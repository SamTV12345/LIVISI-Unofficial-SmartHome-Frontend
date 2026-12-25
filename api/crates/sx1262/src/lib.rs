//! The SX1262 as a receiver for FSK packets. Checksum and whitening of the chip stay off: it hands
//! over what is on air, and whoever knows the packets makes sense of it. It can also send one
//! packet (see [`Sx1262::transmit`]), which the gateway needs to answer a device during inclusion.
//!
//! The commands are those of chapter 13 of the data sheet (DS.SX1261-2.W.APP).
#![cfg_attr(not(test), no_std)]

use embedded_hal::delay::DelayNs;
use embedded_hal::digital::{InputPin, OutputPin};
use embedded_hal::spi::{Operation, SpiDevice};

const CRYSTAL_HZ: u64 = 32_000_000;
/// 117.3 kHz: the narrowest filter that lets the whole signal of the devices through.
const BANDWIDTH_117_KHZ: u8 = 0x0B;
const NO_PULSE_SHAPING: u8 = 0;
const SYNC_WORD_REGISTER: u16 = 0x06C0;
const RX_GAIN_REGISTER: u16 = 0x08AC;
const BOOSTED_GAIN: u8 = 0x96;
const RX_DONE: u16 = 0x0002;
const TX_DONE: u16 = 0x0001;
const ALL_INTERRUPTS: u16 = 0xFFFF;
/// The part of the status that says what the chip is doing.
const CHIP_MODE: u8 = 0x70;
const RECEIVING: u8 = 0x50;
const WAIT_STEP_US: u32 = 10;
const LONGEST_WAIT_US: u32 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Spi,
    Pin,
    /// The chip did not get ready. Most likely it is not there.
    Busy,
    /// It is there but does not listen: its status, and the bits of `GetDeviceErrors`.
    Deaf {
        status: u8,
        errors: u16,
    },
}

/// Where the clock of the chip comes from. Boards differ, even between revisions.
#[derive(Clone, Copy)]
enum Clock {
    /// An oscillator that the chip has to switch on.
    Tcxo,
    Crystal,
}

pub struct Listening {
    pub frequency_hz: u32,
    pub bits_per_second: u32,
    pub deviation_hz: u32,
    pub sync: [u8; 2],
}

pub struct Sx1262<Spi, Busy, Reset, Delay> {
    spi: Spi,
    busy: Busy,
    reset: Reset,
    delay: Delay,
}

