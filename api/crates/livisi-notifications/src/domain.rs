use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

const MAX_NAME: usize = 64;
const MAX_TEXT: usize = 300;
/// The controller's numbers went through an `f32` on the way here.
const SAME: f64 = 0.001;

/// What is asked of a value, in the words of the scenarios.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "operator")]
pub enum Test {
    Changed,
    Equal { value: Value },
    Greater { value: f64 },
    Less { value: f64 },
    Between { min: f64, max: f64 },
}

impl Test {
    fn holds(&self, actual: &Value) -> bool {
        let number = actual.as_f64();
        match self {
            Self::Changed => true,
            Self::Equal { value } => same(value, actual),
            Self::Greater { value } => number.is_some_and(|n| n > *value),
            Self::Less { value } => number.is_some_and(|n| n < *value),
            Self::Between { min, max } => number.is_some_and(|n| n >= *min && n <= *max),
        }
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() < SAME,
        _ => a == b,
    }
}

/// What sets a message off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trigger {
    pub capability: String,
    /// Something that happens and leaves no state behind, `MotionDetected` for example.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    pub property: String,
    #[serde(flatten)]
    pub test: Test,
}

/// Something the controller reported about a capability.
#[derive(Debug, Clone)]
pub struct Change {
    pub capability: String,
    /// `StateChanged` for a state.
    pub event: String,
    /// Reads a property as it was before; `None` if nobody knows.
    pub before: Value,
    /// The properties that came with the event.
    pub after: Value,
}

impl Trigger {
    /// Whether the change is the one the user waits for. A state only counts at the moment it gets
    /// there: a room that is too warm is reported once and not with every tenth of a degree.
    fn is_set_off_by(&self, change: &Change) -> bool {
        if self.capability != change.capability {
            return false;
        }
        let after = change.after.get(&self.property);
        if let Some(event) = &self.event {
            return *event == change.event
                && (self.test == Test::Changed
                    || after.is_some_and(|value| self.test.holds(value)));
        }
        let Some(after) = after else {
            return false;
        };
        let before = change.before.get(&self.property);
        match self.test {
            Test::Changed => before.is_none_or(|before| !same(before, after)),
            _ => self.test.holds(after) && !before.is_some_and(|before| self.test.holds(before)),
        }
    }
}

/// A message and what it takes for it to be sent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    /// The headline.
    pub name: String,
    pub text: String,
    pub enabled: bool,
    pub trigger: Trigger,
    /// The scenario that sends the message, if it belongs to one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    pub push: bool,
    pub sms: bool,
    /// How long the message stays quiet after it was sent.
    pub pause_seconds: u32,
}

impl Message {
    pub fn is_due(
        &self,
        change: &Change,
        last_sent: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> bool {
        let pause = chrono::Duration::seconds(self.pause_seconds.into());
        self.enabled
            && self.trigger.is_set_off_by(change)
            && last_sent.is_none_or(|last| now - last >= pause)
    }

    fn validate(&self) -> Result<(), &'static str> {
        let filled =
            |text: &str, max: usize| !text.trim().is_empty() && text.chars().count() <= max;
        if !filled(&self.id, MAX_NAME) || !filled(&self.name, MAX_NAME) {
            return Err("A message needs a name of at most 64 characters.");
        }
        if !filled(&self.text, MAX_TEXT) {
            return Err("A message needs a text of at most 300 characters.");
        }
        if self.trigger.capability.is_empty() || self.trigger.property.is_empty() {
            return Err("A message needs a trigger.");
        }
        if !self.push && !self.sms {
            return Err("A message needs a way to be sent.");
        }
        Ok(())
    }
}

/// A browser or an installed app that gets push messages, as the browser describes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PushDevice {
    pub name: String,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    pub added_at: DateTime<Utc>,
}

