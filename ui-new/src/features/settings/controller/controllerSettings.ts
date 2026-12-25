import type {Device} from "@/models/Device";
import {controllerAction} from "@/lib/api/controllerAction";

const constant = (value: string) => ({type: "Constant", value});

export const restartAction = (controller: Device) =>
    ({...controllerAction(controller, "Restart"), params: {reason: constant("User requested to restart smarthome controller.")}});

export const updateAction = (controller: Device) =>
    ({...controllerAction(controller, "TriggerSoftwareUpdate"), params: {shcUpdateAction: constant("Update")}});

export const timeZoneAction = (controller: Device, timeZone: string) =>
    ({...controllerAction(controller, "SetTimeZone"), params: {timeZone: constant(timeZone)}});

/** The original app sends this one for `core.RWE`, whatever the controller is. */
export const forgetWifiAction = (controller: Device) =>
    ({...controllerAction(controller, "ForgetActiveNetwork"), namespace: "core.RWE", params: {}});

const textOf = (config: Device["config"], key: string): string | undefined => {
    const value = (config as unknown as Record<string, unknown>)[key];
    return typeof value === "string" && value !== "" ? value : undefined;
};

export const timeZoneOf = (controller: Device) => textOf(controller.config, "timeZone");

/** As the controller names it itself, "firmware-software". */
export const versionOf = (controller: Device): string | undefined => {
    const parts = [textOf(controller.config, "firmwareVersion"), textOf(controller.config, "softwareVersion")];
    return parts.every(Boolean) ? parts.join("-") : parts.find(Boolean);
};

/** The version that waits to be installed. The controller goes on naming it for a while after it was. */
export const updateFor = (controller: Device, available: unknown): string | undefined =>
    typeof available === "string" && available !== "" && available !== versionOf(controller) ? available : undefined;

/** The names Windows has for time zones, by their distance to Greenwich, as in the original app. */
const ZONES: Record<string, string[]> = {
    "-12:00": ["Dateline"],
    "-10:00": ["Hawaiian"],
    "-09:00": ["Alaskan"],
    "-08:00": ["Pacific"],
    "-07:00": ["Mountain"],
    "-06:00": ["Canada Central", "Central America", "Mexico"],
    "-05:00": ["Eastern", "S.A. Pacific", "U.S. Eastern"],
    "-04:00": ["Atlantic", "Pacific S.A.", "S.A. Western"],
    "-03:30": ["Newfoundland"],
    "-03:00": ["E. South America", "Greenland", "S.A. Eastern"],
    "+00:00": ["GMT", "Morocco", "UTC"],
    "+01:00": ["Central Europe", "Central European", "Romance", "W. Central Africa", "W. Europe"],
    "+02:00": ["E. Europe", "Egypt", "FLE", "GTB", "Israel", "South Africa"],
    "+03:00": ["Arab", "Arabic", "E. Africa", "Middle East", "Russian"],
    "+03:30": ["Iran"],
    "+04:00": ["Arabian", "Caucasus", "Georgian"],
    "+04:30": ["Afghanistan"],
    "+05:00": ["Ekaterinburg", "West Asia"],
    "+05:30": ["India", "Sri Lanka"],
    "+05:45": ["Nepal"],
    "+06:00": ["Central Asia", "N. Central Asia"],
    "+06:30": ["Myanmar"],
    "+07:00": ["North Asia", "S.E. Asia"],
    "+08:00": ["China", "North Asia East", "Singapore", "Taipei", "W. Australia"],
    "+09:00": ["Korea", "Tokyo", "Yakutsk"],
    "+09:30": ["AUS Central", "Cen. Australia"],
    "+10:00": ["AUS Eastern", "E. Australia", "Tasmania", "Vladivostok", "West Pacific"]
};

const idOf = (name: string) => name === "UTC" ? name : `${name} Standard Time`;

export type TimeZone = {id: string, label: string};

/** All time zones to choose from, and the current one if it is none of them. */
export const timeZones = (current: string | undefined): TimeZone[] => {
    const known = Object.entries(ZONES).flatMap(([offset, names]) => names.map((name) => ({id: idOf(name), label: `(GMT ${offset}) ${name}`})));
    return current === undefined || known.some(({id}) => id === current) ? known : [{id: current, label: current}, ...known];
};
