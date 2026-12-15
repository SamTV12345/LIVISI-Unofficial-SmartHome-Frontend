use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct USBStatus {
    pub external_storage: bool,
}
