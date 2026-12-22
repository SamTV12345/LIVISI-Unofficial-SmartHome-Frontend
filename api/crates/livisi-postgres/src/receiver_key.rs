use livisi_infrastructure::Database;

/// The key that the gateway shares with the radio receiver. There is one, made at the first start.
pub struct PostgresReceiverKey {
    database: Database,
}

impl PostgresReceiverKey {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {err}"))?
            .batch_execute(
                "
                create table if not exists receiver_key (
                    only_one boolean primary key default true check (only_one),
                    key text not null
                );
                ",
            )
            .await
            .map_err(|err| format!("Could not create the receiver_key table: {err}"))?;
        Ok(Self { database })
    }

    /// The stored key, or `fresh` if there was none; then it is stored from now on.
    pub async fn get_or_store(&self, fresh: &str) -> Result<String, String> {
        let failed = |err: String| format!("Could not read the receiver's key: {err}");
        let client = self
            .database
            .client()
            .await
            .map_err(|err| failed(err.to_string()))?;
        client
            .execute(
                "insert into receiver_key (key) values ($1) on conflict do nothing",
                &[&fresh],
            )
            .await
            .map_err(|err| failed(err.to_string()))?;
        let row = client
            .query_one("select key from receiver_key", &[])
            .await
            .map_err(|err| failed(err.to_string()))?;
        Ok(row.get("key"))
    }
}
