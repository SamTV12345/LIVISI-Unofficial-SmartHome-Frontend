use serde::{Deserialize, Serialize};

/// What the controller adds up or records about the meters and batteries of a home.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnergyKind {
    Energy,
    Power,
    Storage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnergyFlow {
    Supply,
    FeedIn,
    Generation,
    SelfConsumption,
    TwoWay,
    ChargeDischarge,
}

/// How long the stretch is that one value stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnergyStep {
    FifteenMinutes,
    Day,
    Month,
    Year,
}

#[derive(Debug, Clone)]
pub struct EnergyQuery {
    pub kind: EnergyKind,
    /// A battery level has none.
    pub flow: Option<EnergyFlow>,
    /// Only energy is added up.
    pub step: Option<EnergyStep>,
    pub meter: String,
    pub start: String,
    pub end: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EnergyPoint {
    pub time: String,
    pub value: f64,
    /// In euros, if there is a tariff.
    pub cost: Option<f64>,
}
