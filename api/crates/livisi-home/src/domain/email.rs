use crate::domain::home_setup::null_as_default;
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct EmailResponse {
    pub result: String,
}

/// A controller that was reset, or never had email notifications set up, sends `null` for
/// every setting it has no value for. This type is also used to parse a client's PUT body, which
/// must still name every field (no `#[serde(default)]` on the struct): only a present `null` is
/// read as empty, an absent field stays a rejected request.
#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct EmailAPI {
    #[serde(deserialize_with = "null_as_default")]
    server_address: String,
    #[serde(deserialize_with = "null_as_default")]
    server_port_number: i32,
    #[serde(deserialize_with = "null_as_default")]
    email_username: String,
    #[serde(deserialize_with = "null_as_default")]
    email_password: String,
    #[serde(deserialize_with = "null_as_default")]
    recipient_list: Vec<String>,
    #[serde(deserialize_with = "null_as_default")]
    notifications_device_unreachable: bool,
    #[serde(deserialize_with = "null_as_default")]
    notification_device_low_battery: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_controller_with_null_email_settings_is_read_as_empty_settings() {
        let settings: EmailAPI = serde_json::from_str(
            r#"{"server_address":null,"server_port_number":null,"email_username":null,"email_password":null,"recipient_list":null,"notifications_device_unreachable":null,"notification_device_low_battery":null}"#,
        )
        .unwrap();

        assert_eq!(settings.server_address, "");
        assert_eq!(settings.server_port_number, 0);
        assert_eq!(settings.recipient_list, Vec::<String>::new());
        assert!(!settings.notifications_device_unreachable);
    }

    #[test]
    fn an_entirely_missing_field_is_still_rejected() {
        let result: Result<EmailAPI, _> = serde_json::from_str(r#"{"server_address":"x"}"#);

        assert!(result.is_err());
    }
}
