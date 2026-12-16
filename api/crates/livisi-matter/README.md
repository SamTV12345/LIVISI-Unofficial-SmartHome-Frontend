# livisi-matter (Versuch)

Eine Matter-Bridge vor dem LIVISI-Gateway. Sie zeigt **einen** Zwischenstecker als Matter-Steckdose,
sodass Alexa, Google Home oder Apple Home ihn lokal schalten können, ohne Skill und ohne Cloud.

Das ist ein Versuch, um zu sehen, ob der Weg trägt. Er ist bewusst klein und liegt außerhalb des
Gateway-Builds (eigenes Cargo-Workspace), bis er sich bewährt hat.

## Starten

```
cd api/crates/livisi-matter
MATTER_DEVICE_ID=<ID des Zwischensteckers aus GET /device> \
LIVISI_GATEWAY_URL=http://127.0.0.1:8000 \
LIVISI_USER=... LIVISI_PASSWORD=... \
MATTER_STATE_DIR=/var/lib/livisi-matter \
cargo run --release
```

| Variable | Bedeutung |
|---|---|
| `MATTER_DEVICE_ID` | Pflicht. ID des Steckers (Schlüssel in der Antwort von `GET /device`). |
| `LIVISI_GATEWAY_URL` | Adresse des Gateways, Standard `http://127.0.0.1:8000`. |
| `LIVISI_USER`, `LIVISI_PASSWORD` | Nur bei Basic-Anmeldung. |
| `MATTER_STATE_DIR` | Ordner für die Kopplung. Ohne Angabe liegt sie im Temp-Ordner und geht beim Neustart verloren. |

Beim ersten Start gibt die Bridge einen Kopplungscode und einen QR-Code aus. In der Alexa-App:
Geräte, Hinzufügen, Matter, Code eingeben. Weil die Bridge nicht zertifiziert ist, zeigen die
Apps eine Warnung; sie lässt sich bestätigen.

## Voraussetzungen

- Bridge und Echo im selben Netz, Multicast (mDNS) und IPv6 müssen durchgehen. In einem Container
  heißt das Host-Netzwerk.
- Die Bridge benutzt die öffentlichen Test-Zugangsdaten von `rs-matter` (Kopplungscode fest). Wer im
  Netz den Code kennt, kann sie nur koppeln, solange das Fenster offen ist, also bis zur ersten Kopplung.

## Was nicht geprüft ist

- Nicht gegen Alexa, Google oder Apple getestet und nicht gegen ein echtes Gateway. Die Bridge
  kompiliert, startet gegen ein Attrappen-Gateway und öffnet das Koppelfenster. Weiter kam sie in
  der Testumgebung nicht, weil dort IPv6 fehlt.
- Die Formen von `GET /device` und `POST /action` sind aus der Web-Oberfläche übernommen.

## Noch nicht gebaut

Mehrere Geräte, Thermostat, Türkontakt, Leistungs- und Energiewerte, Geräte, die später dazukommen
(die Geräteliste ist fest), Anbindung an den Gateway-Prozess, Container-Image.
