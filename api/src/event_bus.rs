//! The event bus as an adapter: it carries what the home says to those who
//! listen (sentry mode, snapshots), and turns the bus's deliveries into calls
//! of their use cases.
//!
//! The event types of the home and of sentry mode know nothing about the bus.
//! Here they are wrapped so the bus can store and deliver them. The type
//! names are the contract between them and are stored for good: never change
//! one.

use std::sync::Arc;

use async_trait::async_trait;
use livisi_events::{Event, EventBus, HandlerError};
use livisi_home::application::HomeEvents;
use livisi_home::domain::{self as home, HomeEvent};
use livisi_notifications::application::{NotificationService, Outbox, SendError as MessageError};
use livisi_notifications::domain::Delivery;
use livisi_sentry::application::{SendError, SentryService};
use livisi_sentry::domain as sentry;
use livisi_sentry::domain::SentryAlert;
use livisi_snapshots::Snapshots;
use serde::{Deserialize, Serialize};

pub const NOTIFY_ON_CONTACT_CHANGED: &str = "alerting.notify_on_contact_changed";
pub const NOTIFY_ON_BATTERY_LOW: &str = "alerting.notify_on_battery_low";
pub const NOTIFY_ON_SMOKE_ALARM: &str = "alerting.notify_on_smoke_alarm";
pub const NOTIFY_ON_BRIDGE_STOPPED: &str = "alerting.notify_on_bridge_stopped";
pub const TELL_GATEWAY_MESSAGE: &str = "alerting.tell_gateway_message";
pub const SEND_MESSAGE: &str = "notifications.send";
pub const SAVE_ON_CONFIG_REFRESHED: &str = "snapshots.save_on_config_refreshed";

const CONTACT_CHANGED: &str = "registry.contact_changed";
const BATTERY_LOW: &str = "registry.battery_low";
const SMOKE_ALARM_RAISED: &str = "registry.smoke_alarm_raised";
const CONFIG_REFRESHED: &str = "registry.config_refreshed";
const BRIDGE_STOPPED: &str = "gateway.bridge_stopped";
const GATEWAY_MESSAGE: &str = "gateway.message";
const MESSAGE_DUE: &str = "notifications.message_due";

/// Wraps an event so that the bus can carry it under `$name`.
macro_rules! on_the_bus {
    ($wrapper:ident, $inner:ty, $name:expr, $aggregate:expr) => {
        #[derive(Debug, Clone, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $wrapper(pub $inner);

        impl Event for $wrapper {
            const TYPE: &'static str = $name;

            fn aggregate_id(&self) -> String {
                let event = &self.0;
                $aggregate(event)
            }
        }
    };
}

// What the home publishes.
on_the_bus!(
    PublishedContactChanged,
    home::ContactChanged,
    CONTACT_CHANGED,
    |e: &home::ContactChanged| e.device_id.clone()
);
on_the_bus!(
    PublishedBatteryLow,
    home::BatteryLow,
    BATTERY_LOW,
    |e: &home::BatteryLow| e.device_id.clone()
);
on_the_bus!(
    PublishedSmokeAlarm,
    home::SmokeAlarmRaised,
    SMOKE_ALARM_RAISED,
    |e: &home::SmokeAlarmRaised| e.device_id.clone()
);
on_the_bus!(
    PublishedConfigRefreshed,
    home::ConfigRefreshed,
    CONFIG_REFRESHED,
    |_: &home::ConfigRefreshed| "config".to_string()
);

// What sentry mode reads of it, in its own terms.
on_the_bus!(
    HeardContactChanged,
    sentry::ContactChanged,
    CONTACT_CHANGED,
    |e: &sentry::ContactChanged| e.device_id.clone()
);
on_the_bus!(
    HeardBatteryLow,
    sentry::BatteryLow,
    BATTERY_LOW,
    |e: &sentry::BatteryLow| e.device_id.clone()
);
on_the_bus!(
    HeardSmokeAlarm,
    sentry::SmokeAlarmRaised,
    SMOKE_ALARM_RAISED,
    |e: &sentry::SmokeAlarmRaised| e.device_id.clone()
);

