use chrono::{DateTime, Duration, DurationRound, Utc};
use serde_json::Value;

/// One value of one device over the years.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Series {
    /// Where it is measured, in a way that outlives a reset of the controller.
    pub origin: String,
    pub property: String,
}

/// What a value became, and when.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub series: Series,
    pub at: DateTime<Utc>,
    pub value: f64,
}

/// A value of a series at a time, or its mean from that time on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub at: DateTime<Utc>,
    pub value: f64,
}

impl Reading {
    /// Of a number only the last value of a minute is kept, as a meter may report every second.
    /// When a door opened or a lamp went on is kept as it was. What is neither cannot be kept.
    pub fn new(series: Series, at: DateTime<Utc>, value: &Value) -> Option<Self> {
        let (at, value) = match value {
            Value::Bool(on) => (at, f64::from(u8::from(*on))),
            Value::Number(number) => (
                at.duration_trunc(Duration::minutes(1)).unwrap_or(at),
                number.as_f64().filter(|number| number.is_finite())?,
            ),
            _ => return None,
        };
        Some(Self { series, at, value })
    }
}

/// The readings in the properties of one capability.
pub fn readings_in(origin: &str, at: DateTime<Utc>, properties: &Value) -> Vec<Reading> {
    let properties = properties.as_object().into_iter().flatten();
    properties
        .filter_map(|(property, value)| {
            let series = Series {
                origin: origin.to_owned(),
                property: property.clone(),
            };
            Reading::new(series, at, value)
        })
        .collect()
}

/// More points than this nobody can tell apart in a chart.
const MOST_POINTS: i64 = 800;
/// Up to here every reading is worth showing.
const EVERY_READING: Duration = Duration::days(2);

/// How long the stretch is that one point of a period stands for; `None` for every reading.
pub(crate) fn step_for(period: Duration) -> Option<Duration> {
    if period <= EVERY_READING {
        return None;
    }
    [5, 15, 30, 60, 3 * 60, 6 * 60, 12 * 60, 24 * 60]
        .into_iter()
        .chain((2..).map(|days| days * 24 * 60))
        .map(Duration::minutes)
        .find(|step| period.num_minutes() / step.num_minutes() <= MOST_POINTS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    #[test]
    fn numbers_are_kept_by_the_minute_and_switches_to_the_moment() {
        let time = at("2026-12-31T10:15:42.5Z");
        let mut readings = readings_in(
            "plug.Switch",
            time,
            &json!({"power": 12.5, "onState": true, "mode": "Auto", "gone": null}),
        );
        readings.sort_by(|a, b| a.series.property.cmp(&b.series.property));
        let kept: Vec<_> = readings
            .iter()
            .map(|reading| (reading.series.property.as_str(), reading.at, reading.value))
            .collect();
        assert_eq!(
            kept,
            [
                ("onState", time, 1.0),
                ("power", at("2026-12-31T10:15:00Z"), 12.5)
            ]
        );
    }

    #[test]
    fn a_long_period_gets_no_more_points_than_a_chart_can_show() {
        assert_eq!(step_for(Duration::days(1)), None);
        for (days, minutes) in [(7, 15), (30, 60), (365, 12 * 60), (3650, 5 * 24 * 60)] {
            assert_eq!(
                step_for(Duration::days(days)),
                Some(Duration::minutes(minutes)),
                "{days} days"
            );
        }
    }
}
