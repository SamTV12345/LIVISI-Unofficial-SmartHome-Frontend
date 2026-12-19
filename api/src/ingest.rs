//! What happens to an event of the SHC once it arrives: the home applies it,
//! the UI sees it right away, and whatever it meant in the home's terms goes
//! out through the home's event port.

use std::sync::Arc;

use livisi_home::application::{HomeEvents, HomeService};
use livisi_home::domain::socket_event::{Properties, SocketData, SocketEvent, Source};
use livisi_restore::Found;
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
    finds: mpsc::UnboundedSender<Found>,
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

            // A restore waits for devices the controller finds.
            if let Some(found) = crate::restore::found_device(&event) {
                let _ = finds.send(found);
            }

            // Whoever exposes devices learns what the event meant for one.
            if let Some(id) = &event.device
                && let Some(device) =
                    home.read(|home| home.devices.get(id).and_then(|d| expose(id, d)))
            {
                exposure.publish(StateChange::Changed(device));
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

            for change in changes {
                if let Err(err) = published.publish(&change).await {
                    log::error!("Could not publish {:?}: {}", change, err);
                }
            }
        }
    })
}
