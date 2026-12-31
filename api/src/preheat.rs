//! The early start of the heating wired to the rooms, their plans and their history.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use livisi_exposure::application::HomeAccess;
use livisi_exposure::domain::{Command, DeviceId};
use livisi_history::HistoryService;
use livisi_home::application::HomeService;
use livisi_home::domain::Home;
use livisi_home::domain::home::DeviceStore;
use livisi_home::domain::interaction::InteractionResponse;
use livisi_preheat::{House, PlanPoint, PreheatService, Room};
use serde_json::Value;

use crate::heating::{USUAL_DAYS, report_of, rooms};

const CHECK: Duration = Duration::from_secs(60);
/// How the original app and others write that a scenario is switched off.
const SWITCHES: [&str; 4] = ["enabled", "isEnabled", "isActive", "scenarioActive"];

pub struct Rooms {
    pub home: HomeService,
    pub history: HistoryService,
    pub access: Arc<dyn HomeAccess>,
}

fn number(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_str()?.parse().ok())
}

fn is_active(interaction: &InteractionResponse, now: DateTime<Utc>) -> bool {
    let time = |text: &Option<String>| {
        DateTime::parse_from_rfc3339(text.as_deref()?)
            .ok()
            .map(|time| time.to_utc())
    };
    let off = |value: &Value| {
        value == &Value::Bool(false)
            || value
                .as_str()
                .is_some_and(|text| text.eq_ignore_ascii_case("false"))
    };
    let tagged = |key: &str| {
        let tags = interaction.tags.as_ref();
        tags.and_then(|tags| tags.get(key))
            .is_some_and(|text| text.eq_ignore_ascii_case("false"))
    };
    time(&interaction.valid_from).is_none_or(|from| from <= now)
        && time(&interaction.valid_to).is_none_or(|to| now <= to)
        && !SWITCHES
            .iter()
            .any(|key| interaction.extra.get(*key).is_some_and(off) || tagged(key))
}

/// The change of a heating plan that a rule stands for: one time of the week, one temperature.
fn plan_point(rule: &Value) -> Option<(String, PlanPoint)> {
    let only = |name: &str| match rule[name].as_array()?.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    };
    if rule["constraints"]
        .as_array()
        .is_some_and(|c| !c.is_empty())
    {
        return None;
    }
    let when = only("triggers")?["properties"].clone();
    // Of a plan for every other week nobody but the controller knows which week it is.
    if number(&when["recurrenceInterval"]).is_some_and(|weeks| weeks > 1.0) {
        return None;
    }
    let mut clock = when["startTime"].as_str()?.split(':');
    let hour: u32 = clock.next()?.trim().parse().ok()?;
    let minute: u32 = clock.next()?.trim().parse().ok()?;
    let action = only("actions")?;
    let point = PlanPoint {
        days: number(&when["dayOfWeek"])? as u8,
        minute: (hour < 24 && minute < 60).then_some(hour * 60 + minute)?,
        celsius: number(&action["params"]["setpointTemperature"]["value"])?,
    };
    let target = action["target"].as_str()?.rsplit('/').next()?;
    Some((target.to_owned(), point))
}

/// Every change of temperature in the plans that are switched on, with the capability it is for.
fn plans(home: &Home, now: DateTime<Utc>) -> Vec<(String, PlanPoint)> {
    home.interactions
        .iter()
        .filter(|interaction| is_active(interaction, now))
        .flat_map(|interaction| &interaction.rules)
        .filter_map(|rule| plan_point(&serde_json::to_value(rule).ok()?))
        .collect()
}

fn value(device: &DeviceStore, property: &str) -> Option<Value> {
    let states = device.capability_state.as_ref()?;
    let state = states
        .0
        .iter()
        .find_map(|capability| capability.state.as_ref()?.get(property))?;
    serde_json::to_value(state).ok()?.get("value").cloned()
}

