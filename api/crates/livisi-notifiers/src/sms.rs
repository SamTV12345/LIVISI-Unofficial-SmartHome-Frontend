//! SMS through seven.io, <https://docs.seven.io/en/rest-api/endpoints/sms>.

use async_trait::async_trait;
use livisi_notifications::application::{SendError, SmsSender};
use livisi_notifications::domain::SmsAccount;
use serde_json::{Value, json};

const URL: &str = "https://gateway.seven.io/api/sms";

/// The [`SmsSender`] port.
pub struct SevenSms {
    client: reqwest::Client,
    url: String,
}

impl SevenSms {
    pub fn new(url: Option<&str>) -> Result<Self, String> {
        Ok(Self {
            client: crate::client()?,
            url: url.unwrap_or(URL).to_owned(),
        })
    }
}

#[async_trait]
impl SmsSender for SevenSms {
    async fn send(&self, account: &SmsAccount, to: &str, text: &str) -> Result<(), SendError> {
        if account.api_key.is_empty() {
            return Err(SendError::Permanent("There is no API key for SMS.".into()));
        }
        let mut body = json!({"to": to, "text": text});
        if !account.sender.is_empty() {
            body["from"] = json!(account.sender);
        }
        let later = |err: reqwest::Error| {
            SendError::Retryable(format!("The SMS provider did not answer: {err}"))
        };
        let response = self
            .client
            .post(&self.url)
            .header("X-Api-Key", &account.api_key)
            .header("Accept", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(later)?;
        let status = response.status();
        let answer = response.text().await.map_err(later)?;
        if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(SendError::Retryable(format!(
                "The SMS provider answered {status}."
            )));
        }
        result_of(&answer)
    }
}

/// The provider answers 200 even to what it refuses; the code in the answer counts. For some
/// failures the answer is the bare code.
fn result_of(answer: &str) -> Result<(), SendError> {
    let answer: Value = serde_json::from_str(answer.trim()).unwrap_or_default();
    let code = answer.get("success").unwrap_or(&answer);
    let code = code
        .as_str()
        .map_or_else(|| code.to_string(), str::to_owned);
    let why = match code.as_str() {
        // 402: sent already within the last three minutes, by an attempt that seemed to fail.
        "100" | "402" => return Ok(()),
        "600" => {
            return Err(SendError::Retryable(
                "The SMS provider has a problem.".into(),
            ));
        }
        "101" => "The SMS could not be sent to this number.",
        "201" => "The SMS provider does not accept the sender.",
        "202" => "The SMS provider does not accept the phone number.",
        "403" => "The daily limit for this phone number is reached.",
        "500" => "There is not enough credit left for the SMS.",
        "501" => "The spending limit for SMS is reached.",
        "900" | "902" => "The SMS provider does not accept the API key.",
        "903" => "The SMS provider does not accept the gateway's IP address.",
        _ => {
            return Err(SendError::Permanent(format!(
                "The SMS provider answered {code}."
            )));
        }
    };
    Err(SendError::Permanent(why.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_in_the_answer_decides() {
        assert_eq!(result_of(r#"{"success":"100","messages":[]}"#), Ok(()));
        assert_eq!(result_of(r#"{"success":"402"}"#), Ok(()));
        assert!(
            matches!(result_of(r#"{"success":"900"}"#), Err(SendError::Permanent(why)) if why.contains("API key"))
        );
        assert!(
            matches!(result_of("900"), Err(SendError::Permanent(why)) if why.contains("API key"))
        );
        assert!(matches!(
            result_of(r#"{"success":"600"}"#),
            Err(SendError::Retryable(_))
        ));
        assert!(matches!(result_of("<html>"), Err(SendError::Permanent(_))));
    }
}
