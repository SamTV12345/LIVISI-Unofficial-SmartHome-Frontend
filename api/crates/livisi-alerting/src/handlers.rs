//! What alerting does when the registry reports something.

use std::sync::Arc;

use livisi_events::{Event, EventBus, HandlerError};

use crate::inbound::{BatteryLow, ContactChanged, SmokeAlarmRaised};
use crate::provider::SendError;
use crate::service::AlertingService;
use crate::settings::SentryAlert;

pub const NOTIFY_ON_CONTACT_CHANGED: &str = "alerting.notify_on_contact_changed";
pub const NOTIFY_ON_BATTERY_LOW: &str = "alerting.notify_on_battery_low";
pub const NOTIFY_ON_SMOKE_ALARM: &str = "alerting.notify_on_smoke_alarm";

pub fn subscribe(bus: &EventBus, alerting: Arc<AlertingService>) {
    notify_on::<ContactChanged>(bus, NOTIFY_ON_CONTACT_CHANGED, alerting.clone());
    notify_on::<BatteryLow>(bus, NOTIFY_ON_BATTERY_LOW, alerting.clone());
    notify_on::<SmokeAlarmRaised>(bus, NOTIFY_ON_SMOKE_ALARM, alerting);
}

fn notify_on<E>(bus: &EventBus, name: &'static str, alerting: Arc<AlertingService>)
where
    E: Event + Into<SentryAlert>,
{
    bus.subscribe::<E, _, _>(name, move |event, _| {
        let alerting = alerting.clone();
        async move { notify(&alerting, event.into()).await }
    });
}

async fn notify(alerting: &AlertingService, alert: SentryAlert) -> Result<(), HandlerError> {
    alerting.notify(&alert).await.map_err(|error| match error {
        SendError::Retryable(message) => HandlerError::retry(message),
        SendError::Permanent(message) => HandlerError::permanent(message),
    })
}
