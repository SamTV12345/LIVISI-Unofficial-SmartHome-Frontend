use chrono::{DateTime, Datelike, Duration, TimeZone, Utc};
use chrono_tz::Europe::Berlin;

/// From this minute of these days on the plan wants this temperature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanPoint {
    /// The controller's days are bits: Sunday is 1, Monday 2, … Saturday 64.
    pub days: u8,
    pub minute: u32,
    pub celsius: f64,
}

/// A room as it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    pub location: String,
    pub temperature: f64,
    pub target: f64,
    pub plan: Vec<PlanPoint>,
    /// A window is open, or somebody took the thermostat off its plan.
    pub hindered: bool,
}

/// A raise by less is no reason to begin early.
const RAISE: f64 = 0.5;
/// Less time than this nobody notices.
const WORTH: Duration = Duration::minutes(10);
/// Nobody wants to heat half the night, whatever the history says.
const LONGEST: Duration = Duration::hours(4);

/// The next change of the plan. The days are those of Germany, as the controller was only sold
/// there and in its neighbourhood.
pub fn next_point(plan: &[PlanPoint], now: DateTime<Utc>) -> Option<(DateTime<Utc>, f64)> {
    let today = now.with_timezone(&Berlin).date_naive();
    (0..=1)
        .flat_map(|later| {
            let day = today + Duration::days(later);
            let bit = 1u8 << day.weekday().num_days_from_sunday();
            plan.iter()
                .filter(move |point| point.days & bit != 0)
                .filter_map(move |point| {
                    let time = day.and_hms_opt(point.minute / 60, point.minute % 60, 0)?;
                    // A time that is left out in spring is none.
                    let time = Berlin.from_local_datetime(&time).earliest()?;
                    Some((time.to_utc(), point.celsius))
                })
        })
        .filter(|(time, _)| *time > now)
        .min_by_key(|(time, _)| *time)
}

/// The change of the plan for which the heating has to begin now, if there is one.
///
/// Only the very next change counts: what the plan does before it, like an hour of airing, would
/// take back an earlier start anyway.
pub fn start_now(
    room: &Room,
    minutes_per_degree: f64,
    now: DateTime<Utc>,
) -> Option<(DateTime<Utc>, f64)> {
    let (time, celsius) = next_point(&room.plan, now)?;
    if room.hindered || celsius - room.target < RAISE || celsius - room.temperature < RAISE {
        return None;
    }
    let seconds = minutes_per_degree * (celsius - room.temperature) * 60.0;
    let needed = Duration::seconds(seconds as i64).min(LONGEST);
    (needed >= WORTH && time - now <= needed).then_some((time, celsius))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY_DAY: u8 = 127;
    /// Monday to Friday.
    const WORKDAYS: u8 = 62;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    fn point(days: u8, hour: u32, celsius: f64) -> PlanPoint {
        PlanPoint {
            days,
            minute: hour * 60,
            celsius,
        }
    }

    fn room() -> Room {
        Room {
            location: "bath".into(),
            temperature: 17.0,
            target: 17.0,
            plan: vec![point(EVERY_DAY, 6, 21.0), point(EVERY_DAY, 22, 17.0)],
            hindered: false,
        }
    }

    #[test]
    fn the_plan_goes_by_the_clock_on_the_wall_and_the_day_of_the_week() {
        let plan = [
            point(WORKDAYS, 6, 21.0),
            point(65, 8, 20.0),
            point(EVERY_DAY, 22, 17.0),
        ];
        // A Friday in winter, one hour ahead of UTC.
        let friday = next_point(&plan, at("2027-01-01T04:00:00Z"));
        assert_eq!(friday, Some((at("2027-01-01T05:00:00Z"), 21.0)));
        let evening = next_point(&plan, at("2027-01-01T05:00:00Z"));
        assert_eq!(evening, Some((at("2027-01-01T21:00:00Z"), 17.0)));
        let saturday = next_point(&plan, at("2027-01-01T21:00:00Z"));
        assert_eq!(saturday, Some((at("2027-01-02T07:00:00Z"), 20.0)));
        // In summer it is two hours.
        let summer = next_point(&plan, at("2027-07-01T00:00:00Z"));
        assert_eq!(summer, Some((at("2027-07-01T04:00:00Z"), 21.0)));
        assert_eq!(next_point(&[], at("2027-01-01T04:00:00Z")), None);
    }

    #[test]
    fn it_begins_as_early_as_the_room_needs() {
        // Four degrees at 20 minutes each: 80 minutes before six.
        let begins = |time| start_now(&room(), 20.0, at(time));
        assert_eq!(begins("2027-01-01T03:39:00Z"), None);
        let planned = Some((at("2027-01-01T05:00:00Z"), 21.0));
        assert_eq!(begins("2027-01-01T03:40:00Z"), planned);
        // The warmer the room still is, the later.
        let warmer = Room {
            temperature: 19.0,
            ..room()
        };
        assert_eq!(start_now(&warmer, 20.0, at("2027-01-01T04:19:00Z")), None);
        assert_eq!(
            start_now(&warmer, 20.0, at("2027-01-01T04:20:00Z")),
            planned
        );
    }

    #[test]
    fn it_does_not_heat_half_the_night_or_for_nothing() {
        let shortly_before = at("2027-01-01T04:55:00Z");
        assert_eq!(start_now(&room(), 300.0, at("2027-01-01T00:59:00Z")), None);
        assert!(start_now(&room(), 300.0, at("2027-01-01T01:00:00Z")).is_some());
        assert!(start_now(&room(), 20.0, shortly_before).is_some());
        for changed in [
            Room {
                hindered: true,
                ..room()
            },
            // Somebody wants it that warm already.
            Room {
                target: 21.0,
                ..room()
            },
            Room {
                temperature: 20.8,
                ..room()
            },
            Room {
                plan: vec![],
                ..room()
            },
            // The plan has something else in mind before.
            Room {
                plan: vec![
                    point(EVERY_DAY, 6, 21.0),
                    PlanPoint {
                        days: EVERY_DAY,
                        minute: 5 * 60 + 58,
                        celsius: 16.0,
                    },
                ],
                ..room()
            },
        ] {
            assert_eq!(
                start_now(&changed, 20.0, shortly_before),
                None,
                "{changed:?}"
            );
        }
        // Two minutes for a room that warms up at once.
        assert_eq!(start_now(&room(), 0.5, at("2027-01-01T04:59:00Z")), None);
    }
}
