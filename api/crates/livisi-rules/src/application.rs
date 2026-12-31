use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use futures::lock::Mutex;
use serde::{Deserialize, Serialize};

use crate::domain::{Action, CalendarEvent, Facts, Price, Rule, Sources, Trigger, Weather};

/// Where the facts come from.
#[async_trait]
pub trait Outside: Send + Sync {
    /// The weather at the home.
    async fn weather(&self) -> Result<Weather, String>;
    /// The prices of today, and of tomorrow when they are known.
    async fn prices(&self, zone: &str) -> Result<Vec<Price>, String>;
    /// The events that run between the two times.
    async fn events(
        &self,
        calendar: &str,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<Vec<CalendarEvent>, String>;
}

/// Does what a rule asks for.
#[async_trait]
pub trait Hands: Send + Sync {
    /// `rule` is the name, which a message carries as its title.
    async fn act(&self, rule: &str, action: &Action) -> Result<(), String>;
}

/// What outlives a restart.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub rules: Vec<Rule>,
    pub sources: Sources,
    /// Which rules held last, so that a restart does not act again.
    pub holding: BTreeMap<String, bool>,
}

#[async_trait]
pub trait RulesStore: Send + Sync {
    async fn load(&self) -> Result<Kept, String>;
    async fn save(&self, kept: &Kept) -> Result<(), String>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum RuleError {
    Invalid(&'static str),
    NotFound,
    Failed(String),
}

/// How a rule is doing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleState {
    /// `None` while that is not known.
    pub holds: Option<bool>,
    pub acted_at: Option<DateTime<Utc>>,
    /// What did not work the last time.
    pub error: Option<String>,
}

/// How old a fact may get before it is asked for again, and before it is no longer believed.
const WEATHER_AGE: Duration = Duration::minutes(15);
const PRICES_AGE: Duration = Duration::hours(1);
const EVENTS_AGE: Duration = Duration::minutes(10);
const TOO_OLD: i32 = 6;
/// After a failure the source gets a break.
const BREAK: Duration = Duration::minutes(5);

/// A fact with its age.
struct Aged<T> {
    value: Option<(T, DateTime<Utc>)>,
    failed_at: Option<DateTime<Utc>>,
    error: Option<String>,
}

impl<T> Default for Aged<T> {
    fn default() -> Self {
        Self {
            value: None,
            failed_at: None,
            error: None,
        }
    }
}

impl<T> Aged<T> {
    fn is_due(&self, age: Duration, now: DateTime<Utc>) -> bool {
        self.value.as_ref().is_none_or(|(_, at)| now - *at >= age)
            && self.failed_at.is_none_or(|at| now - at >= BREAK)
    }

    fn take(&mut self, answer: Result<T, String>, now: DateTime<Utc>) {
        match answer {
            Ok(value) => {
                *self = Self {
                    value: Some((value, now)),
                    ..Self::default()
                };
            }
            Err(error) => {
                log::warn!("A source of the rules failed: {error}");
                self.failed_at = Some(now);
                self.error = Some(error);
            }
        }
    }

    fn get(&self, age: Duration, now: DateTime<Utc>) -> Option<&T> {
        let (value, at) = self.value.as_ref()?;
        (now - *at < age * TOO_OLD).then_some(value)
    }
}

#[derive(Default)]
struct Known {
    weather: Aged<Weather>,
    prices: Aged<Vec<Price>>,
    events: Aged<Vec<CalendarEvent>>,
}

struct Inner {
    kept: Kept,
    known: Known,
    states: HashMap<String, RuleState>,
    /// What did not work and is tried again, as long as the rule stays as it is.
    open: HashMap<String, Vec<Action>>,
}

pub struct RulesService {
    outside: Arc<dyn Outside>,
    hands: Arc<dyn Hands>,
    store: Arc<dyn RulesStore>,
    inner: Mutex<Inner>,
}

impl RulesService {
    pub async fn new(
        outside: Arc<dyn Outside>,
        hands: Arc<dyn Hands>,
        store: Arc<dyn RulesStore>,
    ) -> Result<Self, String> {
        Ok(Self {
            inner: Mutex::new(Inner {
                kept: store.load().await?,
                known: Known::default(),
                states: HashMap::new(),
                open: HashMap::new(),
            }),
            outside,
            hands,
            store,
        })
    }

