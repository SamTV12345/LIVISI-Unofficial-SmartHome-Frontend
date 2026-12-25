export const CAPABILITY_PREFIX = '/capability/'
export const CAPABILITY_FULL_PATH = "/capability/states"

export const INTERACTION_PREFIX = '/interaction'

export const USER_STORAGE_FULL_PATH = "/userstorage"

export const HOME_PAGE_DEVIVE_VISIBILITY = "HomepageDeviceVisibility"


export const CATEGORY = 'CategoryOrderAndVisibility'


export const HEATING = 'VRCC'
export const RADIATOR_THERMOSTAT = "RST"

export const WANDSENDER = "WSC2"

export const ZWISCHENSTECKER = "PSS"
export const ZWISCHENSTECKER_OUTDOOR = "PSSO"
export const FENSTERKONTAKT = "WDS"

export const RAUCHMELDER = "WSD2"

// In-wall light switch actuator (ISS2 = newer hardware revision of ISS); both expose an onState boolean like PSS.
export const LICHTSCHALTER = "ISS"
export const LICHTSCHALTER_2 = "ISS2"

export const DIMMER = "ISD2"
export const ROLLLADEN = "ISR2"
// Motion detector (WMDO = outdoor variant); both are read-only sensors (MotionDetectionSensor + LuminanceSensor).
export const BEWEGUNGSMELDER = "WMD"
export const BEWEGUNGSMELDER_OUTDOOR = "WMDO"

// Philips Hue lights behind the controller (product "Hue.Philips"). Shown read-only: the state names of their capabilities
// (brightness, colorTemperature, hue, saturation) are known, their value ranges and the on/off state of OnOffLight are not.
export const HUE_LIGHT_TYPES = ["OnOffLight", "DimmableLight", "ColorTemperatureLight", "ColorLight", "ExtendedColorLight", "Luminaire"]

/** The rarer devices of the controller's own radio: wall thermostats, push buttons, floor heating, siren … */
export const FURTHER_COSIP_TYPES = ["RST2", "WRT", "PSD", "PSR", "ISC2", "BRC8", "FSC8", "SIR", "WSD"]

/** What the drivers of other manufacturers and the services on the controller add. */
export const PARTNER_TYPES = [
    "BT-LLB", "BT-PSS", "BT-RGB", "BT-RST", "BT-WDS", "BT-WDSS", "BT-WMD", "BT-WS", "BT-WSD",
    "BaseModule", "IndoorModule", "OutdoorModule", "RainModule", "WindModule",
    "Dishwasher", "TumbleDryer", "WashingMachine",
    "ENTR", "GarageDoor", "MowerDevice", "iMOW", "SmartCam", "EasyHomeControl",
    "AnalogMeter", "SmartMeter", "GenerationMeter", "TwoWayMeter", "EnergyMeter", "Inverter",
    "Storage", "StorageBasic", "StorageClassic", "StorageExtended",
    "WakeOnLan", "HTTPRequest"
]

export const TYPES = [WANDSENDER, ZWISCHENSTECKER, HEATING, RADIATOR_THERMOSTAT, ZWISCHENSTECKER_OUTDOOR, FENSTERKONTAKT, RAUCHMELDER, LICHTSCHALTER, LICHTSCHALTER_2, DIMMER, ROLLLADEN, BEWEGUNGSMELDER, BEWEGUNGSMELDER_OUTDOOR, ...HUE_LIGHT_TYPES,
    ...FURTHER_COSIP_TYPES, ...PARTNER_TYPES]

export const LOCATION_ENDPOINT = '/location'