impl PushDevice {
    /// Names the device without giving its address away: whoever has that can write to it.
    pub fn id(&self) -> String {
        Sha256::digest(&self.endpoint)
            .iter()
            .take(16)
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

/// How SMS are sent: with the user's account at seven.io.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SmsAccount {
    pub api_key: String,
    /// What is shown as sender; the provider picks one if it is empty.
    pub sender: String,
    pub recipients: Vec<String>,
}

impl SmsAccount {
    pub fn is_usable(&self) -> bool {
        !self.api_key.is_empty() && !self.recipients.is_empty()
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        let digits = |text: &str| text.chars().all(|c| c.is_ascii_digit());
        let is_number = |number: &String| {
            let number = number.strip_prefix('+').unwrap_or_default();
            digits(number) && (7..=15).contains(&number.len())
        };
        if !self.recipients.iter().all(is_number) {
            return Err("Phone numbers start with + and the country code, like +49151234567.");
        }
        let named =
            self.sender.len() <= 11 && self.sender.chars().all(|c| c.is_ascii_alphanumeric());
        let numbered = self.sender.len() <= 16 && digits(self.sender.trim_start_matches('+'));
        if !named && !numbered {
            return Err("The sender is at most 11 letters and digits, or a phone number.");
        }
        Ok(())
    }
}

/// Everything that is kept.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Notifications {
    pub messages: Vec<Message>,
    pub devices: Vec<PushDevice>,
    pub sms: SmsAccount,
    /// Proves to the push services that messages come from this gateway.
    pub push_key: String,
}

impl Notifications {
    /// Adds the message, or replaces the one with its id.
    pub fn put(&mut self, message: Message) -> Result<(), &'static str> {
        message.validate()?;
        match self
            .messages
            .iter_mut()
            .find(|known| known.id == message.id)
        {
            Some(known) => *known = message,
            None => self.messages.push(message),
        }
        Ok(())
    }

    /// Adds the device, or replaces the one with its address.
    pub fn register(&mut self, device: PushDevice) -> Result<(), &'static str> {
        if !is_push_address(&device.endpoint) || device.p256dh.is_empty() || device.auth.is_empty()
        {
            return Err("This is no push subscription.");
        }
        self.devices
            .retain(|known| known.endpoint != device.endpoint);
        self.devices.push(device);
        Ok(())
    }

    /// Who gets the message.
    pub fn deliveries(&self, title: &str, text: &str, push: bool, sms: bool) -> Vec<Delivery> {
        let devices = self
            .devices
            .iter()
            .filter(|_| push)
            .map(|device| Delivery::Push {
                device: device.id(),
                title: title.to_owned(),
                text: text.to_owned(),
            });
        let phones = self
            .sms
            .recipients
            .iter()
            .filter(|_| sms && self.sms.is_usable());
        let phones = phones.map(|to| Delivery::Sms {
            to: to.clone(),
            text: format!("{title}: {text}"),
        });
        devices.chain(phones).collect()
    }
}

/// Push services are only reached encrypted. The own machine is the exception that browsers make too.
fn is_push_address(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://127.0.0.1:")
}

/// One message to one receiver, so that a retry for one does not reach the others again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "channel", rename_all = "snake_case")]
pub enum Delivery {
    Push {
        device: String,
        title: String,
        text: String,
    },
    Sms {
        to: String,
        text: String,
    },
}

