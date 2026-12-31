//! Takes the sums of the meters over from the controller, and answers with those the gateway kept
//! where the controller has none any more.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use livisi_events::EventBus;
use livisi_history::{EnergyHistory, EnergyRecords, EnergySeries, EnergySum};
use livisi_home::application::HomeService;
use livisi_home::domain::Home;
use livisi_home::domain::energy::{EnergyKind, EnergyPoint, EnergyQuery};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::event_bus::HeardConfigRefreshed;

pub const TAKE_OVER_ENERGY_ON_CONFIG_REFRESHED: &str =
    "history.take_over_energy_on_config_refreshed";

/// The devices that count energy.
const METERS: [&str; 10] = [
    "AnalogMeter",
    "SmartMeter",
    "GenerationMeter",
    "TwoWayMeter",
    "EnergyMeter",
    "Inverter",
    "Storage",
    "StorageClassic",
    "StorageBasic",
    "StorageExtended",
];

/// What their capabilities count, as `energySources.ts` of the UI asks for it.
fn flows_of(capability: &str) -> &'static [&'static str] {
    match capability {
        "EnergyConsumptionSensor" | "TwoWayMeterEnergyConsumptionSensor" | "SupplyEnergySensor" => {
            &["supply"]
        }
        "TwoWayMeterEnergyFeedSensor" | "EnergyFeedSensor" | "FeedInEnergySensor" => &["feedin"],
        "GenerationMeterEnergySensor" | "EnergySensor" | "EnergyGenerationSensor" => {
            &["generation", "selfconsumption"]
        }
        _ => &[],
    }
}

/// Every meter with everything it counts.
fn meters(home: &Home) -> Vec<(String, String)> {
    let mut meters = Vec::new();
    for capability in &home.capabilities {
        let Some(device) = home
            .devices
            .get(capability.device.trim_start_matches("/device/"))
            .filter(|device| METERS.contains(&device.r#type.as_str()))
        else {
            continue;
        };
        // A meter behind a gateway of its own is asked for by its id there.
        let meter = device
            .config
            .as_ref()
            .and_then(|config| config.other.get("meterId")?.as_str())
            .filter(|id| !id.is_empty())
            .unwrap_or(&device.serial_number);
        for flow in flows_of(&capability.r#type) {
            meters.push((meter.to_owned(), (*flow).to_owned()));
        }
    }
    meters.sort();
    meters.dedup();
    meters
}

fn word(value: impl Serialize) -> Option<String> {
    Some(serde_json::to_value(value).ok()?.as_str()?.to_owned())
}

fn read_word<T: DeserializeOwned>(word: &str) -> Result<T, String> {
    serde_json::from_value(Value::String(word.to_owned())).map_err(|error| error.to_string())
}

/// What is asked for, if it is something that is added up.
fn series_of(query: &EnergyQuery) -> Option<EnergySeries> {
    (query.kind == EnergyKind::Energy).then_some(())?;
    Some(EnergySeries {
        meter: query.meter.clone(),
        flow: word(query.flow?)?,
        step: word(query.step?)?,
    })
}

fn sum_of(point: &EnergyPoint) -> Option<EnergySum> {
    let at = DateTime::parse_from_rfc3339(&point.time)
        .map(|time| time.to_utc())
        .ok()
        // Of a day there may be only the date.
        .or_else(|| {
            let day: NaiveDate = point.time.parse().ok()?;
            Some(day.and_hms_opt(0, 0, 0)?.and_utc())
        })?;
    Some(EnergySum {
        at,
        kwh: point.value,
        cost: point.cost,
    })
}

fn point_of(sum: &EnergySum) -> EnergyPoint {
    EnergyPoint {
        time: sum.at.to_rfc3339_opts(SecondsFormat::AutoSi, true),
        value: sum.kwh,
        cost: sum.cost,
    }
}

/// What the controller answers to the question, together with what the gateway kept. Without an
/// answer of the controller that is what the gateway kept; `None` if there is nothing.
pub async fn complete(
    history: &EnergyHistory,
    query: &EnergyQuery,
    answered: &[EnergyPoint],
) -> Option<Vec<EnergyPoint>> {
    let series = series_of(query)?;
    let sums: Vec<EnergySum> = answered.iter().filter_map(sum_of).collect();
    let time = |text: &str| Some(DateTime::parse_from_rfc3339(text).ok()?.to_utc());
    let (start, end) = (time(&query.start)?, time(&query.end)?);
    match history.complete(&series, start, end, &sums).await {
        Ok(sums) if sums.is_empty() => None,
        Ok(sums) => Some(sums.iter().map(point_of).collect()),
        Err(error) => {
            log::error!("{error}");
            None
        }
    }
}

struct ControllerSums(HomeService);

#[async_trait]
impl EnergyRecords for ControllerSums {
    async fn sums(
        &self,
        series: &EnergySeries,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<EnergySum>, String> {
        let query = EnergyQuery {
            kind: EnergyKind::Energy,
            flow: Some(read_word(&series.flow)?),
            step: Some(read_word(&series.step)?),
            meter: series.meter.clone(),
            start: start.to_rfc3339_opts(SecondsFormat::Millis, true),
            end: end.to_rfc3339_opts(SecondsFormat::Millis, true),
        };
        let points = self.0.energy_history(&query).await;
        let points = points.map_err(|error| error.to_string())?;
        Ok(points.iter().filter_map(sum_of).collect())
    }
}

/// After every refresh of the home, thus at the start and once a day, the last sums are taken over.
pub fn subscribe(bus: &EventBus, history: EnergyHistory, home: HomeService) {
    let busy = Arc::new(tokio::sync::Mutex::new(()));
    bus.subscribe::<HeardConfigRefreshed, _, _>(
        TAKE_OVER_ENERGY_ON_CONFIG_REFRESHED,
        move |_, _| {
            let (history, home, busy) = (history.clone(), home.clone(), busy.clone());
            async move {
                let meters = home.read(meters);
                if !meters.is_empty() {
                    // No other handler should wait for years of records.
                    tokio::spawn(async move {
                        let Ok(_only) = busy.try_lock() else {
                            return;
                        };
                        let count = history
                            .catch_up(&ControllerSums(home), &meters, Utc::now())
                            .await;
                        log::info!("Took {count} sums of energy over from the controller.");
                    });
                }
                Ok(())
            }
        },
    );
}
