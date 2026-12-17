//! Matter keeps its pairings and settings as small blobs under a number. They go to the
//! database of the gateway, so they survive a restart without a directory of files.

use std::sync::Arc;

use livisi_exposure::application::ProtocolStore;
use livisi_exposure::domain::Protocol;
use rs_matter::error::{Error, ErrorCode};
use rs_matter::persist::KvBlobStore;
use tokio::runtime::Handle;

/// A [`KvBlobStore`] on the gateway's [`ProtocolStore`]. Matter asks synchronously, from a thread
/// of its own, so each call waits for the database on the gateway's runtime.
pub struct DatabaseKv {
    store: Arc<dyn ProtocolStore>,
    protocol: Protocol,
    runtime: Handle,
}

impl DatabaseKv {
    pub fn new(store: Arc<dyn ProtocolStore>, protocol: Protocol, runtime: Handle) -> Self {
        Self {
            store,
            protocol,
            runtime,
        }
    }
}

pub fn key_name(key: u16) -> String {
    format!("kv-{key:04x}")
}

fn failed(error: livisi_exposure::application::StoreError) -> Error {
    log::error!("Matter state could not be kept: {}", error.0);
    ErrorCode::StdIoError.into()
}

impl KvBlobStore for DatabaseKv {
    fn load<'a>(&mut self, key: u16, buf: &'a mut [u8]) -> Result<Option<&'a [u8]>, Error> {
        let loaded = self
            .runtime
            .block_on(self.store.load(&self.protocol, &key_name(key)))
            .map_err(failed)?;
        let Some(blob) = loaded else {
            return Ok(None);
        };
        let target = buf.get_mut(..blob.len()).ok_or(ErrorCode::NoSpace)?;
        target.copy_from_slice(&blob);
        Ok(Some(&*target))
    }

    fn store(&mut self, key: u16, data: &[u8], _buf: &mut [u8]) -> Result<(), Error> {
        self.runtime
            .block_on(self.store.store(&self.protocol, &key_name(key), data))
            .map_err(failed)
    }

    fn remove(&mut self, key: u16, _buf: &mut [u8]) -> Result<(), Error> {
        self.runtime
            .block_on(self.store.remove(&self.protocol, &key_name(key)))
            .map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn blobs_are_kept_by_key_and_missing_ones_are_none() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let mut kv = DatabaseKv::new(
            Arc::new(Memory::default()),
            Protocol::new("matter").unwrap(),
            runtime.handle().clone(),
        );
        let mut buf = [0u8; 16];
        assert_eq!(kv.load(7, &mut buf).unwrap(), None);
        kv.store(7, &[1, 2, 3], &mut buf).unwrap();
        assert_eq!(kv.load(7, &mut buf).unwrap(), Some(&[1u8, 2, 3][..]));
        kv.remove(7, &mut buf).unwrap();
        assert_eq!(kv.load(7, &mut buf).unwrap(), None);
    }

    #[test]
    fn a_blob_that_does_not_fit_the_buffer_is_an_error_not_a_cut_off_blob() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let mut kv = DatabaseKv::new(
            Arc::new(Memory::default()),
            Protocol::new("matter").unwrap(),
            runtime.handle().clone(),
        );
        let mut big = [0u8; 4];
        kv.store(1, &[1, 2, 3, 4, 5, 6], &mut big).unwrap();
        assert!(kv.load(1, &mut big).is_err());
    }

    #[test]
    fn key_names_are_stable() {
        assert_eq!(key_name(0x1010), "kv-1010");
    }

    #[derive(Default)]
    struct Memory(Mutex<HashMap<String, Vec<u8>>>);

    // The port is an `async_trait`, so the test double is written the way that trait expects.
    #[::async_trait::async_trait]
    impl ProtocolStore for Memory {
        async fn load(
            &self,
            _protocol: &Protocol,
            key: &str,
        ) -> Result<Option<Vec<u8>>, livisi_exposure::application::StoreError> {
            Ok(self.0.lock().unwrap().get(key).cloned())
        }
        async fn store(
            &self,
            _protocol: &Protocol,
            key: &str,
            value: &[u8],
        ) -> Result<(), livisi_exposure::application::StoreError> {
            self.0
                .lock()
                .unwrap()
                .insert(key.to_owned(), value.to_vec());
            Ok(())
        }
        async fn remove(
            &self,
            _protocol: &Protocol,
            key: &str,
        ) -> Result<(), livisi_exposure::application::StoreError> {
            self.0.lock().unwrap().remove(key);
            Ok(())
        }
    }
}
