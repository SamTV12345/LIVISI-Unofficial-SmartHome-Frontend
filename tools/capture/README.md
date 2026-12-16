# HAR-Aufzeichnung der Originalapp

Zeichnet auf, wie die Original-Webapp deiner SHC ihre Aufrufe macht, damit die Schreib-Endpunkte
(Zustände, Benutzer, Szenarien, Kategorien, Anlernen …) belegt nachgebaut werden können.

```
cd tools/capture
npm install
npx playwright install chromium
node capture.mjs --shc http://<IP-der-SHC>
```

Ablauf: Ein Browser öffnet die Originalapp. Du meldest dich selbst an (das Passwort liest das
Werkzeug nie). Danach öffnet es 16 Seiten zum Ansehen automatisch und führt dich durch
10 Schritte, in denen du selbst etwas anlegst und wieder löschst. Testobjekte heißen `ZZ-…`.

Nicht dabei, mit Absicht: Software-Update, Neustart, Werksreset, Aktivitätsprotokoll löschen,
eigenes Passwort ändern.

Ergebnis im Ordner `capture-<Zeitstempel>/`:

| Datei | Weitergeben? |
|---|---|
| `bereinigt.har` | ja, nach kurzem Blick hinein |
| `schritte.json`, `*.png` | ja (die Bilder zeigen deine Geräte- und Raumnamen) |
| `roh-NICHT-WEITERGEBEN.har` | nein, enthält Zugangsdaten |

`bereinigt.har` enthält nur API-Aufrufe. Header mit Zugangsdaten, Cookies, Anmelde-Antworten,
Passwörter, Tokens, Seriennummern, MAC-Adressen, Koordinaten, E-Mail-Adressen, Benutzernamen und
WLAN-Namen sind entfernt oder geschwärzt. Ob dabei im Einzelfall etwas durchrutscht, kann ich nicht
ausschließen; prüfe die Datei, bevor du sie teilst.

Geräte, die du nicht hast (Rollläden, Bewegungsmelder, Hue, Kamera), lassen sich so nicht aufzeichnen.

Test der Bereinigung: `npm test`.
