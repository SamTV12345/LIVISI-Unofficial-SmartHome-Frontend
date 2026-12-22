//! Asks for the settings over the USB cable.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use esp_hal::Async;
use esp_hal::uart::UartRx;
use esp_println::{print, println};
use livisi_radio::link::Key;

use crate::settings::{Settings, Store};
use crate::uplink::split_address;

pub type Keyboard = UartRx<'static, Async>;

#[derive(Clone, Copy, PartialEq)]
pub enum Echo {
    Shown,
    /// For what nobody should read over a shoulder.
    Stars,
}

const LONGEST_LINE: usize = 128;
const BACKSPACE: [u8; 2] = [0x08, 0x7F];

/// Reads until Enter. The other side of the cable does not show what is typed, so this does.
pub async fn read_line(keyboard: &mut Keyboard, echo: Echo) -> String {
    let mut line = Vec::new();
    loop {
        let mut byte = [0];
        if keyboard.read_async(&mut byte).await.is_err() {
            continue;
        }
        match byte[0] {
            // Some terminals send both; the second one is then an empty line, which nobody minds.
            b'\r' | b'\n' if line.is_empty() => {}
            b'\r' | b'\n' => {
                println!();
                return String::from_utf8_lossy(&line).trim().to_string();
            }
            byte if BACKSPACE.contains(&byte) => {
                if line.pop().is_some() {
                    print!("\u{8} \u{8}");
                }
            }
            byte if byte >= b' ' && line.len() < LONGEST_LINE => {
                line.push(byte);
                if echo == Echo::Stars {
                    print!("*");
                } else if byte.is_ascii() {
                    print!("{}", char::from(byte));
                }
            }
            _ => {}
        }
    }
}

async fn question(keyboard: &mut Keyboard, text: &str, echo: Echo) -> String {
    print!("{text}: ");
    read_line(keyboard, echo).await
}

/// Asks for everything and keeps it.
pub async fn ask(keyboard: &mut Keyboard, store: &mut Store) -> Settings {
    loop {
        println!("\nLIVISI receiver: settings");
        let wifi = question(keyboard, "Name of the Wi-Fi (2.4 GHz)", Echo::Shown).await;
        let password = question(keyboard, "Password of the Wi-Fi", Echo::Stars).await;
        let gateway = loop {
            let text = "Address of the gateway, like 10.0.0.5:5542";
            let address = question(keyboard, text, Echo::Shown).await;
            if split_address(&address).is_some() {
                break address;
            }
            println!("That is not an address with a port.");
        };
        let key = loop {
            let text = "Key (in the gateway under Settings, Radio receiver)";
            match Key::from_text(&question(keyboard, text, Echo::Stars).await) {
                Some(key) => break key,
                None => println!("The key has 64 characters, 0 to 9 and a to f."),
            }
        };
        let settings = Settings {
            wifi,
            password,
            gateway,
            key,
        };
        if store.save(&settings).is_ok() {
            println!("Saved.");
            return settings;
        }
        println!("The settings could not be saved. Once more, please.");
    }
}
