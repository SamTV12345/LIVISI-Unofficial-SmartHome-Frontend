//! The small OLED on the Heltec board. It shows at a glance whether the board is in the Wi-Fi and
//! talking to the gateway, how much it has heard, and how strong the last packet was — so the
//! screen is not simply black. It only reads the shared status below; it never changes behaviour.

use core::sync::atomic::{AtomicBool, AtomicI16, AtomicU32, Ordering};

use embassy_net::Stack;
use embassy_time::{Duration, Instant, Timer};
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::FONT_6X10;
use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::prelude::*;
use embedded_graphics::text::{Baseline, Text, TextStyleBuilder};
use esp_hal::Blocking;
use esp_hal::i2c::master::I2c;
use log::warn;
use ssd1306::mode::DisplayConfig;
use ssd1306::rotation::DisplayRotation;
use ssd1306::size::DisplaySize128x64;
use ssd1306::{I2CDisplayInterface, Ssd1306};

use crate::receiver;

/// `i16::MIN` means "no packet heard yet", like the receiver's own silence value.
const NO_SIGNAL: i16 = i16::MIN;

static HEARD: AtomicU32 = AtomicU32::new(0);
static LAST_DBM: AtomicI16 = AtomicI16::new(NO_SIGNAL);
static WIFI_UP: AtomicBool = AtomicBool::new(false);
static GATEWAY_UP: AtomicBool = AtomicBool::new(false);

/// The receiver calls this for every packet it keeps.
pub fn heard(dbm: i16) {
    HEARD.fetch_add(1, Ordering::Relaxed);
    LAST_DBM.store(dbm, Ordering::Relaxed);
}

/// The uplink calls these as the two connections come and go.
pub fn wifi(up: bool) {
    WIFI_UP.store(up, Ordering::Relaxed);
}

pub fn gateway(up: bool) {
    GATEWAY_UP.store(up, Ordering::Relaxed);
}

/// Redrawn once a second; a slow I2C write never blocks anything that matters.
const REDRAW_EVERY: Duration = Duration::from_secs(1);

#[embassy_executor::task]
pub async fn show(i2c: I2c<'static, Blocking>, stack: Stack<'static>) {
    let interface = I2CDisplayInterface::new(i2c);
    let mut display = Ssd1306::new(interface, DisplaySize128x64, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();
    if display.init().is_err() {
        warn!("The OLED does not answer; carrying on without it.");
        return;
    }
    let font = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    let from_top = TextStyleBuilder::new().baseline(Baseline::Top).build();
    loop {
        let text = screen(&stack);
        let _ = display.clear(BinaryColor::Off);
        let _ = Text::with_text_style(&text, Point::new(0, 0), font, from_top).draw(&mut display);
        let _ = display.flush();
        Timer::after(REDRAW_EVERY).await;
    }
}

/// `"up"` or `"--"` for a connection flag.
fn up_down(up: bool) -> &'static str {
    if up { "up" } else { "--" }
}

/// Six short lines, each at most 21 characters wide (128 px / the 6-px font).
fn screen(stack: &Stack<'static>) -> alloc::string::String {
    let wifi = up_down(WIFI_UP.load(Ordering::Relaxed));
    let gateway = up_down(GATEWAY_UP.load(Ordering::Relaxed));
    let ip = match stack.config_v4() {
        Some(config) => alloc::format!("{}", config.address.address()),
        None => alloc::string::String::from("--"),
    };
    let last = LAST_DBM.load(Ordering::Relaxed);
    let rssi = if last == NO_SIGNAL {
        alloc::string::String::from("--")
    } else {
        alloc::format!("{last}dBm")
    };
    alloc::format!(
        "LIVISI RX v{}\nWiFi: {}\nIP: {}\nGW: {}\nPkts:{} Lost:{}\nRSSI:{} {}",
        env!("CARGO_PKG_VERSION"),
        wifi,
        ip,
        gateway,
        HEARD.load(Ordering::Relaxed),
        receiver::lost(),
        rssi,
        uptime(Instant::now().as_secs()),
    )
}

/// Compact uptime, e.g. `3s`, `5m`, `2h07m`, `4d`.
fn uptime(seconds: u64) -> alloc::string::String {
    if seconds < 60 {
        alloc::format!("{seconds}s")
    } else if seconds < 3600 {
        alloc::format!("{}m", seconds / 60)
    } else if seconds < 86400 {
        alloc::format!("{}h{:02}m", seconds / 3600, (seconds % 3600) / 60)
    } else {
        alloc::format!("{}d", seconds / 86400)
    }
}
