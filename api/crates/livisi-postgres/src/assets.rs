use livisi_infrastructure::Database;

/// Keeps the files of the SHC's resource server (icons, images, fonts) as bytes in Postgres.
/// The SHC is no longer developed, so a file that was fetched once does not change any more.
#[derive(Clone)]
pub struct PostgresAssetsRepository {
    database: Database,
}

impl PostgresAssetsRepository {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {}", err))?
            .batch_execute(
                "
                create table if not exists assets (
                    path text primary key,
                    content bytea not null,
                    stored_at timestamptz not null default now()
                );
                ",
            )
            .await
            .map_err(|err| format!("Could not create assets table: {}", err))?;
        Ok(Self { database })
    }

    pub async fn get(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        let row = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not load asset {path}: {}", err))?
            .query_opt("select content from assets where path = $1", &[&path])
            .await
            .map_err(|err| format!("Could not load asset {path}: {}", err))?;
        Ok(row.map(|row| row.get("content")))
    }

    pub async fn put(&self, path: &str, content: &[u8]) -> Result<(), String> {
        self.database
            .client()
            .await
            .map_err(|err| format!("Could not store asset {path}: {}", err))?
            .execute(
                "
                insert into assets (path, content) values ($1, $2)
                on conflict (path) do update set content = excluded.content, stored_at = now()
                ",
                &[&path, &content],
            )
            .await
            .map_err(|err| format!("Could not store asset {path}: {}", err))?;
        Ok(())
    }
}
