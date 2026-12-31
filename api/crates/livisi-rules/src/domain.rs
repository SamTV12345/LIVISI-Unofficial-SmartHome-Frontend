use chrono::{DateTime, Duration, Utc};
use chrono_tz::Europe::Berlin;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WeatherValue {
    /// °C outside.
    Temperature,
    /// Gusts in km/h.
    Wind,
    /// Rain and snow in mm per hour.
    Rain,
}

/// When a rule acts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Trigger {
    Weather {
        value: WeatherValue,
        /// Above the limit, or below it.
        above: bool,
        limit: f64,
    },
    /// The price on the exchange, in cents per kWh, without taxes and fees.
    PriceBelow { cents: f64 },
    /// The cheapest hours of the day, which need not follow each other.
    CheapestHours { hours: u8 },
    /// While an event of the calendar runs that has this text in its title.
    Calendar { text: String },
    /// When another program calls the address with this secret in it.
    Webhook {
        #[serde(default)]
        secret: String,
    },
}

/// What a rule does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Switch {
        device: String,
        on: bool,
    },
    Temperature {
        device: String,
        celsius: f32,
    },
    /// Starts a scenario of the controller.
    Scenario {
        id: String,
    },
    Message {
        text: String,
        push: bool,
        sms: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub trigger: Trigger,
    /// When it begins to be so.
    pub actions: Vec<Action>,
    /// When it is over. A webhook is over at once and has none.
    #[serde(default)]
    pub afterwards: Vec<Action>,
}

/// Where the facts come from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sources {
    /// The address of a calendar in the iCalendar format; empty for none.
    pub calendar: String,
    /// The zone of the power exchange.
    pub price_zone: String,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            calendar: String::new(),
            price_zone: "DE-LU".to_owned(),
        }
    }
}

impl Sources {
    pub fn validate(&self) -> Result<(), &'static str> {
        let is_zone = |zone: &str| {
            (2..=12).contains(&zone.len())
                && zone.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        };
        if !is_zone(&self.price_zone) {
            return Err("This is no price zone.");
        }
        let calendar = self.calendar.as_str();
        if !calendar.is_empty()
            && !["http://", "https://"]
                .iter()
                .any(|scheme| calendar.starts_with(scheme))
        {
            return Err("The calendar needs an address that begins with https://.");
        }
        Ok(())
    }
}

