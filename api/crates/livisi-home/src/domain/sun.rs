//! When the sun rises and sets at the home's place.

use chrono::{DateTime, Days, NaiveDate, Utc};
use serde::Serialize;
use sunrise::{Coordinates, SolarDay, SolarEvent};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SunTimes {
    pub geo_location: String,
    pub latitude: f64,
    pub longitude: f64,
    pub sunrise: Option<String>,
    pub sunset: Option<String>,
    pub next_sunrise: Option<String>,
    pub next_sunset: Option<String>,
    pub next_event_name: Option<String>,
    pub next_event_at: Option<String>,
}

/// The sun times at `geo_location` ("lat,lon" in the SHC's loose notation) as
/// seen from `now`. `None` when the location cannot be read.
pub fn sun_times(geo_location: &str, now: DateTime<Utc>) -> Option<SunTimes> {
    let (latitude, longitude) = parse_geo_location(geo_location)?;
    let today = now.date_naive();
    let tomorrow = today.checked_add_days(Days::new(1)).unwrap_or(today);

    let sunrise_today = event_time(latitude, longitude, today, SolarEvent::Sunrise);
    let sunset_today = event_time(latitude, longitude, today, SolarEvent::Sunset);
    let sunrise_tomorrow = event_time(latitude, longitude, tomorrow, SolarEvent::Sunrise);
    let sunset_tomorrow = event_time(latitude, longitude, tomorrow, SolarEvent::Sunset);

    let next_sunrise = first_future_event(now, sunrise_today, sunrise_tomorrow);
    let next_sunset = first_future_event(now, sunset_today, sunset_tomorrow);

    let next_event = match (next_sunrise, next_sunset) {
        (Some(sunrise), Some(sunset)) if sunrise <= sunset => Some(("sunrise", sunrise)),
        (Some(_), Some(sunset)) => Some(("sunset", sunset)),
        (Some(sunrise), None) => Some(("sunrise", sunrise)),
        (None, Some(sunset)) => Some(("sunset", sunset)),
        (None, None) => None,
    };

    Some(SunTimes {
        geo_location: geo_location.to_string(),
        latitude,
        longitude,
        sunrise: sunrise_today.map(|time| time.to_rfc3339()),
        sunset: sunset_today.map(|time| time.to_rfc3339()),
        next_sunrise: next_sunrise.map(|time| time.to_rfc3339()),
        next_sunset: next_sunset.map(|time| time.to_rfc3339()),
        next_event_name: next_event.map(|event| event.0.to_string()),
        next_event_at: next_event.map(|event| event.1.to_rfc3339()),
    })
}

pub fn parse_geo_location(geo_location: &str) -> Option<(f64, f64)> {
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();

    for char in geo_location.chars() {
        if char.is_ascii_digit() || char == '.' || char == '-' || char == '+' {
            current.push(char);
        } else if !current.is_empty() {
            tokens.push(current.clone());
            current.clear();
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    if tokens.len() < 2 {
        return None;
    }

    let mut first = tokens[0].parse::<f64>().ok()?;
    let mut second = tokens[1].parse::<f64>().ok()?;

    if !(-90.0..=90.0).contains(&first)
        && (-90.0..=90.0).contains(&second)
        && (-180.0..=180.0).contains(&first)
    {
        std::mem::swap(&mut first, &mut second);
    }
    if !(-90.0..=90.0).contains(&first) || !(-180.0..=180.0).contains(&second) {
        return None;
    }
    Some((first, second))
}

fn event_time(
    latitude: f64,
    longitude: f64,
    date: NaiveDate,
    event: SolarEvent,
) -> Option<DateTime<Utc>> {
    let coordinates = Coordinates::new(latitude, longitude)?;
    SolarDay::new(coordinates, date).event_time(event)
}

fn first_future_event(
    now: DateTime<Utc>,
    first: Option<DateTime<Utc>>,
    second: Option<DateTime<Utc>>,
) -> Option<DateTime<Utc>> {
    if let Some(time) = first
        && time > now
    {
        return Some(time);
    }
    second.filter(|time| *time > now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn the_location_is_read_in_the_notations_of_the_shc() {
        assert_eq!(parse_geo_location("49.3, 6.8"), Some((49.3, 6.8)));
        assert_eq!(parse_geo_location("lat=49.3;lon=6.8"), Some((49.3, 6.8)));
    }

    #[test]
    fn swapped_coordinates_are_put_right_and_nonsense_is_refused() {
        assert_eq!(parse_geo_location("120.0, 45.0"), Some((45.0, 120.0)));
        assert_eq!(parse_geo_location("95, 200"), None);
        assert_eq!(parse_geo_location("49.3"), None);
        assert_eq!(parse_geo_location("nowhere"), None);
    }

    #[test]
    fn the_next_event_is_the_sooner_of_sunrise_and_sunset() {
        let noon = Utc.with_ymd_and_hms(2026, 6, 15, 12, 0, 0).unwrap();
        let times = sun_times("49.3, 6.8", noon).unwrap();
        assert_eq!(times.next_event_name.as_deref(), Some("sunset"));
        let night = Utc.with_ymd_and_hms(2026, 6, 15, 23, 30, 0).unwrap();
        let times = sun_times("49.3, 6.8", night).unwrap();
        assert_eq!(times.next_event_name.as_deref(), Some("sunrise"));
    }

    #[test]
    fn an_unreadable_location_has_no_sun_times() {
        assert!(sun_times("somewhere", Utc::now()).is_none());
    }
}
