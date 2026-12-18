//! A store in memory, for the tests of this crate.

use std::collections::HashMap;
use std::sync::Mutex;

use livisi_exposure::application::{ProtocolStore, StoreError};
use livisi_exposure::domain::Protocol;

#[derive(Default)]
pub(crate) struct Memory(Mutex<HashMap<String, Vec<u8>>>);

// The port is an `async_trait`, so the test double is written the way that trait expects.
#[::async_trait::async_trait]
impl ProtocolStore for Memory {
    async fn load(&self, _protocol: &Protocol, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.0.lock().unwrap().get(key).cloned())
    }
    async fn store(&self, _protocol: &Protocol, key: &str, value: &[u8]) -> Result<(), StoreError> {
        self.0
            .lock()
            .unwrap()
            .insert(key.to_owned(), value.to_vec());
        Ok(())
    }
    async fn remove(&self, _protocol: &Protocol, key: &str) -> Result<(), StoreError> {
        self.0.lock().unwrap().remove(key);
        Ok(())
    }
}
