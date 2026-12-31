//! What the history says about the heating of a room.

use chrono::{DateTime, Duration, Utc};
use livisi_history::{HeatingReport, HistoryService, Point, RoomCourses, heating_report};
use livisi_home::application::HomeService;
use livisi_home::domain::Home;
use livisi_home::domain::home::DeviceStore;

use crate::history::series_of;

pub const USUAL_DAYS: i64 = 30;
pub const CLIMATE: &str = "VRCC";

/// The capabilities of a room that say something about its heating.
pub struct Room {
    pub location: String,
    pub name: String,
    /// The id of the room climate itself.
    pub climate: String,
    temperature: String,
    target: String,
    pub windows: Vec<String>,
    paused: Vec<String>,
}

fn capability_with<'a>(device: &'a DeviceStore, property: &str) -> Option<&'a str> {
    let states = device.capability_state.as_ref()?;
    states
        .0
        .iter()
        .find(|state| {
            state
                .state
                .as_ref()
                .is_some_and(|values| values.contains_key(property))
        })
        .map(|state| state.id.as_str())
}

pub fn rooms(home: &Home) -> Vec<Room> {
    let mut rooms: Vec<Room> = home
        .devices
        .iter()
        .filter(|(_, device)| device.r#type == CLIMATE)
        .filter_map(|(id, climate)| {
            let place = climate.location_data.as_ref()?;
            let in_room = |property: &str| {
                home.devices
                    .values()
                    .filter(|device| device.location == climate.location)
                    .filter_map(|device| capability_with(device, property))
                    .map(ToOwned::to_owned)
                    .collect()
            };
            Some(Room {
                location: place.id.clone(),
                name: place.config.name.clone(),
                climate: id.clone(),
                temperature: capability_with(climate, "temperature")?.to_owned(),
                target: capability_with(climate, "setpointTemperature")?.to_owned(),
                windows: in_room("isOpen"),
                paused: in_room("windowReductionActive"),
            })
        })
        .collect();
    rooms.sort_by(|a, b| a.name.cmp(&b.name));
    rooms
}

pub async fn report_of(
    home: &HomeService,
    history: &HistoryService,
    room: &Room,
    days: i64,
    now: DateTime<Utc>,
) -> Result<HeatingReport, String> {
    let start = now - Duration::days(days);
    let course = async |capability: &str, property: &str| -> Result<Vec<Point>, String> {
        match series_of(home, capability, property) {
            Some(series) => history.every_reading(&series, start, now).await,
            None => Ok(Vec::new()),
        }
    };
    let mut courses = RoomCourses {
        temperature: course(&room.temperature, "temperature").await?,
        target: course(&room.target, "setpointTemperature").await?,
        ..RoomCourses::default()
    };
    for window in &room.windows {
        courses.windows.push(course(window, "isOpen").await?);
    }
    for paused in &room.paused {
        let paused = course(paused, "windowReductionActive").await?;
        courses.paused.push(paused);
    }
    Ok(heating_report(&courses, now))
}
