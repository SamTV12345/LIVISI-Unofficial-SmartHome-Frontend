//! A database-backed event bus.
//!
//! Events are written to the `events` table in the same transaction as the
//! change that caused them (transactional outbox), so an event is never lost
//! and never published for a change that was rolled back. For every handler
//! subscribed to the event's type, a row in `event_deliveries` tracks that
//! handler's progress on its own: a failing handler is retried with
//! exponential backoff and ends up as `dead` after too many attempts, without
//! affecting the other handlers of the same event.
//!
//! ```ignore
//! #[derive(Serialize, Deserialize)]
//! struct ContactChanged { device_id: String, is_open: bool }
//!
//! impl Event for ContactChanged {
//!     const TYPE: &'static str = "registry.contact_changed";
//!     fn aggregate_id(&self) -> String { self.device_id.clone() }
//! }
//!
//! bus.subscribe("alerting.notify_on_contact_changed", |event: ContactChanged, _meta| async move {
//!     send_notification(&event).await?;
//!     Ok(())
//! });
//!
//! bus.publish(&ContactChanged { device_id, is_open: true }).await?;
//! ```
//!
//! Delivery is at-least-once: a handler may see an event again after a crash
//! between doing its work and recording success, so handlers must be
//! idempotent. Deliveries of one handler are processed in order per aggregate.

mod bus;
mod event;
mod processor;
mod store;

pub use bus::{EventBus, EventBusConfig, Tx};
pub use event::{Event, EventMeta, HandlerError};
pub use processor::ProcessorHandle;
pub use store::{DeliveryStatus, DeliveryView, EventBusError};

#[cfg(test)]
mod tests;
