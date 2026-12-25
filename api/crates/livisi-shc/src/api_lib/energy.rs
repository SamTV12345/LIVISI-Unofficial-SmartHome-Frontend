use crate::api_lib::{ApiError, accepted_json};
use crate::client::ShcClient;
use livisi_home::domain::energy::{EnergyFlow, EnergyKind, EnergyPoint, EnergyQuery, EnergyStep};
use serde_json::Value;

/// The most the original app asks for at once.
const PAGE_SIZE: usize = 500;
/// Four hours of a meter that reports every second or so; nothing that anyone draws has more.
const MOST_PAGES: usize = 40;

/// What the meters and batteries recorded.
#[derive(Clone)]
pub struct Energy {
    base_url: String,
    client: ShcClient,
}

impl Energy {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/data/utility"),
            client: client.clone(),
        }
    }

    /// The values in the order of time.
    pub async fn history(&self, query: &EnergyQuery) -> Result<Vec<EnergyPoint>, ApiError> {
        let address = self.address(query);
        let mut points: Vec<EnergyPoint> = Vec::new();
        for page in 1..=MOST_PAGES {
            let url = format!("{address}&page={page}&pagesize={PAGE_SIZE}");
            let response = self.client.http().get(url).send().await?;
            let answer = accepted_json("Reading the energy history", response).await?;
            let rows = answer[0]["data"].as_array().cloned().unwrap_or_default();
            points.extend(rows.iter().filter_map(read));
            if rows.len() < PAGE_SIZE {
                break;
            }
        }
        points.sort_by(|a, b| a.time.cmp(&b.time));
        Ok(join_tariffs(points))
    }

    fn address(&self, query: &EnergyQuery) -> String {
        let kind = match query.kind {
            EnergyKind::Energy => "energy",
            EnergyKind::Power => "power",
            EnergyKind::Storage => "storage",
        };
        let flow = match query.flow {
            None => "",
            Some(EnergyFlow::Supply) => "/supply",
            Some(EnergyFlow::FeedIn) => "/feedin",
            Some(EnergyFlow::Generation) => "/generation",
            Some(EnergyFlow::SelfConsumption) => "/selfconsumption",
            Some(EnergyFlow::TwoWay) => "/twoway",
            Some(EnergyFlow::ChargeDischarge) => "/chargedischarge",
        };
        let step = match query.step {
            None => "",
            Some(EnergyStep::FifteenMinutes) => "&aggregation=fifteenminutes",
            Some(EnergyStep::Day) => "&aggregation=day",
            Some(EnergyStep::Month) => "&aggregation=month",
            Some(EnergyStep::Year) => "&aggregation=year",
        };
        format!(
            "{}/{kind}{flow}?meterid={}{step}&start={}&end={}",
            self.base_url,
            urlencoding::encode(&query.meter),
            urlencoding::encode(&query.start),
            urlencoding::encode(&query.end)
        )
    }
}

fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str()?.parse().ok())
        .filter(|number: &f64| number.is_finite())
}

/// A row has a time, a value and, with a tariff, a cost: `{"ti": …, "vl": …, "cv": …}`.
fn read(row: &Value) -> Option<EnergyPoint> {
    let time = row["ti"].as_str()?;
    // The controller means UTC, also where it does not say so.
    let day_time = time.split_once('T').map_or("", |(_, rest)| rest);
    let zoned = day_time.contains(['Z', '+', '-']);
    Some(EnergyPoint {
        time: if zoned || day_time.is_empty() {
            time.to_owned()
        } else {
            format!("{time}Z")
        },
        value: number(&row["vl"])?,
        cost: number(&row["cv"]),
    })
}

/// A meter with a high and a low tariff has a row for each at the same time.
fn join_tariffs(points: Vec<EnergyPoint>) -> Vec<EnergyPoint> {
    let mut joined: Vec<EnergyPoint> = Vec::with_capacity(points.len());
    for point in points {
        match joined.last_mut() {
            Some(last) if last.time == point.time => {
                last.value += point.value;
                last.cost = match (last.cost, point.cost) {
                    (None, None) => None,
                    (a, b) => Some(a.unwrap_or_default() + b.unwrap_or_default()),
                };
            }
            _ => joined.push(point),
        }
    }
    joined
}
