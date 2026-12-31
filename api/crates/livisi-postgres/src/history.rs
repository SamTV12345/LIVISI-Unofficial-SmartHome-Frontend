use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use livisi_history::{HistoryStore, Point, Reading, Series};
use livisi_infrastructure::Database;
use tokio_postgres::Row;

/// The history in Postgres. A reading has the number of its series only, as there are millions.
#[derive(Clone)]
pub struct PostgresHistoryStore {
    database: Database,
}

fn failed(error: impl std::fmt::Display) -> String {
    format!("The history in the database failed: {error}")
}

fn point(row: Row) -> Point {
    Point {
        at: row.get("at"),
        value: row.get("value"),
    }
}

impl PostgresHistoryStore {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(failed)?
            .batch_execute(
                "create table if not exists history_series (
                    id bigint generated always as identity primary key,
                    origin text not null,
                    property text not null,
                    unique (origin, property)
                 );
                 create table if not exists history_readings (
                    series bigint not null references history_series (id) on delete cascade,
                    at timestamptz not null,
                    value double precision not null,
                    primary key (series, at)
                 );
                 create table if not exists history_taken_over (
                    origin text primary key,
                    until timestamptz not null
                 );",
            )
            .await
            .map_err(failed)?;
        Ok(Self { database })
    }
}

#[async_trait]
impl HistoryStore for PostgresHistoryStore {
    async fn add(&self, readings: &[Reading]) -> Result<(), String> {
        let origins: Vec<&str> = readings.iter().map(|r| r.series.origin.as_str()).collect();
        let properties: Vec<&str> = readings
            .iter()
            .map(|r| r.series.property.as_str())
            .collect();
        let times: Vec<DateTime<Utc>> = readings.iter().map(|r| r.at).collect();
        let values: Vec<f64> = readings.iter().map(|r| r.value).collect();
        let client = self.database.client().await.map_err(failed)?;
        client
            .execute(
                "insert into history_series (origin, property)
                 select distinct origin, property
                 from unnest($1::text[], $2::text[]) as heard (origin, property)
                 where not exists (
                    select from history_series known
                    where known.origin = heard.origin and known.property = heard.property)
                 on conflict do nothing",
                &[&origins, &properties],
            )
            .await
            .map_err(failed)?;
        // One statement cannot change a row twice, so of two readings for a time the last is taken.
        client
            .execute(
                "insert into history_readings (series, at, value)
                 select distinct on (series.id, heard.at) series.id, heard.at, heard.value
                 from unnest($1::text[], $2::text[], $3::timestamptz[], $4::float8[])
                    with ordinality as heard (origin, property, at, value, place)
                 join history_series series using (origin, property)
                 order by series.id, heard.at, heard.place desc
                 on conflict (series, at) do update set value = excluded.value",
                &[&origins, &properties, &times, &values],
            )
            .await
            .map_err(failed)?;
        Ok(())
    }

    async fn course(
        &self,
        series: &Series,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        step: Option<Duration>,
    ) -> Result<Vec<Point>, String> {
        let client = self.database.client().await.map_err(failed)?;
        let rows = match step {
            None => {
                client
                    .query(
                        "select at, value from history_readings
                         where series = (select id from history_series where origin = $1 and property = $2)
                           and at >= $3 and at < $4
                         order by at",
                        &[&series.origin, &series.property, &start, &end],
                    )
                    .await
            }
            Some(step) => {
                let seconds = step.num_seconds() as f64;
                client
                    .query(
                        "select date_bin(make_interval(secs => $5), at, timestamptz '2001-01-01 00:00Z') as at,
                                avg(value) as value
                         from history_readings
                         where series = (select id from history_series where origin = $1 and property = $2)
                           and at >= $3 and at < $4
                         group by 1
                         order by 1",
                        &[&series.origin, &series.property, &start, &end, &seconds],
                    )
                    .await
            }
        };
        Ok(rows.map_err(failed)?.into_iter().map(point).collect())
    }

