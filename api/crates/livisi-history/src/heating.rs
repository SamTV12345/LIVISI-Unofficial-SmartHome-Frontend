//! What the history of a room says about its heating.

use chrono::{DateTime, Duration, Utc};

use crate::domain::Point;

/// A raise by less says little about how fast the room gets warm.
const RAISE: f64 = 1.0;
/// So close to the target the room counts as warm; the sensors only know a tenth or so.
const NEARLY: f64 = 0.3;
/// A room that is not warm by then was hindered by something.
const LONGEST: Duration = Duration::hours(8);
/// From so many warm-ups on their middle means something.
const ENOUGH: usize = 3;
/// Airing for this long is good for the room and hardly costs anything.
const AIRING: Duration = Duration::minutes(10);

/// The values of a room, each in the order of time and holding until the next one.
#[derive(Debug, Clone, Default)]
pub struct RoomCourses {
    pub temperature: Vec<Point>,
    pub target: Vec<Point>,
    /// 1 while a window is open, one course for each window.
    pub windows: Vec<Vec<Point>>,
    /// 1 while the controller turns the heating down because of a window.
    pub paused: Vec<Vec<Point>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HeatingReport {
    /// How long the room takes for one degree; `None` with too few examples.
    pub minutes_per_degree: Option<f64>,
    /// How warm it usually is when the target is raised.
    pub usual_start: Option<f64>,
    pub warm_ups: usize,
    /// How long it was heated with a window open, not counting a short airing.
    pub window_minutes: i64,
    /// How often that happened.
    pub window_times: usize,
}

fn value_at(points: &[Point], time: DateTime<Utc>) -> Option<f64> {
    let after = points.partition_point(|point| point.at <= time);
    Some(points[after.checked_sub(1)?].value)
}

fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied()
}

/// The start temperature and the minutes for one degree of every time the room got warm.
fn warm_ups(room: &RoomCourses) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    for (index, pair) in room.target.windows(2).enumerate() {
        let (before, raised) = (pair[0], pair[1]);
        let Some(start) = value_at(&room.temperature, raised.at) else {
            continue;
        };
        if raised.value - before.value < RAISE || raised.value - start < RAISE {
            continue;
        }
        let next = room.target.get(index + 2).map(|point| point.at);
        let until = next.map_or(raised.at + LONGEST, |next| next.min(raised.at + LONGEST));
        let warm = room.temperature.iter().find(|point| {
            point.at > raised.at && point.at <= until && point.value >= raised.value - NEARLY
        });
        if let Some(warm) = warm {
            let minutes = (warm.at - raised.at).num_minutes() as f64;
            found.push((start, minutes / (warm.value - start)));
        }
    }
    found
}

/// When at least one window was open, from the end of the short airing on.
fn open_too_long(
    windows: &[Vec<Point>],
    end: DateTime<Utc>,
) -> Vec<(DateTime<Utc>, DateTime<Utc>)> {
    let mut changes: Vec<DateTime<Utc>> = windows.iter().flatten().map(|point| point.at).collect();
    changes.sort();
    changes.dedup();
    let mut periods = Vec::new();
    let mut opened: Option<DateTime<Utc>> = None;
    for time in changes {
        let open = windows
            .iter()
            .any(|window| value_at(window, time) == Some(1.0));
        match (opened, open) {
            (None, true) => opened = Some(time),
            (Some(since), false) => {
                periods.push((since, time));
                opened = None;
            }
            _ => {}
        }
    }
    periods.extend(opened.map(|since| (since, end)));
    periods
        .into_iter()
        .map(|(since, until)| (since + AIRING, until))
        .filter(|(since, until)| since < until)
        .collect()
}

/// How long the room asked for warmth between the two times.
fn heated(room: &RoomCourses, since: DateTime<Utc>, until: DateTime<Utc>) -> Duration {
    let courses = [&room.temperature, &room.target]
        .into_iter()
        .chain(&room.paused);
    let mut changes: Vec<DateTime<Utc>> = courses
        .flatten()
        .map(|point| point.at)
        .filter(|at| since < *at && *at < until)
        .chain([since, until])
        .collect();
    changes.sort();
    let is_heated = |time| {
        let paused = |course: &Vec<Point>| value_at(course, time) == Some(1.0);
        let (temperature, target) = (
            value_at(&room.temperature, time),
            value_at(&room.target, time),
        );
        !room.paused.iter().any(paused)
            && temperature
                .zip(target)
                .is_some_and(|(temperature, target)| target > temperature)
    };
    changes
        .windows(2)
        .filter(|pair| is_heated(pair[0]))
        .map(|pair| pair[1] - pair[0])
        .sum()
}

