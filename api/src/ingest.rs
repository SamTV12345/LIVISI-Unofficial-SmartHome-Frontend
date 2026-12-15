//! What happens to an event of the SHC once it arrives: the registry applies
//! it, the UI sees it right away, and whatever it meant in domain terms goes
//! out on the event bus.

use std::sync::Arc;

use livisi_events::EventBus;
use livisi_registry::Registry;
use livisi_shc::SocketEvent;
use livisi_shc::models::socket_event::{Properties, SocketData};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::web::ws::LiveFeed;

pub fn spawn(
    mut events: mpsc::Receiver<SocketEvent>,
    registry: Registry,
    bus: Arc<EventBus>,
    live: LiveFeed,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        while let Some(mut event) = events.recv().await {
            let changes = registry.apply_socket_event(&mut event);

            if let Some(Properties::Value(props)) = &event.properties {
                log::debug!("Unhandled websocket properties payload: {}", props);
            }
            if let Some(SocketData::Value(data)) = &event.data {
                log::debug!("Unhandled websocket data payload: {}", data);
            }

            // The UI must not wait for the database.
            live.send(&event);

            for change in changes {
                if let Err(err) = change.publish(&bus).await {
                    log::error!("Could not publish {:?}: {}", change, err);
                }
            }
        }
    })
}
