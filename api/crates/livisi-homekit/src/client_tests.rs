//! The whole bridge against a HomeKit controller we did not write (`tests/homekit_client.py`, on
//! top of aiohomekit, which Home Assistant uses). The other tests play the controller themselves
//! and so cannot notice when both sides share a mistake.
//!
//! Needs `pip install -r crates/livisi-homekit/tests/requirements.txt`. Without it the test is
//! skipped, unless `LIVISI_HOMEKIT_CLIENT_REQUIRED` is set, as it is in CI.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command as Process, Stdio};
use std::time::Duration;

use async_trait::async_trait;
use livisi_exposure::application::{
    AccessError, ExposureStore, HomeAccess, StateChanges, StateStream, StoreError,
};
use livisi_exposure::domain::{Command, DeviceId};
use serde_json::{Value, json};
use tokio::sync::broadcast;

use super::*;

/// A home that does what it is told and reports it, like the real one.
struct FakeHome {
    devices: Mutex<Vec<ExposedDevice>>,
    sent: Mutex<Vec<Command>>,
    changes: broadcast::Sender<StateChange>,
}

impl FakeHome {
    fn set(&self, id: &str, ability: Ability) {
        self.change(id, |device| device.abilities = vec![ability]);
    }

    fn change(&self, id: &str, change: impl FnOnce(&mut ExposedDevice)) {
        let mut devices = self.devices.lock().unwrap();
        let device = devices.iter_mut().find(|d| d.id.0 == id).unwrap();
        change(device);
        let _ = self.changes.send(StateChange::Changed(device.clone()));
    }
}

#[async_trait]
impl HomeAccess for FakeHome {
    async fn devices(&self) -> Result<Vec<ExposedDevice>, AccessError> {
        Ok(self.devices.lock().unwrap().clone())
    }
    async fn send(&self, device: &DeviceId, command: Command) -> Result<(), AccessError> {
        self.sent.lock().unwrap().push(command);
        if let Command::SetSwitch(on) = command {
            self.set(&device.0, Ability::Switch { on });
        }
        Ok(())
    }
}

struct Changes(broadcast::Sender<StateChange>);
struct Stream(broadcast::Receiver<StateChange>);

impl StateChanges for Changes {
    fn subscribe(&self) -> Box<dyn StateStream> {
        Box::new(Stream(self.0.subscribe()))
    }
}

#[async_trait]
impl StateStream for Stream {
    async fn next(&mut self) -> Option<StateChange> {
        self.0.recv().await.ok()
    }
}

#[derive(Default)]
struct Selection(Mutex<BTreeSet<DeviceId>>);

#[async_trait]
impl ExposureStore for Selection {
    async fn enabled_or(&self, _protocol: &Protocol, initial: bool) -> Result<bool, StoreError> {
        Ok(initial)
    }
    async fn set_enabled(&self, _protocol: &Protocol, _enabled: bool) -> Result<(), StoreError> {
        Ok(())
    }
    async fn selected(&self, _protocol: &Protocol) -> Result<Vec<DeviceId>, StoreError> {
        Ok(self.0.lock().unwrap().iter().cloned().collect())
    }
    async fn set_selected(
        &self,
        _protocol: &Protocol,
        device: &DeviceId,
        selected: bool,
    ) -> Result<(), StoreError> {
        let mut all = self.0.lock().unwrap();
        if selected {
            all.insert(device.clone());
        } else {
            all.remove(device);
        }
        Ok(())
    }
}

/// What was announced, as `(c#, paired)`.
#[derive(Clone, Default)]
struct Announced(Arc<Mutex<Vec<(u32, bool)>>>);

impl Announcer for Announced {
    fn announce(&mut self, record: &HapServiceRecord) {
        self.0
            .lock()
            .unwrap()
            .push((record.config_number, record.paired));
    }
    fn withdraw(&mut self) {}
}

impl Announced {
    async fn becomes(&self, expected: (u32, bool)) {
        for _ in 0..300 {
            if self.0.lock().unwrap().last() == Some(&expected) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("announced {:?}, not {expected:?}", self.0.lock().unwrap());
    }
}

/// The foreign controller, one answer per command.
struct Controller {
    process: Child,
    stdin: ChildStdin,
    stdout: Option<BufReader<ChildStdout>>,
}

impl Controller {
    /// `None` when aiohomekit is not installed and nobody insists on it.
    async fn start(port: u16) -> Option<Self> {
        let python = std::env::var("LIVISI_HOMEKIT_PYTHON").unwrap_or("python3".to_owned());
        let installed = Process::new(&python)
            .args(["-c", "import aiohomekit"])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if !installed {
            assert!(
                std::env::var_os("LIVISI_HOMEKIT_CLIENT_REQUIRED").is_none(),
                "aiohomekit is required but not installed for {python}"
            );
            eprintln!("skipped: aiohomekit is not installed");
            return None;
        }
        let mut process = Process::new(python)
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/homekit_client.py"
            ))
            .arg(port.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut controller = Self {
            stdin: process.stdin.take().unwrap(),
            stdout: process.stdout.take().map(BufReader::new),
            process,
        };
        assert_eq!(controller.answer().await, json!({"ok": "ready"}));
        Some(controller)
    }

