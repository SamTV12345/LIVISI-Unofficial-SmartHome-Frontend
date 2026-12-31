use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::domain::{Change, Delivery, Message, Notifications, PushDevice, SmsAccount};

/// Why a message did not get out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError {
    /// It may well work later.
    Retryable(String),
    /// It would fail the same way again.
    Permanent(String),
    /// The receiver does not exist any more.
    Gone,
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Retryable(message) | Self::Permanent(message) => f.write_str(message),
            Self::Gone => f.write_str("The device does not take messages any more."),
        }
    }
}

/// Keeps everything across restarts.
#[async_trait]
pub trait NotificationStore: Send + Sync {
    async fn load(&self) -> Result<Notifications, String>;
    async fn save(&self, notifications: &Notifications) -> Result<(), String>;
}

/// Writes to browsers and installed apps.
#[async_trait]
pub trait PushSender: Send + Sync {
    /// A new private key, in the form that `public_key` and `send` read.
    fn new_key(&self) -> Result<String, String>;
    /// What a browser needs in order to subscribe.
    fn public_key(&self, key: &str) -> Result<String, String>;
    async fn send(
        &self,
        key: &str,
        device: &PushDevice,
        title: &str,
        text: &str,
    ) -> Result<(), SendError>;
}

#[async_trait]
pub trait SmsSender: Send + Sync {
    async fn send(&self, account: &SmsAccount, to: &str, text: &str) -> Result<(), SendError>;
}

/// Takes deliveries and hands each back to [`NotificationService::deliver`], again if it failed.
#[async_trait]
pub trait Outbox: Send + Sync {
    async fn put(&self, delivery: Delivery) -> Result<(), String>;
}

/// What went wrong for the user.
#[derive(Debug, PartialEq, Eq)]
pub enum NotificationError {
    Invalid(String),
    NotFound,
    /// Neither the user's nor the gateway's fault.
    Failed(String),
}

impl From<&'static str> for NotificationError {
    fn from(problem: &'static str) -> Self {
        Self::Invalid(problem.to_owned())
    }
}

type Answer<T = ()> = Result<T, NotificationError>;

/// The use cases.
pub struct NotificationService {
    store: Arc<dyn NotificationStore>,
    push: Arc<dyn PushSender>,
    sms: Arc<dyn SmsSender>,
    outbox: Arc<dyn Outbox>,
    kept: RwLock<Notifications>,
    /// One change at a time, or one would undo the other.
    changing: futures::lock::Mutex<()>,
    last_sent: Mutex<HashMap<String, DateTime<Utc>>>,
}

impl NotificationService {
    pub async fn new(
        store: Arc<dyn NotificationStore>,
        push: Arc<dyn PushSender>,
        sms: Arc<dyn SmsSender>,
        outbox: Arc<dyn Outbox>,
    ) -> Result<Self, String> {
        let mut kept = store.load().await?;
        if kept.push_key.is_empty() {
            kept.push_key = push.new_key()?;
            store.save(&kept).await?;
        }
        Ok(Self {
            store,
            push,
            sms,
            outbox,
            kept: RwLock::new(kept),
            changing: futures::lock::Mutex::new(()),
            last_sent: Mutex::default(),
        })
    }