    /// The rules with how they are doing, and the sources with what is wrong with them.
    pub async fn current(&self) -> (Vec<(Rule, RuleState)>, Sources, Vec<String>) {
        let inner = self.inner.lock().await;
        let rules = inner.kept.rules.iter().map(|rule| {
            let state = inner.states.get(&rule.id).cloned().unwrap_or_default();
            (rule.clone(), state)
        });
        let Known {
            weather,
            prices,
            events,
        } = &inner.known;
        let errors = [&weather.error, &prices.error, &events.error];
        (
            rules.collect(),
            inner.kept.sources.clone(),
            errors.into_iter().flatten().cloned().collect(),
        )
    }

    /// Adds a rule or changes the one with its id. `secret` is for a webhook that has none yet.
    pub async fn put(&self, mut rule: Rule, secret: String) -> Result<Rule, RuleError> {
        rule.validate().map_err(RuleError::Invalid)?;
        let mut inner = self.inner.lock().await;
        let known = inner.kept.rules.iter().position(|r| r.id == rule.id);
        let before = known.map(|index| inner.kept.rules[index].clone());
        if let Trigger::Webhook { secret: own } = &mut rule.trigger {
            // Whoever knows it can act, so nobody chooses it.
            *own = match before.as_ref().map(|before| &before.trigger) {
                Some(Trigger::Webhook { secret: kept }) => kept.clone(),
                _ => secret,
            };
            rule.afterwards.clear();
        }
        let mut kept = inner.kept.clone();
        match known {
            Some(index) => kept.rules[index] = rule.clone(),
            None => kept.rules.push(rule.clone()),
        }
        // A changed trigger is looked at anew. A changed name is no reason to act again.
        let same = before
            .is_some_and(|before| before.trigger == rule.trigger && before.enabled == rule.enabled);
        if !same {
            kept.holding.remove(&rule.id);
        }
        self.store.save(&kept).await.map_err(RuleError::Failed)?;
        inner.kept = kept;
        if !same {
            inner.states.remove(&rule.id);
        }
        inner.open.remove(&rule.id);
        Ok(rule)
    }

    pub async fn remove(&self, id: &str) -> Result<(), RuleError> {
        let mut inner = self.inner.lock().await;
        let mut kept = inner.kept.clone();
        kept.rules.retain(|rule| rule.id != id);
        if kept.rules.len() == inner.kept.rules.len() {
            return Err(RuleError::NotFound);
        }
        kept.holding.remove(id);
        self.store.save(&kept).await.map_err(RuleError::Failed)?;
        inner.kept = kept;
        inner.states.remove(id);
        inner.open.remove(id);
        Ok(())
    }

    pub async fn put_sources(&self, sources: Sources) -> Result<(), RuleError> {
        sources.validate().map_err(RuleError::Invalid)?;
        let mut inner = self.inner.lock().await;
        let kept = Kept {
            sources,
            ..inner.kept.clone()
        };
        self.store.save(&kept).await.map_err(RuleError::Failed)?;
        inner.kept = kept;
        inner.known = Known::default();
        Ok(())
    }

    /// Runs the rule whose webhook has this secret.
    pub async fn call(&self, secret: &str, now: DateTime<Utc>) -> Result<(), RuleError> {
        let mut inner = self.inner.lock().await;
        let called = |rule: &&Rule| match &rule.trigger {
            Trigger::Webhook { secret: own } => rule.enabled && !own.is_empty() && own == secret,
            _ => false,
        };
        let rule = inner.kept.rules.iter().find(called).cloned();
        let rule = rule.ok_or(RuleError::NotFound)?;
        let failed = self.act(&mut inner, &rule, &rule.actions, now).await;
        // The caller learns of it and can call again.
        failed.map_or(Ok(()), |(_, error)| Err(RuleError::Failed(error)))
    }

