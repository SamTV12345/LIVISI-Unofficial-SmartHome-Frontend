//! What the home measured, kept for good: every change of a value of a device. The controller
//! keeps its own records for a while only, and they are gone with it.

mod domain;
mod energy;
mod heating;
mod service;

pub use domain::{Point, Reading, Series, readings_in};
pub use energy::{EnergyHistory, EnergyRecords, EnergySeries, EnergyStore, EnergySum};
pub use heating::{HeatingReport, RoomCourses, heating_report};
pub use service::{HistoryService, HistoryStore, PAGE_SIZE, Record, Records, Source};
