//! Listens to the devices and keeps what it hears until it can be handed over.

use alloc::vec::Vec;
use core::sync::atomic::{AtomicI16, AtomicU32, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Instant, Timer};
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_hal::Blocking;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Input, Output};
use esp_hal::spi::master::Spi;
use livisi_radio::frame;
use log::{error, info};
use sx1262::{Error, Listening, Sx1262};

pub type Chip = Sx1262<
    ExclusiveDevice<Spi<'static, Blocking>, Output<'static>, Delay>,
    Input<'static>,
    Output<'static>,
    Delay,
>;

pub struct Packet {
    pub heard_at: Instant,
    pub dbm: i16,
    pub raw: Vec<u8>,
}

const KEPT_PACKETS: usize = 64;
/// Much shorter than a recording, which takes some 200 ms (the full `RAW_LEN` window).
const LOOK_EVERY: Duration = Duration::from_millis(2);
const SILENCE: i16 = i16::MIN;

pub static PACKETS: Channel<CriticalSectionRawMutex, Packet, KEPT_PACKETS> = Channel::new();
/// Frames the gateway asked the board to put on air (e.g. a NetworkAccept during
/// inclusion). The hearing loop sends them between looks and then listens again.
pub static TO_SEND: Channel<CriticalSectionRawMutex, Vec<u8>, 4> = Channel::new();
static LOST: AtomicU32 = AtomicU32::new(0);
static STRONGEST: AtomicI16 = AtomicI16::new(SILENCE);

pub fn lost() -> u32 {
    LOST.load(Ordering::Relaxed)
}

/// The strongest signal since the last time somebody asked.
pub fn take_strongest() -> i16 {
    STRONGEST.swap(SILENCE, Ordering::Relaxed)
}

#[embassy_executor::task]
pub async fn hear(mut chip: Chip) {
    let settings = Listening {
        frequency_hz: frame::FREQUENCY_HZ,
        bits_per_second: frame::BITS_PER_SECOND,
        deviation_hz: frame::DEVIATION_HZ,
        sync: frame::PREAMBLE,
    };
    loop {
        match chip.listen(&settings, frame::RAW_LEN as u8) {
            Ok(()) => {
                info!("Listening at {} Hz.", settings.frequency_hz);
                let error = listen(&mut chip, &settings).await;
                error!("The radio chip failed: {error:?}");
            }
            Err(error) => error!("The radio chip does not start: {error:?}"),
        }
        Timer::after_secs(5).await;
    }
}

async fn listen(chip: &mut Chip, settings: &Listening) -> Error {
    let mut raw = [0; frame::RAW_LEN];
    loop {
        // Put on air whatever the gateway asked for, then go back to receiving.
        while let Ok(outgoing) = TO_SEND.try_receive() {
            info!("Sending {} bytes on air.", outgoing.len());
            if let Err(error) = chip.transmit(&outgoing) {
                return error;
            }
            if let Err(error) = chip.listen(settings, frame::RAW_LEN as u8) {
                return error;
            }
        }
        match look(chip, &mut raw) {
            Ok(Some(dbm)) if frame::is_packet(&raw) => keep(Packet {
                heard_at: Instant::now(),
                dbm,
                raw: raw.to_vec(),
            }),
            Ok(_) => {}
            Err(error) => return error,
        }
        Timer::after(LOOK_EVERY).await;
    }
}

fn look(chip: &mut Chip, raw: &mut [u8]) -> Result<Option<i16>, Error> {
    STRONGEST.fetch_max(chip.signal()?, Ordering::Relaxed);
    chip.received(raw)
}

/// When there is no more room, the oldest packet has to go.
fn keep(packet: Packet) {
    info!(
        "Heard something, {} dBm, readable packets: {}",
        packet.dbm,
        frame::packets(&packet.raw).len()
    );
    crate::display::heard(packet.dbm);
    if PACKETS.is_full() && PACKETS.try_receive().is_ok() {
        LOST.fetch_add(1, Ordering::Relaxed);
    }
    let _ = PACKETS.try_send(packet);
}
