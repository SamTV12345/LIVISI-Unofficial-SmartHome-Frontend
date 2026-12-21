use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::*;
use crate::application::ports::{StateChanges, StateStream};
use crate::domain::{Ability, StateChange};

fn plug(id: &str) -> ExposedDevice {
    ExposedDevice {
        id: id.into(),
        name: format!("Stecker {id}"),
        room: None,
        abilities: vec![Ability::Switch { on: false }],
        reachable: true,
    }
}

fn contact(id: &str) -> ExposedDevice {
    ExposedDevice {
        abilities: vec![Ability::Contact { open: false }],
        ..plug(id)
    }
}

#[derive(Default)]
struct FakeHome {
    devices: Mutex<Vec<ExposedDevice>>,
    sent: Mutex<Vec<(DeviceId, Command)>>,
}

#[async_trait]
impl HomeAccess for FakeHome {
    async fn devices(&self) -> Result<Vec<ExposedDevice>, AccessError> {
        Ok(self.devices.lock().unwrap().clone())
    }
    async fn send(&self, device: &DeviceId, command: Command) -> Result<(), AccessError> {
        self.sent.lock().unwrap().push((device.clone(), command));
        Ok(())
    }
}

#[derive(Default)]
struct FakeStore {
    enabled: Mutex<HashMap<Protocol, bool>>,
    selected: Mutex<HashMap<Protocol, BTreeSet<DeviceId>>>,
    reads: Mutex<usize>,
}

#[async_trait]
impl ExposureStore for FakeStore {
    async fn enabled_or(&self, protocol: &Protocol, initial: bool) -> Result<bool, StoreError> {
        let mut enabled = self.enabled.lock().unwrap();
        Ok(*enabled.entry(protocol.clone()).or_insert(initial))
    }
    async fn set_enabled(&self, protocol: &Protocol, enabled: bool) -> Result<(), StoreError> {
        let mut all = self.enabled.lock().unwrap();
        all.insert(protocol.clone(), enabled);
        Ok(())
    }
    async fn selected(&self, protocol: &Protocol) -> Result<Vec<DeviceId>, StoreError> {
        *self.reads.lock().unwrap() += 1;
        Ok(self
            .selected
            .lock()
            .unwrap()
            .get(protocol)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .collect())
    }
    async fn set_selected(
        &self,
        protocol: &Protocol,
        device: &DeviceId,
        selected: bool,
    ) -> Result<(), StoreError> {
        let mut all = self.selected.lock().unwrap();
        let entry = all.entry(protocol.clone()).or_default();
        if selected {
            entry.insert(device.clone());
        } else {
            entry.remove(device);
        }
        Ok(())
    }
}

/// Hands out the changes it is given, then ends.
struct FakeChanges(Mutex<Vec<StateChange>>);

impl StateChanges for FakeChanges {
    fn subscribe(&self) -> Box<dyn StateStream> {
        Box::new(Queue(self.0.lock().unwrap().drain(..).collect()))
    }
}

struct Queue(std::collections::VecDeque<StateChange>);

#[async_trait]
impl StateStream for Queue {
    async fn next(&mut self) -> Option<StateChange> {
        self.0.pop_front()
    }
}

fn matter() -> Protocol {
    Protocol::new("matter").unwrap()
}

fn setup(
    devices: Vec<ExposedDevice>,
    changes: Vec<StateChange>,
) -> (ExposureService, Arc<FakeHome>, Arc<FakeStore>) {
    let home = Arc::new(FakeHome {
        devices: Mutex::new(devices),
        ..Default::default()
    });
    let store = Arc::new(FakeStore::default());
    let service = ExposureService::new(
        home.clone(),
        Arc::new(FakeChanges(Mutex::new(changes))),
        store.clone(),
    );
    for protocol in ["matter", "mqtt"] {
        service.remember_enabled(&Protocol::new(protocol).unwrap(), true);
    }
    (service, home, store)
}

#[tokio::test]
async fn what_the_start_says_counts_only_until_somebody_has_decided() {
    let (service, _, _) = setup(vec![], vec![]);
    assert!(!service.load_enabled(&matter(), false).await.unwrap());
    assert!(!service.is_enabled(&matter()));
    assert!(!service.load_enabled(&matter(), true).await.unwrap());

    service.set_enabled(&matter(), true).await.unwrap();
    assert!(service.is_enabled(&matter()));
    assert!(service.load_enabled(&matter(), false).await.unwrap());
}

