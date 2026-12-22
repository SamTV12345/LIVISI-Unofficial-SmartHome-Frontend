//! The device keys of the user: the list printed for the devices (`SGTIN,SerialNo,Key`), kept so
//! it cannot get lost. The gateway stores what it is given, tells which device each key belongs to
//! and which device has none, and hands the list back; it does not use the keys itself.

use std::collections::{BTreeMap, HashSet};

use async_trait::async_trait;
use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use livisi_home::domain::home::{DeviceStore, Home};
use livisi_postgres::{DeviceKeyRow, PostgresDeviceKeysRepository};
use serde::Serialize;
use serde_json::json;

use crate::application::AppState;

const HEADER: [&str; 3] = ["SGTIN", "SerialNo", "Key"];

/// The rows of an uploaded list, or the line that cannot be read.
pub fn parse_csv(text: &str) -> Result<Vec<DeviceKeyRow>, String> {
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim()))
        .filter(|(_, line)| !line.is_empty());
    let (_, header) = lines.next().ok_or("The list is empty")?;
    let separator = if header.contains(';') { ';' } else { ',' };
    let columns: Vec<&str> = header.split(separator).map(str::trim).collect();
    if columns != HEADER {
        return Err(format!(
            "The first line must be the header {}",
            HEADER.join(&separator.to_string())
        ));
    }
    let mut rows = Vec::new();
    for (number, line) in lines {
        let fields: Vec<&str> = line.split(separator).map(str::trim).collect();
        let [sgtin, serial_no, key] = fields[..] else {
            return Err(format!("Line {number} does not have three columns"));
        };
        if sgtin.is_empty() || serial_no.is_empty() || key.is_empty() {
            return Err(format!("Line {number} has an empty column"));
        }
        rows.push(DeviceKeyRow {
            serial_no: serial_no.to_string(),
            sgtin: sgtin.to_string(),
            key: key.to_string(),
        });
    }
    if rows.is_empty() {
        return Err("The list has no devices".to_string());
    }
    Ok(rows)
}

fn to_csv(rows: &[DeviceKeyRow]) -> String {
    let mut csv = format!("{}\n", HEADER.join(","));
    for row in rows {
        csv.push_str(&format!("{},{},{}\n", row.sgtin, row.serial_no, row.key));
    }
    csv
}

/// Where the keys are kept between two starts of the gateway.
#[async_trait]
pub trait DeviceKeyStore: Send + Sync {
    async fn put_all(&self, rows: &[DeviceKeyRow]) -> Result<(), String>;
    async fn all(&self) -> Result<Vec<DeviceKeyRow>, String>;
}

#[async_trait]
impl DeviceKeyStore for PostgresDeviceKeysRepository {
    async fn put_all(&self, rows: &[DeviceKeyRow]) -> Result<(), String> {
        PostgresDeviceKeysRepository::put_all(self, rows).await
    }

    async fn all(&self) -> Result<Vec<DeviceKeyRow>, String> {
        PostgresDeviceKeysRepository::all(self).await
    }
}

fn storage_failed(err: String) -> Response {
    // The message names no key: the repository only reports what the database said.
    log::error!("Device keys: {err}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "The device keys could not be stored or read",
    )
        .into_response()
}

/// The protocol of the devices that come with a key. The others only exist in the controller or
/// belong to another system, such as Philips Hue.
const KEYED_PROTOCOL: &str = "Cosip";

/// A device of the home, as far as a person needs it to recognise it.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct PairedDevice {
    id: String,
    name: String,
    room: Option<String>,
    r#type: String,
    serial_no: String,
}

impl PairedDevice {
    fn of(id: &str, device: &DeviceStore) -> Self {
        let serial_no = device.serial_number.trim().to_owned();
        let name = device.config.as_ref().and_then(|c| c.name.clone());
        Self {
            id: id.to_owned(),
            name: name.unwrap_or_else(|| serial_no.clone()),
            room: device
                .location_data
                .as_ref()
                .map(|location| location.config.name.clone()),
            r#type: device.r#type.clone(),
            serial_no,
        }
    }
}

/// A stored key, without the key itself, and the device it belongs to.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct StoredKey {
    serial_no: String,
    sgtin: String,
    /// `None` when no paired device has this serial number.
    device: Option<PairedDevice>,
}

/// The stored keys held against the devices of the home. It is worked out for each request, so it
/// is right after an upload as well as after a device was added or removed.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyOverview {
    /// Whether the devices of the home are known at all. If not, a key without a device says nothing.
    home_known: bool,
    devices: Vec<StoredKey>,
    /// The paired devices that come with a key, but no key is stored for them.
    missing: Vec<PairedDevice>,
}

fn overview(rows: &[DeviceKeyRow], home: &Home) -> KeyOverview {
    let mut paired: BTreeMap<&str, PairedDevice> = home
        .devices
        .iter()
        .filter(|(_, device)| !device.serial_number.trim().is_empty())
        .map(|(id, device)| (device.serial_number.trim(), PairedDevice::of(id, device)))
        .collect();
    let keyed: HashSet<&str> = home
        .devices
        .values()
        .filter(|device| {
            let protocol = device
                .config
                .as_ref()
                .and_then(|c| c.protocol_id.as_deref());
            protocol == Some(KEYED_PROTOCOL)
        })
        .map(|device| device.serial_number.trim())
        .collect();
    let devices = rows
        .iter()
        .map(|row| StoredKey {
            serial_no: row.serial_no.clone(),
            sgtin: row.sgtin.clone(),
            device: paired.remove(row.serial_no.trim()),
        })
        .collect();
    // What is left has no key.
    let mut missing: Vec<PairedDevice> = paired
        .into_iter()
        .filter(|(serial, _)| keyed.contains(serial))
        .map(|(_, device)| device)
        .collect();
    missing.sort_by(|a, b| (&a.room, &a.name, &a.serial_no).cmp(&(&b.room, &b.name, &b.serial_no)));
    KeyOverview {
        home_known: !home.devices.is_empty(),
        devices,
        missing,
    }
}

