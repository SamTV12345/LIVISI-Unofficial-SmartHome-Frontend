//! A LIVISI motion detector only counts: it tells that something moved, never that it is quiet
//! again. The other ecosystems know a state instead, so a movement counts for a while.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

/// How long a movement counts. Each further one starts it anew.
pub(crate) const HOLD: Duration = Duration::from_secs(60);

/// When each detector last saw something move, by the clock of the gateway.
#[derive(Clone, Default)]
pub(crate) struct Movements(Arc<Mutex<HashMap<String, Instant>>>);

impl Movements {
    pub(crate) fn saw(&self, device: &str) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(device.to_owned(), Instant::now());
    }

    pub(crate) fn recent(&self, device: &str) -> bool {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(device)
            .is_some_and(|seen| seen.elapsed() < HOLD)
    }
}
