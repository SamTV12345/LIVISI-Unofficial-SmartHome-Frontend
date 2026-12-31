//! The adapter against a broker that knows just enough of MQTT.

use std::collections::{BTreeMap, HashMap, HashSet};

use async_trait::async_trait;
use bytes::BytesMut;
use livisi_exposure::application::{
    AccessError, ExposureStore, HomeAccess, StateChanges, StateStream, StoreError,
};
use livisi_exposure::domain::{Ability, Command, DeviceId, StateChange};
use rumqttc::mqttbytes::QoS;
use rumqttc::mqttbytes::v4::{
    ConnAck, ConnectReturnCode, Packet, PubAck, Publish, SubAck, SubscribeReasonCode,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::broadcast;

use super::*;

#[derive(Clone, Default)]
struct Broker(Arc<Mutex<Kept>>);

#[derive(Default)]
struct Kept {
    topics: BTreeMap<String, String>,
    logins: Vec<Option<(String, String)>>,
}

impl Broker {
    /// Listens on a port of its own. What is sent into the channel goes to the gateway.
    async fn start(self) -> (u16, broadcast::Sender<Publish>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sender, _) = broadcast::channel::<Publish>(8);
        let to_gateway = sender.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let (broker, mut to_gateway) = (self.clone(), to_gateway.subscribe());
                tokio::spawn(async move {
                    let mut received = BytesMut::new();
                    loop {
                        let mut answer = BytesMut::new();
                        tokio::select! {
                            read = stream.read_buf(&mut received) => {
                                if read.unwrap_or(0) == 0 {
                                    return;
                                }
                                while let Ok(packet) = Packet::read(&mut received, 1 << 20) {
                                    broker.take(packet, &mut answer);
                                }
                            }
                            Ok(message) = to_gateway.recv() => {
                                message.write(&mut answer).unwrap();
                            }
                        }
                        if stream.write_all(&answer).await.is_err() {
                            return;
                        }
                    }
                });
            }
        });
        (port, sender)
    }

    fn take(&self, packet: Packet, answer: &mut BytesMut) {
        let mut kept = self.0.lock().unwrap();
        match packet {
            Packet::Connect(connect) => {
                let login = connect.login.map(|login| (login.username, login.password));
                kept.logins.push(login);
                ConnAck::new(ConnectReturnCode::Success, false)
                    .write(answer)
                    .unwrap();
            }
            Packet::Subscribe(subscribe) => {
                let codes = vec![SubscribeReasonCode::Success(QoS::AtMostOnce)];
                SubAck::new(subscribe.pkid, codes).write(answer).unwrap();
            }
            Packet::Publish(publish) => {
                assert!(publish.retain);
                PubAck::new(publish.pkid).write(answer).unwrap();
                let payload = String::from_utf8(publish.payload.to_vec()).unwrap();
                if payload.is_empty() {
                    kept.topics.remove(&publish.topic);
                } else {
                    kept.topics.insert(publish.topic, payload);
                }
            }
            _ => {}
        }
    }

    async fn until(&self, what: &str, check: impl Fn(&Kept) -> bool) {
        for _ in 0..200 {
            if check(&self.0.lock().unwrap()) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{what}: {:?}", self.0.lock().unwrap().topics);
    }
}

struct Home {
    plug_on: Mutex<bool>,
    sent: Mutex<Vec<Command>>,
    changes: broadcast::Sender<StateChange>,
}

impl Home {
    fn plug(&self) -> ExposedDevice {
        ExposedDevice {
            id: "plug".into(),
            name: "Stehlampe".into(),
            room: None,
            abilities: vec![Ability::Switch {
                on: *self.plug_on.lock().unwrap(),
            }],
            reachable: true,
        }
    }
}

struct HomeHandle(Arc<Home>);

#[async_trait]
impl HomeAccess for HomeHandle {
    async fn devices(&self) -> Result<Vec<ExposedDevice>, AccessError> {
        Ok(vec![self.0.plug()])
    }
    async fn send(&self, _device: &DeviceId, command: Command) -> Result<(), AccessError> {
        self.0.sent.lock().unwrap().push(command);
        *self.0.plug_on.lock().unwrap() = command == Command::SetSwitch(true);
        let _ = self.0.changes.send(StateChange::Changed(self.0.plug()));
        Ok(())
    }
}

impl StateChanges for HomeHandle {
    fn subscribe(&self) -> Box<dyn StateStream> {
        Box::new(Stream(self.0.changes.subscribe()))
    }
}

struct Stream(broadcast::Receiver<StateChange>);

#[async_trait]
impl StateStream for Stream {
    async fn next(&mut self) -> Option<StateChange> {
        self.0.recv().await.ok()
    }
}

#[derive(Default)]
struct Store {
    enabled: Mutex<bool>,
    selected: Mutex<HashSet<DeviceId>>,
    blobs: Mutex<HashMap<String, Vec<u8>>>,
}

