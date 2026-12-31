# Rules of the gateway

The scenarios of the controller know the devices, the time and the sun. The rules of the gateway react to what is outside
of that: `Automation -> Rules of the gateway`. They run only while the gateway runs; what has to work without it belongs
in a scenario of the controller.

| When | Meaning | Source |
|---|---|---|
| Weather | outside temperature, gusts of wind or rain above or below a limit | [Open-Meteo](https://open-meteo.com), every 15 minutes, for the place in `Settings -> General` rounded to 0.1° |
| Price below a value | the price on the exchange in cents per kWh, without taxes and fees | [Energy-Charts](https://api.energy-charts.info) (Fraunhofer ISE), every hour |
| Cheapest hours | the N cheapest hours of today (time of Berlin), which need not follow each other | as above |
| Calendar event | while an event runs whose title has a text in it; also repeated and whole-day events | any iCal address, every 10 minutes |
| Webhook | another program sends a POST to the address of the rule | |

**Then** happens when it begins to be so, **when it is over** when it no longer is: switch a plug or light, set a target
temperature, start a scenario of the controller, send a message as push or SMS.

- A rule acts once and not every minute, also after a restart of the gateway.
- If a source does not answer, nothing changes. After a while (six times its interval) what it said last no longer counts,
  and the page shows `not known yet`.
- An action that did not work, because the controller did not answer for example, is tried again every minute, as long as
  it is still so.
- `Run now` does what stands under **then**, to try it out.

## Webhook

```bash
curl -X POST https://<gateway>/hooks/<secret>
```

The address needs no login; the secret in it (192 random bits, made by the gateway) allows to run this one rule and
nothing else. To get a new one, delete the rule and make it again. Only `POST` works, so that the preview of a chat app
does not run the rule.

## Settings

`WEATHER_URL` and `PRICES_URL` replace the addresses of the two services, e.g. by an Open-Meteo of your own.

The code: `api/crates/livisi-rules` decides, `api/crates/livisi-outside` asks the services.