    /// Runs a rule because a person wants to see what it does.
    pub async fn run(&self, id: &str, now: DateTime<Utc>) -> Result<(), RuleError> {
        let mut inner = self.inner.lock().await;
        let rule = inner.kept.rules.iter().find(|rule| rule.id == id).cloned();
        let rule = rule.ok_or(RuleError::NotFound)?;
        let failed = self.act(&mut inner, &rule, &rule.actions, now).await;
        failed.map_or(Ok(()), |(_, error)| Err(RuleError::Failed(error)))
    }

    /// Looks at every rule and acts on what changed.
    pub async fn check(&self, now: DateTime<Utc>) {
        let mut inner = self.inner.lock().await;
        self.learn(&mut inner, now).await;
        let facts = Facts {
            weather: inner.known.weather.get(WEATHER_AGE, now).copied(),
            prices: inner.known.prices.get(PRICES_AGE, now).cloned(),
            events: inner.known.events.get(EVENTS_AGE, now).cloned(),
        };
        for rule in inner.kept.rules.clone() {
            if !rule.enabled || matches!(rule.trigger, Trigger::Webhook { .. }) {
                continue;
            }
            let holds = rule.trigger.holds(&facts, now);
            inner.states.entry(rule.id.clone()).or_default().holds = holds;
            // What is not known changes nothing.
            let Some(holds) = holds else { continue };
            let before = inner.kept.holding.get(&rule.id).copied();
            let actions = if before == Some(holds) {
                // Only what did not work before.
                inner.open.remove(&rule.id).unwrap_or_default()
            } else {
                inner.open.remove(&rule.id);
                inner.kept.holding.insert(rule.id.clone(), holds);
                if let Err(error) = self.store.save(&inner.kept).await {
                    log::error!(
                        "The rules could not keep that '{}' acts: {error}",
                        rule.name
                    );
                }
                match (holds, before) {
                    (true, _) => rule.actions.clone(),
                    (false, Some(true)) => rule.afterwards.clone(),
                    // It was not so before the rule was made either.
                    (false, _) => Vec::new(),
                }
            };
            if actions.is_empty() {
                continue;
            }
            if let Some((failed, _)) = self.act(&mut inner, &rule, &actions, now).await {
                inner.open.insert(rule.id.clone(), failed);
            }
        }
    }

    /// Carries out the actions; returns those that did not work, and why.
    async fn act(
        &self,
        inner: &mut Inner,
        rule: &Rule,
        actions: &[Action],
        now: DateTime<Utc>,
    ) -> Option<(Vec<Action>, String)> {
        log::info!("The rule '{}' acts.", rule.name);
        let mut failed = Vec::new();
        let mut errors = Vec::new();
        for action in actions {
            if let Err(error) = self.hands.act(&rule.name, action).await {
                log::warn!("The rule '{}' could not act: {error}", rule.name);
                failed.push(action.clone());
                errors.push(error);
            }
        }
        let error = (!errors.is_empty()).then(|| errors.join(" "));
        let state = inner.states.entry(rule.id.clone()).or_default();
        state.acted_at = Some(now);
        state.error.clone_from(&error);
        error.map(|error| (failed, error))
    }

