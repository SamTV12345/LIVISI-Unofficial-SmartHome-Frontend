//! The rules wired to the home, the messages and the outside.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use livisi_exposure::application::HomeAccess;
use livisi_exposure::domain::{Command, DeviceId};
use livisi_home::application::HomeService;
use livisi_home::domain::sun::parse_geo_location;
use livisi_notifications::application::NotificationService;
use livisi_outside::Internet;
use livisi_rules::{Action, CalendarEvent, Hands, Outside, Price, RulesService, Weather};

const CHECK: Duration = Duration::from_secs(60);

pub struct AroundTheHome {
    pub internet: Internet,
    pub home: HomeService,
}

#[async_trait]
impl Outside for AroundTheHome {
    async fn weather(&self) -> Result<Weather, String> {
        let setup = self
            .home
            .home_setup()
            .await
            .map_err(|error| error.to_string())?;
        let (latitude, longitude) = parse_geo_location(&setup.config.geo_location)
            .ok_or("Without the place of the home there is no weather for it.")?;
        self.internet.weather(latitude, longitude).await
    }

    async fn prices(&self, zone: &str) -> Result<Vec<Price>, String> {
        self.internet.prices(zone).await
    }

    async fn events(
        &self,
        calendar: &str,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<Vec<CalendarEvent>, String> {
        self.internet.events(calendar, from, to).await
    }
}

pub struct AtHome {
    pub access: Arc<dyn HomeAccess>,
    pub home: HomeService,
    pub notifications: Arc<NotificationService>,
}

impl AtHome {
    async fn command(&self, device: &str, command: Command) -> Result<(), String> {
        let device = DeviceId::from(device);
        let known = self.access.devices().await.map_err(|error| error.0)?;
        let found = known.iter().find(|known| known.id == device);
        let found = found.ok_or("A device of the rule does not exist any more.")?;
        // A light is switched as well, only by another command.
        let command = match command {
            Command::SetSwitch(on) if !found.can(command.needs()) => Command::SetLight(on),
            command => command,
        };
        if !found.can(command.needs()) {
            return Err(format!("{} cannot do that.", found.friendly_name()));
        }
        self.access
            .send(&device, command)
            .await
            .map_err(|error| error.0)
    }
}

#[async_trait]
impl Hands for AtHome {
    async fn act(&self, rule: &str, action: &Action) -> Result<(), String> {
        match action {
            Action::Switch { device, on } => self.command(device, Command::SetSwitch(*on)).await,
            Action::Temperature { device, celsius } => {
                let command = Command::set_target(*celsius)
                    .map_err(|_| "The temperature is out of range.".to_owned())?;
                self.command(device, command).await
            }
            Action::Scenario { id } => self
                .home
                .trigger_interaction(id.clone())
                .await
                .map(|_| ())
                .map_err(|error| error.to_string()),
            Action::Message { text, push, sms } => {
                self.notifications.tell(rule, text, *push, *sms).await;
                Ok(())
            }
        }
    }
}

pub fn spawn(rules: Arc<RulesService>) {
    tokio::spawn(async move {
        let mut check = tokio::time::interval(CHECK);
        check.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            check.tick().await;
            rules.check(Utc::now()).await;
        }
    });
}