    /// Reads on a thread of its own, so that the bridge goes on meanwhile.
    async fn answer(&mut self) -> Value {
        let mut stdout = self.stdout.take().unwrap();
        let (stdout, line) = tokio::task::spawn_blocking(move || {
            let mut line = String::new();
            stdout.read_line(&mut line).unwrap();
            (stdout, line)
        })
        .await
        .unwrap();
        self.stdout = Some(stdout);
        serde_json::from_str(&line).expect("the controller died, see its output above")
    }

    async fn ask(&mut self, command: Value) -> Value {
        writeln!(self.stdin, "{command}").unwrap();
        self.answer().await
    }

    async fn ok(&mut self, command: Value) -> Value {
        let mut answer = self.ask(command.clone()).await;
        assert!(answer.get("ok").is_some(), "{command} gave {answer}");
        answer["ok"].take()
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn device(id: &str, name: &str, ability: Ability) -> ExposedDevice {
    ExposedDevice {
        id: DeviceId::from(id),
        name: name.to_owned(),
        room: None,
        abilities: vec![ability],
        reachable: true,
    }
}

fn free_port() -> u16 {
    let probe = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    probe.local_addr().unwrap().port()
}

/// The iid of the characteristic each kind of device has first (see `device::layout`).
const MAIN: u64 = 9;
const HEATING_MODE: u64 = 10;
const TARGET_TEMPERATURE: u64 = 12;

#[tokio::test]
async fn a_foreign_homekit_controller_can_pair_and_use_the_bridge() {
    let port = free_port();
    let Some(mut controller) = Controller::start(port).await else {
        return;
    };

    let changes = broadcast::Sender::new(16);
    let home = Arc::new(FakeHome {
        devices: Mutex::new(vec![
            device("a-window", "Fenster", Ability::Contact { open: false }),
            device(
                "a-smoke",
                "Rauchmelder",
                Ability::Smoke {
                    alarm: false,
                    battery_low: false,
                },
            ),
            device("a-motion", "Flur", Ability::Motion { detected: false }),
            device("b-plug", "Stecker", Ability::Switch { on: true }),
            device(
                "c-heating",
                "Heizung",
                Ability::Thermostat {
                    current: Some(20.0),
                    target: Some(21.0),
                },
            ),
        ]),
        sent: Mutex::default(),
        changes: changes.clone(),
    });
    let service = Arc::new(ExposureService::new(
        home.clone(),
        Arc::new(Changes(changes)),
        Arc::new(Selection::default()),
    ));
    service.load_enabled(&protocol(), true).await.unwrap();
    for id in ["b-plug", "c-heating"] {
        let id = DeviceId::from(id);
        service.select(&protocol(), &id, true).await.unwrap();
    }
    let store: Arc<dyn ProtocolStore> = Arc::new(memory::Memory::default());
    let announced = Announced::default();
    assert!(service.is_down(&protocol()).await.unwrap());
    let bridge = tokio::spawn(supervise(
        service.clone(),
        store.clone(),
        Config { port },
        announced.clone(),
    ));
    announced.becomes((1, false)).await;

    assert!(!service.is_down(&protocol()).await.unwrap());

    // Pairing takes the very code the settings page shows, and no other.
    let code = pairing_info(store.as_ref()).await.unwrap().unwrap();
    let wrong = controller.ask(json!(["pair", "111-22-333"])).await;
    assert_eq!(wrong, json!({"error": "AuthenticationError"}));
    controller.ok(json!(["pair", code.manual_code])).await;
    announced.becomes((1, true)).await;
    let pairings = controller.ok(json!(["pairings"])).await;
    assert_eq!(pairings, json!(["admin"]));

    let accessories = controller.ok(json!(["accessories"])).await;
    assert_eq!(
        accessories,
        json!({"1": "LIVISI Bridge", "2": "Stecker", "3": "Heizung"})
    );

    // Reading, also what the bridge says about itself.
    let read = controller.ok(json!(["read", 2, MAIN])).await;
    assert_eq!(read, json!({"value": true}));
    let read = controller.ok(json!(["read", 1, 5])).await;
    assert_eq!(read, json!({"value": "LIVISI Bridge"}));

    // Writing: a boolean, the same as a number, identify, and the heating.
    for (aid, iid, value) in [
        (2, MAIN, json!(false)),
        (2, MAIN, json!(1)),
        (1, device::IDENTIFY_IID, json!(true)),
        (2, device::IDENTIFY_IID, json!(true)),
        (3, HEATING_MODE, json!(1)),
        (3, TARGET_TEMPERATURE, json!(22.5)),
    ] {
        let failed = controller.ok(json!(["write", aid, iid, value])).await;
        assert_eq!(failed, json!([]), "writing {value} to {aid}.{iid}");
    }
    let failed = controller.ok(json!(["write", 2, 5, "Nope"])).await;
    assert_eq!(failed, json!([-70404]), "a name is read only");
    let expected = [
        Command::SetSwitch(false),
        Command::SetSwitch(true),
        Command::SetTarget(22.5),
    ];
    for _ in 0..50 {
        if home.sent.lock().unwrap().len() >= expected.len() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // Each device has a queue of its own, so only the order per device is fixed.
    let sent = home.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), expected.len(), "{sent:?}");
    assert!(expected.iter().all(|c| sent.contains(c)), "{sent:?}");

    // A change in the home reaches the controller without it asking.
    let failed = controller.ok(json!(["subscribe", 2, MAIN])).await;
    assert_eq!(failed, json!([]));
    home.set("b-plug", Ability::Switch { on: false });
    let event = controller.ok(json!(["event"])).await;
    assert_eq!(event, json!([2, MAIN, false]));

    // A device out of reach has no current value, but it still has its name. Back again it says
    // so, although it is switched as before.
    home.change("b-plug", |device| device.reachable = false);
    let mut read = Value::Null;
    for _ in 0..50 {
        read = controller.ok(json!(["read", 2, MAIN])).await;
        if read.get("value").is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(read["status"], json!(-70402), "{read}");
    let read = controller.ok(json!(["read", 2, 5])).await;
    assert_eq!(read, json!({"value": "Stecker"}));
    home.change("b-plug", |device| device.reachable = true);
    let event = controller.ok(json!(["event"])).await;
    assert_eq!(event, json!([2, MAIN, false]));

    // Another device, first in the order of ids: the known ones keep their numbers, the old
    // connection ends, the subscription works on the new one, and the controllers are told.
    controller.ok(json!(["forget_reconnects"])).await;
    let window = DeviceId::from("a-window");
    service.select(&protocol(), &window, true).await.unwrap();
    controller.ok(json!(["reconnected"])).await;
    announced.becomes((2, true)).await;
    let accessories = controller.ok(json!(["accessories"])).await;
    assert_eq!(
        accessories,
        json!({"1": "LIVISI Bridge", "2": "Stecker", "3": "Heizung", "4": "Fenster"})
    );

    // Smoke and motion reach a controller that subscribed, and motion ends again.
    controller.ok(json!(["forget_reconnects"])).await;
    for id in ["a-motion", "a-smoke"] {
        let id = DeviceId::from(id);
        service.select(&protocol(), &id, true).await.unwrap();
    }
    controller.ok(json!(["reconnected"])).await;
    announced.becomes((3, true)).await;
    let accessories = controller.ok(json!(["accessories"])).await;
    assert_eq!(accessories["5"], "Flur");
    assert_eq!(accessories["6"], "Rauchmelder");
    let smoke = |alarm| Ability::Smoke {
        alarm,
        battery_low: false,
    };
    let motion = |detected| Ability::Motion { detected };
    for aid in [5, 6] {
        let failed = controller.ok(json!(["subscribe", aid, MAIN])).await;
        assert_eq!(failed, json!([]));
    }
    for (id, ability, event) in [
        ("a-smoke", smoke(true), json!([6, MAIN, 1])),
        ("a-motion", motion(true), json!([5, MAIN, true])),
        ("a-motion", motion(false), json!([5, MAIN, false])),
        ("a-smoke", smoke(false), json!([6, MAIN, 0])),
    ] {
        home.set(id, ability);
        assert_eq!(controller.ok(json!(["event"])).await, event);
    }

    // Removed in the app, the bridge can be set up again at once.
    controller.ok(json!(["unpair"])).await;
    announced.becomes((3, false)).await;
    controller.ok(json!(["pair", code.manual_code])).await;
    announced.becomes((3, true)).await;

    // Switched off, the bridge closes its port; switched on again, the pairing is still good.
    let open = async || TcpListener::bind(("0.0.0.0", port)).await.is_err();
    assert!(open().await);
    service.set_enabled(&protocol(), false).await.unwrap();
    for _ in 0..200 {
        if !open().await {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(!open().await, "the port is still open");
    // The connection from before is gone as well.
    let read = controller.ask(json!(["read", 2, 5])).await;
    assert!(read.get("error").is_some(), "{read}");
    service.set_enabled(&protocol(), true).await.unwrap();
    let mut read = Value::Null;
    for _ in 0..20 {
        read = controller.ask(json!(["read", 2, 5])).await;
        if read.get("error").is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    assert_eq!(read, json!({"ok": {"value": "Stecker"}}));

    bridge.abort();
}
