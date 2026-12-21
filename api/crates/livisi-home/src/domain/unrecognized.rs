//! Reading what the controller sends, and noticing what we have no type for.
//!
//! The gateway goes on with such an event as well as it can. It is also kept as it came, so that
//! support for it can be added from real examples.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::domain::socket_event::{Properties, SocketData, SocketEvent};

/// More of a payload is not kept.
const MAX_PAYLOAD_CHARS: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Not an event at all: broken JSON, or a field every event has is missing.
    Malformed,
    /// An event whose `properties` fit none of our types.
    UnknownProperties,
    /// An event whose `data` fits none of our types.
    UnknownData,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::UnknownProperties => "unknown_properties",
            Self::UnknownData => "unknown_data",
        }
    }
}

/// An event we have no type for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnrecognizedEvent {
    pub reason: Reason,
    pub event_type: Option<String>,
    pub source: Option<String>,
    /// The same for events that differ only in their values or their device.
    pub kind: String,
    /// What the controller sent.
    pub payload: String,
}

/// One message of the controller. It can be both: an event that is passed on, although a part
/// of it is unknown.
#[derive(Debug)]
pub struct Received {
    pub event: Option<SocketEvent>,
    pub unrecognized: Option<UnrecognizedEvent>,
}

impl Received {
    pub fn read(payload: &str) -> Self {
        let event = serde_json::from_str::<SocketEvent>(payload);
        let reason = match &event {
            Err(_) => Some(Reason::Malformed),
            Ok(event) if matches!(event.properties, Some(Properties::Value(_))) => {
                Some(Reason::UnknownProperties)
            }
            Ok(event) if matches!(event.data, Some(SocketData::Value(_))) => {
                Some(Reason::UnknownData)
            }
            Ok(_) => None,
        };
        Self {
            event: event.ok(),
            unrecognized: reason.map(|reason| UnrecognizedEvent::new(reason, payload)),
        }
    }
}

impl UnrecognizedEvent {
    fn new(reason: Reason, payload: &str) -> Self {
        // Also a malformed event may be JSON with a type to show.
        let json: Value = serde_json::from_str(payload).unwrap_or_default();
        let text = |key: &str| json[key].as_str().map(str::to_owned);
        let (event_type, source) = (text("type"), text("source"));
        let names: BTreeSet<&str> = ["properties", "data"]
            .iter()
            .filter_map(|part| json[*part].as_object())
            .flat_map(|fields| fields.keys().map(String::as_str))
            .collect();
        let kind = format!(
            "{}|{}|{}|{}",
            reason.as_str(),
            event_type.as_deref().unwrap_or_default(),
            // "/device/<id>" -> "device"
            source
                .as_deref()
                .and_then(|source| source.split('/').nth(1))
                .unwrap_or_default(),
            names.into_iter().collect::<Vec<_>>().join(","),
        );
        Self {
            reason,
            event_type,
            source,
            kind,
            payload: payload.chars().take(MAX_PAYLOAD_CHARS).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(source: &str, properties: &str) -> String {
        format!(
            r#"{{"type":"StateChanged","source":"{source}","timestamp":"t","properties":{properties}}}"#
        )
    }

    #[test]
    fn an_event_we_know_is_not_reported() {
        let received = Received::read(&event("/capability/c", r#"{"isOpen":true}"#));
        assert!(received.event.is_some());
        assert_eq!(received.unrecognized, None);
    }

    #[test]
    fn unknown_properties_are_reported_and_the_event_still_goes_on() {
        let payload = event("/capability/c", r#"{"motionDetectedCount":7}"#);
        let received = Received::read(&payload);
        assert!(received.event.is_some());
        let unrecognized = received.unrecognized.unwrap();
        assert_eq!(unrecognized.reason, Reason::UnknownProperties);
        assert_eq!(unrecognized.event_type.as_deref(), Some("StateChanged"));
        assert_eq!(unrecognized.source.as_deref(), Some("/capability/c"));
        assert_eq!(unrecognized.payload, payload);
    }

    #[test]
    fn unknown_data_is_reported() {
        let payload = r#"{"type":"New","source":"/system","timestamp":"t","data":{"a":1}}"#;
        let unrecognized = Received::read(payload).unrecognized.unwrap();
        assert_eq!(unrecognized.reason, Reason::UnknownData);
    }

    #[test]
    fn what_is_no_event_is_kept_as_it_came() {
        for (payload, event_type) in [("not json", None), (r#"{"type":"X"}"#, Some("X"))] {
            let received = Received::read(payload);
            assert!(received.event.is_none());
            let unrecognized = received.unrecognized.unwrap();
            assert_eq!(unrecognized.reason, Reason::Malformed);
            assert_eq!(unrecognized.event_type.as_deref(), event_type);
            assert_eq!(unrecognized.payload, payload);
        }
    }

    #[test]
    fn events_are_of_one_kind_when_only_device_and_values_differ() {
        let kind = |source, properties| {
            let received = Received::read(&event(source, properties));
            received.unrecognized.unwrap().kind
        };
        let motion = kind("/capability/a", r#"{"motion":1,"zone":"x"}"#);
        assert_eq!(motion, kind("/capability/b", r#"{"zone":"y","motion":2}"#));
        assert_ne!(motion, kind("/capability/a", r#"{"tilt":1}"#));
        assert_ne!(motion, kind("/device/a", r#"{"motion":1,"zone":"x"}"#));
    }

    #[test]
    fn a_huge_payload_is_cut() {
        let unrecognized = Received::read(&"ä".repeat(MAX_PAYLOAD_CHARS + 5));
        let kept = unrecognized.unrecognized.unwrap().payload;
        assert_eq!(kept.chars().count(), MAX_PAYLOAD_CHARS);
    }
}
