# Radio receiver

A program for the **Heltec WiFi LoRa 32 V3 (868 MHz)**. The board hears what the LIVISI devices send at 868.3 MHz and hands it to the gateway over Wi-Fi. It never sends anything on that frequency.

What is heard is still encrypted. The gateway shows it under `Settings -> Radio receiver`.

## Setting it up

1. **Open the door in the gateway.** Set `RADIO_PORT=5542` and start it again. The port has to be reachable from your network, and only from there. `Settings -> Radio receiver` then shows a key.
2. **Screw on the antenna** before the board gets power.
3. **Flash the board.** Connect it with a USB cable that also carries data and open [esptool-js](https://espressif.github.io/esptool-js/) in Chrome or Edge. Connect with 921600 baud, choose `livisi-receiver.bin` with the flash address `0x0` and press *Program*. The file is an artifact of the CI job `firmware`.
4. **Enter the settings.** Press *Disconnect* and close that page: only one page at a time can talk to the board, and its console cannot be typed into. Open the [serial terminal](https://googlechromelabs.github.io/serial-terminal/), choose 115200 baud, connect and press *RST* on the board. It asks for the name and password of your Wi-Fi (2.4 GHz, WPA2), for the address of the gateway with the port, e.g. `10.0.0.5:5542`, and for the key.

After that it only needs power. Type `setup` and Enter in the terminal to change the settings.

## The display

The board's small OLED shows the state at a glance instead of staying black: the firmware
version, whether the board is in the Wi-Fi and its IP, whether it reaches the gateway, how many
packets it has heard (and lost), the strength of the last packet, and the uptime. It only reads
this status; it never changes what the board does. The screen is the Heltec V3's built-in SSD1306
(I2C on SDA GPIO17 / SCL GPIO18, reset GPIO21, powered through Vext on GPIO36).

## What is kept where

The password of the Wi-Fi and the key are only in the flash of the board, not in the program and not in this repository. The flash is not encrypted: whoever has the board in hand can read them.

The board calls the gateway and has no open port. Both prove to each other that they know the key, and everything between them is encrypted (Noise `NNpsk0`).

## Building it

```bash
espup install --targets esp32s3 --toolchain-version 1.95.0.0
. ~/export-esp.sh
cargo build --release
espflash save-image --chip esp32s3 --flash-size 8mb --merge target/xtensa-esp32s3-none-elf/release/livisi-receiver livisi-receiver.bin
```

The compiler has to be 1.95: with a newer one the program builds but does not start.

The packets and the connection are in `api/crates/livisi-radio`, the driver for the radio chip is in `api/crates/sx1262`. Both are tested there.