#[tokio::test]
async fn a_protocol_that_is_switched_off_sees_and_does_nothing_but_keeps_its_selection() {
    let (service, home, _) = setup(vec![plug("a")], vec![]);
    let device = DeviceId::from("a");
    service.select(&matter(), &device, true).await.unwrap();

    service.set_enabled(&matter(), false).await.unwrap();
    assert!(service.exposed(&matter()).await.unwrap().is_empty());
    assert_eq!(
        service
            .command(&matter(), &device, Command::SetSwitch(true))
            .await,
        Err(ExposureError::NotExposed)
    );
    assert!(home.sent.lock().unwrap().is_empty());
    assert!(!service.is_down(&matter()).await.unwrap(), "off on purpose");
    assert!(
        service
            .selection(&matter())
            .await
            .unwrap()
            .contains(&device)
    );

    service.set_enabled(&matter(), true).await.unwrap();
    assert_eq!(service.exposed(&matter()).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_protocol_sees_only_the_devices_selected_for_it() {
    let (service, _, _) = setup(vec![plug("a"), plug("b")], vec![]);
    service.select(&matter(), &"a".into(), true).await.unwrap();

    let ids: Vec<_> = service
        .exposed(&matter())
        .await
        .unwrap()
        .into_iter()
        .map(|d| d.id)
        .collect();
    assert_eq!(ids, vec![DeviceId::from("a")]);
    assert!(
        service
            .exposed(&Protocol::new("mqtt").unwrap())
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn an_unknown_device_cannot_be_selected_but_a_gone_one_can_be_removed() {
    let (service, home, _) = setup(vec![plug("a")], vec![]);
    assert_eq!(
        service.select(&matter(), &"nope".into(), true).await,
        Err(ExposureError::UnknownDevice)
    );

    service.select(&matter(), &"a".into(), true).await.unwrap();
    home.devices.lock().unwrap().clear();
    service.select(&matter(), &"a".into(), false).await.unwrap();
    assert!(service.exposed(&matter()).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_command_reaches_the_home_only_for_a_selected_device_that_can_do_it() {
    let (service, home, _) = setup(vec![plug("a"), plug("b"), contact("c")], vec![]);
    service.select(&matter(), &"a".into(), true).await.unwrap();
    service.select(&matter(), &"c".into(), true).await.unwrap();

    service
        .command(&matter(), &"a".into(), Command::SetSwitch(true))
        .await
        .unwrap();
    assert_eq!(
        service
            .command(&matter(), &"b".into(), Command::SetSwitch(true))
            .await,
        Err(ExposureError::NotExposed)
    );
    assert_eq!(
        service
            .command(&matter(), &"c".into(), Command::SetSwitch(true))
            .await,
        Err(ExposureError::Unsupported)
    );
    assert_eq!(
        service
            .command(&matter(), &"a".into(), Command::set_target(21.0).unwrap())
            .await,
        Err(ExposureError::Unsupported)
    );

    // Only the one allowed command got through.
    assert_eq!(
        *home.sent.lock().unwrap(),
        vec![(DeviceId::from("a"), Command::SetSwitch(true))]
    );
}

#[tokio::test]
async fn another_protocols_selection_does_not_allow_a_command() {
    let (service, home, _) = setup(vec![plug("a")], vec![]);
    service.select(&matter(), &"a".into(), true).await.unwrap();
    let mqtt = Protocol::new("mqtt").unwrap();

    assert_eq!(
        service
            .command(&mqtt, &"a".into(), Command::SetSwitch(true))
            .await,
        Err(ExposureError::NotExposed)
    );
    assert!(home.sent.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_feed_passes_selected_devices_and_resyncs_and_skips_the_rest() {
    let changes = vec![
        StateChange::Changed(plug("b")),
        StateChange::Changed(plug("a")),
        StateChange::Removed("b".into()),
        StateChange::Resync,
        StateChange::Removed("a".into()),
    ];
    let (service, _, _) = setup(vec![plug("a"), plug("b")], changes);
    service.select(&matter(), &"a".into(), true).await.unwrap();

    let mut feed = service.changes(&matter());
    assert_eq!(feed.next().await, Some(StateChange::Changed(plug("a"))));
    assert_eq!(feed.next().await, Some(StateChange::Resync));
    assert_eq!(feed.next().await, Some(StateChange::Removed("a".into())));
    assert_eq!(feed.next().await, None);
}

#[tokio::test]
async fn the_selection_is_read_from_the_store_once_not_for_every_change() {
    let changes = (0..20).map(|_| StateChange::Changed(plug("a"))).collect();
    let (service, _, store) = setup(vec![plug("a")], changes);
    service.select(&matter(), &"a".into(), true).await.unwrap();

    let mut feed = service.changes(&matter());
    while feed.next().await.is_some() {}
    assert!(
        *store.reads.lock().unwrap() <= 1,
        "the store was asked {} times",
        store.reads.lock().unwrap()
    );
}

#[test]
fn a_protocol_name_is_a_safe_key() {
    assert!(Protocol::new("matter").is_ok());
    assert!(Protocol::new("mqtt-2").is_ok());
    for bad in ["", "Matter", "ma tter", "a/b", &"x".repeat(33)] {
        assert!(Protocol::new(bad).is_err(), "{bad:?}");
    }
}

#[tokio::test]
async fn a_protocol_is_down_when_devices_are_selected_but_nobody_serves_them() {
    let (service, home, _) = setup(vec![plug("a")], vec![]);
    assert!(!service.is_down(&matter()).await.unwrap(), "nothing to do");

    service.select(&matter(), &"a".into(), true).await.unwrap();
    assert!(service.is_down(&matter()).await.unwrap());

    let running = service.running(&matter());
    assert!(!service.is_down(&matter()).await.unwrap());
    drop(running);
    // Also when the home has lost its devices, as long as they are selected.
    home.devices.lock().unwrap().clear();
    assert!(service.is_down(&matter()).await.unwrap());
}
