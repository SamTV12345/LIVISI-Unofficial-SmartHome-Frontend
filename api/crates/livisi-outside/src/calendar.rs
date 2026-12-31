//! Just enough of iCalendar (RFC 5545): when does which event run.

use std::collections::HashSet;

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use livisi_rules::CalendarEvent;
use rrule::RRuleSet;

/// For times without a zone, whole days among them.
const HOME: Tz = chrono_tz::Europe::Berlin;
/// No event is this long, so none that began earlier can still run.
const LONGEST: Duration = Duration::days(90);
const MOST_REPETITIONS: u16 = 1000;

/// A line like `DTSTART;TZID=Europe/Berlin:20260112T080000`.
struct Property {
    name: String,
    parameters: String,
    value: String,
}

impl Property {
    fn read(line: &str) -> Option<Self> {
        // A colon inside quotes belongs to a parameter.
        let mut quoted = false;
        let colon = line.find(|c| {
            quoted ^= c == '"';
            c == ':' && !quoted
        })?;
        let (head, value) = (&line[..colon], &line[colon + 1..]);
        let (name, parameters) = head.split_once(';').unwrap_or((head, ""));
        Some(Self {
            name: name.to_ascii_uppercase(),
            parameters: parameters.to_owned(),
            value: value.trim_end().to_owned(),
        })
    }

    fn zone(&self) -> Tz {
        let named = self.parameters.split(';').find_map(|parameter| {
            let (name, zone) = parameter.split_once('=')?;
            name.eq_ignore_ascii_case("TZID")
                .then(|| zone.trim_matches('"').parse().ok())
                .flatten()
        });
        named.unwrap_or(HOME)
    }

    fn time(&self) -> Option<Time> {
        self.time_of(&self.value)
    }

    fn time_of(&self, text: &str) -> Option<Time> {
        let zone = self.zone();
        if text.len() == 8 {
            let day = NaiveDate::parse_from_str(text, "%Y%m%d").ok()?;
            return Some(Time {
                at: local(HOME, day.and_hms_opt(0, 0, 0)?)?,
                whole_day: true,
            });
        }
        let (text, zone) = match text.strip_suffix('Z') {
            Some(text) => (text, Tz::UTC),
            None => (text, zone),
        };
        let time = NaiveDateTime::parse_from_str(text, "%Y%m%dT%H%M%S").ok()?;
        Some(Time {
            at: local(zone, time)?,
            whole_day: false,
        })
    }
}

/// In the hour that does not exist in spring, the next one counts.
fn local(zone: Tz, time: NaiveDateTime) -> Option<DateTime<Tz>> {
    let found = zone.from_local_datetime(&time).earliest();
    found.or_else(|| {
        zone.from_local_datetime(&(time + Duration::hours(1)))
            .earliest()
    })
}

#[derive(Clone, Copy)]
struct Time {
    at: DateTime<Tz>,
    whole_day: bool,
}

#[derive(Default)]
struct Entry {
    uid: String,
    title: String,
    start: Option<Time>,
    end: Option<Time>,
    duration: Option<Duration>,
    repeats: Option<String>,
    /// Repetitions that do not take place.
    except: Vec<DateTime<Utc>>,
    /// The repetition that this entry stands for.
    instead_of: Option<DateTime<Utc>>,
    cancelled: bool,
}

/// `P1DT2H30M`
fn duration(text: &str) -> Option<Duration> {
    let mut seconds = 0i64;
    let mut number = 0i64;
    for c in text.trim_start_matches('+').strip_prefix('P')?.chars() {
        let unit = match c {
            '0'..='9' => {
                number = number * 10 + i64::from(c.to_digit(10)?);
                continue;
            }
            'T' => continue,
            'W' => 7 * 86_400,
            'D' => 86_400,
            'H' => 3_600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        seconds += number.checked_mul(unit)?;
        number = 0;
    }
    Duration::try_seconds(seconds)
}

fn text(value: &str) -> String {
    let mut plain = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        plain.push(match c {
            '\\' => match chars.next() {
                Some('n' | 'N') => ' ',
                Some(escaped) => escaped,
                None => break,
            },
            c => c,
        });
    }
    plain
}

