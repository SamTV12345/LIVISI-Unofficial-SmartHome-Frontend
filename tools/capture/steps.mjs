// Was aufgezeichnet wird. Nur Ansehen geht automatisch; alles, was etwas anlegt oder ändert,
// führst du selbst aus, damit nichts ohne dich an der SHC passiert. Testobjekte heißen "ZZ-…".
//
// Bewusst NICHT dabei: Software-Update, Neustart, Werksreset, Aktivitätsprotokoll löschen,
// eigenes Passwort ändern. Diese Aufrufe würden an deiner Anlage etwas zerstören oder dich
// aussperren; sie baue ich nicht nach.

/** Seiten, die nur angesehen werden. */
export const VIEW_ROUTES = [
    "generalSettings", "homeSetup", "users", "statesOverview", "servicesOverview", "categoriesEditpage",
    "reports", "selectDeviceCategory", "shcDetails", "driversOverview", "myLocationsSettings",
    "activityLogSettings", "pushNotifications", "scenarios", "messages", "devices"
];

/** Schritte, bei denen du in der Originalapp etwas tust. `route` öffnet vorher die passende Seite. */
export const GUIDED_STEPS = [
    {
        id: "zustand",
        route: "addState",
        title: "Zustand anlegen, umbenennen, löschen",
        todo: [
            "Lege einen Zustand mit dem Namen ZZ-Zustand an und speichere.",
            "Öffne ihn wieder, benenne ihn in ZZ-Zustand2 um und speichere.",
            "Lösche ihn danach wieder."
        ]
    },
    {
        id: "benutzer",
        route: "users",
        title: "Benutzer anlegen und löschen",
        todo: [
            "Lege einen Benutzer ZZ-Test mit einem Wegwerf-Passwort an (Anlegen-Seite der Benutzer).",
            "Ändere seine Rechte, falls die Seite das anbietet.",
            "Lösche ZZ-Test wieder. Dein eigenes Passwort bitte NICHT ändern."
        ]
    },
    {
        id: "szenario-tuer",
        route: "newScenario",
        title: "Szenario mit Türkontakt und Zwischenstecker",
        todo: [
            "Lege ein Szenario ZZ-Tür an: Auslöser Türkontakt geht auf, Aktion Zwischenstecker umschalten (falls es Umschalten gibt, sonst Einschalten).",
            "Speichere. Schalte es danach aus und wieder ein.",
            "Benenne es um, kopiere es, falls die App das anbietet, und lösche dann beide."
        ]
    },
    {
        id: "szenario-heizung",
        route: "newScenario",
        title: "Szenario mit Uhrzeit, Verzögerung, Sperrzeit und Bedingung",
        todo: [
            "Lege ein Szenario ZZ-Heizung an: Auslöser Uhrzeit, Aktion Solltemperatur eines Heizthermostats.",
            "Füge eine Verzögerung hinzu, eine Sperrzeit und eine Bedingung (soweit die App es anbietet).",
            "Speichere und lösche es danach wieder."
        ]
    },
    {
        id: "szenario-vorlagen",
        route: "selectDeviceCategory",
        title: "Szenario aus einer Vorlage",
        todo: [
            "Wähle eine Vorlage, die mit deinen Geräten geht (z. B. Heizraum, Fenster-Absenkung oder Lichtschalter am Zwischenstecker).",
            "Gehe den Assistenten bis zum Speichern durch, speichere, lösche das Szenario danach."
        ]
    },
    {
        id: "geraet",
        route: "devices",
        title: "Gerät: Info, Bericht, Einstellungen",
        todo: [
            "Öffne ein Heizthermostat: Geräteinformationen, danach Bericht/Verlauf.",
            "Öffne einen Zwischenstecker: Informationen, Bericht und die zusätzlichen Einstellungen, soweit vorhanden.",
            "Öffne einen Türkontakt: Informationen. Ändere nichts."
        ]
    },
    {
        id: "kategorien",
        route: "categoriesEditpage",
        title: "Kategorien ansehen und bearbeiten",
        todo: [
            "Öffne eine Kategorie (z. B. Klima) und deren Geräteauswahl.",
            "Ändere die Auswahl und speichere, danach stelle sie wieder so ein, wie sie war."
        ]
    },
    {
        id: "dienste",
        route: "servicesOverview",
        title: "Dienste ansehen",
        todo: [
            "Öffne jeden Dienst (Sonnenauf-/-untergang, SMS-Kontingent, Datenspeicher, Systemzugriff) und seine Einstellungen.",
            "Ändere nichts und speichere nichts."
        ]
    },
    {
        id: "anlernen",
        route: "devices",
        title: "Gerät hinzufügen bis zur Suche",
        todo: [
            "Starte \"Gerät hinzufügen\", benutze den Produktfilter, öffne die Einführungsseiten.",
            "Bricht ab, sobald die Suche nach einem Gerät läuft. Lerne kein Gerät an."
        ]
    },
    {
        id: "nachrichten",
        route: "messages",
        title: "Nachrichten",
        todo: ["Lies eine Nachricht, markiere alle als gelesen. Lösche nichts."]
    }
];
