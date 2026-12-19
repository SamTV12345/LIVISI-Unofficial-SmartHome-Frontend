//! The device keys of the user: the list printed for the devices (`SGTIN,SerialNo,Key`), kept so
//! it cannot get lost. The gateway stores what it is given and hands it back; it does not use
//! the keys itself.

use async_trait::async_trait;
use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use livisi_postgres::{DeviceKeyRow, PostgresDeviceKeysRepository};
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

/// Which devices have a key, without the keys.
pub(crate) async fn get_device_keys(State(state): State<AppState>) -> Response {
    match state.device_keys.all().await {
        Ok(rows) => Json(json!({
            "devices": rows
                .iter()
                .map(|row| json!({"serialNo": row.serial_no, "sgtin": row.sgtin}))
                .collect::<Vec<_>>(),
        }))
        .into_response(),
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
    use super::*;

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
