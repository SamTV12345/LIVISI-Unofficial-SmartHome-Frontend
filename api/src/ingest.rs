//! What happens to an event of the SHC once it arrives: the home applies it,
//! the UI sees it right away, and whatever it meant in the home's terms goes
//! out through the home's event port.

use std::sync::Arc;

use livisi_home::application::{HomeEvents, HomeService};
use livisi_home::domain::socket_event::{SocketEvent, Source};
use livisi_home::domain::unrecognized::{Received, UnrecognizedEvent};
use livisi_notifications::application::NotificationService;
use livisi_notifications::domain::Change;
use livisi_postgres::{PostgresUnrecognizedEvents, UnrecognizedEventRow};
use livisi_restore::Found;
use serde_json::Value;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::exposure::ChangeBus;
use crate::history::Recorder;
use crate::web::ws::LiveFeed;

/// The event for the notifications, if a message hangs on it. The home still has to be as it was
/// before the event.
fn watched_change(
    notifications: &NotificationService,
    home: &HomeService,
    event: &SocketEvent,
) -> Option<Change> {
    let capability = event.source.strip_prefix("/capability/")?;
    if !notifications.watches(capability) {
        return None;
    }
    let state = home.read(|home| {
        home.devices
            .values()
            .flat_map(|device| device.capability_state.iter().flat_map(|states| &states.0))
            .find(|state| state.id == capability)
            .and_then(|state| serde_json::to_value(&state.state).ok())
    });
    Some(Change {
        capability: capability.to_owned(),
        event: event.r#type.clone(),
        before: plain_values(state.unwrap_or_default()),
        after: plain_values(serde_json::to_value(&event.properties).unwrap_or_default()),
    })
}

/// The controller wraps some values as `{"value": …, "lastChanged": …}`.
pub fn plain_values(properties: Value) -> Value {
    let Value::Object(properties) = properties else {
        return Value::Null;
    };
    let plain = |(name, value): (String, Value)| {
        let inner = value.get("value").cloned();
        (name, inner.unwrap_or(value))
    };
    Value::Object(properties.into_iter().map(plain).collect())
}

#[allow(clippy::too_many_arguments)] // Everybody who hears of an event.
pub fn spawn(
    mut events: mpsc::Receiver<Received>,
    home: HomeService,
    published: Arc<dyn HomeEvents>,
    notifications: Arc<NotificationService>,
    recorder: Recorder,
    live: LiveFeed,
    exposure: ChangeBus,
    finds: mpsc::UnboundedSender<Found>,
    unrecognized: mpsc::Sender<UnrecognizedEvent>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        while let Some(received) = events.recv().await {
            if let Some(event) = received.unrecognized {
                // Only a note for later: with the database behind, rather lose one than wait.
                let _ = unrecognized.try_send(event);
            }
            let Some(mut event) = received.event else {
                continue;
            };
            let count_before = ChangeBus::count_before(&home, &event.source);
            let watched = watched_change(&notifications, &home, &event);
            recorder.hear(&home, &event);
            let changes = home.apply_controller_event(&mut event);

            // The UI must not wait for the database.
            live.send(&event);

            // A restore waits for devices the controller finds.
            if let Some(found) = crate::restore::found_device(&event) {
                let _ = finds.send(found);
            }

            // Whoever exposes devices learns what the event meant for one.
            if let Some(id) = &event.device {
                exposure.device_changed(&home, id, &count_before);
            }

            // A device or room added, removed or moved in the SHC itself (not
            // through our own endpoints) only ever shows up here as an event
            // about an id we don't recognise yet: the websocket never hands us
            // the new full list. Pull a fresh one now instead of waiting for
            // the once-a-day refresh.
            match event.get_source() {
                Source::Device => {
                    if let Some(id) = event.get_id()
                        && home.read(|home| !home.devices.contains_key(&id))
                    {
                        let home = home.clone();
                        tokio::spawn(async move {
                            home.refresh_devices_and_locations().await;
                        });
                    }
                }
                Source::Location => {
                    let home = home.clone();
                    tokio::spawn(async move {
                        home.refresh_devices_and_locations().await;
                    });
                }
                _ => {}
            }

            if let Some(change) = watched {
                notifications.observe(&change, chrono::Utc::now()).await;
            }

            for change in changes {
                if let Err(err) = published.publish(&change).await {
                    log::error!("Could not publish {:?}: {}", change, err);
                }
            }
        }
    })
}

/// Keeps the events nobody has a type for, away from the path of the others.
pub fn spawn_recorder(store: PostgresUnrecognizedEvents) -> mpsc::Sender<UnrecognizedEvent> {
    let (sender, mut events) = mpsc::channel::<UnrecognizedEvent>(256);
    tokio::spawn(async move {
        while let Some(event) = events.recv().await {
            let row = UnrecognizedEventRow {
                reason: event.reason.as_str().to_owned(),
                event_type: event.event_type,
                source: event.source,
                kind: event.kind,
                payload: event.payload,
            };
            if let Err(error) = store.add(&row).await {
                log::error!("{error}");
            }
        }
    });
    sender
}
