use std::env;

use deadpool_postgres::{Manager, ManagerConfig, Object, Pool, RecyclingMethod};
use tokio_postgres::NoTls;

/// Used when `DATABASE_URL` is not set (matches the docker-compose setup).
pub const DEFAULT_DATABASE_URL: &str = "postgres://smarthome:smarthome@postgres:5432/smarthome";

const MAX_CONNECTIONS: usize = 8;

#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    #[error("invalid database url: {0}")]
    InvalidUrl(tokio_postgres::Error),
    #[error("could not build the connection pool: {0}")]
    Pool(#[from] deadpool_postgres::BuildError),
    #[error("could not get a database connection: {0}")]
    Connection(#[from] deadpool_postgres::PoolError),
    #[error("database error: {0}")]
    Query(#[from] tokio_postgres::Error),
}

/// A pool of Postgres connections. Cloning it is cheap and shares the pool.
#[derive(Clone)]
pub struct Database {
    pool: Pool,
}

impl Database {
    /// Connects with `DATABASE_URL`, or the docker-compose default.
    pub fn from_env() -> Result<Self, DatabaseError> {
        let url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_string());
        Self::connect(&url)
    }

    pub fn connect(url: &str) -> Result<Self, DatabaseError> {
        let config: tokio_postgres::Config = url.parse().map_err(DatabaseError::InvalidUrl)?;
        Self::from_config(config)
    }

    pub fn from_config(config: tokio_postgres::Config) -> Result<Self, DatabaseError> {
        let manager = Manager::from_config(
            config,
            NoTls,
            ManagerConfig {
                recycling_method: RecyclingMethod::Fast,
            },
        );
        let pool = Pool::builder(manager).max_size(MAX_CONNECTIONS).build()?;
        Ok(Self { pool })
    }

    pub async fn client(&self) -> Result<Object, DatabaseError> {
        Ok(self.pool.get().await?)
    }

    /// Fails when the database cannot be reached; used once at startup.
    pub async fn check(&self) -> Result<(), DatabaseError> {
        self.client().await?.simple_query("select 1").await?;
        Ok(())
    }
}
