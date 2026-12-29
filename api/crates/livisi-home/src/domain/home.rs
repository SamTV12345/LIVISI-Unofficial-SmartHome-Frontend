use crate::domain::capability::CapValueType::CapValueItem;
use crate::domain::capability::{CapabilityConfig, CapabilityResponse, CapabilityStateResponse};
use crate::domain::device::{DeviceConfig, DeviceResponse};
use crate::domain::email::EmailAPI;
use crate::domain::events::{BatteryLow, ContactChanged, HomeEvent, SmokeAlarmRaised};
use crate::domain::interaction::InteractionResponse;
use crate::domain::location::LocationResponse;
use crate::domain::message::MessageResponse;
use crate::domain::socket_event::{Properties, SocketData, SocketEvent, Source};
use crate::domain::status::StatusResponse;
use crate::domain::user_storage::UserStorageResponse;
use crate::domain::{capability, interaction};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStore {
    pub manufacturer: String,
    pub r#type: String,
    pub version: String,
    pub product: String,
    pub serial_number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<DeviceConfig>,
    pub volatile: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_data: Option<LocationResponse>,
    pub capability_state: Option<CapabilityStateResponse>,
    /// Device-level state (isReachable, isBatteryLow, ...) kept fresh via
    /// websocket events. Uses the same key/value shape as /device/states.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<HashMap<String, crate::domain::capability::CapValueType>>,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct CapabilitiesStore {
    pub id: String,
    pub r#type: String,
    pub device: String,
    pub config: CapabilityConfig,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct Home {
    pub devices: HashMap<String, DeviceStore>,
    pub status: Option<StatusResponse>,
    pub user_storage: Option<UserStorageResponse>,
    pub locations: Vec<LocationResponse>,
    pub capabilities: Vec<CapabilitiesStore>,
    pub messages: Vec<MessageResponse>,
    pub email: Option<EmailAPI>,
    #[serde(default)]
    pub interactions: Vec<InteractionResponse>,
}

impl Home {
    /// Records that a device was just heard on air. In standalone mode the
    /// gateway is the controller, so the radio engine's packets are what keep
    /// the home fresh (in proxy mode the SHC's websocket does that). Hearing a
    /// device means it is alive, so it is marked reachable and the UI shows it
    /// as online. Returns whether this changed its reachability (so the caller
    /// need only act on a real change).
    ///
    /// Keyed by the device's address, which is its id in standalone (see the
    /// gateway's standalone controller). A device heard but not in the home yet
    /// is ignored; it is picked up on the next refresh. No per-capability value
    /// is set here: the engine does not yet decode the operation payload into a
    /// capability and value. When it does, its `StateChanged` carries them and
    /// they are applied alongside this.
    pub fn mark_device_heard(&mut self, address: &str) -> bool {
        let Some(device) = self.devices.get_mut(address) else {
            return false;
        };
        let was_reachable = device
            .state
            .as_ref()
            .and_then(|map| map.get("isReachable"))
            .and_then(extract_boolean_capability_value)
            == Some(true);
        device.state.get_or_insert_with(HashMap::new);
        upsert_capability_value(
            &mut device.state,
            "isReachable",
            interaction::FieldValue::BooleanValue(true),
        );
        !was_reachable
    }

    /// Applies one event of the SHC to the cached state and returns what
    /// happened in domain terms (a door opened, a battery ran low, ...).
    pub fn handle_socket_event(&mut self, socket_event: &mut SocketEvent) -> Vec<HomeEvent> {
        let mut events = Vec::new();
        match socket_event.get_source() {
            Source::Device => {
                log::info!("device change");
                if let Some(id) = socket_event.get_id()
                    && let Some(device) = self.devices.get_mut(&id)
                {
                    socket_event.device = Some(id.clone());
                    match &socket_event.properties {
                        Some(Properties::Reachable(reachable)) => {
                            device.state.get_or_insert_with(HashMap::new);
                            upsert_capability_value(
                                &mut device.state,
                                "isReachable",
                                interaction::FieldValue::BooleanValue(reachable.is_reachable),
                            );
                        }
                        Some(Properties::BatteryLow(battery)) => {
                            let previous = device
                                .state
                                .as_ref()
                                .and_then(|map| map.get("isBatteryLow"))
                                .and_then(extract_boolean_capability_value);
                            device.state.get_or_insert_with(HashMap::new);
                            upsert_capability_value(
                                &mut device.state,
                                "isBatteryLow",
                                interaction::FieldValue::BooleanValue(battery.is_battery_low),
                            );
                            if battery.is_battery_low && previous != Some(true) {
                                events.extend(
                                    device_ref(
                                        device.id.clone(),
                                        device
                                            .config
                                            .as_ref()
                                            .and_then(|config| config.name.clone()),
                                        device
                                            .location_data
                                            .as_ref()
                                            .map(|location| location.config.name.clone()),
                                    )
                                    .map(|device| {
                                        HomeEvent::BatteryLow(BatteryLow {
                                            device_id: device.0,
                                            device_name: device.1,
                                            location_name: device.2,
                                            occurred_at: socket_event.timestamp.clone(),
                                        })
                                    }),
                                );
                            }
                        }
                        Some(Properties::CPUUsage(cpu)) => {
                            device.state.get_or_insert_with(HashMap::new);
                            upsert_capability_value(
                                &mut device.state,
                                "cpuUsage",
                                interaction::FieldValue::FloatValue(cpu.cpu_usage as f32),
                            );
                        }
                        Some(Properties::CPULoad(cpu)) => {
                            device.state.get_or_insert_with(HashMap::new);
                            upsert_capability_value(
                                &mut device.state,
                                "cpuUsage",
                                interaction::FieldValue::FloatValue(cpu.cpu_load as f32),
                            );
                        }
                        Some(Properties::MemoryUsage(memory)) => {
                            device.state.get_or_insert_with(HashMap::new);
                            upsert_capability_value(
                                &mut device.state,
                                "memoryUsage",
                                interaction::FieldValue::FloatValue(memory.memory_usage as f32),
                            );
                        }
                        Some(Properties::MemoryLoad(memory)) => {
                            device.state.get_or_insert_with(HashMap::new);
                            upsert_capability_value(
                                &mut device.state,
                                "memoryUsage",
                                interaction::FieldValue::FloatValue(memory.memory_load as f32),
                            );
                        }
                        Some(Properties::DiskUsage(disk)) => {
                            device.state.get_or_insert_with(HashMap::new);
                            upsert_capability_value(
                                &mut device.state,
                                "diskUsage",
                                interaction::FieldValue::FloatValue(disk.disk_usage as f32),
                            );
                        }
                        Some(Properties::OperationStatus(status)) => {
                            device.state.get_or_insert_with(HashMap::new);
                            upsert_capability_value(
                                &mut device.state,
                                "operationStatus",
                                interaction::FieldValue::StringValue(
                                    status.operation_status.clone(),
                                ),
                            );
                        }
                        Some(Properties::OSState(status)) => {
                            device.state.get_or_insert_with(HashMap::new);
                            upsert_capability_value(
                                &mut device.state,
                                "operationStatus",
                                interaction::FieldValue::StringValue(status.os_state.clone()),
                            );
                        }
                        _ => {}
                    }
                }
            }
            Source::Capability => {
                log::info!("capability change");
                self.devices.iter_mut().for_each(|(id, device)| {
                    if let Some(capabilities) = &device.capabilities {
                        let found_id = &socket_event.get_id();
                        if let Some(found_id) = found_id.clone()
                            && capabilities.contains(&socket_event.source) {
                                let sentry_device_type = device.r#type.clone();
                                let sentry_device_id = device.id.clone();
                                let sentry_device_name =
                                    device.config.as_ref().and_then(|config| config.name.clone());
                                let sentry_location_name = device
                                    .location_data
                                    .as_ref()
                                    .map(|location| location.config.name.clone());
                                let state = device.capability_state.as_mut();
                                socket_event.device = Some(id.clone());
                                if let Some(cap_state) = state {
                                    cap_state.0.iter_mut().for_each(|cap_s| {
                                        if cap_s.id == found_id {
                                            match &socket_event.properties {
                                                None => {}
                                                Some(_) if socket_event.is_occurrence() => {}
                                                Some(props) => {
                                                    match props {
                                                        Properties::HumidityChange(h) => {
                                                            upsert_capability_value(
                                                                &mut cap_s.state,
                                                                "humidity",
                                                                interaction::FieldValue::FloatValue(h.humidity as f32),
                                                            );
                                                        }
                                                        Properties::Temperature(temp) => {
                                                            upsert_capability_value(
                                                                &mut cap_s.state,
                                                                "temperature",
                                                                interaction::FieldValue::FloatValue(temp.temperature as f32),
                                                            );
                                                        }
                                                        Properties::OnState(e) => {
                                                            upsert_capability_value(
                                                                &mut cap_s.state,
                                                                "onState",
                                                                interaction::FieldValue::BooleanValue(e.on_state),
                                                            );
                                                        }
                                                        Properties::HeatingSetPoint(v) => {
                                                            upsert_capability_value(
                                                                &mut cap_s.state,
                                                                "setpointTemperature",
                                                                interaction::FieldValue::FloatValue(v.setpoint_temperature as f32),
                                                            );
                                                        }
                                                        Properties::IsOpen(is_open) => {
                                                            // Only react when the capability already has a
                                                            // state map (matching the previous behaviour);
                                                            // a sentry alert is raised on an actual change.
                                                            if cap_s.state.is_some() {
                                                                let previous_is_open = cap_s
                                                                    .state
                                                                    .as_ref()
                                                                    .and_then(|map| map.get("isOpen"))
                                                                    .and_then(extract_boolean_capability_value);
                                                                upsert_capability_value(
                                                                    &mut cap_s.state,
                                                                    "isOpen",
                                                                    interaction::FieldValue::BooleanValue(is_open.is_open),
                                                                );
                                                                // Only window/door contacts ("WDS") are watched.
                                                                if previous_is_open != Some(is_open.is_open)
                                                                    && sentry_device_type == "WDS"
                                                                {
                                                                    events.extend(
                                                                        device_ref(
                                                                            sentry_device_id.clone(),
                                                                            sentry_device_name.clone(),
                                                                            sentry_location_name.clone(),
                                                                        )
                                                                        .map(|device| {
                                                                            HomeEvent::ContactChanged(ContactChanged {
                                                                                device_id: device.0,
                                                                                device_name: device.1,
                                                                                location_name: device.2,
                                                                                is_open: is_open.is_open,
                                                                                occurred_at: socket_event.timestamp.clone(),
                                                                            })
                                                                        }),
                                                                    );
                                                                }
                                                            }
                                                        }
                                                        Properties::IsSmokeAlarm(smoke) => {
                                                            let previous_alarm = cap_s
                                                                .state
                                                                .as_ref()
                                                                .and_then(|map| map.get("isSmokeAlarm"))
                                                                .and_then(extract_boolean_capability_value);
                                                            upsert_capability_value(
                                                                &mut cap_s.state,
                                                                "isSmokeAlarm",
                                                                interaction::FieldValue::BooleanValue(smoke.is_smoke_alarm),
                                                            );
                                                            // WSD/WSD2 smoke detectors report when the
                                                            // alarm switches on.
                                                            if smoke.is_smoke_alarm
                                                                && previous_alarm != Some(true)
                                                                && sentry_device_type.starts_with("WSD")
                                                            {
                                                                events.extend(
                                                                    device_ref(
                                                                        sentry_device_id.clone(),
                                                                        sentry_device_name.clone(),
                                                                        sentry_location_name.clone(),
                                                                    )
                                                                    .map(|device| {
                                                                        HomeEvent::SmokeAlarmRaised(SmokeAlarmRaised {
                                                                            device_id: device.0,
                                                                            device_name: device.1,
                                                                            location_name: device.2,
                                                                            occurred_at: socket_event.timestamp.clone(),
                                                                        })
                                                                    }),
                                                                );
                                                            }
                                                        }
                                                        // These are kept under their own names.
                                                        Properties::MotionDetectedCount(_)
                                                        | Properties::Luminance(_)
                                                        | Properties::WindowReduction(_)
                                                        | Properties::OnOff(_)
                                                        | Properties::Brightness(_)
                                                        | Properties::ColorTemperature(_)
                                                        | Properties::Hue(_)
                                                        | Properties::Saturation(_)
                                                        | Properties::LastButtonPress(_)
                                                        | Properties::ZustandChange(_)
                                                        | Properties::PointTemperature(_)
                                                        | Properties::Daylight(_) => {
                                                            if let Ok(raw) = serde_json::to_value(props) {
                                                                merge_raw_capability_properties(
                                                                    &mut cap_s.state,
                                                                    &raw,
                                                                );
                                                            }
                                                        }
                                                        // Every property the SHC can report has a
                                                        // typed variant above only when we bothered
                                                        // to model it; one we have not yet falls
                                                        // through to the untagged catch-all
                                                        // `Value`. Without
                                                        // this, such a capability's cached state
                                                        // would never change between full refreshes
                                                        // (once at boot, once a day), even though
                                                        // the SHC pushes the change right away.
                                                        Properties::Value(raw) => {
                                                            merge_raw_capability_properties(
                                                                &mut cap_s.state,
                                                                raw,
                                                            );
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                        }
                                    })
                                }
                            }
                    }
                })
            }
            Source::Location => {
                log::info!("location change")
            }
            Source::User => {
                log::info!("user change")
            }
            Source::System => {
                log::info!("system change");

                if let Some(Properties::ConfigVersion(config_version)) = &socket_event.properties
                    && let Some(status) = self.status.as_mut()
                {
                    status.config_version = config_version.config_version;
                }

                if let Some(SocketData::ConfigVersion(config_version_data)) = &socket_event.data {
                    if let Some(status) = self.status.as_mut() {
                        status.config_version = config_version_data.config_version;
                    }
                    self.set_interactions(config_version_data.interactions.clone());
                }
            }
            Source::Message => {
                if let Some(id) = socket_event.id.clone() {
                    let mut found_item = false;
                    self.messages.iter_mut().for_each(|m| {
                        if m.id == id {
                            found_item = true;
                            m.class = socket_event.class.clone();
                            m.read = socket_event.read.unwrap_or(m.read);
                        }
                    });

                    if !found_item {
                        //TODO hier weiter:

                        /*
                        {"id":"21c509371e95491c9684c1d8e64fb421","class":"message","type":"LogLevelChanged","namespace":"core.RWE","desc":"/desc/device/SHCA.RWE/1.0/message/LogLevelChanged","source":"/device/00000000000000000000000000000000","timestamp":"2024-07-28T19:48:04.781511Z","devices":[],"capabilities":[],"read":true,"properties":{"changeReason":"Test","expiresAfterMinutes":120,"module":"","requesterInfo":"Administrator"}}
                         */

                        let props = match serde_json::to_string(&socket_event.properties) {
                            Ok(serialized) => serde_json::from_str(&serialized).ok(),
                            Err(_) => None,
                        };

                        self.messages.push(MessageResponse {
                            id,
                            timestamp: socket_event.timestamp.clone(),
                            read: socket_event.read.unwrap_or(false),
                            devices: None,
                            messages: None,
                            capabilities: None,
                            properties: props,
                            class: socket_event.class.clone(),
                            r#type: socket_event.r#type.clone(),
                            namespace: socket_event.namespace.clone(),
                            tags: None,
                        })
                    }
                }
            }
        }

        // "DeviceUnreachable" messages carry the affected devices in their data
        // payload instead of a device-sourced property event.
        if let Some(SocketData::DeviceUnreachable(unreachable)) = &socket_event.data {
            for device_path in &unreachable.devices {
                let device_id = device_path.trim_start_matches("/device/");
                if let Some(device) = self.devices.get_mut(device_id) {
                    device.state.get_or_insert_with(HashMap::new);
                    upsert_capability_value(
                        &mut device.state,
                        "isReachable",
                        interaction::FieldValue::BooleanValue(false),
                    );
                }
            }
        }

        events
    }

    pub fn set_email(&mut self, email: EmailAPI) {
        self.email = Some(email);
    }

    /// Forgets a device the controller no longer has; `set_devices` only ever adds.
    pub fn remove_device(&mut self, id: &str) {
        self.devices.remove(id);
    }

    /// Takes over the controller's device list. The list has neither the states of the capabilities
    /// nor the rooms in it, so a device that is already known keeps the ones it has.
    pub fn set_devices(&mut self, devices: DeviceResponse) {
        devices.0.into_iter().for_each(|device| {
            let known = device.id.as_ref().and_then(|id| self.devices.remove(id));
            let (location_data, capability_state) = match known {
                Some(known) => (
                    known
                        .location_data
                        .filter(|_| known.location == device.location),
                    known.capability_state,
                ),
                None => (None, None),
            };
            let device_store = DeviceStore {
                manufacturer: device.manufacturer.clone(),
                r#type: device.r#type.clone(),
                version: device.version.clone(),
                product: device.product.clone(),
                serial_number: device.serial_number.clone(),
                id: device.id.clone(),
                location: device.location.clone(),
                config: device.config.clone(),
                volatile: device.volatile.clone(),
                capabilities: device.capabilities.clone(),
                tags: device.tags.clone(),
                location_data,
                capability_state,
                state: None,
            };
            self.devices
                .insert(device.id.clone().unwrap(), device_store);
        });
    }

    pub fn set_status(&mut self, status: StatusResponse) {
        self.status = Some(status);
    }

    pub fn set_locations(&mut self, locations: Vec<LocationResponse>) {
        self.locations.clone_from(&locations);
        self.devices.iter_mut().for_each(|(id, device)| {
            if let Some(location) = &device.location {
                let opt_location = locations.iter().find(|location_iter| {
                    location_iter.id == location.replace("/location/", "").clone()
                });
                if let Some(wrapped) = opt_location {
                    device.location_data = Some(LocationResponse {
                        id: wrapped.id.clone(),
                        config: wrapped.config.clone(),
                        devices: None,
                        tags: wrapped.tags.clone(),
                    });
                    self.locations.iter_mut().for_each(|location| {
                        if location.id == wrapped.id {
                            if let Some(devices) = &mut location.devices {
                                devices.push(id.clone());
                            } else {
                                location.devices = Some(vec![id.clone()]);
                            }
                        }
                    });
                }
            }
        });
    }

    pub fn set_capabilities(&mut self, capabilities: CapabilityResponse) {
        self.capabilities = capabilities
            .0
            .iter()
            .map(|capability| CapabilitiesStore {
                id: capability.id.clone(),
                r#type: capability.r#type.clone(),
                device: capability.device.clone(),
                config: capability.config.clone(),
            })
            .collect::<Vec<_>>();
    }

    pub fn set_capabilities_state(&mut self, capabilities_arg: CapabilityStateResponse) {
        self.devices.iter_mut().for_each(|(_, device)| {
            if let Some(capabilities) = &device.capabilities {
                let mut cap = Vec::new();
                capabilities.iter().for_each(|capability| {
                    let capability_store = capabilities_arg.0.iter().find(|capability_store| {
                        capability_store.id == *capability.replace("/capability/", "")
                    });
                    if let Some(capability_store) = capability_store {
                        cap.push(capability_store.clone());
                    }
                });
                device.capability_state = Some(CapabilityStateResponse(cap));
            }
        })
    }

    pub fn set_user_storage(&mut self, user_storage: UserStorageResponse) {
        self.user_storage = Some(user_storage);
    }

    pub fn set_messages(&mut self, messages: Vec<MessageResponse>) {
        self.messages.clone_from(&messages);
    }

    pub fn set_interactions(&mut self, interactions: Vec<InteractionResponse>) {
        self.interactions.clone_from(&interactions);
    }
}

/// Inserts/overwrites a single capability value (stamped with the current time)
/// into a capability's state map, if that map exists. Centralises the repeated
/// "build a CapValueItem and insert it" logic from `handle_socket_event`.
fn upsert_capability_value(
    state: &mut Option<HashMap<String, crate::domain::capability::CapValueType>>,
    key: &str,
    value: interaction::FieldValue,
) {
    if let Some(map) = state.as_mut() {
        map.insert(
            key.to_string(),
            CapValueItem(capability::CapValueItem {
                value: Some(value),
                last_changed: Utc::now().to_rfc3339(),
            }),
        );
    }
}

/// Merges a capability-change event's raw properties into its cached state,
/// under the names they have there. That is for the typed `Properties` without
/// a special meaning for the home, and for whatever else the SHC might report
/// that we have not modelled (a Hue light's `hue` and `saturation`). The SHC
/// sends each property either as a bare primitive (`{"onOff": true}`, as the
/// typed variants above also assume) or wrapped (`{"onOff": {"value": true,
/// "lastChanged": "..."}}`, the shape the REST snapshot already uses); both
/// are accepted. An entry we cannot read as a primitive is left alone rather
/// than guessed at.
fn merge_raw_capability_properties(
    state: &mut Option<HashMap<String, crate::domain::capability::CapValueType>>,
    raw: &Value,
) {
    let Some(object) = raw.as_object() else {
        return;
    };
    state.get_or_insert_with(HashMap::new);
    for (key, value) in object {
        let primitive = if value.is_object() {
            value.get("value")
        } else {
            Some(value)
        };
        let Some(field_value) = primitive.cloned().and_then(|primitive| {
            serde_json::from_value::<interaction::FieldValue>(primitive).ok()
        }) else {
            continue;
        };
        upsert_capability_value(state, key, field_value);
    }
}

fn extract_boolean_capability_value(
    capability_value: &crate::domain::capability::CapValueType,
) -> Option<bool> {
    match capability_value {
        crate::domain::capability::CapValueType::CapabilityInnerVal(value) => {
            match &value.value.value {
                Some(interaction::FieldValue::BooleanValue(value)) => Some(*value),
                _ => None,
            }
        }
        crate::domain::capability::CapValueType::CapValueItem(value) => match &value.value {
            Some(interaction::FieldValue::BooleanValue(value)) => Some(*value),
            _ => None,
        },
    }
}

/// A device is only reported when it has an id and a name, so notifications
/// always say which device they are about.
fn device_ref(
    id: Option<String>,
    name: Option<String>,
    location: Option<String>,
) -> Option<(String, String, Option<String>)> {
    Some((id?, name?, location))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::capability::{CapValueType, CapabilityStateResponse};
    use crate::domain::device::DeviceResponse;
    use crate::domain::location::LocationResponse;
    use crate::domain::socket_event::SocketEvent;
    use serde_json::json;

    /// A single WDS contact sensor (`device-1`) carrying one capability
    /// (`cap-1`) whose cached state starts as `isOpen: false`.
    fn wds_device_data() -> Home {
        let mut data = Home::default();
        let devices: DeviceResponse = serde_json::from_value(json!([
            {
                "manufacturer": "RWE",
                "type": "WDS",
                "version": "1.0",
                "product": "SHC.RWE",
                "serialNumber": "serial-1",
                "id": "device-1",
                "location": "/location/loc-1",
                "capabilities": ["/capability/cap-1"],
                "config": { "name": "Front Door" }
            }
        ]))
        .unwrap();
        data.set_devices(devices);

        let states: CapabilityStateResponse = serde_json::from_value(json!([
            {
                "id": "cap-1",
                "state": {
                    "isOpen": { "value": false, "lastChanged": "2024-01-01T00:00:00Z" }
                }
            }
        ]))
        .unwrap();
        data.set_capabilities_state(states);
        data
    }

    fn device_list(location: &str) -> DeviceResponse {
        serde_json::from_value(json!([{
            "manufacturer": "RWE",
            "type": "WDS",
            "version": "1.0",
            "product": "SHC.RWE",
            "serialNumber": "serial-1",
            "id": "device-1",
            "location": location,
            "capabilities": ["/capability/cap-1"],
            "config": { "name": "Renamed Door" }
        }]))
        .unwrap()
    }

    fn rooms() -> Vec<LocationResponse> {
        serde_json::from_value(json!([
            { "id": "loc-1", "config": { "name": "Hall", "type": "Hall" } }
        ]))
        .unwrap()
    }

    /// The controller's device list has no states in it. Losing the known ones made every device
    /// disappear from Matter and HomeKit until the next daily refresh.
    #[test]
    fn a_new_device_list_keeps_the_state_and_room_of_a_known_device() {
        let mut data = wds_device_data();
        data.set_locations(rooms());

        data.set_devices(device_list("/location/loc-1"));

        let device = &data.devices["device-1"];
        let name = device.config.as_ref().and_then(|c| c.name.clone());
        assert_eq!(name.as_deref(), Some("Renamed Door"));
        let states = device.capability_state.as_ref().expect("state lost");
        assert_eq!(states.0[0].id, "cap-1");
        assert_eq!(device.location_data.as_ref().unwrap().id, "loc-1");
    }

    #[test]
    fn a_device_that_moved_does_not_keep_its_old_room() {
        let mut data = wds_device_data();
        data.set_locations(rooms());

        data.set_devices(device_list("/location/loc-2"));

        assert!(data.devices["device-1"].location_data.is_none());
    }

    fn capability_event(properties: serde_json::Value) -> SocketEvent {
        serde_json::from_value(json!({
            "type": "StateChanged",
            "namespace": "core.RWE",
            "desc": "/desc",
            "source": "/capability/cap-1",
            "timestamp": "2024-01-02T00:00:00Z",
            "properties": properties
        }))
        .unwrap()
    }

    fn cached_value<'a>(data: &'a Home, device_id: &str, key: &str) -> Option<&'a CapValueType> {
        let device = data.devices.get(device_id)?;
        let inner = device
            .capability_state
            .as_ref()?
            .0
            .iter()
            .find(|c| c.id == "cap-1")?;
        inner.state.as_ref()?.get(key)
    }

    #[test]
    fn set_devices_indexes_by_id() {
        let data = wds_device_data();
        assert_eq!(data.devices.len(), 1);
        assert!(data.devices.contains_key("device-1"));
    }

    #[test]
    fn capability_state_is_attached_to_its_device() {
        let data = wds_device_data();
        let value = cached_value(&data, "device-1", "isOpen").expect("isOpen should be cached");
        assert_eq!(extract_boolean_capability_value(value), Some(false));
    }

    #[test]
    fn is_open_change_updates_cache_and_reports_it() {
        let mut data = wds_device_data();
        let mut event = capability_event(json!({ "isOpen": true }));

        let events = data.handle_socket_event(&mut event);

        let value = cached_value(&data, "device-1", "isOpen").unwrap();
        assert_eq!(extract_boolean_capability_value(value), Some(true));

        assert_eq!(
            events,
            vec![HomeEvent::ContactChanged(ContactChanged {
                device_id: "device-1".to_string(),
                device_name: "Front Door".to_string(),
                location_name: None,
                is_open: true,
                occurred_at: "2024-01-02T00:00:00Z".to_string(),
            })],
            "an open/close change on a WDS sensor must be reported"
        );
    }

    #[test]
    fn is_open_without_change_is_not_reported() {
        let mut data = wds_device_data();
        let mut event = capability_event(json!({ "isOpen": false }));

        let events = data.handle_socket_event(&mut event);

        assert!(events.is_empty());
        let value = cached_value(&data, "device-1", "isOpen").unwrap();
        assert_eq!(extract_boolean_capability_value(value), Some(false));
    }

    /// A Philips-Hue on/off light (`BrightnessOnOff`/`Switch` capability):
    /// the SHC reports its state under `onOff`, not under the `onState` key
    /// native `SwitchActuator`/`OnState` devices use.
    fn hue_on_off_device_data() -> Home {
        let mut data = Home::default();
        let devices: DeviceResponse = serde_json::from_value(json!([
            {
                "manufacturer": "Philips",
                "type": "OnOffLight",
                "version": "2.0",
                "product": "Hue.Philips",
                "serialNumber": "serial-1",
                "id": "device-1",
                "capabilities": ["/capability/cap-1"],
                "config": { "name": "Carport" }
            }
        ]))
        .unwrap();
        data.set_devices(devices);

        let states: CapabilityStateResponse = serde_json::from_value(json!([
            {
                "id": "cap-1",
                "state": {
                    "onOff": { "value": false, "lastChanged": "2024-01-01T00:00:00Z" }
                }
            }
        ]))
        .unwrap();
        data.set_capabilities_state(states);
        data
    }

    #[test]
    fn a_hue_light_turning_on_updates_the_cached_on_off_state() {
        let mut data = hue_on_off_device_data();
        let mut event = capability_event(json!({ "onOff": true }));

        let _ = data.handle_socket_event(&mut event);

        let value = cached_value(&data, "device-1", "onOff")
            .expect("onOff should still be cached after the event");
        assert_eq!(
            extract_boolean_capability_value(value),
            Some(true),
            "without it the cache goes stale until the next full refresh"
        );
    }

    /// The motion detector has a capability of its own for the brightness. What came along with a
    /// movement would stay here and contradict it later.
    #[test]
    fn what_comes_along_with_an_occurrence_is_no_state() {
        let mut data = hue_on_off_device_data();
        for (kind, properties) in [
            ("MotionDetected", json!({ "luminance": 61 })),
            (
                "ButtonPressed",
                json!({ "index": 4, "keyPressCounter": 26, "lastPressedButtonIndex": 4, "type": "ShortPress" }),
            ),
        ] {
            let mut event = capability_event(properties);
            event.r#type = kind.to_string();
            let _ = data.handle_socket_event(&mut event);
            // Whoever listens still learns which device it was.
            assert_eq!(event.device.as_deref(), Some("device-1"));
        }
        assert!(cached_value(&data, "device-1", "luminance").is_none());
        assert!(cached_value(&data, "device-1", "index").is_none());
    }

    #[test]
    fn a_hue_light_brightness_change_is_cached_under_its_own_key() {
        let mut data = hue_on_off_device_data();
        let mut event = capability_event(json!({ "brightness": 42 }));

        let _ = data.handle_socket_event(&mut event);

        let value = cached_value(&data, "device-1", "brightness").expect("brightness cached");
        match value {
            CapValueType::CapValueItem(item) => match item.value.as_ref().unwrap() {
                interaction::FieldValue::IntegerValue(v) => assert_eq!(*v, 42),
                other => panic!("unexpected value variant: {:?}", other),
            },
            other => panic!("unexpected cap value variant: {:?}", other),
        }
    }

    #[test]
    fn temperature_event_updates_cached_value() {
        let mut data = wds_device_data();
        let mut event = capability_event(json!({ "temperature": 21.5 }));

        let _ = data.handle_socket_event(&mut event);

        let value = cached_value(&data, "device-1", "temperature").expect("temperature cached");
        match value {
            CapValueType::CapValueItem(item) => match item.value.as_ref().unwrap() {
                interaction::FieldValue::FloatValue(v) => {
                    assert!((*v - 21.5).abs() < f32::EPSILON)
                }
                other => panic!("unexpected value variant: {:?}", other),
            },
            other => panic!("unexpected cap value variant: {:?}", other),
        }
    }

    #[test]
    fn reachable_event_is_persisted_on_device_state() {
        let mut data = wds_device_data();
        let mut event: SocketEvent = serde_json::from_value(json!({
            "type": "StateChanged",
            "namespace": "core.RWE",
            "desc": "/desc",
            "source": "/device/device-1",
            "timestamp": "2024-01-02T00:00:00Z",
            "properties": { "isReachable": false }
        }))
        .unwrap();

        let events = data.handle_socket_event(&mut event);
        assert!(events.is_empty());

        let device = data.devices.get("device-1").unwrap();
        let value = device.state.as_ref().unwrap().get("isReachable").unwrap();
        assert_eq!(extract_boolean_capability_value(value), Some(false));
        assert_eq!(event.device.as_deref(), Some("device-1"));
    }

    #[test]
    fn hearing_a_device_marks_it_reachable_once() {
        let mut data = wds_device_data();

        // First time heard: reachable flips on, reported as a change.
        assert!(data.mark_device_heard("device-1"));
        let device = data.devices.get("device-1").unwrap();
        let value = device.state.as_ref().unwrap().get("isReachable").unwrap();
        assert_eq!(extract_boolean_capability_value(value), Some(true));

        // Heard again while already reachable: still true, but no change.
        assert!(!data.mark_device_heard("device-1"));

        // A device we have not loaded is ignored, not invented.
        assert!(!data.mark_device_heard("not-a-device"));
        assert!(!data.devices.contains_key("not-a-device"));
    }

    #[test]
    fn battery_low_event_is_persisted_and_reported_once() {
        let mut data = wds_device_data();
        let mut event: SocketEvent = serde_json::from_value(json!({
            "type": "StateChanged",
            "namespace": "core.RWE",
            "desc": "/desc",
            "source": "/device/device-1",
            "timestamp": "2024-01-02T00:00:00Z",
            "properties": { "isBatteryLow": true }
        }))
        .unwrap();

        let events = data.handle_socket_event(&mut event);
        assert_eq!(
            events,
            vec![HomeEvent::BatteryLow(BatteryLow {
                device_id: "device-1".to_string(),
                device_name: "Front Door".to_string(),
                location_name: None,
                occurred_at: "2024-01-02T00:00:00Z".to_string(),
            })],
            "low battery must be reported"
        );

        let device = data.devices.get("device-1").unwrap();
        let value = device.state.as_ref().unwrap().get("isBatteryLow").unwrap();
        assert_eq!(extract_boolean_capability_value(value), Some(true));

        // Same event again: state stays, but it is not reported twice.
        let mut event2: SocketEvent = serde_json::from_value(json!({
            "type": "StateChanged",
            "namespace": "core.RWE",
            "desc": "/desc",
            "source": "/device/device-1",
            "timestamp": "2024-01-02T00:01:00Z",
            "properties": { "isBatteryLow": true }
        }))
        .unwrap();
        assert!(data.handle_socket_event(&mut event2).is_empty());
    }

    #[test]
    fn smoke_alarm_on_wsd2_updates_cache_and_is_reported() {
        let mut data = Home::default();
        let devices: DeviceResponse = serde_json::from_value(json!([
            {
                "manufacturer": "RWE",
                "type": "WSD2",
                "version": "1.0",
                "product": "SHC.RWE",
                "serialNumber": "serial-2",
                "id": "device-2",
                "capabilities": ["/capability/cap-2"],
                "config": { "name": "Rauchmelder Flur" }
            }
        ]))
        .unwrap();
        data.set_devices(devices);
        let states: CapabilityStateResponse = serde_json::from_value(json!([
            {
                "id": "cap-2",
                "state": {
                    "isSmokeAlarm": { "value": false, "lastChanged": "2024-01-01T00:00:00Z" }
                }
            }
        ]))
        .unwrap();
        data.set_capabilities_state(states);

        let mut event: SocketEvent = serde_json::from_value(json!({
            "type": "StateChanged",
            "namespace": "core.RWE",
            "desc": "/desc",
            "source": "/capability/cap-2",
            "timestamp": "2024-01-02T00:00:00Z",
            "properties": { "isSmokeAlarm": true }
        }))
        .unwrap();

        let events = data.handle_socket_event(&mut event);
        assert_eq!(
            events,
            vec![HomeEvent::SmokeAlarmRaised(SmokeAlarmRaised {
                device_id: "device-2".to_string(),
                device_name: "Rauchmelder Flur".to_string(),
                location_name: None,
                occurred_at: "2024-01-02T00:00:00Z".to_string(),
            })],
            "smoke alarm must be reported"
        );

        let device = data.devices.get("device-2").unwrap();
        let cap = &device.capability_state.as_ref().unwrap().0[0];
        let value = cap.state.as_ref().unwrap().get("isSmokeAlarm").unwrap();
        assert_eq!(extract_boolean_capability_value(value), Some(true));
    }

    /// Both have a type of their own and were forgotten where the state is kept.
    #[test]
    fn states_of_the_user_and_thermostats_are_kept_up_to_date() {
        for (property, before, after) in [
            ("value", json!(false), json!(true)),
            ("pointTemperature", json!(18.0), json!(21.0)),
        ] {
            let mut data = wds_device_data();
            let id = {
                let device = data.devices.values_mut().next().unwrap();
                let state = device.capability_state.as_mut().unwrap();
                state.0[0].state = serde_json::from_value(
                    json!({property: {"value": before, "lastChanged": "2024-01-01T00:00:00Z"}}),
                )
                .unwrap();
                state.0[0].id.clone()
            };
            let mut event: SocketEvent = serde_json::from_value(json!({
                "type": "StateChanged",
                "source": format!("/capability/{id}"),
                "timestamp": "2024-01-02T00:00:00Z",
                "properties": {property: after}
            }))
            .unwrap();
            data.handle_socket_event(&mut event);
            let device = data.devices.values().next().unwrap();
            let state = serde_json::to_value(&device.capability_state).unwrap();
            let now = &state[0]["state"][property];
            assert_eq!(now.get("value").unwrap_or(now), &after, "{property}");
        }
    }

    #[test]
    fn device_unreachable_data_marks_devices_unreachable() {
        let mut data = wds_device_data();
        let mut event: SocketEvent = serde_json::from_value(json!({
            "id": "msg-1",
            "class": "message",
            "type": "DeviceUnreachable",
            "namespace": "core.RWE",
            "desc": "/desc",
            "source": "/message/msg-1",
            "timestamp": "2024-01-02T00:00:00Z",
            "read": false,
            "data": {
                "id": "msg-1",
                "class": "message",
                "type": "DeviceUnreachable",
                "namespace": "core.RWE",
                "desc": "/desc",
                "source": "/message/msg-1",
                "timestamp": "2024-01-02T00:00:00Z",
                "devices": ["/device/device-1"],
                "capabilities": [],
                "read": false,
                "state": true,
                "properties": {}
            }
        }))
        .unwrap();

        let _ = data.handle_socket_event(&mut event);

        let device = data.devices.get("device-1").unwrap();
        let value = device.state.as_ref().unwrap().get("isReachable").unwrap();
        assert_eq!(extract_boolean_capability_value(value), Some(false));
    }

    #[test]
    fn set_locations_links_device_and_location() {
        let mut data = wds_device_data();
        let locations: Vec<LocationResponse> = serde_json::from_value(json!([
            { "id": "loc-1", "config": { "name": "Hallway", "type": "Room" } }
        ]))
        .unwrap();

        data.set_locations(locations);

        let device = data.devices.get("device-1").unwrap();
        let location_data = device
            .location_data
            .as_ref()
            .expect("device should be linked to its location");
        assert_eq!(location_data.config.name, "Hallway");

        let location = data.locations.iter().find(|l| l.id == "loc-1").unwrap();
        assert_eq!(
            location.devices.as_deref(),
            Some(&["device-1".to_string()][..])
        );
    }
}
