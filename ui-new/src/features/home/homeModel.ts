import {booleanState, climateOf, isOn, isShown, kindOf, lastChangeOf} from "@/features/devices/deviceModel";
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

export type RecentChange = {device: Device, time: string};

/** The kinds whose last change tells what happened at home; a temperature that moved by 0.1° does not. */
const TELLING = new Set(["plug", "lightSwitch", "dimmer", "hue", "shutter", "contact", "motion", "smoke"]);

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
