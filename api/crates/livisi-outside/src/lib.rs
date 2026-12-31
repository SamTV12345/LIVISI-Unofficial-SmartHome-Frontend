//! Adapter: what the rules want to know of the outside.
//!
//! - Weather: <https://open-meteo.com>, free for private use, CC BY 4.0
//! - Prices: <https://api.energy-charts.info> of the Fraunhofer ISE, CC BY 4.0 for DE-LU
//! - Calendar: any address that answers with an iCalendar file

mod calendar;

use std::time::Duration;

use chrono::{DateTime, Utc};
use livisi_rules::{CalendarEvent, Price, Weather};
use serde::Deserialize;

pub const WEATHER_URL: &str = "https://api.open-meteo.com";
pub const PRICES_URL: &str = "https://api.energy-charts.info";

/// A calendar of many years has a few MB.
const MOST_BYTES: usize = 20 * 1024 * 1024;

#[derive(Clone)]
pub struct Internet {
    http: reqwest::Client,
    weather_url: String,
    prices_url: String,
}

#[derive(Deserialize)]
struct Forecast {
    current: Current,
}

#[derive(Deserialize)]
struct Current {
    temperature_2m: f64,
    precipitation: f64,
    wind_gusts_10m: f64,
}

#[derive(Deserialize)]
struct Exchange {
    unix_seconds: Vec<i64>,
    /// In euros per MWh.
    price: Vec<Option<f64>>,
}

/// The address belongs to the user, and one of a calendar is as good as a password.
fn failed(what: &str) -> impl Fn(reqwest::Error) -> String {
    move |error| format!("{what}: {}", error.without_url())
}

impl Internet {
    pub fn new(weather_url: Option<&str>, prices_url: Option<&str>) -> Result<Self, String> {
        let address = |given: Option<&str>, usual: &str| {
            given.unwrap_or(usual).trim_end_matches('/').to_owned()
        };
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .user_agent("LIVISI-Unofficial-Gateway")
                .build()
                .map_err(|error| error.to_string())?,
            weather_url: address(weather_url, WEATHER_URL),
            prices_url: address(prices_url, PRICES_URL),
        })
    }

    pub async fn weather(&self, latitude: f64, longitude: f64) -> Result<Weather, String> {
        // A tenth of a degree is exact enough, and nobody else needs to know the house.
        let url = format!(
            "{}/v1/forecast?latitude={latitude:.1}&longitude={longitude:.1}&current=temperature_2m,precipitation,wind_gusts_10m",
            self.weather_url
        );
        let answer = self.http.get(url).send().await;
        let Forecast { current } = answer
            .and_then(reqwest::Response::error_for_status)
            .map_err(failed("The weather could not be asked for"))?
            .json()
            .await
            .map_err(failed("The answer about the weather is not readable"))?;
        Ok(Weather {
            temperature: current.temperature_2m,
            gusts: current.wind_gusts_10m,
            rain: current.precipitation,
        })
    }

    /// From today to tomorrow, whose prices are empty until about 13 o'clock.
    pub async fn prices(&self, zone: &str) -> Result<Vec<Price>, String> {
        let tomorrow = (Utc::now() + chrono::Duration::days(1))
            .with_timezone(&chrono_tz::Europe::Berlin)
            .format("%Y-%m-%d");
        let answer = self
            .http
            .get(format!(
                "{}/price?bzn={zone}&end={tomorrow}",
                self.prices_url
            ))
            .send()
            .await;
        let exchange: Exchange = answer
            .and_then(reqwest::Response::error_for_status)
            .map_err(failed("The price of power could not be asked for"))?
            .json()
            .await
            .map_err(failed(
                "The answer about the price of power is not readable",
            ))?;
        Ok(prices_of(&exchange))
    }

    pub async fn events(
        &self,
        address: &str,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<Vec<CalendarEvent>, String> {
        let answer = self.http.get(address).send().await;
        let mut answer = answer
            .and_then(reqwest::Response::error_for_status)
            .map_err(failed("The calendar could not be asked for"))?;
        let mut file = Vec::new();
        while let Some(chunk) = answer
            .chunk()
            .await
            .map_err(failed("The calendar could not be read"))?
        {
            if file.len() + chunk.len() > MOST_BYTES {
                return Err("The calendar is too large.".to_owned());
            }
            file.extend_from_slice(&chunk);
        }
        calendar::events(&String::from_utf8_lossy(&file), from, to)
    }
}

fn prices_of(exchange: &Exchange) -> Vec<Price> {
    let times: Vec<DateTime<Utc>> = exchange
        .unix_seconds
        .iter()
        .filter_map(|seconds| DateTime::from_timestamp(*seconds, 0))
        .collect();
    // The last one is as long as the one before it.
    let last = times.len().checked_sub(2).map(|i| times[i + 1] - times[i]);
    times
        .iter()
        .enumerate()
        .zip(&exchange.price)
        .filter_map(|((index, start), price)| {
            let end = times.get(index + 1).copied().or(Some(*start + last?))?;
            Some(Price {
                start: *start,
                end,
                cents: (*price)? / 10.0,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_come_in_cents_with_their_quarter_of_an_hour() {
        let exchange: Exchange = serde_json::from_str(
            r#"{"license_info":"","unix_seconds":[1767222000,1767222900,1767223800],"price":[132.5,null,-5.0],"unit":"EUR / MWh"}"#,
        )
        .unwrap();
        let prices = prices_of(&exchange);
        let cents: Vec<f64> = prices.iter().map(|price| price.cents).collect();
        assert_eq!(cents, [13.25, -0.5]);
        for price in prices {
            assert_eq!((price.end - price.start).num_minutes(), 15);
        }
    }
}
