//! The way to the gateway: into the Wi-Fi, through the door with the key, and then hand over what
//! was heard. The board calls the gateway, never the other way round, so it has no open port.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use embassy_futures::select::{Either, select};
use embassy_net::dns::DnsQueryType;
use embassy_net::tcp::TcpSocket;
use embassy_net::{Runner, Stack};
use embassy_time::{Duration, Instant, Ticker, Timer};
use embedded_io_async::{Read, Write};
use esp_hal::rng::Rng;
use esp_radio::wifi::sta::StationConfig;
use esp_radio::wifi::{AuthenticationMethodConfig, Config, Interface, WifiController};
use livisi_radio::link::{Knock, Link, Message, announced, framed};
use log::{info, warn};

use crate::receiver::{self, PACKETS};
use crate::settings::Settings;

const TRY_AGAIN: Duration = Duration::from_secs(5);
const SAY_ALIVE: Duration = Duration::from_secs(10);
/// When the gateway does not confirm for so long, the connection is dead.
const PATIENCE: Duration = Duration::from_secs(20);

fn entropy(bytes: &mut [u8]) {
    Rng::new().read(bytes);
}

/// `host:port`
pub fn split_address(address: &str) -> Option<(&str, u16)> {
    let (host, port) = address.rsplit_once(':')?;
    let port = port.parse().ok().filter(|port| *port != 0)?;
    (!host.is_empty()).then_some((host, port))
}

#[embassy_executor::task]
pub async fn run_network(mut network: Runner<'static, Interface>) {
    network.run().await
}

#[embassy_executor::task]
pub async fn stay_in_wifi(mut wifi: WifiController<'static>, settings: Settings) {
    let config = match wifi_config(settings) {
        Ok(config) => config,
        Err(reason) => {
            warn!("{reason} Type 'setup' to change it.");
            return;
        }
    };
    if let Err(error) = wifi.set_config(&config) {
        warn!("The Wi-Fi does not take the settings: {error:?}");
        return;
    }
    loop {
        match wifi.connect_async().await {
            Ok(_) => {
                info!("In the Wi-Fi.");
                let reason = wifi.wait_for_disconnect_async().await;
                warn!("The Wi-Fi is gone: {reason:?}");
            }
            Err(error) => warn!("Could not get into the Wi-Fi: {error:?}"),
        }
        Timer::after(TRY_AGAIN).await;
    }
}

fn wifi_config(settings: Settings) -> Result<Config, &'static str> {
    let name = settings.wifi.try_into();
    let password = settings.password.try_into();
    let station = StationConfig::default()
        .with_ssid(name.map_err(|_| "The name of the Wi-Fi is not possible.")?)
        .with_authentication(AuthenticationMethodConfig::Wpa2Personal(
            password.map_err(|_| "The password of the Wi-Fi is not possible.")?,
        ));
    Ok(Config::Station(station))
}

#[embassy_executor::task]
pub async fn hand_over(stack: Stack<'static>, settings: Settings) {
    let (mut incoming, mut outgoing) = (vec![0; 2048], vec![0; 4096]);
    loop {
        stack.wait_config_up().await;
        let mut socket = TcpSocket::new(stack, &mut incoming, &mut outgoing);
        socket.set_timeout(Some(PATIENCE));
        let Err(reason) = talk(stack, &mut socket, &settings).await;
        warn!("No connection to the gateway: {reason}");
        socket.abort();
        Timer::after(TRY_AGAIN).await;
    }
}

/// Runs until something goes wrong; returns what.
async fn talk(
    stack: Stack<'static>,
    socket: &mut TcpSocket<'_>,
    settings: &Settings,
) -> Result<core::convert::Infallible, String> {
    let (host, port) = split_address(&settings.gateway).ok_or("the address is not one")?;
    let addresses = stack
        .dns_query(host, DnsQueryType::A)
        .await
        .map_err(|error| alloc::format!("{host} is not known ({error:?})"))?;
    let address = *addresses.first().ok_or("the name has no address")?;
    socket
        .connect((address, port))
        .await
        .map_err(|error| alloc::format!("{address}:{port} does not answer ({error:?})"))?;
    let mut link = enter(socket, settings).await?;
    info!("Connected to the gateway.");

    let mut alive = Ticker::every(SAY_ALIVE);
    loop {
        let message = match select(PACKETS.receive(), alive.next()).await {
            Either::First(packet) => Message::Heard {
                age_ms: packet.heard_at.elapsed().as_millis() as u32,
                dbm: packet.dbm,
                raw: packet.raw,
            },
            Either::Second(()) => Message::Alive {
                uptime_s: Instant::now().as_secs() as u32,
                strongest_dbm: receiver::take_strongest(),
                lost: receiver::lost(),
            },
        };
        let sealed = link.seal(&message).map_err(|_| "sealing failed")?;
        send(socket, &sealed).await?;
    }
}

async fn enter(socket: &mut TcpSocket<'_>, settings: &Settings) -> Result<Link, String> {
    let wrong_key = "it does not accept the key";
    let (knock, first) = Knock::new(&settings.key, entropy).map_err(|_| wrong_key)?;
    send(socket, &first).await?;
    let mut length = [0; 2];
    socket
        .read_exact(&mut length)
        .await
        .map_err(|_| wrong_key)?;
    let mut answer: Vec<u8> = vec![0; announced(length).map_err(|_| wrong_key)?];
    socket
        .read_exact(&mut answer)
        .await
        .map_err(|_| wrong_key)?;
    Ok(knock.answered(&answer).map_err(|_| wrong_key)?)
}

async fn send(socket: &mut TcpSocket<'_>, part: &[u8]) -> Result<(), String> {
    let failed = |error| alloc::format!("it does not take anything any more ({error:?})");
    socket.write_all(&framed(part)).await.map_err(failed)?;
    socket.flush().await.map_err(failed)
}