/// Which devices have a key and which do not, without the keys.
pub(crate) async fn get_device_keys(State(state): State<AppState>) -> Response {
    match state.device_keys.all().await {
        Ok(rows) => Json(state.home.read(|home| overview(&rows, home))).into_response(),
        Err(err) => storage_failed(err),
    }
}

/// Stores an uploaded list; a device that is already stored gets the new key.
pub(crate) async fn put_device_keys(State(state): State<AppState>, body: String) -> Response {
    let rows = match parse_csv(&body) {
        Ok(rows) => rows,
        Err(reason) => return (StatusCode::BAD_REQUEST, reason).into_response(),
    };
    match state.device_keys.put_all(&rows).await {
        Ok(()) => Json(json!({"stored": rows.len()})).into_response(),
        Err(err) => storage_failed(err),
    }
}

/// The stored list as the file it was uploaded as.
pub(crate) async fn export_device_keys(State(state): State<AppState>) -> Response {
    match state.device_keys.all().await {
        Ok(rows) => (
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=\"device-keys.csv\"",
                ),
                (header::CACHE_CONTROL, "no-store"),
            ],
            to_csv(&rows),
        )
            .into_response(),
        Err(err) => storage_failed(err),
    }
}

#[cfg(test)]
mod tests {
    use livisi_home::domain::device::DeviceResponse;

    use super::*;

    fn row(serial_no: &str) -> DeviceKeyRow {
        DeviceKeyRow {
            serial_no: serial_no.to_owned(),
            sgtin: format!("sgtin-{serial_no}"),
            key: "secret".to_owned(),
        }
    }

    fn home(devices: &[(&str, &str, &str)]) -> Home {
        let devices: Vec<_> = devices
            .iter()
            .map(|(name, serial, protocol)| {
                json!({
                    "manufacturer": "RWE", "type": "PSS", "version": "1", "product": "CosipDevices.RWE",
                    "serialNumber": serial, "id": format!("id-{name}"),
                    "config": { "name": name, "protocolId": protocol }
                })
            })
            .collect();
        let devices: DeviceResponse = serde_json::from_value(json!(devices)).unwrap();
        let mut home = Home::default();
        home.set_devices(devices);
        home
    }

    #[test]
    fn each_key_finds_its_device_and_what_has_none_is_named() {
        let home = home(&[
            ("Plug", "111", "Cosip"),
            ("Radiator", "333", "Cosip"),
            // Neither has a key that could be missing.
            ("Holiday", "6d8bbb86", "Virtual"),
            ("Sender", "", "Virtual"),
        ]);
        let found = overview(&[row("111"), row("222")], &home);
        assert!(found.home_known);
        let names: Vec<_> = found
            .devices
            .iter()
            .map(|key| key.device.as_ref().map(|device| device.name.as_str()))
            .collect();
        assert_eq!(names, [Some("Plug"), None]);
        let missing: Vec<_> = found.missing.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(missing, ["Radiator"]);
        assert!(!serde_json::to_string(&found).unwrap().contains("secret"));
    }

    #[test]
    fn without_the_devices_of_the_home_no_key_counts_as_left_over() {
        let found = overview(&[row("111")], &Home::default());
        assert!(!found.home_known);
        assert_eq!(found.devices.len(), 1);
        assert!(found.missing.is_empty());
    }

    #[test]
    fn a_list_with_the_header_is_read_row_by_row() {
        let rows = parse_csv("SGTIN,SerialNo,Key\nAAA,111,k1\n\nBBB,222,k2\n").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (&rows[1].sgtin, &rows[1].serial_no, &rows[1].key),
            (&"BBB".to_string(), &"222".to_string(), &"k2".to_string())
        );
    }

    #[test]
    fn a_semicolon_list_with_a_byte_order_mark_is_read_too() {
        let rows = parse_csv("\u{feff}SGTIN;SerialNo;Key\r\nAAA;111;k1\r\n").unwrap();
        assert_eq!(rows[0].serial_no, "111");
    }

    #[test]
    fn a_list_that_is_wrong_is_rejected_with_the_line_and_not_stored_in_part() {
        assert!(parse_csv("").is_err());
        assert!(
            parse_csv("Foo,Bar,Baz\nA,1,k")
                .unwrap_err()
                .contains("header")
        );
        assert!(
            parse_csv("SGTIN,SerialNo,Key\nA,1,k\nB,2")
                .unwrap_err()
                .contains("Line 3")
        );
        assert!(
            parse_csv("SGTIN,SerialNo,Key\nA,,k")
                .unwrap_err()
                .contains("Line 2")
        );
        assert!(parse_csv("SGTIN,SerialNo,Key\n").is_err());
    }

    #[test]
    fn the_export_reads_back_as_the_same_list() {
        let rows = parse_csv("SGTIN,SerialNo,Key\nAAA,111,k1\nBBB,222,k2\n").unwrap();
        let again = parse_csv(&to_csv(&rows)).unwrap();
        assert_eq!(rows.len(), again.len());
        assert_eq!(rows[0].key, again[0].key);
    }
}
