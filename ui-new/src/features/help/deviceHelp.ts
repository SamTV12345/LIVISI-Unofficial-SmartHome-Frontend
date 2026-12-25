// Reset help for LIVISI / innogy / RWE SmartHome devices.
// The steps are taken from the manufacturer manuals and the LIVISI/LSH community (see DEVICE_HELP_SOURCES) and are
// written down as text keys, so every language has the same content. They were not tried on real hardware by us.

/** How a device is reset. Each method has its own ordered steps under `ui_new.device_help.methods.<id>`. */
export type ResetMethodId =
    | "plug"
    | "battery_button"
    | "flush_mounted"
    | "radiator_thermostat"
    | "window_contact"
    | "wall_transmitter"
    | "wall_switch_surface"
    | "smoke_detector_long_life"
    | "smoke_detector_standard"
    | "siren"
    | "power_control"
    | "energy_control"
    | "floor_heating"
    | "central_classic"
    | "central_2"

export const RESET_METHOD_STEPS: Record<ResetMethodId, number> = {
    plug: 3,
    battery_button: 5,
    flush_mounted: 5,
    radiator_thermostat: 4,
    window_contact: 3,
    wall_transmitter: 4,
    wall_switch_surface: 3,
    smoke_detector_long_life: 2,
    smoke_detector_standard: 3,
    siren: 5,
    power_control: 2,
    energy_control: 2,
    floor_heating: 3,
    central_classic: 5,
    central_2: 3
}

export type DeviceHelpEntry = {
    /** Stable id, also the key under `ui_new.device_help.devices.<id>`. */
    id: string
    /** Type codes as the gateway reports them (`device.type`). Empty if the code is not known. */
    types: string[]
    /** Extra search terms that are not part of the translated name (old product names, abbreviations). */
    keywords: string[]
    /** Reset methods in the order they are shown. Empty: the device is not reset through LIVISI. */
    methods: ResetMethodId[]
    /** Hint shown below the steps, key under `ui_new.device_help.notes.<id>`. */
    note?: string
    /** No steps for exactly this model were found; the general method (or that of a sibling model) is shown instead. */
    general?: boolean
    /** Whether the device is added again in this app after the reset. */
    readdable: boolean
}

export const DEVICE_HELP: DeviceHelpEntry[] = [
    {id: "plug", types: ["PSS"], keywords: ["steckdose", "zwischenstecker", "plug", "prise", "pss"], methods: ["plug"], readdable: true},
    {id: "plug_outdoor", types: ["PSSO"], keywords: ["steckdose", "outdoor", "aussen", "außen", "pss", "psso"], methods: ["plug"], general: true, readdable: true},
    {id: "radiator_thermostat", types: ["RST"], keywords: ["heizkoerperthermostat", "heizkörperthermostat", "rst", "thermostat"], methods: ["radiator_thermostat"], readdable: true},
    {id: "room_thermostat", types: ["WRT", "RST2"], keywords: ["raumthermostat", "wrt", "thermostat"], methods: ["battery_button"], general: true, readdable: true},
    {id: "window_contact", types: ["WDS"], keywords: ["tuer", "tür", "fenster", "kontakt", "sensor", "wds", "door", "window"], methods: ["window_contact"], readdable: true},
    {id: "wall_transmitter", types: ["WSC2"], keywords: ["wandsender", "taster", "schalter", "wsc", "wsc2"], methods: ["wall_transmitter"], readdable: true},
    {id: "wall_switch", types: ["ISC2", "BRC8"], keywords: ["wandschalter", "aufputz", "schalter", "taster"], methods: ["wall_switch_surface"], note: "wall_switch", readdable: true},
    {id: "light_switch", types: ["ISS", "ISS2"], keywords: ["lichtschalter", "unterputz", "schaltaktor", "iss", "iss2"], methods: ["flush_mounted"], general: true, readdable: true},
    {id: "dimmer", types: ["ISD2"], keywords: ["dimmer", "unterputz", "dimmaktor", "isd"], methods: ["flush_mounted"], general: true, readdable: true},
    {id: "shutter", types: ["ISR2"], keywords: ["rollladen", "jalousie", "unterputz", "rolladenaktor", "isr"], methods: ["flush_mounted"], general: true, readdable: true},
    {id: "smoke_detector", types: ["WSD2", "WSD"], keywords: ["rauchmelder", "smoke", "detecteur", "wsd", "wsd2"], methods: ["smoke_detector_long_life", "smoke_detector_standard"], readdable: true},
    {id: "motion_detector", types: ["WMD", "WMDO"], keywords: ["bewegungsmelder", "motion", "wmd", "wmdo", "outdoor"], methods: ["battery_button"], general: true, readdable: true},
    {id: "siren", types: ["SIR"], keywords: ["sirene", "alarm", "siren"], methods: ["siren"], readdable: true},
    {id: "floor_heating", types: ["FSC8"], keywords: ["fussbodenheizung", "fußbodenheizung", "floor heating", "stellantrieb"], methods: ["floor_heating"], readdable: true},
    {id: "power_control", types: ["SmartMeter", "GenerationMeter", "TwoWayMeter"], keywords: ["power control", "stromzaehler", "stromzähler", "energie", "solar", "photovoltaik"], methods: ["power_control"], readdable: true},
    {id: "energy_control", types: ["AnalogMeter"], keywords: ["energy control", "energiezaehler", "energiezähler", "energie"], methods: ["energy_control"], readdable: true},
    {id: "central_classic", types: [], keywords: ["zentrale", "shc", "smarthome controller", "classic", "klassisch", "display"], methods: ["central_classic"], note: "central", readdable: false},
    {id: "central_2", types: [], keywords: ["zentrale", "shc", "smarthome controller", "2.0", "pair"], methods: ["central_2"], note: "central", readdable: false},
    {id: "hue", types: ["OnOffLight", "DimmableLight", "ColorTemperatureLight", "ColorLight", "ExtendedColorLight", "Luminaire"], keywords: ["hue", "philips", "leuchte", "lampe", "licht", "light"], methods: [], note: "hue", readdable: false}
]

export type DeviceHelpSource = {id: string, url: string}

export const DEVICE_HELP_SOURCES: DeviceHelpSource[] = [
    {id: "lsh_reset", url: "https://lsh.community/factory-reset-de/"},
    {id: "pss_manual", url: "https://www.manualslib.de/manual/215407/Rwe-Smarthome-Pss.html"},
    {id: "window_contact_thread", url: "https://community.simon42.com/t/livisi-tuerkontakt/35115"},
    {id: "radiator_article", url: "https://www.iphone-ticker.de/innogy-smarthome-wenn-die-heizung-verrueckt-spielt-110004/"}
]

const normalize = (value: string) => value.toLowerCase().normalize("NFKD").replace(/[\u0300-\u036f]/g, "").trim()

/**
 * Filters the entries by a free text. Every word of the query has to appear in the translated name, a type code or a
 * keyword, so "stecker pss" and "PSS stecker" find the same entry. An empty query returns everything.
 */
export const filterDeviceHelp = (entries: DeviceHelpEntry[], query: string, nameOf: (entry: DeviceHelpEntry) => string): DeviceHelpEntry[] => {
    const words = normalize(query).split(/\s+/).filter(Boolean)
    if (words.length === 0) return entries
    return entries.filter((entry) => {
        const haystack = [nameOf(entry), ...entry.types, ...entry.keywords].map(normalize).join(" ")
        return words.every((word) => haystack.includes(word))
    })
}