    /// Asks the sources that a rule needs, if what is known of them is too old.
    async fn learn(&self, inner: &mut Inner, now: DateTime<Utc>) {
        let needs = |wanted: fn(&Trigger) -> bool| {
            let mut rules = inner.kept.rules.iter();
            rules.any(|rule| rule.enabled && wanted(&rule.trigger))
        };
        let weather = needs(|trigger| matches!(trigger, Trigger::Weather { .. }));
        let prices = needs(|trigger| {
            matches!(
                trigger,
                Trigger::PriceBelow { .. } | Trigger::CheapestHours { .. }
            )
        });
        let calendar = needs(|trigger| matches!(trigger, Trigger::Calendar { .. }));
        let Sources {
            calendar: address,
            price_zone,
        } = &inner.kept.sources;
        if weather && inner.known.weather.is_due(WEATHER_AGE, now) {
            inner.known.weather.take(self.outside.weather().await, now);
        }
        if prices && inner.known.prices.is_due(PRICES_AGE, now) {
            let answer = self.outside.prices(price_zone).await;
            inner.known.prices.take(answer, now);
        }
        if calendar && !address.is_empty() && inner.known.events.is_due(EVENTS_AGE, now) {
            let to = now + EVENTS_AGE * TOO_OLD;
            let answer = self.outside.events(address, now, to).await;
            inner.known.events.take(answer, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as SyncMutex;

    use super::*;
    use crate::domain::WeatherValue;

    #[derive(Default)]
    struct Fake {
        temperature: SyncMutex<Option<f64>>,
        asked: SyncMutex<usize>,
        acted: SyncMutex<Vec<Action>>,
        broken: SyncMutex<bool>,
        kept: SyncMutex<Kept>,
    }

    #[async_trait]
    impl Outside for Fake {
        async fn weather(&self) -> Result<Weather, String> {
            *self.asked.lock().unwrap() += 1;
            let temperature = *self.temperature.lock().unwrap();
            Ok(Weather {
                temperature: temperature.ok_or("no answer")?,
                gusts: 0.0,
                rain: 0.0,
            })
        }
        async fn prices(&self, _: &str) -> Result<Vec<Price>, String> {
            panic!("no rule needs prices")
        }
        async fn events(
            &self,
            _: &str,
            _: DateTime<Utc>,
            _: DateTime<Utc>,
        ) -> Result<Vec<CalendarEvent>, String> {
            panic!("no rule needs a calendar")
        }
    }

    #[async_trait]
    impl Hands for Fake {
        async fn act(&self, _: &str, action: &Action) -> Result<(), String> {
            if *self.broken.lock().unwrap() {
                return Err("The controller does not answer.".into());
            }
            self.acted.lock().unwrap().push(action.clone());
            Ok(())
        }
    }

    #[async_trait]
    impl RulesStore for Fake {
        async fn load(&self) -> Result<Kept, String> {
            Ok(self.kept.lock().unwrap().clone())
        }
        async fn save(&self, kept: &Kept) -> Result<(), String> {
            *self.kept.lock().unwrap() = kept.clone();
            Ok(())
        }
    }

    fn switch(on: bool) -> Action {
        Action::Switch {
            device: "plug".into(),
            on,
        }
    }

    fn frost() -> Rule {
        Rule {
            id: "frost".into(),
            name: "Frost".into(),
            enabled: true,
            trigger: Trigger::Weather {
                value: WeatherValue::Temperature,
                above: false,
                limit: 0.0,
            },
            actions: vec![switch(true)],
            afterwards: vec![switch(false)],
        }
    }

    async fn service(fake: &Arc<Fake>) -> RulesService {
        RulesService::new(fake.clone(), fake.clone(), fake.clone())
            .await
            .unwrap()
    }

    fn at(minute: i64) -> DateTime<Utc> {
        DateTime::UNIX_EPOCH + Duration::minutes(minute)
    }

    fn acted(fake: &Fake) -> Vec<Action> {
        std::mem::take(&mut fake.acted.lock().unwrap())
    }

    #[tokio::test]
    async fn a_rule_acts_when_it_begins_and_when_it_is_over_and_not_in_between() {
        let fake = Arc::new(Fake::default());
        *fake.temperature.lock().unwrap() = Some(3.0);
        let rules = service(&fake).await;
        rules.put(frost(), String::new()).await.unwrap();
        rules.check(at(0)).await;
        assert_eq!(acted(&fake), []);

        *fake.temperature.lock().unwrap() = Some(-1.0);
        rules.check(at(5)).await;
        assert_eq!(
            acted(&fake),
            [],
            "the weather is not asked for every minute"
        );
        rules.check(at(15)).await;
        assert_eq!(acted(&fake), [switch(true)]);
        rules.check(at(30)).await;
        assert_eq!(acted(&fake), []);

        // A restart in between does not act again.
        let rules = service(&fake).await;
        rules.check(at(45)).await;
        assert_eq!(acted(&fake), []);
        *fake.temperature.lock().unwrap() = Some(2.0);
        rules.check(at(60)).await;
        assert_eq!(acted(&fake), [switch(false)]);
    }

    #[tokio::test]
    async fn while_a_source_is_silent_nothing_changes() {
        let fake = Arc::new(Fake::default());
        *fake.temperature.lock().unwrap() = Some(-1.0);
        let rules = service(&fake).await;
        rules.put(frost(), String::new()).await.unwrap();
        rules.check(at(0)).await;
        acted(&fake);
        *fake.temperature.lock().unwrap() = None;
        for minute in 1..=200 {
            rules.check(at(minute)).await;
        }
        assert_eq!(acted(&fake), []);
        assert!(*fake.asked.lock().unwrap() < 45, "a break after a failure");
        let (states, _, errors) = rules.current().await;
        assert_eq!(states[0].1.holds, None);
        assert_eq!(errors, ["no answer"]);
    }

    #[tokio::test]
    async fn what_did_not_work_is_tried_again() {
        let fake = Arc::new(Fake::default());
        *fake.temperature.lock().unwrap() = Some(-1.0);
        *fake.broken.lock().unwrap() = true;
        let rules = service(&fake).await;
        rules.put(frost(), String::new()).await.unwrap();
        rules.check(at(0)).await;
        assert!(rules.current().await.0[0].1.error.is_some());
        *fake.broken.lock().unwrap() = false;
        rules.check(at(1)).await;
        rules.check(at(2)).await;
        assert_eq!(acted(&fake), [switch(true)]);
        assert_eq!(rules.current().await.0[0].1.error, None);
    }

    #[tokio::test]
    async fn only_the_right_secret_runs_a_webhook_and_a_change_keeps_it() {
        let fake = Arc::new(Fake::default());
        let rules = service(&fake).await;
        let hook = |secret: &str| Rule {
            id: "hook".into(),
            trigger: Trigger::Webhook {
                secret: secret.into(),
            },
            ..frost()
        };
        let made = rules.put(hook("chosen"), "random".into()).await.unwrap();
        assert_eq!(made.afterwards, []);
        let again = rules.put(hook(""), "other".into()).await.unwrap();
        assert_eq!(again.trigger, made.trigger);

        for wrong in ["", "chosen", "other"] {
            assert_eq!(rules.call(wrong, at(0)).await, Err(RuleError::NotFound));
        }
        rules.call("random", at(0)).await.unwrap();
        assert_eq!(acted(&fake), [switch(true)]);

        let off = Rule {
            enabled: false,
            ..hook("")
        };
        rules.put(off, String::new()).await.unwrap();
        assert_eq!(rules.call("random", at(0)).await, Err(RuleError::NotFound));
    }

    #[tokio::test]
    async fn a_removed_rule_is_gone() {
        let fake = Arc::new(Fake::default());
        let rules = service(&fake).await;
        rules.put(frost(), String::new()).await.unwrap();
        rules.remove("frost").await.unwrap();
        assert_eq!(rules.remove("frost").await, Err(RuleError::NotFound));
        assert_eq!(*fake.kept.lock().unwrap(), Kept::default());
    }
}
