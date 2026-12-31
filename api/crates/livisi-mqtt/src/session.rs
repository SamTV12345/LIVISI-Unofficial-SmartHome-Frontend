use std::collections::{BTreeMap, BTreeSet};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::Arc;
use std::time::Duration;

use livisi_exposure::application::{ExposureService, ProtocolStore, Running};
use livisi_exposure::domain::{ExposedDevice, StateChange};
use rumqttc::{
    AsyncClient, Event, EventLoop, LastWill, MqttOptions, Packet, Publish, QoS, Transport,
};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::messages::{self, Message};
use crate::{CHECK, MqttControl, Settings, Status, protocol};

const RETRY: Duration = Duration::from_secs(5);
/// How long a goodbye may take.
const GOODBYE: Duration = Duration::from_secs(2);
/// Under this name the topics that the broker has from us are kept, so that they can be taken back from
/// the broker, also after a restart.
const ANNOUNCED: &str = "announced";
/// More than a home has to say at once.
const WAITING: usize = 5_000;

/// Of two clients with the same id the broker would throw one out.
fn client_id() -> String {
    let random = RandomState::new().build_hasher().finish();
    format!("livisi-{random:016x}")
}

fn options(settings: &Settings) -> MqttOptions {
    let mut options = MqttOptions::new(client_id(), &settings.host, settings.port);
    options.set_keep_alive(Duration::from_secs(30));
    options.set_max_packet_size(256 * 1024, 256 * 1024);
    if !settings.username.is_empty() {
        options.set_credentials(&settings.username, &settings.password);
    }
    if settings.tls {
        options.set_transport(Transport::tls_with_default_config());
    }
    options.set_last_will(LastWill::new(
        messages::STATUS,
        messages::OFFLINE,
        QoS::AtLeastOnce,
        true,
    ));
    options
}

/// Keeps the connection alive and hands on what comes in. It has to run beside the session, which
/// could otherwise wait for itself while it publishes.
fn listen(
    mut connection: EventLoop,
    events: mpsc::UnboundedSender<Result<Event, String>>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            let event = connection.poll().await.map_err(|error| error.to_string());
            let failed = event.is_err();
            if events.send(event).is_err() {
                return;
            }
            if failed {
                tokio::time::sleep(RETRY).await;
            }
        }
    })
}

struct Session<'a> {
    service: &'a Arc<ExposureService>,
    store: &'a Arc<dyn ProtocolStore>,
    client: AsyncClient,
    /// What the broker has from us.
    sent: BTreeMap<String, String>,
    announced: BTreeSet<String>,
}

/// One connection, until the settings change or MQTT is switched off.
pub async fn run(
    service: &Arc<ExposureService>,
    store: &Arc<dyn ProtocolStore>,
    control: &MqttControl,
    settings: Settings,
) {
    let (client, connection) = AsyncClient::new(options(&settings), WAITING);
    let (sender, mut events) = mpsc::unbounded_channel();
    let listener = listen(connection, sender);
    let mut changes = service.changes(&protocol());
    let mut session = Session {
        service,
        store,
        client,
        sent: BTreeMap::new(),
        announced: load_announced(store.as_ref()).await,
    };
    // There while connected; whoever watches the bridges learns from it that MQTT works.
    let mut running: Option<Running> = None;
    let mut check = tokio::time::interval(CHECK);
    loop {
        tokio::select! {
            event = events.recv() => match event {
                Some(Ok(Event::Incoming(Packet::ConnAck(_)))) => {
                    log::info!("MQTT is connected to {}:{}.", settings.host, settings.port);
                    control.set(Status { connected: true, error: None });
                    running = Some(service.running(&protocol()));
                    session.greet().await;
                }
                Some(Ok(Event::Incoming(Packet::Publish(publish)))) => session.hear(publish).await,
                Some(Ok(_)) => {}
                Some(Err(error)) => {
                    if running.take().is_some() || control.status().error.is_none() {
                        log::error!("MQTT is not connected: {error}");
                    }
                    control.set(Status { connected: false, error: Some(error) });
                }
                None => break,
            },
            change = changes.next() => match change {
                Some(StateChange::Changed(device)) if running.is_some() => session.tell(&device),
                Some(_) if running.is_some() => session.sync().await,
                Some(_) => {}
                None => break,
            },
            () = control.wait_until(&mut check) => {
                let on = service.is_enabled(&protocol());
                if running.is_some() {
                    // Switched off, no device is exposed any more, so all are taken back.
                    session.sync().await;
                }
                if !on || Settings::load(store.as_ref()).await.is_ok_and(|now| now != settings) {
                    break;
                }
            }
        }
    }
    if running.is_some() {
        session.leave(&mut events).await;
    }
    listener.abort();
}

