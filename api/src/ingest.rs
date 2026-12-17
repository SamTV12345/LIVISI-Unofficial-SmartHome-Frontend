//! What happens to an event of the SHC once it arrives: the home applies it,
//! the UI sees it right away, and whatever it meant in the home's terms goes
//! out through the home's event port.

use std::sync::Arc;

use livisi_home::application::{HomeEvents, HomeService};
use livisi_home::domain::socket_event::{Properties, SocketData, SocketEvent};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use livisi_exposure::domain::StateChange;

use crate::exposure::{ChangeBus, expose};
use crate::web::ws::LiveFeed;

pub fn spawn(
    mut events: mpsc::Receiver<SocketEvent>,
    home: HomeService,
    published: Arc<dyn HomeEvents>,
    live: LiveFeed,
    exposure: ChangeBus,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        while let Some(mut event) = events.recv().await {
            let changes = home.apply_controller_event(&mut event);

            if let Some(Properties::Value(props)) = &event.properties {
                log::debug!("Unhandled websocket properties payload: {}", props);
            }
            if let Some(SocketData::Value(data)) = &event.data {
                log::debug!("Unhandled websocket data payload: {}", data);
            }

            // The UI must not wait for the database.
            live.send(&event);

            // Whoever exposes devices learns what the event meant for one.
            if let Some(id) = &event.device
                && let Some(device) =
                    home.read(|home| home.devices.get(id).and_then(|d| expose(id, d)))
            {
                exposure.publish(StateChange::Changed(device));
            }

            for change in changes {
                if let Err(err) = published.publish(&change).await {
                    log::error!("Could not publish {:?}: {}", change, err);
                }
            }
        }
    })
}
