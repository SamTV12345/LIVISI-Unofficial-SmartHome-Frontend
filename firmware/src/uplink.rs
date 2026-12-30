//! The way to the gateway: into the Wi-Fi, through the door with the key, and then hand over what
//! was heard. The board calls the gateway, never the other way round, so it has no open port.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use embassy_futures::select::{Either, select};
use embassy_net::dns::DnsQueryType;
use embassy_net::tcp::{TcpReader, TcpSocket};
use embassy_net::{Runner, Stack};
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_sync::mutex::Mutex;
use embassy_time::{Duration, Instant, Ticker, Timer};
use embedded_io_async::{Read, Write};
use esp_hal::rng::Rng;
use esp_hal::time::Duration as ScanTime;
use esp_radio::wifi::scan::{ScanConfig, ScanTypeConfig};
use esp_radio::wifi::sta::{ScanMethod, StationConfig};
use esp_radio::wifi::{AuthenticationMethodConfig, Config, Interface, WifiController};
use livisi_radio::link::{Command, Knock, Link, Message, announced, framed};
use log::{info, warn};

use crate::receiver::{self, PACKETS};
use crate::settings::Settings;

const TRY_AGAIN: Duration = Duration::from_secs(5);
const SAY_ALIVE: Duration = Duration::from_secs(10);
/// When the gateway does not confirm for so long, the connection is dead.
const PATIENCE: Duration = Duration::from_secs(20);
/// In steps of 0.25 dBm. The library starts with 20 (5 dBm), too quiet for an access point that is
/// a floor away. Above about 65 some boards fail to authenticate.
const WIFI_POWER: i8 = 60;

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
    if let Err(error) = wifi.set_max_tx_power(WIFI_POWER) {
        warn!("The Wi-Fi stays at its low power: {error:?}");
    }
    loop {
        match wifi.connect_async().await {
            Ok(_) => {
                info!("In the Wi-Fi.");
                crate::display::wifi(true);
                let reason = wifi.wait_for_disconnect_async().await;
                crate::display::wifi(false);
                warn!("The Wi-Fi is gone: {reason:?}");
            }
            Err(error) => {
                warn!("Could not get into the Wi-Fi: {error:?}");
                look_around(&mut wifi).await;
            }
        }
        Timer::after(TRY_AGAIN).await;
    }
}

/// Says which networks the board hears: it tells a wrong name, a wrong band and a weak signal
/// apart. It stays longer on each channel than the search before connecting does.
async fn look_around(wifi: &mut WifiController<'static>) {
    let search = ScanConfig::default()
        .with_scan_type(ScanTypeConfig::Active {
            min: ScanTime::from_millis(100),
            max: ScanTime::from_millis(300),
        })
        .with_max(15);
    match wifi.scan_async(&search).await {
        Ok(networks) if networks.is_empty() => warn!("The board hears no Wi-Fi at all."),
        Ok(networks) => {
            for network in networks {
                info!(
                    "Hears {:?} on channel {}, {} dBm, {:?}",
                    network.ssid, network.channel, network.signal_strength, network.auth_method
                );
            }
        }
        Err(error) => warn!("Could not look for networks: {error:?}"),
    }
}

fn wifi_config(settings: Settings) -> Result<Config, &'static str> {
    let name = settings.wifi.try_into();
    let password = settings.password.try_into();
    let station = StationConfig::default()
        .with_ssid(name.map_err(|_| "The name of the Wi-Fi is not possible.")?)
        .with_authentication(AuthenticationMethodConfig::Wpa2Personal(
            password.map_err(|_| "The password of the Wi-Fi is not possible.")?,
        ))
        // All channels, and then the strongest: the quick search takes the first access point with
        // the name, however weak it is.
        .with_scan_method(ScanMethod::AllChannels);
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
        crate::display::gateway(false);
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
    let link = enter(socket, settings).await?;
    info!("Connected to the gateway.");
    crate::display::gateway(true);

    // The board now also listens on the connection: the gateway can send a command
    // to put a frame on air (inclusion). Reading and writing run as two loops on the
    // two halves of the socket, so a slow read never cancels a send and vice versa;
    // the link is shared between them (its two directions have their own keys). The
    // read loop drives each read to completion, so the stream never desyncs.
    let (mut reader, mut writer) = socket.split();
    let link = Mutex::<NoopRawMutex, Link>::new(link);

    let uplink = async {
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
            let sealed = match link.lock().await.seal(&message) {
                Ok(sealed) => sealed,
                Err(_) => return String::from("sealing failed"),
            };
            if let Err(reason) = send(&mut writer, &sealed).await {
                return reason;
            }
        }
    };

    let downlink = async {
        loop {
            let part = match read_part(&mut reader).await {
                Ok(part) => part,
                Err(reason) => return reason,
            };
            let command = match link.lock().await.open_command(&part) {
                Ok(command) => command,
                Err(_) => return String::from("a command could not be read"),
            };
            match command {
                Command::Transmit { raw } => {
                    // Wait for room rather than drop. A NetworkAccept goes out as five
                    // CORESTACK fragments but the send queue holds fewer, so try_send would
                    // lose the last fragment and the device could never reassemble the
                    // accept — it would keep sending inclusion requests. Backpressure here
                    // lets the hearing loop drain the queue between fragments.
                    receiver::TO_SEND.send(raw).await;
                }
            }
        }
    };

    match select(uplink, downlink).await {
        Either::First(reason) | Either::Second(reason) => Err(reason),
    }
}

/// Reads one length-prefixed part the gateway sent.
async fn read_part(reader: &mut TcpReader<'_>) -> Result<Vec<u8>, String> {
    let gone = |error| alloc::format!("the gateway stopped sending ({error:?})");
    let mut length = [0; 2];
    reader.read_exact(&mut length).await.map_err(gone)?;
    let mut body = vec![0; announced(length).map_err(|_| "a part has a bad length")?];
    reader.read_exact(&mut body).await.map_err(gone)?;
    Ok(body)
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

async fn send<W: Write>(writer: &mut W, part: &[u8]) -> Result<(), String> {
    let failed = |error| alloc::format!("it does not take anything any more ({error:?})");
    writer.write_all(&framed(part)).await.map_err(failed)?;
    writer.flush().await.map_err(failed)
}
