//! Restore wired to the home: the saved configuration, the controller and its device search as
//! the ports of `livisi-restore`, and the controller's `DeviceFound` events as what drives it.
//! This is the only place that knows both sides.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use livisi_home::application::HomeService;
use livisi_home::domain::action::ActionPost;
use livisi_home::domain::home::Home;
use livisi_home::domain::livisi_response_type::LivisResponseType;
use livisi_home::domain::location::{LocationConfig, LocationResponse};
use livisi_home::domain::socket_event::{SocketData, SocketEvent};
use livisi_restore::domain::{Blueprint, BlueprintDevice, Room, Target};
use livisi_restore::{Blueprints, Discovery, Found, RestoreService, TargetHome};
use livisi_snapshots::Snapshots;
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedReceiver;

/// The namespace the controller's own actions go out in.
const CONTROLLER_NAMESPACE: &str = "core.RWE";

/// The saved configuration with the most devices, read as a blueprint.
pub(crate) struct SnapshotBlueprints {
    snapshots: Snapshots,
}

impl SnapshotBlueprints {
    pub(crate) fn new(snapshots: Snapshots) -> Self {
        Self { snapshots }
    }
}

#[async_trait]
impl Blueprints for SnapshotBlueprints {
    async fn best(&self) -> Result<Option<Blueprint>, String> {
        let Some(saved) = self.snapshots.richest().await? else {
            return Ok(None);
        };
        let home: Home = serde_json::from_value(saved)
            .map_err(|err| format!("Could not read the saved configuration: {err}"))?;
        Ok(Some(blueprint_of(&home)))
    }
}

fn blueprint_of(home: &Home) -> Blueprint {
    let rooms = home
        .locations
        .iter()
        .map(|location| Room {
            id: location.id.clone(),
            name: location.config.name.clone(),
            kind: location.config.r#type.clone(),
        })
        .collect();
    let devices = home
        .devices
        .values()
        .map(|device| BlueprintDevice {
            serial: device.serial_number.clone(),
            manufacturer: device.manufacturer.clone(),
            kind: device.r#type.clone(),
            name: device
                .config
                .as_ref()
                .and_then(|config| config.name.clone())
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| device.serial_number.clone()),
            room_id: device
                .location
                .as_deref()
                .map(|href| href.trim_start_matches("/location/").to_owned()),
        })
        .collect();
    Blueprint { rooms, devices }
}

/// The controller the devices are brought back onto.
pub(crate) struct ControllerTarget {
    home: HomeService,
}

impl ControllerTarget {
    pub(crate) fn new(home: HomeService) -> Self {
        Self { home }
    }
}

#[async_trait]
impl TargetHome for ControllerTarget {
    async fn state(&self) -> Result<Target, String> {
        let rooms = self
            .home
            .locations_now()
            .await
            .map_err(|err| err.to_string())?
            .into_iter()
            .map(|location| Room {
                id: location.id,
                name: location.config.name,
                kind: location.config.r#type,
            })
            .collect();
        let serials = self
            .home
            .devices_now()
            .await
            .map_err(|err| err.to_string())?
            .0
            .into_iter()
            .map(|device| device.serial_number)
            .collect();
        Ok(Target { rooms, serials })
    }

    async fn create_room(&self, name: &str, kind: &str) -> Result<String, String> {
        let created = self
            .home
            .create_location(LocationResponse {
                id: String::new(),
                config: LocationConfig {
                    name: name.to_owned(),
                    r#type: kind.to_owned(),
                },
                tags: None,
                devices: None,
            })
            .await
            .map_err(|err| err.to_string())?;
        self.home.refresh_locations().await;
        Ok(created.id)
    }

    async fn configure(
        &self,
        found: &Found,
        name: &str,
        room_id: Option<&str>,
    ) -> Result<(), String> {
        // The same call the "add device" page makes.
        self.home
            .update_device(found.id.clone(), device_body(found, name, room_id))
            .await
            .map_err(|err| err.to_string())?;
        self.home.refresh_locations().await;
        Ok(())
    }
}

/// The found device as the controller reported it, with the name and room the person had given it.
fn device_body(found: &Found, name: &str, room_id: Option<&str>) -> Value {
    let mut body = found.document.clone();
    if let Some(object) = body.as_object_mut() {
        let config = object.entry("config").or_insert_with(|| json!({}));
        match config.as_object_mut() {
            Some(config) => {
                config.insert("name".into(), json!(name));
            }
            None => *config = json!({ "name": name }),
        }
        if let Some(room_id) = room_id {
            object.insert("location".into(), json!(format!("/location/{room_id}")));
        }
    }
    body
}

/// The controller's own search for new devices.
pub(crate) struct ControllerDiscovery {
    home: HomeService,
}

impl ControllerDiscovery {
    pub(crate) fn new(home: HomeService) -> Self {
        Self { home }
    }

