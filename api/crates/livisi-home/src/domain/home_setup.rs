use serde::Serialize;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct HomeSetupResponse {
    pub config: HomeSetupConfig,
    pub id: Option<String>,
    pub tags: Option<Value>,
}

/// A controller that was reset sends `null` for every setting it has no value for.
pub(crate) fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct HomeSetupConfig {
    #[serde(deserialize_with = "null_as_default")]
    pub country: String,
    #[serde(deserialize_with = "null_as_default")]
    pub geo_location: String,
    #[serde(deserialize_with = "null_as_default")]
    pub household_type: String,
    #[serde(deserialize_with = "null_as_default")]
    pub living_area: i32,
    #[serde(deserialize_with = "null_as_default")]
    pub name: String,
    #[serde(deserialize_with = "null_as_default")]
    pub number_of_floors: i32,
    #[serde(deserialize_with = "null_as_default")]
    pub number_of_persons: i32,
    #[serde(deserialize_with = "null_as_default")]
    pub post_code: String,
    /// Fields this gateway does not know; a write sends them back unchanged.
    #[serde(flatten)]
    pub other: serde_json::Map<String, Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_controller_with_null_settings_is_read_as_empty_settings() {
        let setup: HomeSetupResponse = serde_json::from_str(
            r#"{"id":"x","config":{"country":null,"geoLocation":"","householdType":null,"livingArea":null,"name":null,"numberOfFloors":null,"numberOfPersons":null,"postCode":null}}"#,
        )
        .unwrap();
        assert_eq!(setup.config.country, "");
        assert_eq!(setup.config.living_area, 0);
        assert_eq!(setup.config.geo_location, "");
    }
}
