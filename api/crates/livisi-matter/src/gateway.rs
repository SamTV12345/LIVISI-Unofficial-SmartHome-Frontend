//! The part that talks to the LIVISI gateway: read the state of one plug socket and switch it.
//!
//! The wire shapes are those the web UI uses (`GET /device`, `POST /action`); they have not been
//! checked against a gateway in front of real hardware.

use std::time::Duration;

use serde_json::{Value, json};

/// The capability that carries `onState`, with what is needed to switch it.
#[derive(Debug, PartialEq, Eq)]
pub struct PlugState {
    pub capability_id: String,
    pub product: String,
    pub on: bool,
}

/// Finds the `onState` of one device in the answer of `GET /device`.
pub fn plug_state(devices: &Value, device_id: &str) -> Option<PlugState> {
    let device = devices.get(device_id)?;
    let product = device.get("product")?.as_str()?.to_owned();
    let capability = device
        .get("capabilityState")?
        .as_array()?
        .iter()
        .find(|capability| {
            capability
                .pointer("/state/onState/value")
                .is_some_and(Value::is_boolean)
        })?;
    Some(PlugState {
        capability_id: capability.get("id")?.as_str()?.to_owned(),
        product,
        on: capability.pointer("/state/onState/value")?.as_bool()?,
    })
}

/// The body of `POST /action` that switches a plug socket, as the web UI sends it.
pub fn switch_action(plug: &PlugState, on: bool) -> Value {
    json!({
        "id": plug.capability_id,
        "target": format!("/capability/{}", plug.capability_id),
        "namespace": plug.product,
        "type": "SetState",
        "params": { "onState": { "type": "Constant", "value": on } }
    })
}

pub struct Gateway {
    base: String,
    credentials: Option<(String, String)>,
    client: reqwest::blocking::Client,
}

impl Gateway {
    pub fn new(base: &str, credentials: Option<(String, String)>) -> Result<Self, reqwest::Error> {
        Ok(Self {
            base: base.trim_end_matches('/').to_owned(),
            credentials,
            client: reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()?,
        })
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::blocking::RequestBuilder {
        let request = self.client.request(method, format!("{}{path}", self.base));
        match &self.credentials {
            Some((user, password)) => request.basic_auth(user, Some(password)),
            None => request,
        }
    }

    pub fn read(&self, device_id: &str) -> Result<Option<PlugState>, reqwest::Error> {
        let devices: Value = self
            .request(reqwest::Method::GET, "/device")
            .send()?
            .error_for_status()?
            .json()?;
        Ok(plug_state(&devices, device_id))
    }

    pub fn switch(&self, plug: &PlugState, on: bool) -> Result<(), reqwest::Error> {
        self.request(reqwest::Method::POST, "/action")
            .json(&switch_action(plug, on))
            .send()?
            .error_for_status()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devices() -> Value {
        json!({
            "d1": {
                "type": "PSS", "product": "Device.PSS.RWE",
                "capabilityState": [
                    {"id": "c1", "state": {"onState": {"value": true}}},
                    {"id": "c2", "state": {"powerInWatt": {"value": 3.5}}}
                ]
            },
            "d2": {"type": "WDS", "product": "Device.WDS.RWE", "capabilityState": [{"id": "c9", "state": {"isOpen": {"value": false}}}]}
        })
    }

    #[test]
    fn the_on_state_is_read_from_the_capability_that_has_one() {
        let plug = plug_state(&devices(), "d1").unwrap();
        assert_eq!(
            plug,
            PlugState {
                capability_id: "c1".into(),
                product: "Device.PSS.RWE".into(),
                on: true
            }
        );
    }

    #[test]
    fn a_device_without_on_state_or_an_unknown_id_is_not_a_plug() {
        assert_eq!(plug_state(&devices(), "d2"), None);
        assert_eq!(plug_state(&devices(), "nope"), None);
    }

    #[test]
    fn the_action_names_the_capability_and_carries_the_wanted_state() {
        let plug = plug_state(&devices(), "d1").unwrap();
        let body = switch_action(&plug, false);
        assert_eq!(body["target"], "/capability/c1");
        assert_eq!(body["namespace"], "Device.PSS.RWE");
        assert_eq!(body["params"]["onState"]["value"], false);
    }
}