    async fn send(&self, kind: &str) -> Result<(), String> {
        let controller = self
            .home
            .read(|home| {
                home.devices
                    .iter()
                    .find(|(_, device)| matches!(device.r#type.as_str(), "SHC" | "SHCA"))
                    .map(|(id, _)| id.clone())
            })
            .ok_or_else(|| "The controller is not known yet.".to_owned())?;
        let action = ActionPost {
            r#type: kind.to_owned(),
            id: action_id(),
            namespace: CONTROLLER_NAMESPACE.to_owned(),
            target: format!("/device/{controller}"),
            params: None,
        };
        match self.home.post_action(action).await {
            Ok(LivisResponseType::Ok(_)) => Ok(()),
            Ok(LivisResponseType::Err(err)) => Err(format!("The controller refused: {err:?}")),
            Err(err) => Err(err.to_string()),
        }
    }
}

#[async_trait]
impl Discovery for ControllerDiscovery {
    async fn start(&self) -> Result<(), String> {
        self.send("ActivateDeviceDiscovery").await
    }

    async fn stop(&self) -> Result<(), String> {
        self.send("DeactivateDeviceDiscovery").await
    }
}

/// An id for an action: unique within this process and the clock, which is all the controller asks.
fn action_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!(
        "{:032x}",
        nanos ^ u128::from(COUNTER.fetch_add(1, Ordering::Relaxed))
    )
}

/// What the controller reports when it finds a device, if `event` is that.
pub(crate) fn found_device(event: &SocketEvent) -> Option<Found> {
    if event.r#type.rsplit('/').next()? != "DeviceFound" {
        return None;
    }
    let Some(SocketData::Value(data)) = &event.data else {
        return None;
    };
    Some(Found {
        id: data.get("id")?.as_str()?.to_owned(),
        serial: data.get("serialNumber")?.as_str()?.to_owned(),
        document: data.clone(),
    })
}

/// Hands every found device to the restore, one after the other.
pub(crate) fn spawn_finds(mut finds: UnboundedReceiver<Found>, restore: Arc<RestoreService>) {
    tokio::spawn(async move {
        while let Some(found) = finds.recv().await {
            restore.on_found(&found).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(value: Value) -> SocketEvent {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_found_device_event_carries_the_device_as_reported() {
        let found = found_device(&event(json!({
            "type": "DeviceFound",
            "namespace": "core.RWE",
            "source": "/device/SHC",
            "timestamp": "2026-12-19T10:00:00Z",
            "data": {"id": "abc", "serialNumber": "S1", "type": "PSS", "config": {"name": "x"}}
        })))
        .unwrap();
        assert_eq!((found.id.as_str(), found.serial.as_str()), ("abc", "S1"));
        assert_eq!(found.document["type"], "PSS");
    }

    #[test]
    fn other_events_and_incomplete_finds_are_no_finds() {
        let other = json!({"type": "StateChanged", "namespace": "n", "source": "s", "timestamp": "t", "data": {"id": "a", "serialNumber": "S"}});
        assert!(found_device(&event(other)).is_none());
        let incomplete = json!({"type": "DeviceFound", "namespace": "n", "source": "s", "timestamp": "t", "data": {"id": "a"}});
        assert!(found_device(&event(incomplete)).is_none());
    }

    #[test]
    fn the_device_is_saved_with_its_old_name_and_room_and_everything_else_as_found() {
        let found = Found {
            id: "abc".into(),
            serial: "S1".into(),
            document: json!({"id": "abc", "serialNumber": "S1", "config": {"name": "new", "protocolId": "p"}}),
        };
        let body = device_body(&found, "Kaffeemaschine", Some("r7"));
        assert_eq!(
            body["config"],
            json!({"name": "Kaffeemaschine", "protocolId": "p"})
        );
        assert_eq!(body["location"], "/location/r7");
        assert_eq!(body["serialNumber"], "S1");
        assert!(device_body(&found, "x", None).get("location").is_none());
    }

    #[test]
    fn a_device_without_config_gets_one() {
        let found = Found {
            id: "a".into(),
            serial: "S".into(),
            document: json!({"id": "a"}),
        };
        assert_eq!(
            device_body(&found, "Lampe", None)["config"],
            json!({"name": "Lampe"})
        );
    }

    #[test]
    fn the_blueprint_reads_names_rooms_and_serials_of_a_saved_home() {
        let home: Home = serde_json::from_value(json!({
            "devices": {
                "d1": {"manufacturer": "RWE", "type": "PSS", "version": "1", "product": "p",
                       "serialNumber": "S1", "location": "/location/r1",
                       "config": {"name": "Kaffeemaschine"}},
                "d2": {"manufacturer": "RWE", "type": "WDS", "version": "1", "product": "p",
                       "serialNumber": "S2", "config": {"name": "  "}}
            },
            "locations": [{"id": "r1", "config": {"name": "Kueche", "type": "Kitchen"}}],
            "capabilities": [],
            "messages": []
        }))
        .unwrap();
        let blueprint = blueprint_of(&home);
        assert_eq!(blueprint.rooms[0].name, "Kueche");
        let by_serial = |serial: &str| {
            blueprint
                .devices
                .iter()
                .find(|d| d.serial == serial)
                .unwrap()
        };
        assert_eq!(by_serial("S1").name, "Kaffeemaschine");
        assert_eq!(by_serial("S1").room_id.as_deref(), Some("r1"));
        // A blank name falls back to the serial number, so the device is never nameless.
        assert_eq!(by_serial("S2").name, "S2");
        assert_eq!(by_serial("S2").room_id, None);
    }
}