fn entries(file: &str) -> Vec<Entry> {
    // A long line goes on in the next one, which then begins with a space.
    let file = file.replace("\r\n", "\n");
    let file = file.replace("\n ", "").replace("\n\t", "");
    let mut entries = Vec::new();
    let mut entry: Option<Entry> = None;
    // An alarm inside an event has a duration of its own.
    let mut inside = 0;
    for property in file.lines().filter_map(Property::read) {
        match (property.name.as_str(), property.value.as_str()) {
            ("BEGIN", "VEVENT") => {
                entry = Some(Entry::default());
                inside = 0;
            }
            ("END", "VEVENT") => entries.extend(entry.take()),
            ("BEGIN", _) => inside += 1,
            ("END", _) => inside -= 1,
            _ if inside > 0 => {}
            (name, value) => {
                let Some(entry) = entry.as_mut() else {
                    continue;
                };
                match name {
                    "UID" => value.clone_into(&mut entry.uid),
                    "SUMMARY" => entry.title = text(value),
                    "DTSTART" => entry.start = property.time(),
                    "DTEND" => entry.end = property.time(),
                    "DURATION" => entry.duration = duration(value),
                    "RRULE" => entry.repeats = Some(value.to_owned()),
                    "EXDATE" => entry.except.extend(
                        value
                            .split(',')
                            .filter_map(|day| Some(property.time_of(day)?.at.to_utc())),
                    ),
                    "RECURRENCE-ID" => {
                        entry.instead_of = property.time().map(|time| time.at.to_utc());
                    }
                    "STATUS" => entry.cancelled = value.eq_ignore_ascii_case("CANCELLED"),
                    _ => {}
                }
            }
        }
    }
    entries
}

impl Entry {
    fn length(&self, start: Time) -> Duration {
        self.end
            .map(|end| end.at.to_utc() - start.at.to_utc())
            .or(self.duration)
            .unwrap_or_else(|| {
                if start.whole_day {
                    Duration::days(1)
                } else {
                    Duration::zero()
                }
            })
    }

