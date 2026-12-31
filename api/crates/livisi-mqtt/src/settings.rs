use livisi_exposure::application::ProtocolStore;
use serde::{Deserialize, Serialize};

const KEY: &str = "settings";

/// How to reach the broker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    /// Empty for a broker without a login.
    pub username: String,
    pub password: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 1883,
            tls: false,
            username: String::new(),
            password: String::new(),
        }
    }
}

impl Settings {
    /// Takes over what a person entered. A password is never shown, so without a new one the old
    /// one stays, but only for the broker it was entered for.
    pub fn changed_to(&self, entered: Settings, password: Option<String>) -> Self {
        let kept = || {
            if entered.host == self.host {
                self.password.clone()
            } else {
                String::new()
            }
        };
        Self {
            password: password.unwrap_or_else(kept),
            ..entered
        }
    }

    pub async fn load(store: &dyn ProtocolStore) -> Result<Self, String> {
        let kept = store
            .load(&crate::protocol(), KEY)
            .await
            .map_err(|error| error.0)?;
        Ok(kept
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default())
    }

    pub async fn save(&self, store: &dyn ProtocolStore) -> Result<(), String> {
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        store
            .store(&crate::protocol(), KEY, &bytes)
            .await
            .map_err(|error| error.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_password_never_goes_to_another_broker() {
        let known = Settings {
            host: "home".into(),
            password: "secret".into(),
            ..Settings::default()
        };
        let at = |host: &str| Settings {
            host: host.into(),
            port: 8883,
            ..Settings::default()
        };
        assert_eq!(known.changed_to(at("home"), None).password, "secret");
        assert_eq!(known.changed_to(at("home"), None).port, 8883);
        assert_eq!(known.changed_to(at("other"), None).password, "");
        let new = known.changed_to(at("other"), Some("new".into()));
        assert_eq!(new.password, "new");
    }
}