    async fn last_before(
        &self,
        series: &Series,
        time: DateTime<Utc>,
    ) -> Result<Option<Point>, String> {
        let row = self
            .database
            .client()
            .await
            .map_err(failed)?
            .query_opt(
                "select at, value from history_readings
                 where series = (select id from history_series where origin = $1 and property = $2)
                   and at < $3
                 order by at desc limit 1",
                &[&series.origin, &series.property, &time],
            )
            .await
            .map_err(failed)?;
        Ok(row.map(point))
    }

    async fn taken_over_until(&self, origin: &str) -> Result<Option<DateTime<Utc>>, String> {
        let row = self
            .database
            .client()
            .await
            .map_err(failed)?
            .query_opt(
                "select until from history_taken_over where origin = $1",
                &[&origin],
            )
            .await
            .map_err(failed)?;
        Ok(row.map(|row| row.get("until")))
    }

    async fn set_taken_over_until(&self, origin: &str, time: DateTime<Utc>) -> Result<(), String> {
        self.database
            .client()
            .await
            .map_err(failed)?
            .execute(
                "insert into history_taken_over (origin, until) values ($1, $2)
                 on conflict (origin) do update set until = excluded.until",
                &[&origin, &time],
            )
            .await
            .map_err(failed)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn store() -> PostgresHistoryStore {
        let url = std::env::var("LIVISI_TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://postgres:postgres@127.0.0.1:55002/postgres".to_string()
        });
        let schema = format!("x_{}", crate::unique_name());
        Database::connect(&url)
            .unwrap()
            .client()
            .await
            .unwrap_or_else(|e| panic!("the test database is not reachable: {e}"))
            .batch_execute(&format!("create schema {schema}"))
            .await
            .unwrap();
        let mut config: tokio_postgres::Config = url.parse().unwrap();
        config.options(format!("-c search_path={schema}"));
        PostgresHistoryStore::new(Database::from_config(config).unwrap())
            .await
            .unwrap()
    }

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    fn series(property: &str) -> Series {
        Series {
            origin: "1.RoomTemperature".into(),
            property: property.into(),
        }
    }

    fn reading(property: &str, time: &str, value: f64) -> Reading {
        Reading {
            series: series(property),
            at: at(time),
            value,
        }
    }

    #[tokio::test]
    async fn readings_come_back_in_order_and_only_those_of_the_series() {
        let store = store().await;
        store
            .add(&[
                reading("temperature", "2026-01-01T10:05:00Z", 21.0),
                reading("temperature", "2026-01-01T10:00:00Z", 19.0),
                reading("temperature", "2026-01-01T10:00:00Z", 20.0),
                reading("humidity", "2026-01-01T10:00:00Z", 50.0),
            ])
            .await
            .unwrap();
        // The same again, corrected.
        store
            .add(&[reading("temperature", "2026-01-01T10:05:00Z", 22.0)])
            .await
            .unwrap();
        let (start, end) = (at("2026-01-01T00:00:00Z"), at("2026-01-02T00:00:00Z"));
        let course = store
            .course(&series("temperature"), start, end, None)
            .await
            .unwrap();
        let values: Vec<f64> = course.iter().map(|point| point.value).collect();
        assert_eq!(values, [20.0, 22.0]);

        let means = store
            .course(&series("temperature"), start, end, Some(Duration::hours(1)))
            .await
            .unwrap();
        assert_eq!(
            means,
            [Point {
                at: at("2026-01-01T10:00:00Z"),
                value: 21.0
            }]
        );

        let last = store.last_before(&series("temperature"), end).await;
        assert_eq!(last.unwrap().unwrap().value, 22.0);
        assert!(
            store
                .last_before(&series("temperature"), start)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn it_remembers_up_to_when_the_controllers_records_were_taken_over() {
        let store = store().await;
        assert_eq!(store.taken_over_until("a").await.unwrap(), None);
        for time in ["2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z"] {
            store.set_taken_over_until("a", at(time)).await.unwrap();
            assert_eq!(store.taken_over_until("a").await.unwrap(), Some(at(time)));
        }
    }
}