    pub fn current(&self) -> Notifications {
        self.kept
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn push_public_key(&self) -> Result<String, String> {
        self.push.public_key(&self.current().push_key)
    }

    async fn change(&self, change: impl FnOnce(&mut Notifications) -> Answer + Send) -> Answer {
        let _alone = self.changing.lock().await;
        let mut next = self.current();
        change(&mut next)?;
        self.store
            .save(&next)
            .await
            .map_err(NotificationError::Failed)?;
        *self.kept.write().unwrap_or_else(PoisonError::into_inner) = next;
        Ok(())
    }

    pub async fn put_message(&self, message: Message) -> Answer {
        self.change(|kept| Ok(kept.put(message)?)).await
    }

    pub async fn remove_message(&self, id: &str) -> Answer {
        self.change(|kept| {
            let before = kept.messages.len();
            kept.messages.retain(|message| message.id != id);
            if kept.messages.len() == before {
                Err(NotificationError::NotFound)
            } else {
                Ok(())
            }
        })
        .await
    }

    /// `api_key` is `None` to keep the stored one, which is never handed out.
    pub async fn put_sms(
        &self,
        api_key: Option<String>,
        sender: String,
        recipients: Vec<String>,
    ) -> Answer {
        self.change(|kept| {
            let account = SmsAccount {
                api_key: api_key.unwrap_or_else(|| kept.sms.api_key.clone()),
                sender,
                recipients,
            };
            account.validate()?;
            kept.sms = account;
            Ok(())
        })
        .await
    }

    pub async fn register(&self, device: PushDevice) -> Answer {
        self.change(|kept| Ok(kept.register(device)?)).await
    }

    pub async fn forget(&self, device: &str) -> Answer {
        self.change(|kept| {
            let before = kept.devices.len();
            kept.devices.retain(|known| known.id() != device);
            if kept.devices.len() == before {
                Err(NotificationError::NotFound)
            } else {
                Ok(())
            }
        })
        .await
    }

    /// Sends right away, so that the user learns what is wrong.
    pub async fn test(&self, title: &str, text: &str, push: bool, sms: bool) -> Answer {
        let deliveries = self.current().deliveries(title, text, push, sms);
        if deliveries.is_empty() {
            return Err("There is nobody to send it to.".into());
        }
        let mut failed = None;
        for delivery in deliveries {
            if let Err(error) = self.deliver(&delivery).await {
                failed = Some(NotificationError::Failed(error.to_string()));
            }
        }
        failed.map_or(Ok(()), Err)
    }

    /// Queues a message of the gateway itself.
    pub async fn tell(&self, title: &str, text: &str, push: bool, sms: bool) {
        for delivery in self.current().deliveries(title, text, push, sms) {
            if let Err(error) = self.outbox.put(delivery).await {
                log::error!("Could not queue the message '{title}': {error}");
            }
        }
    }

    /// Whether any message hangs on the capability.
    pub fn watches(&self, capability: &str) -> bool {
        let kept = self.kept.read().unwrap_or_else(PoisonError::into_inner);
        kept.messages
            .iter()
            .any(|message| message.enabled && message.trigger.capability == capability)
    }

    /// Queues what the change is worth telling.
    pub async fn observe(&self, change: &Change, now: DateTime<Utc>) {
        let kept = self.current();
        for message in &kept.messages {
            {
                let mut last_sent = self
                    .last_sent
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if !message.is_due(change, last_sent.get(&message.id).copied(), now) {
                    continue;
                }
                last_sent.insert(message.id.clone(), now);
            }
            for delivery in kept.deliveries(&message.name, &message.text, message.push, message.sms)
            {
                if let Err(error) = self.outbox.put(delivery).await {
                    log::error!("Could not queue the message '{}': {error}", message.name);
                }
            }
        }
    }

    /// Sends one delivery of the outbox. A device that is gone is forgotten.
    pub async fn deliver(&self, delivery: &Delivery) -> Result<(), SendError> {
        let kept = self.current();
        match delivery {
            Delivery::Sms { to, text } => self.sms.send(&kept.sms, to, text).await,
            Delivery::Push {
                device: id,
                title,
                text,
            } => {
                let Some(device) = kept.devices.iter().find(|device| device.id() == *id) else {
                    // Signed off since.
                    return Ok(());
                };
                let sent = self.push.send(&kept.push_key, device, title, text).await;
                if sent == Err(SendError::Gone) {
                    log::info!(
                        "'{}' takes no push messages any more and is removed.",
                        device.name
                    );
                    let _ = self.forget(id).await;
                }
                sent
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::domain::{Test, Trigger};

    #[derive(Default)]
    struct Fake {
        saved: Mutex<Notifications>,
        queued: Mutex<Vec<Delivery>>,
        gone: bool,
    }

    #[async_trait]
    impl NotificationStore for Fake {
        async fn load(&self) -> Result<Notifications, String> {
            Ok(self.saved.lock().unwrap().clone())
        }
        async fn save(&self, notifications: &Notifications) -> Result<(), String> {
            *self.saved.lock().unwrap() = notifications.clone();
            Ok(())
        }
    }

    #[async_trait]
    impl PushSender for Fake {
        fn new_key(&self) -> Result<String, String> {
            Ok("key".into())
        }
        fn public_key(&self, key: &str) -> Result<String, String> {
            Ok(format!("public {key}"))
        }
        async fn send(&self, _: &str, _: &PushDevice, _: &str, _: &str) -> Result<(), SendError> {
            if self.gone {
                Err(SendError::Gone)
            } else {
                Ok(())
            }
        }
    }

    #[async_trait]
    impl SmsSender for Fake {
        async fn send(&self, _: &SmsAccount, _: &str, _: &str) -> Result<(), SendError> {
            Ok(())
        }
    }

    #[async_trait]
    impl Outbox for Fake {
        async fn put(&self, delivery: Delivery) -> Result<(), String> {
            self.queued.lock().unwrap().push(delivery);
            Ok(())
        }
    }

    async fn service(fake: Fake) -> (NotificationService, Arc<Fake>) {
        let fake = Arc::new(fake);
        let service =
            NotificationService::new(fake.clone(), fake.clone(), fake.clone(), fake.clone());
        (service.await.unwrap(), fake)
    }

    fn device() -> PushDevice {
        PushDevice {
            name: "Phone".into(),
            endpoint: "https://push.example/1".into(),
            p256dh: "k".into(),
            auth: "a".into(),
            added_at: Utc::now(),
        }
    }

    fn message() -> Message {
        Message {
            id: "m".into(),
            name: "Tür".into(),
            text: "Die Tür ist offen".into(),
            enabled: true,
            trigger: Trigger {
                capability: "c".into(),
                event: None,
                property: "isOpen".into(),
                test: Test::Equal { value: json!(true) },
            },
            scenario: None,
            push: true,
            sms: true,
            pause_seconds: 300,
        }
    }

    fn opened() -> Change {
        Change {
            capability: "c".into(),
            event: "StateChanged".into(),
            before: json!({"isOpen": false}),
            after: json!({"isOpen": true}),
        }
    }

    #[tokio::test]
    async fn a_change_queues_one_delivery_per_receiver_and_then_pauses() {
        let (service, fake) = service(Fake::default()).await;
        service.put_message(message()).await.unwrap();
        service.register(device()).await.unwrap();
        let phones = vec!["+49151234567".to_owned(), "+49157654321".to_owned()];
        service
            .put_sms(Some("k".into()), String::new(), phones)
            .await
            .unwrap();

        assert!(service.watches("c") && !service.watches("d"));
        let now = Utc::now();
        service.observe(&opened(), now).await;
        service.observe(&opened(), now).await;

        let queued = fake.queued.lock().unwrap();
        assert_eq!(queued.len(), 3);
        assert!(queued.contains(&Delivery::Sms {
            to: "+49151234567".into(),
            text: "Tür: Die Tür ist offen".into()
        }));
    }

    #[tokio::test]
    async fn the_key_for_push_is_made_once() {
        let (service, fake) = service(Fake::default()).await;
        assert_eq!(service.push_public_key().unwrap(), "public key");
        assert_eq!(fake.saved.lock().unwrap().push_key, "key");
    }

    #[tokio::test]
    async fn a_device_that_is_gone_is_forgotten() {
        let (service, _) = service(Fake {
            gone: true,
            ..Fake::default()
        })
        .await;
        service.register(device()).await.unwrap();
        let sent = service.test("a", "b", true, false).await;
        assert!(matches!(sent, Err(NotificationError::Failed(_))));
        assert!(service.current().devices.is_empty());
        assert!(matches!(
            service.test("a", "b", true, false).await,
            Err(NotificationError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn the_sms_key_stays_unless_a_new_one_comes() {
        let (service, _) = service(Fake::default()).await;
        service
            .put_sms(Some("secret".into()), String::new(), vec![])
            .await
            .unwrap();
        service
            .put_sms(None, "Livisi".into(), vec![])
            .await
            .unwrap();
        assert_eq!(service.current().sms.api_key, "secret");
        assert!(
            service
                .put_sms(None, String::new(), vec!["0151".into()])
                .await
                .is_err()
        );
        assert_eq!(service.current().sms.sender, "Livisi");
    }

    #[tokio::test]
    async fn messages_are_replaced_and_removed_by_id() {
        let (service, _) = service(Fake::default()).await;
        service.put_message(message()).await.unwrap();
        service
            .put_message(Message {
                enabled: false,
                ..message()
            })
            .await
            .unwrap();
        assert_eq!(service.current().messages.len(), 1);
        assert!(!service.watches("c"));
        assert!(
            service
                .put_message(Message {
                    text: " ".into(),
                    ..message()
                })
                .await
                .is_err()
        );
        service.remove_message("m").await.unwrap();
        assert_eq!(
            service.remove_message("m").await,
            Err(NotificationError::NotFound)
        );
    }
}
