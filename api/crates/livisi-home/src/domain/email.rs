use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct EmailResponse {
    pub result: String,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct EmailAPI {
    server_address: String,
    server_port_number: i32,
    email_username: String,
    email_password: String,
    recipient_list: Vec<String>,
    notifications_device_unreachable: bool,
    notification_device_low_battery: bool,
}