pub fn heating_report(room: &RoomCourses, end: DateTime<Utc>) -> HeatingReport {
    let warm_ups = warm_ups(room);
    let enough = warm_ups.len() >= ENOUGH;
    let (starts, rates): (Vec<f64>, Vec<f64>) = warm_ups.iter().copied().unzip();
    let wasted: Vec<Duration> = open_too_long(&room.windows, end)
        .into_iter()
        .map(|(since, until)| heated(room, since, until))
        .filter(|duration| *duration >= Duration::minutes(1))
        .collect();
    HeatingReport {
        minutes_per_degree: median(rates).filter(|_| enough),
        usual_start: median(starts).filter(|_| enough),
        warm_ups: warm_ups.len(),
        window_minutes: wasted.iter().sum::<Duration>().num_minutes(),
        window_times: wasted.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minute: i64) -> DateTime<Utc> {
        DateTime::UNIX_EPOCH + Duration::minutes(minute)
    }

    fn course(points: &[(i64, f64)]) -> Vec<Point> {
        points
            .iter()
            .map(|(minute, value)| Point {
                at: at(*minute),
                value: *value,
            })
            .collect()
    }

    #[test]
    fn a_room_that_got_warm_often_enough_tells_how_long_it_takes() {
        const DAY: i64 = 1440;
        let mut room = RoomCourses::default();
        for (day, minutes) in [(0, 120), (1, 160), (2, 200)] {
            let morning = day * DAY + 360;
            room.target.extend(course(&[
                (day * DAY, 17.0),
                (morning, 21.0),
                (morning + 900, 17.0),
            ]));
            room.temperature.extend(course(&[
                (day * DAY, 17.0),
                (morning + 60, 19.0),
                (morning + minutes, 21.0),
                (morning + 1000, 17.0),
            ]));
        }
        let report = heating_report(&room, at(3 * DAY));
        assert_eq!(report.warm_ups, 3);
        assert_eq!(report.minutes_per_degree, Some(40.0));
        assert_eq!(report.usual_start, Some(17.0));

        room.target.truncate(6);
        let report = heating_report(&room, at(3 * DAY));
        assert_eq!((report.warm_ups, report.minutes_per_degree), (2, None));
    }

    #[test]
    fn a_raise_that_was_taken_back_or_never_reached_does_not_count() {
        let room = RoomCourses {
            target: course(&[(0, 17.0), (60, 21.0), (90, 17.0), (600, 21.0)]),
            temperature: course(&[(0, 17.0), (120, 21.0), (590, 18.0), (1200, 21.0)]),
            ..RoomCourses::default()
        };
        assert_eq!(heating_report(&room, at(2000)).warm_ups, 0);
    }

    #[test]
    fn heating_with_an_open_window_is_added_up_but_not_a_short_airing() {
        let mut room = RoomCourses {
            target: course(&[(0, 21.0)]),
            // Warm enough from 300 to 400.
            temperature: course(&[(0, 19.0), (300, 21.5), (400, 20.0)]),
            windows: vec![
                course(&[(0, 0.0), (100, 1.0), (108, 0.0), (200, 1.0), (260, 0.0)]),
                // Goes on where the other one is closed.
                course(&[(0, 0.0), (250, 1.0), (420, 0.0)]),
            ],
            paused: vec![],
        };
        let report = heating_report(&room, at(1000));
        // 210 to 300 and 400 to 420, as one time.
        assert_eq!((report.window_minutes, report.window_times), (110, 1));

        room.paused = vec![course(&[(0, 0.0), (220, 1.0), (430, 0.0)])];
        let report = heating_report(&room, at(1000));
        assert_eq!((report.window_minutes, report.window_times), (10, 1));
    }

    #[test]
    fn a_window_that_is_still_open_counts_until_now() {
        let room = RoomCourses {
            target: course(&[(0, 21.0)]),
            temperature: course(&[(0, 19.0)]),
            windows: vec![course(&[(100, 1.0)])],
            paused: vec![],
        };
        assert_eq!(heating_report(&room, at(170)).window_minutes, 60);
        assert_eq!(
            heating_report(&RoomCourses::default(), at(0)),
            HeatingReport::default()
        );
    }
}
