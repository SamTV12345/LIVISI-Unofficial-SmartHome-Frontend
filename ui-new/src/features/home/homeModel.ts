import {booleanState, climateOf, isOn, isShown, isUserState, kindOf, lastChangeOf, type DeviceKind} from "@/features/devices/deviceModel";
import {BEWEGUNGSMELDER_OUTDOOR, ZWISCHENSTECKER_OUTDOOR} from "@/lib/FieldConstants";
import type {Device} from "@/models/Device";
import type {Interaction} from "@/models/Interaction";

/** From here on a room should be aired; mould likes it above that. */
export const HUMID = 70;

export type HomeOverview = {
    climates: Device[],
    /** Everything with a plain on and off. */
    switchables: Device[],
    heating: number,
    on: number,
    openContacts: Device[],
    contacts: number
};

const inOrder = (a: Device, b: Device) =>
    (a.locationData?.config.name ?? a.config.name).localeCompare(b.locationData?.config.name ?? b.config.name);

export const homeOverview = (devices: Device[]): HomeOverview => {
    const shown = devices.filter(isShown).sort(inOrder);
    const climates = shown.filter((device) => kindOf(device) === "climate");
    const switchables = shown.filter((device) => isOn(device) !== undefined);
    const contacts = shown.filter((device) => kindOf(device) === "contact");
    return {
        climates,
        switchables,
        heating: climates.filter((device) => climateOf(device).heating).length,
        on: switchables.filter(isOn).length,
        contacts: contacts.length,
        openContacts: contacts.filter((device) => booleanState(device, "isOpen")?.value)
    };
};

/** The parts of the home, in the order and by the names of the controller's own app. */
export const AREAS = ["light", "climate", "security", "doors", "outside", "energy", "states"] as const;
export type Area = (typeof AREAS)[number];

const AREA_OF_KIND: Record<DeviceKind, Area | undefined> = {
    climate: "climate",
    // Its room already tells the same.
    radiator: undefined,
    plug: "energy",
    lightSwitch: "light",
    dimmer: "light",
    hue: "light",
    shutter: "doors",
    contact: "doors",
    motion: "security",
    smoke: "security",
    remote: undefined,
    siren: "security",
    lock: "doors",
    garage: "doors",
    mower: "outside",
    appliance: "energy",
    weather: "climate",
    meter: "energy",
    storage: "energy",
    boiler: "climate",
    camera: "security",
    shock: "security",
    trigger: undefined,
    helper: undefined
};

const OUTSIDE: string[] = [ZWISCHENSTECKER_OUTDOOR, BEWEGUNGSMELDER_OUTDOOR, "OutdoorModule", "RainModule", "WindModule"];

export const areaOf = (device: Device): Area | undefined => {
    if (isUserState(device)) return "states";
    if (!isShown(device)) return undefined;
    return OUTSIDE.includes(device.type) ? "outside" : AREA_OF_KIND[kindOf(device)];
};

/** The areas there is something in, with their devices by room. */
export const homeAreas = (devices: Device[]): Array<{area: Area, devices: Device[]}> =>
    AREAS
        .map((area) => ({area, devices: devices.filter((device) => areaOf(device) === area).sort(inOrder)}))
        .filter(({devices: found}) => found.length > 0);

export type RecentChange = {device: Device, time: string};

/** The kinds whose last change tells what happened at home; a temperature that moved by 0.1° does not. */
const TELLING = new Set(["plug", "lightSwitch", "dimmer", "hue", "shutter", "contact", "motion", "smoke", "siren", "lock", "garage", "mower", "appliance", "shock"]);

export const recentChanges = (devices: Device[], count: number): RecentChange[] =>
    devices
        .filter((device) => isShown(device) && TELLING.has(kindOf(device)))
        .flatMap((device) => {
            const time = lastChangeOf(device);
            return time ? [{device, time}] : [];
        })
        .sort((a, b) => Date.parse(b.time) - Date.parse(a.time))
        .slice(0, count);

/** The scenarios the user wants to have on the home page. */
export const homeScenarios = (interactions: Interaction[]): Interaction[] =>
    interactions.filter((interaction) => interaction.tags?.homeScreenVisible === "true");