fn rooms_now(home: &Home, now: DateTime<Utc>) -> Vec<Room> {
    let plans = plans(home, now);
    rooms(home)
        .into_iter()
        .filter_map(|room| {
            let climate = home.devices.get(&room.climate)?;
            let own = climate.capabilities.as_deref().unwrap_or_default();
            let is_own = |target: &str| {
                own.iter()
                    .any(|path| path.rsplit('/').next() == Some(target))
            };
            let hindered = home
                .devices
                .values()
                .filter(|device| device.location == climate.location)
                .any(|device| {
                    ["isOpen", "windowReductionActive"]
                        .iter()
                        .any(|property| value(device, property) == Some(Value::Bool(true)))
                        || value(device, "operationMode").is_some_and(|mode| mode == "Manu")
                });
            Some(Room {
                location: room.location,
                temperature: value(climate, "temperature")?.as_f64()?,
                target: value(climate, "setpointTemperature")?.as_f64()?,
                plan: plans
                    .iter()
                    .filter(|(target, _)| is_own(target))
                    .map(|(_, point)| *point)
                    .collect(),
                hindered,
            })
        })
        .collect()
}

#[async_trait]
impl House for Rooms {
    async fn rooms(&self) -> Vec<Room> {
        self.home.read(|home| rooms_now(home, Utc::now()))
    }

    async fn minutes_per_degree(&self, location: &str) -> Result<Option<f64>, String> {
        let known = self.home.read(rooms);
        let Some(room) = known.iter().find(|room| room.location == location) else {
            return Ok(None);
        };
        let report = report_of(&self.home, &self.history, room, USUAL_DAYS, Utc::now()).await?;
        Ok(report.minutes_per_degree)
    }

    async fn heat(&self, location: &str, celsius: f64) -> Result<(), String> {
        let known = self.home.read(rooms);
        let room = known.iter().find(|room| room.location == location);
        let room = room.ok_or("The room does not exist any more.")?;
        let command = Command::set_target(celsius as f32)
            .map_err(|_| "The temperature is out of range.".to_owned())?;
        self.access
            .send(&DeviceId::from(room.climate.as_str()), command)
            .await
            .map_err(|error| error.0)
    }
}

pub fn spawn(preheat: Arc<PreheatService>) {
    tokio::spawn(async move {
        let mut check = tokio::time::interval(CHECK);
        check.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            check.tick().await;
            preheat.check(Utc::now()).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rule(day: Value, time: &str) -> Value {
        json!({
            "id": "r", "constraints": [],
            "triggers": [{"type": "Custom", "subtype": "WeeklyTrigger", "properties": {"dayOfWeek": day, "recurrenceInterval": 1, "startTime": time}}],
            "actions": [{"type": "SetState", "target": "/capability/c1", "params": {"setpointTemperature": {"type": "Constant", "value": 21.5}}}]
        })
    }

    #[test]
    fn a_rule_of_a_heating_plan_is_understood_and_any_other_is_not() {
        let point = PlanPoint {
            days: 62,
            minute: 390,
            celsius: 21.5,
        };
        let understood = Some(("c1".to_owned(), point));
        assert_eq!(plan_point(&rule(json!(62), "06:30:00")), understood);
        assert_eq!(plan_point(&rule(json!("62"), "06:30")), understood);
        assert_eq!(plan_point(&rule(json!(62), "24:30:00")), None);

        let changed = |path: &str, value: Value| {
            let mut rule = rule(json!(62), "06:30:00");
            *rule.pointer_mut(path).unwrap() = value;
            plan_point(&rule)
        };
        assert_eq!(changed("/constraints", json!([{"type": "Function"}])), None);
        assert_eq!(changed("/triggers", json!([])), None);
        assert_eq!(
            changed("/actions/0/params", json!({"onState": {"value": true}})),
            None
        );
        assert_eq!(
            changed("/triggers/0/properties/recurrenceInterval", json!(2)),
            None
        );
    }

    #[test]
    fn a_plan_that_is_switched_off_or_over_does_not_count() {
        let now = "2027-01-01T04:00:00Z".parse().unwrap();
        let active = |changes: Value| {
            let mut plan = json!({"id": "i", "created": "", "modified": "", "rules": []});
            let changes = changes.as_object().unwrap().clone();
            plan.as_object_mut().unwrap().extend(changes);
            is_active(&serde_json::from_value(plan).unwrap(), now)
        };
        assert!(active(json!({})));
        assert!(active(
            json!({"validTo": "2027-01-02T00:00:00Z", "tags": {"enabled": "true"}})
        ));
        assert!(!active(json!({"validTo": "2026-12-31T00:00:00Z"})));
        assert!(!active(json!({"validFrom": "2027-01-02T00:00:00Z"})));
        assert!(!active(json!({"isActive": false})));
        assert!(!active(json!({"tags": {"enabled": "False"}})));
    }
}