// Said by the gateway itself (see `bridge_watch`) and read by sentry mode as it is.
on_the_bus!(
    BridgeStopped,
    sentry::BridgeStopped,
    BRIDGE_STOPPED,
    |e: &sentry::BridgeStopped| e.bridge.clone()
);

// Said by the watchdog, in words already.
on_the_bus!(
    GatewayMessage,
    sentry::GatewayMessage,
    GATEWAY_MESSAGE,
    |_: &sentry::GatewayMessage| "gateway".to_string()
);

// Queued by the notifications for themselves, so that a failed one is tried again.
on_the_bus!(MessageDue, Delivery, MESSAGE_DUE, |e: &Delivery| e
    .receiver()
    .to_owned());

/// The [`Outbox`] port, over the bus.
pub struct BusOutbox(pub Arc<EventBus>);

#[async_trait]
impl Outbox for BusOutbox {
    async fn put(&self, delivery: Delivery) -> Result<(), String> {
        self.0
            .publish(&MessageDue(delivery))
            .await
            .map_err(|err| err.to_string())
    }
}

pub fn subscribe_notifications(bus: &EventBus, notifications: Arc<NotificationService>) {
    bus.subscribe::<MessageDue, _, _>(SEND_MESSAGE, move |event, _| {
        let notifications = notifications.clone();
        async move {
            match notifications.deliver(&event.0).await {
                Ok(()) => Ok(()),
                Err(MessageError::Retryable(message)) => Err(HandlerError::retry(message)),
                Err(error) => Err(HandlerError::permanent(error.to_string())),
            }
        }
    });
}

/// What the snapshots read of a refresh: only that it happened.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeardConfigRefreshed {}

impl Event for HeardConfigRefreshed {
    const TYPE: &'static str = CONFIG_REFRESHED;

    fn aggregate_id(&self) -> String {
        "config".to_string()
    }
}

/// The [`HomeEvents`] port, over the bus.
#[derive(Clone)]
pub struct BusHomeEvents {
    bus: Arc<EventBus>,
}

impl BusHomeEvents {
    pub fn new(bus: Arc<EventBus>) -> Self {
        Self { bus }
    }
}

#[async_trait]
impl HomeEvents for BusHomeEvents {
    async fn publish(&self, event: &HomeEvent) -> Result<(), String> {
        let published = match event {
            HomeEvent::ContactChanged(e) => {
                self.bus.publish(&PublishedContactChanged(e.clone())).await
            }
            HomeEvent::BatteryLow(e) => self.bus.publish(&PublishedBatteryLow(e.clone())).await,
            HomeEvent::SmokeAlarmRaised(e) => {
                self.bus.publish(&PublishedSmokeAlarm(e.clone())).await
            }
            HomeEvent::ConfigRefreshed(e) => {
                self.bus.publish(&PublishedConfigRefreshed(e.clone())).await
            }
        };
        published.map_err(|err| err.to_string())
    }
}

/// Sentry mode listens to what the home says about contacts, batteries and smoke, and to what the
/// gateway says about its bridges.
pub fn subscribe_sentry(bus: &EventBus, sentry: Arc<SentryService>) {
    let contacts = sentry.clone();
    bus.subscribe::<HeardContactChanged, _, _>(NOTIFY_ON_CONTACT_CHANGED, move |event, _| {
        let sentry = contacts.clone();
        async move {
            sentry
                .notify_about_contact(&event.0.into())
                .await
                .map_err(handler_error)
        }
    });
    always_notify_on::<HeardBatteryLow>(bus, NOTIFY_ON_BATTERY_LOW, sentry.clone(), |e| e.0.into());
    always_notify_on::<HeardSmokeAlarm>(bus, NOTIFY_ON_SMOKE_ALARM, sentry.clone(), |e| e.0.into());
    always_notify_on::<BridgeStopped>(bus, NOTIFY_ON_BRIDGE_STOPPED, sentry.clone(), |e| {
        e.0.into()
    });
    bus.subscribe::<GatewayMessage, _, _>(TELL_GATEWAY_MESSAGE, move |event, _| {
        let sentry = sentry.clone();
        async move {
            sentry
                .notify_unarmed(&event.0.into())
                .await
                .map_err(handler_error)
        }
    });
}