impl Rule {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.name.trim().is_empty() {
            return Err("The rule needs a name.");
        }
        if self.actions.is_empty() {
            return Err("The rule does nothing yet.");
        }
        match &self.trigger {
            Trigger::Weather { limit, .. } if !limit.is_finite() => {
                return Err("The limit is no number.");
            }
            Trigger::PriceBelow { cents } if !cents.is_finite() => {
                return Err("The price is no number.");
            }
            Trigger::CheapestHours { hours } if !(1..=23).contains(hours) => {
                return Err("The hours have to be between 1 and 23.");
            }
            Trigger::Calendar { text } if text.trim().is_empty() => {
                return Err("The text of the calendar event is missing.");
            }
            _ => {}
        }
        for action in self.actions.iter().chain(&self.afterwards) {
            match action {
                Action::Temperature { celsius, .. } if !(6.0..=30.0).contains(celsius) => {
                    return Err("The temperature has to be between 6 and 30 °C.");
                }
                Action::Message { text, push, sms }
                    if text.trim().is_empty() || !(*push || *sms) =>
                {
                    return Err("The message needs a text and a way to send it.");
                }
                Action::Switch { device: id, .. }
                | Action::Temperature { device: id, .. }
                | Action::Scenario { id }
                    if id.is_empty() =>
                {
                    return Err("A device or scenario is not chosen yet.");
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weather {
    pub temperature: f64,
    pub gusts: f64,
    pub rain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Price {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub cents: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarEvent {
    pub title: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

/// What is known of the outside; `None` for what is not known right now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    pub weather: Option<Weather>,
    pub prices: Option<Vec<Price>>,
    pub events: Option<Vec<CalendarEvent>>,
}

/// Whether the current stretch belongs to the cheapest `hours` of its day. The exchange counts its
/// days in the time of Berlin.
fn is_cheap(prices: &[Price], hours: u8, now: DateTime<Utc>) -> Option<bool> {
    let day = |time: DateTime<Utc>| time.with_timezone(&Berlin).date_naive();
    let runs = |price: &&Price| (price.start..price.end).contains(&now);
    let current = prices.iter().find(runs)?;
    let mut today: Vec<&Price> = prices
        .iter()
        .filter(|price| day(price.start) == day(now))
        .collect();
    // Of equally cheap ones the earlier.
    today.sort_by(|a, b| a.cents.total_cmp(&b.cents).then(a.start.cmp(&b.start)));
    let mut left = Duration::hours(hours.into());
    for price in today {
        if left <= Duration::zero() {
            break;
        }
        if price == current {
            return Some(true);
        }
        left -= price.end - price.start;
    }
    Some(false)
}

impl Trigger {
    /// Whether it is so now; `None` when that is not known, or for a call, which has no duration.
    pub fn holds(&self, facts: &Facts, now: DateTime<Utc>) -> Option<bool> {
        match self {
            Self::Weather {
                value,
                above,
                limit,
            } => {
                let weather = facts.weather?;
                let measured = match value {
                    WeatherValue::Temperature => weather.temperature,
                    WeatherValue::Wind => weather.gusts,
                    WeatherValue::Rain => weather.rain,
                };
                Some(if *above {
                    measured > *limit
                } else {
                    measured < *limit
                })
            }
            Self::PriceBelow { cents } => {
                let prices = facts.prices.as_ref()?;
                let current = prices
                    .iter()
                    .find(|price| (price.start..price.end).contains(&now))?;
                Some(current.cents < *cents)
            }
            Self::CheapestHours { hours } => is_cheap(facts.prices.as_ref()?, *hours, now),
            Self::Calendar { text } => {
                let text = text.trim().to_lowercase();
                Some(facts.events.as_ref()?.iter().any(|event| {
                    (event.start..event.end).contains(&now)
                        && event.title.to_lowercase().contains(&text)
                }))
            }
            Self::Webhook { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    #[test]
    fn the_weather_is_compared_with_the_limit() {
        let facts = Facts {
            weather: Some(Weather {
                temperature: -2.0,
                gusts: 70.0,
                rain: 0.0,
            }),
            ..Facts::default()
        };
        let holds = |value, above, limit| {
            let trigger = Trigger::Weather {
                value,
                above,
                limit,
            };
            trigger.holds(&facts, Utc::now())
        };
        assert_eq!(holds(WeatherValue::Temperature, false, 0.0), Some(true));
        assert_eq!(holds(WeatherValue::Wind, true, 75.0), Some(false));
        assert_eq!(holds(WeatherValue::Rain, true, 0.0), Some(false));
        let unknown = Trigger::PriceBelow { cents: 5.0 };
        assert_eq!(unknown.holds(&facts, Utc::now()), None);
    }

    /// A price for each hour, from midnight in Berlin on.
    fn prices(cents: &[f64]) -> Vec<Price> {
        let midnight = at("2026-01-10T23:00:00Z");
        (0..)
            .zip(cents)
            .map(|(hour, cents)| Price {
                start: midnight + Duration::hours(hour),
                end: midnight + Duration::hours(hour + 1),
                cents: *cents,
            })
            .collect()
    }

    #[test]
    fn the_cheapest_hours_are_those_of_the_same_day() {
        let mut day = vec![10.0; 24];
        (day[3], day[13]) = (2.0, 1.0);
        // Tomorrow is cheaper, which does not matter today.
        day.extend([0.0; 24]);
        let facts = Facts {
            prices: Some(prices(&day)),
            ..Facts::default()
        };
        let cheap = |hours, hour: i64| {
            let now = at("2026-01-10T23:30:00Z") + Duration::hours(hour);
            Trigger::CheapestHours { hours }.holds(&facts, now)
        };
        assert_eq!(cheap(2, 3), Some(true));
        assert_eq!(cheap(2, 13), Some(true));
        assert_eq!(cheap(1, 3), Some(false));
        assert_eq!(cheap(2, 0), Some(false));
        assert_eq!(cheap(3, 0), Some(true));
        assert_eq!(cheap(2, 100), None);

        let now = at("2026-01-11T12:30:00Z");
        assert_eq!(
            Trigger::PriceBelow { cents: 1.5 }.holds(&facts, now),
            Some(true)
        );
    }

    #[test]
    fn a_calendar_event_counts_while_it_runs() {
        let facts = Facts {
            events: Some(vec![CalendarEvent {
                title: "Homeoffice Sam".into(),
                start: at("2026-01-12T07:00:00Z"),
                end: at("2026-01-12T16:00:00Z"),
            }]),
            ..Facts::default()
        };
        let trigger = Trigger::Calendar {
            text: "homeoffice".into(),
        };
        for (time, expected) in [
            ("2026-01-12T06:59:00Z", false),
            ("2026-01-12T07:00:00Z", true),
            ("2026-01-12T16:00:00Z", false),
        ] {
            assert_eq!(trigger.holds(&facts, at(time)), Some(expected), "{time}");
        }
    }

    #[test]
    fn a_rule_has_to_be_complete() {
        let rule = Rule {
            id: "r".into(),
            name: "Frost".into(),
            enabled: true,
            trigger: Trigger::CheapestHours { hours: 3 },
            actions: vec![Action::Switch {
                device: "d".into(),
                on: true,
            }],
            afterwards: vec![],
        };
        assert_eq!(rule.validate(), Ok(()));
        let wrong = [
            Rule {
                name: " ".into(),
                ..rule.clone()
            },
            Rule {
                actions: vec![],
                ..rule.clone()
            },
            Rule {
                trigger: Trigger::CheapestHours { hours: 24 },
                ..rule.clone()
            },
            Rule {
                afterwards: vec![Action::Temperature {
                    device: "d".into(),
                    celsius: f32::NAN,
                }],
                ..rule.clone()
            },
        ];
        for rule in wrong {
            assert!(rule.validate().is_err(), "{rule:?}");
        }
        let file = Sources {
            calendar: "file:///etc/passwd".into(),
            ..Sources::default()
        };
        assert!(file.validate().is_err());
    }
}