impl Session<'_> {
    /// The broker may have forgotten everything, so everything is said again.
    async fn greet(&mut self) {
        self.sent.clear();
        for topic in [messages::COMMANDS, messages::HOME_ASSISTANT_STATUS] {
            if let Err(error) = self.client.try_subscribe(topic, QoS::AtLeastOnce) {
                log::error!("MQTT could not listen to {topic}: {error}");
            }
        }
        self.say(messages::STATUS, messages::ONLINE);
        self.sync().await;
    }

    async fn hear(&mut self, publish: Publish) {
        let payload = String::from_utf8_lossy(&publish.payload).into_owned();
        if publish.topic == messages::HOME_ASSISTANT_STATUS {
            // What the broker kept from before says nothing new.
            if payload == messages::ONLINE && !publish.retain {
                self.sent.clear();
                self.say(messages::STATUS, messages::ONLINE);
                self.sync().await;
            }
            return;
        }
        // A command is meant for now. One the broker kept would switch something at every start.
        if publish.retain {
            log::warn!("Ignoring the retained command under {}.", publish.topic);
            return;
        }
        let (id, command) = match messages::command(&publish.topic, &payload) {
            Ok(understood) => understood,
            Err(error) => {
                log::warn!("MQTT: {error}");
                return;
            }
        };
        let service = self.service.clone();
        tokio::spawn(async move {
            if let Err(error) = service.command(&protocol(), &id, command).await {
                log::warn!("Command {command:?} of MQTT for {} failed: {error:?}", id.0);
            }
        });
    }

    /// Brings the broker up to date with the devices that are selected now.
    async fn sync(&mut self) {
        let devices = match self.service.exposed(&protocol()).await {
            Ok(devices) => devices,
            Err(error) => {
                log::warn!("MQTT cannot read the selection: {error:?}");
                return;
            }
        };
        let wanted: BTreeSet<String> = devices
            .iter()
            .flat_map(|device| [messages::announcements(device), messages::state(device)].concat())
            .map(|message| message.topic)
            .collect();
        let gone: Vec<String> = self.announced.difference(&wanted).cloned().collect();
        for device in &devices {
            self.tell(device);
        }
        for topic in &gone {
            // An empty message makes the broker and Home Assistant forget it.
            self.say(topic, "");
        }
        if !gone.is_empty() || wanted != self.announced {
            self.announced = wanted;
            let topics = serde_json::to_vec(&self.announced).unwrap_or_default();
            if let Err(error) = self.store.store(&protocol(), ANNOUNCED, &topics).await {
                log::warn!("MQTT could not keep what it announced: {}", error.0);
            }
        }
    }

    fn tell(&mut self, device: &ExposedDevice) {
        let all = messages::announcements(device).into_iter();
        for Message { topic, payload } in all.chain(messages::state(device)) {
            self.say(&topic, &payload);
        }
    }

    /// Publishes, unless the broker already has it.
    fn say(&mut self, topic: &str, payload: &str) {
        if self.sent.get(topic).is_some_and(|sent| sent == payload) {
            return;
        }
        match self
            .client
            .try_publish(topic, QoS::AtLeastOnce, true, payload)
        {
            Ok(()) => {
                self.sent.insert(topic.to_owned(), payload.to_owned());
            }
            Err(error) => log::warn!("MQTT could not publish {topic}: {error}"),
        }
    }

    async fn leave(&mut self, events: &mut mpsc::UnboundedReceiver<Result<Event, String>>) {
        self.say(messages::STATUS, messages::OFFLINE);
        if self.client.try_disconnect().is_err() {
            return;
        }
        // The goodbye is sent when the connection says that it is over.
        let _ = tokio::time::timeout(GOODBYE, async {
            while let Some(Ok(event)) = events.recv().await {
                if matches!(event, Event::Outgoing(rumqttc::Outgoing::Disconnect)) {
                    break;
                }
            }
        })
        .await;
    }
}

async fn load_announced(store: &dyn ProtocolStore) -> BTreeSet<String> {
    let kept = store.load(&protocol(), ANNOUNCED).await.ok().flatten();
    kept.and_then(|topics| serde_json::from_slice(&topics).ok())
        .unwrap_or_default()
}
