//! A radio receiver for the gateway, on a Heltec WiFi LoRa 32 V3. It hears what the devices of the
//! home send at 868.3 MHz and hands it over as it is. It never sends anything on that frequency.
#![no_std]
#![no_main]

extern crate alloc;

mod console;
mod display;
mod receiver;
mod settings;
mod uplink;

use embassy_executor::Spawner;
use embassy_net::StackResources;
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig};
use esp_hal::i2c::master::{Config as I2cConfig, I2c};
use esp_hal::rng::Rng;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::Rate;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::uart::{Config as UartConfig, UartRx};
use esp_radio::wifi::{Interface, WifiController};
use log::{LevelFilter, info};
use static_cell::StaticCell;

use crate::settings::Store;

esp_bootloader_esp_idf::esp_app_desc!();

#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    esp_println::logger::init_logger(LevelFilter::Info);
    let board = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 73744);
    esp_alloc::heap_allocator!(size: 96 * 1024);
    let timers = TimerGroup::new(board.TIMG0);
    esp_rtos::start(timers.timer0, board.FROM_CPU_INTR0);
    info!("Receiver {}", env!("CARGO_PKG_VERSION"));

    let mut keyboard = UartRx::new(board.UART0, UartConfig::default())
        .expect("the usual speed is possible")
        .with_rx(board.GPIO44)
        .into_async();
    let mut store = Store::new(board.FLASH);
    let settings = match store.load() {
        Some(settings) => settings,
        None => console::ask(&mut keyboard, &mut store).await,
    };

    let spi = Spi::new(
        board.SPI2,
        SpiConfig::default().with_frequency(Rate::from_mhz(8)),
    )
    .expect("the chip's speed is possible")
    .with_sck(board.GPIO9)
    .with_mosi(board.GPIO10)
    .with_miso(board.GPIO11);
    let select = Output::new(board.GPIO8, Level::High, OutputConfig::default());
    let chip = receiver::Chip::new(
        ExclusiveDevice::new(spi, select, Delay::new()).expect("the pin can be set"),
        Input::new(board.GPIO13, InputConfig::default()),
        Output::new(board.GPIO12, Level::High, OutputConfig::default()),
        Delay::new(),
    );

    let wifi = WifiController::new(board.WIFI, Default::default()).expect("the Wi-Fi starts");
    // With the Wi-Fi on, the chip's random numbers come from the noise of its radio.
    let random = Rng::new();
    let seed = u64::from(random.random()) << 32 | u64::from(random.random());
    static SOCKETS: StaticCell<StackResources<4>> = StaticCell::new();
    let (stack, network) = embassy_net::new(
        Interface::station(),
        embassy_net::Config::dhcpv4(Default::default()),
        SOCKETS.init(StackResources::new()),
        seed,
    );

    // The OLED on the Heltec V3 is powered through Vext (GPIO36, low turns it on) and sits on I2C
    // (SDA GPIO17, SCL GPIO18) with its reset on GPIO21. Keep the two pins owned so they hold.
    let _oled_power = Output::new(board.GPIO36, Level::Low, OutputConfig::default());
    let mut oled_reset = Output::new(board.GPIO21, Level::Low, OutputConfig::default());
    let wait = Delay::new();
    wait.delay_millis(20);
    oled_reset.set_high();
    wait.delay_millis(20);
    let display = I2c::new(
        board.I2C0,
        I2cConfig::default().with_frequency(Rate::from_khz(400)),
    )
    .expect("the I2C speed is possible")
    .with_sda(board.GPIO17)
    .with_scl(board.GPIO18);

    spawner.spawn(receiver::hear(chip).expect("it is started once"));
    spawner.spawn(display::show(display, stack).expect("it is started once"));
    spawner.spawn(uplink::run_network(network).expect("it is started once"));
    spawner.spawn(uplink::stay_in_wifi(wifi, settings.clone()).expect("it is started once"));
    spawner.spawn(uplink::hand_over(stack, settings).expect("it is started once"));

    info!("Type 'setup' and Enter to change the settings.");
    loop {
        if console::read_line(&mut keyboard, console::Echo::Shown).await == "setup" {
            console::ask(&mut keyboard, &mut store).await;
            esp_hal::system::software_reset();
        }
    }
}