    /// When it begins, of the repetitions those between the two times.
    fn starts(
        &self,
        start: Time,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<Vec<DateTime<Utc>>, String> {
        let Some(rule) = &self.repeats else {
            return Ok(vec![start.at.to_utc()]);
        };
        let zone = start.at.timezone();
        let begins = start.at.format("%Y%m%dT%H%M%S");
        let set: RRuleSet = format!("DTSTART;TZID={zone}:{begins}\nRRULE:{}", with_utc_end(rule))
            .parse()
            .map_err(|error| format!("{error}"))?;
        let zone = rrule::Tz::UTC;
        let found = set
            .after(from.with_timezone(&zone))
            .before(to.with_timezone(&zone))
            .all(MOST_REPETITIONS);
        Ok(found.dates.iter().map(|date| date.to_utc()).collect())
    }
}

/// A rule may end on a day; the library wants a moment in UTC.
fn with_utc_end(rule: &str) -> String {
    rule.split(';')
        .map(|part| match part.strip_prefix("UNTIL=") {
            Some(day) if day.len() == 8 => format!("UNTIL={day}T235959Z"),
            Some(time) if !time.ends_with('Z') => format!("UNTIL={time}Z"),
            _ => part.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// The events of an iCalendar file that run at some time between the two.
pub fn events(
    file: &str,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Result<Vec<CalendarEvent>, String> {
    if !file.contains("BEGIN:VCALENDAR") {
        return Err("The address of the calendar does not lead to a calendar.".to_owned());
    }
    let entries = entries(file);
    let moved: HashSet<(&str, DateTime<Utc>)> = entries
        .iter()
        .filter_map(|entry| Some((entry.uid.as_str(), entry.instead_of?)))
        .collect();
    let mut events = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.cancelled) {
        let Some(start) = entry.start else { continue };
        let length = entry.length(start);
        let starts = match entry.starts(start, from - LONGEST, to) {
            Ok(starts) => starts,
            Err(error) => {
                log::warn!("Leaving out an event of the calendar that repeats strangely: {error}");
                continue;
            }
        };
        for start in starts {
            let replaced = entry.repeats.is_some()
                && (entry.except.contains(&start) || moved.contains(&(entry.uid.as_str(), start)));
            if !replaced && start < to && start + length > from {
                events.push(CalendarEvent {
                    title: entry.title.clone(),
                    start,
                    end: start + length,
                });
            }
        }
    }
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    fn found(events: &str, from: &str, to: &str) -> Vec<(String, String)> {
        let file = format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{}\r\nEND:VCALENDAR\r\n",
            events.trim().replace('\n', "\r\n")
        );
        super::events(&file, at(from), at(to))
            .unwrap()
            .into_iter()
            .map(|event| {
                let start = event.start.format("%m-%dT%H:%M");
                (event.title, format!("{start} +{}", event.end - event.start))
            })
            .collect()
    }

    #[test]
    fn a_single_event_is_found_while_it_runs() {
        let party = "BEGIN:VEVENT
UID:1
SUMMARY:Feier\\, mit einem sehr langen Titel\\, der in der
  nächsten Zeile weitergeht
DTSTART;TZID=\"Europe/Berlin\":20260710T180000
DTEND;TZID=Europe/Berlin:20260710T230000
BEGIN:VALARM
TRIGGER:-PT15M
DURATION:P9D
END:VALARM
END:VEVENT";
        let title = "Feier, mit einem sehr langen Titel, der in der nächsten Zeile weitergeht";
        let expected = [(title.to_owned(), "07-10T16:00 +PT18000S".to_owned())];
        assert_eq!(
            found(party, "2026-07-10T17:00:00Z", "2026-07-10T17:10:00Z"),
            expected
        );
        assert!(found(party, "2026-07-10T21:00:00Z", "2026-07-11T00:00:00Z").is_empty());
    }

    #[test]
    fn a_whole_day_is_one_at_home() {
        let holiday = "BEGIN:VEVENT
UID:1
SUMMARY:Urlaub
DTSTART;VALUE=DATE:20260803
DTEND;VALUE=DATE:20260817
END:VEVENT";
        let around = |time: &str| found(holiday, time, "2027-01-01T00:00:00Z").len();
        assert_eq!(around("2026-08-16T21:59:00Z"), 1);
        assert_eq!(around("2026-08-16T22:00:00Z"), 0);
    }

    #[test]
    fn repetitions_keep_the_time_of_day_and_know_their_exceptions() {
        let weekly = "BEGIN:VEVENT
UID:1
SUMMARY:Homeoffice
DTSTART;TZID=Europe/Berlin:20260302T080000
DURATION:PT9H
RRULE:FREQ=WEEKLY;BYDAY=MO;UNTIL=20260427
EXDATE;TZID=Europe/Berlin:20260406T080000
END:VEVENT
BEGIN:VEVENT
UID:1
RECURRENCE-ID;TZID=Europe/Berlin:20260413T080000
SUMMARY:Homeoffice
DTSTART;TZID=Europe/Berlin:20260414T100000
DURATION:PT1H
END:VEVENT";
        let days: Vec<String> = found(weekly, "2026-03-20T00:00:00Z", "2026-12-31T00:00:00Z")
            .into_iter()
            .map(|(_, when)| when)
            .collect();
        assert_eq!(
            days,
            [
                // Summer time begins on the 29th.
                "03-23T07:00 +PT32400S",
                "03-30T06:00 +PT32400S",
                "04-20T06:00 +PT32400S",
                "04-27T06:00 +PT32400S",
                "04-14T08:00 +PT3600S",
            ]
        );
    }

    #[test]
    fn a_cancelled_event_and_a_broken_one_do_not_spoil_the_rest() {
        let mixed = "BEGIN:VEVENT
SUMMARY:Abgesagt
STATUS:CANCELLED
DTSTART:20260101T100000Z
DTEND:20260101T120000Z
END:VEVENT
BEGIN:VEVENT
SUMMARY:Kaputt
DTSTART:20260101T100000Z
DTEND:20260101T120000Z
RRULE:FREQ=SOMETIMES
END:VEVENT
BEGIN:VEVENT
SUMMARY:Gut
DTSTART:20260101T100000Z
DTEND:20260101T120000Z
END:VEVENT";
        let found = found(mixed, "2026-01-01T10:30:00Z", "2026-01-01T10:40:00Z");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "Gut");
    }

    #[test]
    fn a_page_that_is_no_calendar_is_named_as_such() {
        let now = at("2026-01-01T00:00:00Z");
        assert!(events("<html>Login</html>", now, now).is_err());
    }
}