impl<Spi, Busy, Reset, Delay> Sx1262<Spi, Busy, Reset, Delay>
where
    Spi: SpiDevice,
    Busy: InputPin,
    Reset: OutputPin,
    Delay: DelayNs,
{
    pub fn new(spi: Spi, busy: Busy, reset: Reset, delay: Delay) -> Self {
        Self {
            spi,
            busy,
            reset,
            delay,
        }
    }

    /// Resets the chip and lets it listen for packets of `length` bytes, one after the other.
    pub fn listen(&mut self, settings: &Listening, length: u8) -> Result<(), Error> {
        match self.listen_with(Clock::Tcxo, settings, length) {
            Err(Error::Deaf { .. }) => self.listen_with(Clock::Crystal, settings, length),
            done => done,
        }
    }

    fn listen_with(&mut self, clock: Clock, settings: &Listening, length: u8) -> Result<(), Error> {
        self.reset.set_low().map_err(|_| Error::Pin)?;
        self.delay.delay_ms(2);
        self.reset.set_high().map_err(|_| Error::Pin)?;
        self.delay.delay_ms(10);

        self.command(&[0x80, 0x00])?; // SetStandby, on the internal oscillator
        self.command(&[0x07, 0x00, 0x00])?; // ClearDeviceErrors: without its crystal it woke up with one
        if let Clock::Tcxo = clock {
            self.command(&[0x97, 0x02, 0x00, 0x01, 0x40])?; // SetDio3AsTcxoCtrl: 1.8 V, 5 ms to settle
        }
        self.command(&[0x89, 0x7F])?; // Calibrate everything
        self.delay.delay_ms(5);
        self.command(&[0x96, 0x01])?; // SetRegulatorMode: DC-DC
        self.command(&[0x9D, 0x01])?; // SetDio2AsRfSwitchCtrl
        self.command(&[0x98, 0xD7, 0xDB])?; // CalibrateImage for 863 to 870 MHz
        self.command(&[0x8A, 0x00])?; // SetPacketType: FSK
        let [a, b, c, d] = steps(settings.frequency_hz).to_be_bytes();
        self.command(&[0x86, a, b, c, d])?; // SetRfFrequency
        self.command(&[0x8F, 0x00, 0x00])?; // SetBufferBaseAddress
        let [_, r1, r2, r3] = bit_time(settings.bits_per_second).to_be_bytes();
        let [_, d1, d2, d3] = steps(settings.deviation_hz).to_be_bytes();
        self.command(&[
            0x8B,
            r1,
            r2,
            r3,
            NO_PULSE_SHAPING,
            BANDWIDTH_117_KHZ,
            d1,
            d2,
            d3,
        ])?; // SetModulationParams
        self.command(&[
            0x8C, // SetPacketParams
            0x00, 0x20, // preamble, only for sending
            // 8 bits of preamble have to be heard. The devices send 32, and the sync word is found in
            // them as well: after silence, waiting for 16 is too long.
            0x04, 16,   // bits of the sync word
            0x00, // no address
            0x00, // always the same length
            length, 0x01, // no checksum
            0x00, // no whitening
        ])?;
        self.write_register(SYNC_WORD_REGISTER, &settings.sync)?;
        self.write_register(RX_GAIN_REGISTER, &[BOOSTED_GAIN])?;
        let [high, low] = RX_DONE.to_be_bytes();
        self.command(&[0x08, high, low, high, low, 0, 0, 0, 0])?; // SetDioIrqParams: on DIO1
        self.clear_interrupts()?;

        self.command(&[0x82, 0xFF, 0xFF, 0xFF])?; // SetRx, without an end
        self.delay.delay_ms(10);
        let mut status = [0];
        self.query(&[0xC0], &mut status)?; // GetStatus
        if status[0] & CHIP_MODE == RECEIVING {
            return Ok(());
        }
        let mut errors = [0; 3];
        self.query(&[0x17], &mut errors)?; // GetDeviceErrors
        Err(Error::Deaf {
            status: status[0],
            errors: u16::from_be_bytes([errors[1], errors[2]]),
        })
    }

    /// The packet that came in, if there is one, and how strong it was in dBm.
    pub fn received(&mut self, packet: &mut [u8]) -> Result<Option<i16>, Error> {
        let mut interrupts = [0; 3];
        self.query(&[0x12], &mut interrupts)?; // GetIrqStatus
        if u16::from_be_bytes([interrupts[1], interrupts[2]]) & RX_DONE == 0 {
            return Ok(None);
        }
        self.clear_interrupts()?;
        let mut status = [0; 4];
        self.query(&[0x14], &mut status)?; // GetPacketStatus: status, errors, at the sync word, average
        let mut buffer = [0; 3];
        self.query(&[0x13], &mut buffer)?; // GetRxBufferStatus: status, length, start
        self.query(&[0x1E, buffer[2], 0x00], packet)?; // ReadBuffer
        Ok(Some(dbm(status[2])))
    }

    /// Sends one packet on air and waits until it is out. Call it after [`listen`]
    /// has set the frequency, modulation and sync word (they are kept through the
    /// standby this uses); the chip is left in standby, so call [`listen`] again to
    /// go back to receiving. `packet` is at most 255 bytes.
    ///
    /// [`listen`]: Self::listen
    pub fn transmit(&mut self, packet: &[u8]) -> Result<(), Error> {
        debug_assert!(packet.len() <= 255, "a packet is at most 255 bytes");
        let length = packet.len() as u8;
        self.command(&[0x80, 0x00])?; // SetStandby, on the internal oscillator
        self.command(&[
            0x8C, // SetPacketParams: as for listening, but this packet's length
            0x00, 0x20, // preamble to send
            0x04, 16,   // bits of the sync word
            0x00, // no address
            0x00, // always the same length
            length, 0x01, // no checksum
            0x00, // no whitening
        ])?;
        self.command(&[0x8F, 0x00, 0x00])?; // SetBufferBaseAddress
        self.write_buffer(packet)?;
        // +14 dBm (25 mW): the most the 868 MHz band allows here, and the config the
        // data sheet gives for it on the SX1262.
        self.command(&[0x95, 0x02, 0x02, 0x00, 0x01])?; // SetPaConfig
        self.command(&[0x8E, 0x0E, 0x04])?; // SetTxParams: +14 dBm, 200 us ramp
        let [high, low] = TX_DONE.to_be_bytes();
        self.command(&[0x08, high, low, high, low, 0, 0, 0, 0])?; // SetDioIrqParams: on DIO1
        self.clear_interrupts()?;
        self.command(&[0x83, 0x00, 0x00, 0x00])?; // SetTx, without a timeout
        for _ in 0..LONGEST_WAIT_US / WAIT_STEP_US {
            let mut interrupts = [0; 3];
            self.query(&[0x12], &mut interrupts)?; // GetIrqStatus
            if u16::from_be_bytes([interrupts[1], interrupts[2]]) & TX_DONE != 0 {
                self.clear_interrupts()?;
                return Ok(());
            }
            self.delay.delay_us(WAIT_STEP_US);
        }
        Err(Error::Busy)
    }

    /// How strong the signal is at this moment, in dBm.
    pub fn signal(&mut self) -> Result<i16, Error> {
        let mut answer = [0; 2];
        self.query(&[0x15], &mut answer)?; // GetRssiInst
        Ok(dbm(answer[1]))
    }

    fn clear_interrupts(&mut self) -> Result<(), Error> {
        let [high, low] = ALL_INTERRUPTS.to_be_bytes();
        self.command(&[0x02, high, low])
    }

    fn write_register(&mut self, register: u16, values: &[u8]) -> Result<(), Error> {
        let [high, low] = register.to_be_bytes();
        self.wait()?;
        self.spi
            .transaction(&mut [
                Operation::Write(&[0x0D, high, low]),
                Operation::Write(values),
            ])
            .map_err(|_| Error::Spi)
    }

    fn command(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.wait()?;
        self.spi.write(bytes).map_err(|_| Error::Spi)
    }

    fn write_buffer(&mut self, payload: &[u8]) -> Result<(), Error> {
        self.wait()?;
        self.spi
            .transaction(&mut [
                Operation::Write(&[0x0E, 0x00]), // WriteBuffer at offset 0
                Operation::Write(payload),
            ])
            .map_err(|_| Error::Spi)
    }

    fn query(&mut self, question: &[u8], answer: &mut [u8]) -> Result<(), Error> {
        self.wait()?;
        self.spi
            .transaction(&mut [Operation::Write(question), Operation::Read(answer)])
            .map_err(|_| Error::Spi)
    }

    fn wait(&mut self) -> Result<(), Error> {
        // It takes the chip up to 600 ns to show that it is busy. Told something before that, it
        // does not listen.
        self.delay.delay_us(1);
        for _ in 0..LONGEST_WAIT_US / WAIT_STEP_US {
            if self.busy.is_low().map_err(|_| Error::Pin)? {
                return Ok(());
            }
            self.delay.delay_us(WAIT_STEP_US);
        }
        Err(Error::Busy)
    }
}

