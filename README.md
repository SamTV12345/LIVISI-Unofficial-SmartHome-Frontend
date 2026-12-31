<div align="center">

# Unofficial LIVISI Gateway

**A fast, modern interface for your LIVISI / innogy SmartHome controller.**<br>
Runs in your own network, works on the phone, and brings your devices to Alexa, Google Home and Apple Home.

[![CI](https://github.com/SamTV12345/LIVISI-Unofficial-SmartHome-Frontend/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/SamTV12345/LIVISI-Unofficial-SmartHome-Frontend/actions/workflows/ci.yml)
[![Docker image](https://img.shields.io/docker/pulls/samuel19982/gateway)](https://hub.docker.com/r/samuel19982/gateway)
[![License](https://img.shields.io/github/license/SamTV12345/LIVISI-Unofficial-SmartHome-Frontend)](LICENSE)

<img src="docs/screenshots/home.png" alt="The home page: climate, doors and windows, and energy as coloured areas" width="860">

</div>

> This is a community project. It is not affiliated with LIVISI in any way.

## What it does

- **Feels familiar.** The menu, the coloured areas and the lists are laid out like the original app, so nobody has to learn anything new.
- **Is fast.** Rooms, devices and their capabilities are cached, and changes arrive live.
- **Matter and HomeKit.** Offer plugs, lights, heating, contacts, smoke and motion detectors to Alexa, Google Home and Apple Home, controlled inside your own network.
- **Rules for what the controller does not know.** React to the weather, the price of power, a calendar or a [webhook](docs/book/src/gateway_rules.md).
- **Home Assistant.** Offer devices through your MQTT broker, where Home Assistant finds them [by itself](docs/book/src/mqtt.md).
- **Remembers.** Every change of a value is kept in the database of the gateway, for years: temperatures, setpoints, doors, power. What the controller recorded before is taken over, and a year can be compared with the one before.
- **Sentry mode.** Get a message by Telegram or webhook when a door opens, a smoke detector goes off or a battery runs low.
- **Watchdog.** Get a message when the controller no longer answers, a device cannot be reached or a room does not get warm.
- **Keeps your device keys.** Store them in the gateway, and see which paired devices have none yet.
- **Your choice of login.** None, basic auth or OIDC (Keycloak, Authelia and others).
- English, German and French, with a light and a dark theme.

<p align="center">
  <img src="docs/screenshots/phone-home.png" alt="Home page on a phone" width="24%">
  <img src="docs/screenshots/phone-climate.png" alt="Climate of all rooms on a phone" width="24%">
  <img src="docs/screenshots/phone-devices.png" alt="Devices by room on a phone" width="24%">
  <img src="docs/screenshots/phone-dark.png" alt="Home page in the dark theme" width="24%">
</p>

## Quick start

Save this as `docker-compose.yml`, fill in the three values in angle brackets and run `docker compose up -d`:

```yaml
services:
  postgres:
    image: postgres:19-alpine
    environment:
      - POSTGRES_DB=smarthome
      - POSTGRES_USER=smarthome
      - POSTGRES_PASSWORD=smarthome
    volumes:
      - postgres-data:/var/lib/postgresql
    healthcheck:
      test: pg_isready -h 127.0.0.1 -U smarthome
      interval: 2s
      retries: 30

  gateway:
    image: samuel19982/gateway:latest
    depends_on:
      postgres:
        condition: service_healthy
    ports:
      - "80:8000"
    environment:
      - BASE_URL=<http://ip-of-your-controller:8080>
      - USERNAME=<your-livisi-username>
      - PASSWORD=<your-livisi-password>
      - DATABASE_URL=postgres://smarthome:smarthome@postgres:5432/smarthome
      - AUTH_MODE=none

volumes:
  postgres-data:
```

Then open `http://<ip-of-your-server>/ui/`.

- `BASE_URL` has no `/` at the end.
- `USERNAME` is `admin` on every controller. The password can be retrieved from the serial number of the device.

> [!WARNING]
> With `AUTH_MODE=none` everybody who reaches the gateway can control your home. Choose [another mode](#login) before you make it reachable from the internet.

<details>
<summary><b>Coming from an older PostgreSQL</b></summary>

PostgreSQL 19 does not open the data of an older version. It refuses to start and leaves the old data as it is. Take your settings along like this, **before** you change the `docker-compose.yml`:

```bash
docker compose stop gateway
docker compose exec -T postgres pg_dump -U smarthome smarthome > smarthome.sql
docker compose down
```

Check that `smarthome.sql` is not empty. Then change the image and the volume path as above, give the volume a new name (e.g. `postgres-data-19`, in both places) and run:

```bash
docker compose up -d --wait postgres
docker compose exec -T postgres psql -U smarthome smarthome < smarthome.sql
docker compose up -d
```

Delete the old volume only when everything works.

</details>

## Configuration

| Variable | Default | Meaning |
|---|---|---|
| `MODE` | `proxy` | `proxy` in front of a controller, or `standalone` [without one](#without-a-controller) |
| `BASE_URL` | required for `proxy` | Address of the controller, e.g. `http://192.168.1.20:8080` |
| `USERNAME`, `PASSWORD` | required | Login of the controller |
| `DATABASE_URL` | required | PostgreSQL connection |
| `AUTH_MODE` | `none` | `none`, `basic` or `oidc`, see [Login](#login) |
| `LISTEN_ADDR` | `0.0.0.0:8000` | Where the gateway listens |
| `MATTER_ENABLED`, `HOMEKIT_ENABLED` | `false` | Whether the bridge is on at the very first start. After that the switch in the settings counts. |
| `MATTER_PORT` | `5540` | Port of the Matter bridge |
| `HOMEKIT_PORT` | `5541` | Port of the HomeKit bridge |
| `WEATHER_URL`, `PRICES_URL` | Open-Meteo, Energy-Charts | Where the [rules](docs/book/src/gateway_rules.md) ask for the weather and the price of power |
| `RADIO_PORT` | closed | Port for a [radio receiver](firmware/README.md), e.g. `5542` |

## Matter and HomeKit

Turn a bridge on under `Settings -> Matter` or `Settings -> HomeKit`, choose the devices, and pair the gateway in the app of your assistant with the code that is shown.

The assistants find the gateway through mDNS, which does not get through Docker's own network. Both have to be in the same network, so give the gateway the network of the host:

```yaml
  postgres:
    # as above, and in addition:
    ports:
      - "127.0.0.1:5432:5432"

  gateway:
    # as above, but without "ports", and with:
    network_mode: host
    environment:
      - DATABASE_URL=postgres://smarthome:smarthome@127.0.0.1:5432/smarthome
```

The UI is then on port 8000.

## Sentry mode

Under `Settings -> Sentry Mode` you turn it on and choose where the messages go: to Telegram or to a webhook of your own.

Doors and windows can be limited to the sensors you choose; without a choice all of them are watched. Smoke alarms and low batteries are reported in any case, as long as sentry mode is on.

<details>
<summary><b>Setting up Telegram</b></summary>

Configure it in the UI under `Settings -> Sentry Mode`.

Required fields:

- `Bot Token`: Telegram bot token from `@BotFather`
- `Chat ID`: target chat or group id

Optional field:

- `Message Thread ID`: required only when you want to send into a specific forum topic in a Telegram supergroup

Setup flow:

1. Open Telegram and start a chat with `@BotFather`
2. Send `/newbot`
3. Follow the prompts from `@BotFather`
4. Choose a display name for the bot
5. Choose a unique bot username ending in `bot`, for example `livisi123434_bot`
6. Copy the bot token returned by `@BotFather`
7. Open a direct chat with your new bot and send `/start`
8. Open this URL in your browser:

```text
https://api.telegram.org/bot<YOUR_BOT_TOKEN>/getUpdates
```

9. Look for the `chat.id` field in the JSON response, for example:

```json
{
  "message": {
    "chat": {
      "id": 123456789,
      "type": "private"
    }
  }
}
```

10. Use that numeric `chat.id` value as `Chat ID` in the UI
11. Open the Sentry Mode page in the UI
12. Select `Telegram` as provider
13. Enter `Bot Token` and `Chat ID`
14. Optionally enter `Message Thread ID`
15. Save the settings
16. Use `Send Test Notification`

Important:

- The bot username like `@livisi123434_bot` is not the chat id.
- For a private chat you usually get a positive numeric `chat.id`.
- For groups or supergroups you usually get a negative `chat.id`, often starting with `-100`.
- If you want to send to a group, add the bot to the group first and send at least one message there before calling `getUpdates`.

Notes:

- Telegram messages are sent whenever a monitored contact sensor changes its `isOpen` state.
- Credentials are stored in PostgreSQL via the sentry settings record.

</details>

## Without a controller

With `MODE=standalone` the gateway is the controller itself. This is still being built:

| Works | Does not work yet |
|---|---|
| Rooms, the place of the home, sunrise and sunset | Switching devices |
| Name, room, category and picture of a paired device | Scenarios and states of your own |
| Removing a device | E-mail, USB storage, drivers, camera pictures |
| Pairing, if the build has a radio engine | Settings of the controller (update, time zone, restart, Wi-Fi) |

A device that is removed is not told, as the gateway cannot send to it yet. Reset it by hand before you pair it again.

What the gateway cannot do answers with status 501, a failure of its own with 500. Status 502 only ever means a controller that did not answer or refused.

## Login

`AUTH_MODE` controls how the UI and API are protected:

- `AUTH_MODE=none`: No authentication required.
- `AUTH_MODE=basic`: Browser/API require HTTP Basic authentication.
- `AUTH_MODE=oidc`: Browser/API require OIDC bearer tokens (e.g. Keycloak, Authelia).

### Basic Auth

```yaml
environment:
  - AUTH_MODE=basic
  - BASIC_USERNAME=<your-login-username>
  - BASIC_PASSWORD=<your-login-password>
```

After 10 different wrong logins within a minute, a client is turned away until that minute is over.

### OIDC

```yaml
environment:
  - AUTH_MODE=oidc
  - OIDC_CLIENT_ID=<your-oidc-client-id>
  - OIDC_REDIRECT_URI=<https://your-host/ui/>
  - OIDC_AUTHORITY=<https://your-provider-authority>
  - OIDC_SCOPE=openid profile email
  - OIDC_AUDIENCE=<optional-audience-override>
```

e.g. with Keycloak:

```yaml
  - name: "AUTH_MODE"
    value: "oidc"
  - name: "OIDC_CLIENT_ID"
    value: "smarthome"
  - name: "OIDC_REDIRECT_URI"
    value: "https://smarthome.example.com/ui/"
  - name: "OIDC_SCOPE"
    value: "openid profile email"
  - name: "OIDC_AUTHORITY"
    value: "https://sso.keycloak.example/realms/prod"
```

Notes:

- `OIDC_AUDIENCE` is optional. Set it if your provider expects a specific audience check.
- `OIDC_AUTHORITY` must expose a valid `/.well-known/openid-configuration` endpoint.

## Windows without Docker

1. Download the latest artifacts from the latest run of [Build release binaries](https://github.com/SamTV12345/LIVISI-Unofficial-SmartHome-Frontend/actions/workflows/buildRust.yml).
2. Extract the files to a folder.
3. Open the file run.bat in your favorite editor
4. Enter the base url e.g. `http://192.168.1.20:8080`
5. Enter the username, normally `admin`
6. Enter your livisi shc password
7. Set `AUTH_MODE` (`none`, `basic`, or `oidc`) and related variables if needed
8. Set `DATABASE_URL` to your PostgreSQL instance, for example `postgres://smarthome:smarthome@localhost:5432/smarthome`
9. Run the script with `.\run.bat`
10. Visit the ip address of your computer on port 8000. You will be redirected to /ui.

## Desktop app

The [desktop app](desktop/README.md) opens your gateway in its own window, sits in the tray and can start with the system. The installers for Windows, macOS and Linux are attached to the [releases](https://github.com/SamTV12345/LIVISI-Unofficial-SmartHome-Frontend/releases). They are not signed, so the system warns once before the first start. The gateway itself still has to run somewhere.

## Repository

| Folder | Content |
|---|---|
| `api` | The gateway, written in Rust |
| `ui-new` | The web interface, written in React |
| `firmware` | A radio receiver on an ESP32 that hears the devices directly |
| `mobile` | The mobile app, written with Expo |
| `desktop` | The desktop app, written with Tauri |
| `docs` | Notes on the controller's API |

## License

[Apache 2.0](LICENSE)