fn handler_error(error: SendError) -> HandlerError {
    match error {
        SendError::Retryable(message) => HandlerError::retry(message),
        SendError::Permanent(message) => HandlerError::permanent(message),
    }
}

/// For what matters whichever contacts are watched.
fn always_notify_on<E: Event>(
    bus: &EventBus,
    name: &'static str,
    sentry: Arc<SentryService>,
    to_alert: fn(E) -> SentryAlert,
) {
    bus.subscribe::<E, _, _>(name, move |event, _| {
        let sentry = sentry.clone();
        async move {
            sentry
                .notify_always(&to_alert(event))
                .await
                .map_err(handler_error)
        }
    });
}

/// The snapshots keep the configuration after every refresh of the home.
pub fn subscribe_snapshots(bus: &EventBus, snapshots: Snapshots) {
    bus.subscribe::<HeardConfigRefreshed, _, _>(SAVE_ON_CONFIG_REFRESHED, move |_, _| {
        let snapshots = snapshots.clone();
        async move {
            match snapshots.save_current().await {
                Ok(true) => log::info!("Saved a config snapshot."),
                Ok(false) => log::warn!("Skipping config snapshot: nothing to export."),
                Err(err) => return Err(HandlerError::retry(err)),
            }
            Ok(())
        }
    });
}

#[cfg(test)]
mod contract {
    //! The home and sentry mode share no code, only these event names and
    //! fields. These tests keep them in step.

    use livisi_events::Event;
    use serde_json::json;

    use super::*;

    #[test]
    fn the_names_the_home_publishes_are_the_names_sentry_listens_to() {
        assert_eq!(PublishedContactChanged::TYPE, HeardContactChanged::TYPE);
        assert_eq!(PublishedBatteryLow::TYPE, HeardBatteryLow::TYPE);
        assert_eq!(PublishedSmokeAlarm::TYPE, HeardSmokeAlarm::TYPE);
        assert_eq!(PublishedConfigRefreshed::TYPE, HeardConfigRefreshed::TYPE);
    }

    #[test]
    fn sentry_reads_what_the_home_wrote() {
        let written = serde_json::to_value(PublishedContactChanged(home::ContactChanged {
            device_id: "d".into(),
            device_name: "Tür".into(),
            location_name: Some("Flur".into()),
            is_open: true,
            occurred_at: "t".into(),
        }))
        .unwrap();
        let heard: HeardContactChanged = serde_json::from_value(written).unwrap();
        assert_eq!(heard.0.device_name, "Tür");
        assert_eq!(heard.0.location_name.as_deref(), Some("Flur"));
        assert!(heard.0.is_open);

        let written = serde_json::to_value(PublishedBatteryLow(home::BatteryLow {
            device_id: "d".into(),
            device_name: "Tür".into(),
            location_name: None,
            occurred_at: "t".into(),
        }))
        .unwrap();
        assert!(serde_json::from_value::<HeardBatteryLow>(written).is_ok());

        let written = serde_json::to_value(PublishedSmokeAlarm(home::SmokeAlarmRaised {
            device_id: "d".into(),
            device_name: "Melder".into(),
            location_name: None,
            occurred_at: "t".into(),
        }))
        .unwrap();
        assert!(serde_json::from_value::<HeardSmokeAlarm>(written).is_ok());
    }

    #[test]
    fn a_newer_home_may_add_fields_without_breaking_sentry() {
        let heard = serde_json::from_value::<HeardBatteryLow>(json!({
            "device_id": "d", "device_name": "n", "location_name": null,
            "occurred_at": "t", "added_later": 1
        }));
        assert!(heard.is_ok());
    }

    #[test]
    fn the_snapshots_read_a_refresh_as_the_home_wrote_it() {
        let written = serde_json::to_value(PublishedConfigRefreshed(home::ConfigRefreshed {
            device_count: 3,
        }))
        .unwrap();
        assert!(serde_json::from_value::<HeardConfigRefreshed>(written).is_ok());
    }
}
