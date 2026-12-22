//! What the board has to know to reach the gateway. It is entered once over USB and stays in the
//! flash of the board; it is in no repository and in no program file.

use alloc::string::String;

use crc::{CRC_32_ISCSI, Crc};
use esp_hal::peripherals::FLASH;
use esp_storage::FlashStorage;
use livisi_radio::link::Key;
use serde::{Deserialize, Serialize};

/// The start of the partition `nvs` in the usual layout. Nothing else uses it.
const ADDRESS: u32 = 0x9000;
const SPACE: usize = 512;
const CHECKSUM: Crc<u32> = Crc::<u32>::new(&CRC_32_ISCSI);

#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    pub wifi: String,
    pub password: String,
    /// Address and port, like `10.0.0.5:5542`.
    pub gateway: String,
    pub key: Key,
}

pub struct Store(FlashStorage<'static>);

impl Store {
    pub fn new(flash: FLASH<'static>) -> Self {
        Self(FlashStorage::new(flash))
    }

    pub fn load(&mut self) -> Option<Settings> {
        let mut bytes = [0; SPACE];
        self.0.read(ADDRESS, &mut bytes).ok()?;
        postcard::from_bytes_crc32(&bytes, CHECKSUM.digest()).ok()
    }

    /// Fails when the settings are too long or the flash is broken.
    pub fn save(&mut self, settings: &Settings) -> Result<(), ()> {
        let mut bytes = [0; SPACE];
        postcard::to_slice_crc32(settings, &mut bytes, CHECKSUM.digest()).map_err(|_| ())?;
        self.0.write(ADDRESS, &bytes).map_err(|_| ())
    }
}
