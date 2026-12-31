//! Begins to heat a room before its plan does, by as long as the room took to get warm so far. The
//! plan itself stays as it is, with the controller.

mod application;
mod domain;

pub use application::{House, Kept, PreheatService, PreheatStore, Started};
pub use domain::{PlanPoint, Room, next_point, start_now};