/// A frequency in the steps of the chip, 32 MHz / 2^25.
const fn steps(hertz: u32) -> u32 {
    (((hertz as u64) << 25) / CRYSTAL_HZ) as u32
}

const fn bit_time(bits_per_second: u32) -> u32 {
    (32 * CRYSTAL_HZ / bits_per_second as u64) as u32
}

fn dbm(raw: u8) -> i16 {
    -i16::from(raw) / 2
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::convert::Infallible;
    use std::rc::Rc;

    use embedded_hal::digital::ErrorType as PinType;
    use embedded_hal::spi::ErrorType as SpiType;

    use super::*;

    /// Writes down what it is told and answers from a list.
    #[derive(Clone, Default)]
    struct Chip {
        told: Rc<RefCell<Vec<Vec<u8>>>>,
        answers: Rc<RefCell<VecDeque<Vec<u8>>>>,
        /// It has just been told something and does not show yet that it is busy with it.
        settling: Rc<Cell<bool>>,
        /// Does not listen while its clock comes from a TCXO, or not at all.
        deaf: Rc<Cell<Option<Deaf>>>,
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Deaf {
        WithTcxo,
        Always,
    }

    impl SpiType for Chip {
        type Error = Infallible;
    }

    impl SpiDevice for Chip {
        fn transaction(&mut self, operations: &mut [Operation<'_, u8>]) -> Result<(), Infallible> {
            let mut told = Vec::new();
            // The real chip simply loses such a command.
            assert!(!self.settling.replace(true), "told too early");
            for operation in operations {
                match operation {
                    Operation::Write(bytes) => told.extend_from_slice(bytes),
                    Operation::Read(bytes) => {
                        let answer = match told[..] {
                            [0xC0] => vec![self.status()],
                            _ => self.answers.borrow_mut().pop_front().unwrap_or_default(),
                        };
                        for (byte, answer) in bytes.iter_mut().zip(answer) {
                            *byte = answer;
                        }
                    }
                    _ => {}
                }
            }
            self.told.borrow_mut().push(told);
            Ok(())
        }
    }

    impl Chip {
        fn status(&self) -> u8 {
            let tcxo = self
                .told
                .borrow()
                .iter()
                .rev()
                .take_while(|t| t[0] != 0x80)
                .any(|t| t[0] == 0x97);
            match self.deaf.get() {
                Some(Deaf::Always) => 0x22,
                Some(Deaf::WithTcxo) if tcxo => 0x22,
                _ => 0x52,
            }
        }
    }

    struct Pin {
        low: bool,
    }

    impl PinType for Pin {
        type Error = Infallible;
    }

    impl InputPin for Pin {
        fn is_high(&mut self) -> Result<bool, Infallible> {
            Ok(!self.low)
        }
        fn is_low(&mut self) -> Result<bool, Infallible> {
            Ok(self.low)
        }
    }

    impl OutputPin for Pin {
        fn set_low(&mut self) -> Result<(), Infallible> {
            Ok(())
        }
        fn set_high(&mut self) -> Result<(), Infallible> {
            Ok(())
        }
    }

    struct Pause(Rc<Cell<bool>>);

    impl DelayNs for Pause {
        fn delay_ns(&mut self, ns: u32) {
            if ns >= 600 {
                self.0.set(false);
            }
        }
    }

    fn radio(chip: &Chip, ready: bool) -> Sx1262<Chip, Pin, Pin, Pause> {
        Sx1262::new(
            chip.clone(),
            Pin { low: ready },
            Pin { low: true },
            Pause(chip.settling.clone()),
        )
    }

    const SETTINGS: Listening = Listening {
        frequency_hz: 868_300_000,
        bits_per_second: 9_600,
        deviation_hz: 19_043,
        sync: [0x9A, 0x7D],
    };

    #[test]
    fn frequency_and_speed_are_told_as_the_data_sheet_wants_them() {
        let chip = Chip::default();
        radio(&chip, true).listen(&SETTINGS, 64).unwrap();
        let told = chip.told.borrow();
        // 868.3 MHz * 2^25 / 32 MHz
        assert!(
            told.contains(&vec![0x86, 0x36, 0x44, 0xCC, 0xCC]),
            "{told:02x?}"
        );
        let modulation = told.iter().find(|t| t[0] == 0x8B).unwrap();
        // 32 * 32 MHz / 9600 = 106666, and 19043 Hz are 19968 steps
        assert_eq!(
            modulation[..],
            [0x8B, 0x01, 0xA0, 0xAA, 0, 0x0B, 0, 0x4E, 0]
        );
        assert!(told.contains(&vec![0x0D, 0x06, 0xC0, 0x9A, 0x7D]));
        assert_eq!(told[told.len() - 2][..], [0x82, 0xFF, 0xFF, 0xFF]);
    }

    #[test]
    fn it_never_tells_the_chip_to_send() {
        let chip = Chip::default();
        let mut radio = radio(&chip, true);
        radio.listen(&SETTINGS, 64).unwrap();
        radio.received(&mut [0; 64]).unwrap();
        radio.signal().unwrap();
        // SetTx, SetTxContinuousWave, SetTxInfinitePreamble
        assert!(
            !chip
                .told
                .borrow()
                .iter()
                .any(|t| [0x83, 0xD1, 0xD2].contains(&t[0]))
        );
    }

    #[test]
    fn transmit_writes_the_packet_and_sends_it() {
        let chip = Chip::default();
        // GetIrqStatus answers with TX_DONE set, so the wait ends at once.
        chip.answers.borrow_mut().push_back(vec![0, 0x00, 0x01]);
        radio(&chip, true).transmit(&[0x11, 0x22, 0x33]).unwrap();
        let told = chip.told.borrow();
        // The payload is written to the buffer...
        assert!(
            told.contains(&vec![0x0E, 0x00, 0x11, 0x22, 0x33]),
            "{told:02x?}"
        );
        // ...the packet length is set...
        let params = told.iter().find(|t| t[0] == 0x8C).unwrap();
        assert_eq!(params[7], 3, "the packet's length");
        // ...and the chip is told to send.
        assert!(
            told.iter().any(|t| t[..] == [0x83, 0x00, 0x00, 0x00]),
            "{told:02x?}"
        );
    }

    #[test]
    fn a_packet_is_read_from_where_the_chip_put_it() {
        let chip = Chip::default();
        chip.answers.borrow_mut().extend([
            vec![0, 0x00, 0x02],
            vec![0, 0, 142, 150],
            vec![0, 64, 128],
            vec![1, 2, 3],
        ]);
        let mut packet = [0; 3];
        assert_eq!(radio(&chip, true).received(&mut packet), Ok(Some(-71)));
        assert_eq!(packet, [1, 2, 3]);
        assert_eq!(chip.told.borrow().last().unwrap()[..], [0x1E, 128, 0]);
    }

    #[test]
    fn without_a_packet_there_is_nothing_to_read() {
        let chip = Chip::default();
        assert_eq!(radio(&chip, true).received(&mut [0; 3]), Ok(None));
    }

    #[test]
    fn a_missing_chip_is_reported() {
        let chip = Chip::default();
        assert_eq!(radio(&chip, false).listen(&SETTINGS, 64), Err(Error::Busy));
    }

    #[test]
    fn a_board_without_a_tcxo_listens_with_its_crystal() {
        let chip = Chip::default();
        chip.deaf.set(Some(Deaf::WithTcxo));
        assert_eq!(radio(&chip, true).listen(&SETTINGS, 64), Ok(()));
    }

    #[test]
    fn a_chip_that_does_not_listen_is_reported() {
        let chip = Chip::default();
        chip.deaf.set(Some(Deaf::Always));
        chip.answers
            .borrow_mut()
            .extend([vec![0, 0, 0x20], vec![0, 0, 0x20]]);
        assert_eq!(
            radio(&chip, true).listen(&SETTINGS, 64),
            Err(Error::Deaf {
                status: 0x22,
                errors: 0x20
            })
        );
    }
}