#[async_trait]
impl ExposureStore for Store {
    async fn enabled_or(&self, _: &Protocol, initial: bool) -> Result<bool, StoreError> {
        *self.enabled.lock().unwrap() = initial;
        Ok(initial)
    }
    async fn set_enabled(&self, _: &Protocol, enabled: bool) -> Result<(), StoreError> {
        *self.enabled.lock().unwrap() = enabled;
        Ok(())
    }
    async fn selected(&self, _: &Protocol) -> Result<Vec<DeviceId>, StoreError> {
        Ok(self.selected.lock().unwrap().iter().cloned().collect())
    }
    async fn set_selected(
        &self,
        _: &Protocol,
        device: &DeviceId,
        selected: bool,
    ) -> Result<(), StoreError> {
        let mut all = self.selected.lock().unwrap();
        if selected {
            all.insert(device.clone());
        } else {
            all.remove(device);
        }
        Ok(())
    }
}

#[async_trait]
impl ProtocolStore for Store {
    async fn load(&self, _: &Protocol, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.blobs.lock().unwrap().get(key).cloned())
    }
    async fn store(&self, _: &Protocol, key: &str, value: &[u8]) -> Result<(), StoreError> {
        let mut blobs = self.blobs.lock().unwrap();
        blobs.insert(key.to_owned(), value.to_vec());
        Ok(())
    }
    async fn remove(&self, _: &Protocol, key: &str) -> Result<(), StoreError> {
        self.blobs.lock().unwrap().remove(key);
        Ok(())
    }
}

const ANNOUNCEMENT: &str = "homeassistant/switch/livisi_plug/switch/config";
const STATE: &str = "livisi/plug/state";

fn command(payload: &str, retain: bool) -> Publish {
    let mut publish = Publish::new("livisi/plug/switch/set", QoS::AtMostOnce, payload);
    publish.retain = retain;
    publish
}

#[tokio::test]
async fn a_selected_device_is_announced_switched_and_taken_back() {
    let broker = Broker::default();
    let (port, to_gateway) = broker.clone().start().await;
    let home = Arc::new(Home {
        plug_on: Mutex::new(false),
        sent: Mutex::default(),
        changes: broadcast::channel(8).0,
    });
    let store = Arc::new(Store::default());
    let service = Arc::new(ExposureService::new(
        Arc::new(HomeHandle(home.clone())),
        Arc::new(HomeHandle(home.clone())),
        store.clone(),
    ));
    let mqtt = protocol();
    let plug = DeviceId::from("plug");
    service.load_enabled(&mqtt, true).await.unwrap();
    service.select(&mqtt, &plug, true).await.unwrap();
    let settings = Settings {
        host: "127.0.0.1".into(),
        port,
        username: "sam".into(),
        password: "secret".into(),
        ..Settings::default()
    };
    settings.save(store.as_ref()).await.unwrap();

    let control = spawn(service.clone(), store.clone());
    broker
        .until("the plug is announced", |kept| {
            kept.topics.contains_key(ANNOUNCEMENT)
                && kept
                    .topics
                    .get(STATE)
                    .is_some_and(|state| state.contains("OFF"))
                && kept
                    .topics
                    .get("livisi/status")
                    .is_some_and(|status| status == "online")
        })
        .await;
    assert!(control.status().connected);
    assert!(!service.is_down(&mqtt).await.unwrap());
    assert_eq!(
        broker.0.lock().unwrap().logins,
        [Some(("sam".to_owned(), "secret".to_owned()))]
    );

    // Only a command that is meant for now counts.
    to_gateway.send(command("OFF", true)).unwrap();
    to_gateway.send(command("ON", false)).unwrap();
    broker
        .until("the plug is on", |kept| {
            kept.topics
                .get(STATE)
                .is_some_and(|state| state.contains("ON"))
        })
        .await;
    assert_eq!(*home.sent.lock().unwrap(), [Command::SetSwitch(true)]);

    service.select(&mqtt, &plug, false).await.unwrap();
    control.settings_changed();
    broker
        .until("only the status is left", |kept| {
            kept.topics.keys().eq(["livisi/status"])
        })
        .await;

    service.set_enabled(&mqtt, false).await.unwrap();
    control.settings_changed();
    broker
        .until("the gateway says goodbye", |kept| {
            kept.topics["livisi/status"] == "offline"
        })
        .await;
    for _ in 0..50 {
        if control.status() == Status::default() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("still {:?}", control.status());
}

#[tokio::test]
async fn a_broker_that_does_not_answer_is_named_as_the_reason() {
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        listener.local_addr().unwrap().port()
    };
    let home = Arc::new(Home {
        plug_on: Mutex::new(false),
        sent: Mutex::default(),
        changes: broadcast::channel(8).0,
    });
    let store = Arc::new(Store::default());
    let service = Arc::new(ExposureService::new(
        Arc::new(HomeHandle(home.clone())),
        Arc::new(HomeHandle(home)),
        store.clone(),
    ));
    service.load_enabled(&protocol(), true).await.unwrap();
    let settings = Settings {
        host: "127.0.0.1".into(),
        port,
        ..Settings::default()
    };
    settings.save(store.as_ref()).await.unwrap();
    let control = spawn(service, store);
    for _ in 0..100 {
        if let Status {
            connected: false,
            error: Some(error),
        } = control.status()
        {
            assert!(error.contains("refused"), "{error}");
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no reason given");
}