impl Delivery {
    pub fn receiver(&self) -> &str {
        match self {
            Self::Push { device, .. } => device,
            Self::Sms { to, .. } => to,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn trigger(test: Test) -> Trigger {
        Trigger {
            capability: "c".into(),
            event: None,
            property: "p".into(),
            test,
        }
    }

    fn change(before: Value, after: Value) -> Change {
        Change {
            capability: "c".into(),
            event: "StateChanged".into(),
            before: json!({"p": before}),
            after: json!({"p": after}),
        }
    }

    fn message(test: Test) -> Message {
        Message {
            id: "m".into(),
            name: "Heizung".into(),
            text: "Zu warm".into(),
            enabled: true,
            trigger: trigger(test),
            scenario: None,
            push: true,
            sms: false,
            pause_seconds: 60,
        }
    }

    #[test]
    fn a_state_counts_when_it_gets_there_and_not_while_it_stays() {
        let warm = trigger(Test::Greater { value: 25.0 });
        assert!(warm.is_set_off_by(&change(json!(24.9), json!(25.1))));
        assert!(!warm.is_set_off_by(&change(json!(25.1), json!(25.4))));
        assert!(!warm.is_set_off_by(&change(json!(25.1), json!(24.0))));
        let on = trigger(Test::Equal { value: json!(true) });
        assert!(on.is_set_off_by(&change(json!(false), json!(true))));
        assert!(!on.is_set_off_by(&change(json!(true), json!(true))));
        let between = trigger(Test::Between { min: 1.0, max: 2.0 });
        assert!(between.is_set_off_by(&change(json!(3), json!(2))));
    }

    #[test]
    fn rounding_on_the_way_is_no_change() {
        let changed = trigger(Test::Changed);
        assert!(!changed.is_set_off_by(&change(json!(f64::from(20.1_f32)), json!(20.1))));
        assert!(changed.is_set_off_by(&change(json!(20.1), json!(20.2))));
    }

    #[test]
    fn an_unknown_past_does_not_swallow_a_message() {
        let mut unknown = change(json!(null), json!(true));
        unknown.before = json!(null);
        assert!(trigger(Test::Equal { value: json!(true) }).is_set_off_by(&unknown));
    }

    #[test]
    fn a_movement_counts_every_time_and_can_be_limited_to_the_dark() {
        let mut movement = change(json!(10), json!(10));
        movement.event = "MotionDetected".into();
        let mut trigger = trigger(Test::Changed);
        assert!(
            !trigger.is_set_off_by(&movement),
            "the brightness did not change"
        );
        trigger.event = Some("MotionDetected".into());
        assert!(trigger.is_set_off_by(&movement));
        trigger.test = Test::Less { value: 5.0 };
        assert!(!trigger.is_set_off_by(&movement));
    }

    #[test]
    fn a_message_is_quiet_during_its_pause_and_while_it_is_off() {
        let change = change(json!(20), json!(30));
        let mut message = message(Test::Greater { value: 25.0 });
        let at = DateTime::from_timestamp(1000, 0).unwrap();
        let later = |seconds| at + chrono::Duration::seconds(seconds);
        assert!(message.is_due(&change, None, at));
        assert!(!message.is_due(&change, Some(at), later(59)));
        assert!(message.is_due(&change, Some(at), later(60)));
        message.enabled = false;
        assert!(!message.is_due(&change, None, at));
    }

    #[test]
    fn only_real_numbers_and_senders_are_taken() {
        let account = |to: &str, sender: &str| SmsAccount {
            api_key: "k".into(),
            sender: sender.into(),
            recipients: vec![to.into()],
        };
        assert!(account("+49151234567", "Livisi").validate().is_ok());
        assert!(account("+49151234567", "").validate().is_ok());
        for (to, sender) in [
            ("0151234567", ""),
            ("+49 151", ""),
            ("+", ""),
            ("+49151234567", "Mein Zuhause"),
        ] {
            assert!(account(to, sender).validate().is_err(), "{to} {sender}");
        }
    }

    #[test]
    fn a_device_is_known_once_and_only_by_a_safe_address() {
        let device = |endpoint: &str| PushDevice {
            name: "Phone".into(),
            endpoint: endpoint.into(),
            p256dh: "k".into(),
            auth: "a".into(),
            added_at: DateTime::UNIX_EPOCH,
        };
        let mut kept = Notifications::default();
        kept.register(device("https://push.example/1")).unwrap();
        kept.register(device("https://push.example/1")).unwrap();
        assert_eq!(kept.devices.len(), 1);
        assert!(kept.register(device("http://10.0.0.1/")).is_err());
        assert!(kept.register(device("file:///etc/passwd")).is_err());
        assert_eq!(
            kept.deliveries("a", "b", true, true).len(),
            1,
            "no SMS without an account"
        );
    }

    #[test]
    fn triggers_are_written_like_the_scenarios_write_their_tests() {
        let written =
            json!({"capability": "c", "property": "isOpen", "operator": "Equal", "value": true});
        let trigger: Trigger = serde_json::from_value(written.clone()).unwrap();
        assert_eq!(serde_json::to_value(trigger).unwrap(), written);
    }
}
