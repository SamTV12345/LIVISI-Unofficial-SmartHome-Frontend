# MQTT and Home Assistant

The gateway can offer devices through an MQTT broker. Switch it on under `Settings -> MQTT`, enter the broker and tick the
devices. Home Assistant finds them by itself, if its MQTT integration uses the same broker.

The gateway connects to the broker and not the other way round, so no port has to be opened for it.

| Topic | Content |
|---|---|
| `livisi/status` | `online` or `offline`; the broker sets `offline` when the gateway is gone |
| `livisi/<id>/availability` | whether the controller reaches the device |
| `livisi/<id>/state` | one JSON object, see below |
| `livisi/<id>/<what>/set` | a command |
| `homeassistant/<kind>/livisi_<id>/<name>/config` | the announcement for Home Assistant |

Everything but the commands is retained. A device that is no longer ticked is taken back from the broker.

| Device | State | Command |
|---|---|---|
| Plug, switch | `switch`: `ON`/`OFF` | `switch`: `ON`, `OFF` |
| Light, dimmer | `light`: `ON`/`OFF`, `brightness`: 0-100 | `light`: `ON`, `OFF`; `brightness`: 0-100 |
| Room climate, radiator | `temperature`, `target`, `humidity` | `target`: 6-30, in half degrees |
| Window and door contact | `open`: `ON`/`OFF` | |
| Smoke detector | `smoke`, `battery_low`: `ON`/`OFF` | |
| Motion detector | `motion`: `ON`/`OFF` | |

A command that was published with the retain flag is ignored, as it would switch the device again at every start.

The code is the adapter `api/crates/livisi-mqtt`; `messages.rs` has all topics.
