import {
    BEWEGUNGSMELDER, BEWEGUNGSMELDER_OUTDOOR, DIMMER, FENSTERKONTAKT, HEATING, HUE_LIGHT_TYPES, LICHTSCHALTER,
    LICHTSCHALTER_2, RADIATOR_THERMOSTAT, RAUCHMELDER, ROLLLADEN, TYPES, WANDSENDER, ZWISCHENSTECKER, ZWISCHENSTECKER_OUTDOOR
} from "@/lib/FieldConstants";
import {hueParts, readHueLightState} from "@/features/devices/controls/hueLightState";
import type {Device} from "@/models/Device";

export type DeviceKind = "climate" | "radiator" | "plug" | "lightSwitch" | "dimmer" | "hue" | "shutter" | "contact" | "motion" | "smoke" | "remote";

const KINDS: Record<string, DeviceKind> = {
    [HEATING]: "climate",
    [RADIATOR_THERMOSTAT]: "radiator",
    [ZWISCHENSTECKER]: "plug",
    [ZWISCHENSTECKER_OUTDOOR]: "plug",
    [LICHTSCHALTER]: "lightSwitch",
    [LICHTSCHALTER_2]: "lightSwitch",
    [DIMMER]: "dimmer",
    ...Object.fromEntries(HUE_LIGHT_TYPES.map((type) => [type, "hue" as const])),
    [ROLLLADEN]: "shutter",
    [FENSTERKONTAKT]: "contact",
    [BEWEGUNGSMELDER]: "motion",
    [BEWEGUNGSMELDER_OUTDOOR]: "motion",
    [RAUCHMELDER]: "smoke",
    [WANDSENDER]: "remote"
};

/** Only what is in `TYPES` can be shown; the controller itself and its helpers are not. */
export const isShown = (device: Device): boolean => TYPES.includes(device.type);

export const kindOf = (device: Device): DeviceKind => KINDS[device.type] ?? "plug";

const USER_STATE = "VariableActuator";

type StateValue = {value?: unknown, lastChanged?: string};
type FoundState<T> = {capabilityId: string, value: T, lastChanged?: string};

const findState = <T>(device: Device, key: string, isType: (value: unknown) => value is T): FoundState<T> | undefined => {
    for (const capability of device.capabilityState ?? []) {
        const state = capability.state?.[key] as StateValue | undefined;
        if (state && isType(state.value)) return {capabilityId: capability.id, value: state.value, lastChanged: state.lastChanged};
    }
    return undefined;
};

/** The first capability that reports a number under this name. */
export const numberState = (device: Device, key: string) => findState(device, key, (value): value is number => typeof value === "number");
/** The first capability that reports yes or no under this name. */
export const booleanState = (device: Device, key: string) => findState(device, key, (value): value is boolean => typeof value === "boolean");

/** Something is wrong with a device; the most urgent thing first. */
export type DeviceProblem = "smoke" | "unreachable" | "batteryLow";
const URGENCY: DeviceProblem[] = ["smoke", "unreachable", "batteryLow"];

export const problemOf = (device: Device): DeviceProblem | undefined => {
    if (booleanState(device, "isSmokeAlarm")?.value) return "smoke";
    if (device.state?.isReachable?.value === false) return "unreachable";
    if (device.state?.isBatteryLow?.value === true) return "batteryLow";
    return undefined;
};

/** The devices with a problem, the most urgent first. */
export const devicesWithProblem = (devices: Device[]): Device[] =>
    devices
        .flatMap((device) => {
            const problem = problemOf(device);
            return problem ? [{device, urgency: URGENCY.indexOf(problem)}] : [];
        })
        .sort((a, b) => a.urgency - b.urgency)
        .map(({device}) => device);

export type Climate = {temperature?: number, setpoint?: number, humidity?: number, heating: boolean};

/** The controller does not say that a radiator is on; a room that is colder than wished for is heated. */
export const climateOf = (device: Device): Climate => {
    const temperature = numberState(device, "temperature")?.value;
    const setpoint = (numberState(device, "setpointTemperature") ?? numberState(device, "pointTemperature"))?.value;
    return {
        temperature,
        setpoint,
        humidity: numberState(device, "humidity")?.value,
        heating: temperature !== undefined && setpoint !== undefined && setpoint > temperature
    };
};

/** Whether a light or a plug is on; undefined for a device that cannot be on. */
export const isOn = (device: Device): boolean | undefined => {
    switch (kindOf(device)) {
        case "hue":
            return hueParts(device).some((part) => readHueLightState(device, part).on === true);
        case "dimmer":
            return (numberState(device, "dimLevel")?.value ?? 0) > 0;
        case "plug":
        case "lightSwitch":
            return booleanState(device, "onState")?.value ?? false;
        default:
            return undefined;
    }
};

const NEVER = 0;

/** When any value of the device changed last. The controller reports 1970 for what never changed. */
export const lastChangeOf = (device: Device): string | undefined => {
    let latest: string | undefined;
    for (const capability of device.capabilityState ?? []) {
        for (const state of Object.values(capability.state ?? {}) as StateValue[]) {
            const changed = state?.lastChanged;
            if (!changed || Date.parse(changed) <= NEVER) continue;
            if (!latest || Date.parse(changed) > Date.parse(latest)) latest = changed;
        }
    }
    return latest;
};

export type DeviceGroup = {id: string, name: string | undefined, devices: Device[]};

const byName = (a: Device, b: Device) => a.config.name.localeCompare(b.config.name);

const byGroupName = (a: DeviceGroup, b: DeviceGroup) =>
    a.name === undefined ? 1 : b.name === undefined ? -1 : a.name.localeCompare(b.name);

/** The devices by room, rooms and devices by name; devices without a room come last. */
export const groupByRoom = (devices: Device[]): DeviceGroup[] => {
    const groups = new Map<string, DeviceGroup>();
    for (const device of devices) {
        const id = device.locationData?.id ?? "";
        const group = groups.get(id) ?? {id, name: device.locationData?.config.name, devices: []};
        group.devices.push(device);
        groups.set(id, group);
    }
    return [...groups.values()]
        .map((group) => ({...group, devices: group.devices.sort(byName)}))
        .sort(byGroupName);
};

/** The devices by what they are. The name of a kind is a matter of the language, so the caller has it. */
export const groupByKind = (devices: Device[], nameOf: (kind: DeviceKind) => string): DeviceGroup[] =>
    [...new Set(devices.map(kindOf))]
        .map((kind) => ({id: kind, name: nameOf(kind), devices: devices.filter((device) => kindOf(device) === kind).sort(byName)}))
        .sort((a, b) => a.name.localeCompare(b.name));

/** The devices by category; a device is listed under each of its categories, those without one come last. */
export const groupByCategory = (devices: Device[], categoryIdsOf: (device: Device) => string[], nameOf: (id: string) => string): DeviceGroup[] => {
    const groups = new Map<string, DeviceGroup>();
    for (const device of [...devices].sort(byName)) {
        const ids = categoryIdsOf(device);
        for (const id of ids.length > 0 ? ids : [""]) {
            const group = groups.get(id) ?? {id, name: id ? nameOf(id) : undefined, devices: []};
            group.devices.push(device);
            groups.set(id, group);
        }
    }
    return [...groups.values()].sort(byGroupName);
};

/** Whether all the words of the search are in the text, in any order. */
export const matchesSearch = (text: string, search: string): boolean =>
    search.toLowerCase().split(/\s+/).every((word) => text.toLowerCase().includes(word));

/** What has to be sent to switch a device on or off, and where. */
export type SwitchCommand = {
    capabilityId: string,
    namespace: string,
    property: string,
    on: boolean,
    valueFor: (on: boolean) => boolean | number
};

/** Commands to Hue lights go out in the controller's namespace, as in the original app. */
const HUE_NAMESPACE = "core.RWE";
const FULL = 100;

/** Undefined for what cannot be switched as a whole, like a sensor or a light with two halves. */
export const switchCommand = (device: Device): SwitchCommand | undefined => {
    const kind = kindOf(device);
    const level = (on: boolean) => on ? FULL : 0;
    if (kind === "plug" || kind === "lightSwitch") {
        const state = booleanState(device, "onState");
        return state && {capabilityId: state.capabilityId, namespace: device.product, property: "onState", on: state.value, valueFor: (on) => on};
    }
    if (kind === "dimmer") {
        const state = numberState(device, "dimLevel");
        return state && {capabilityId: state.capabilityId, namespace: device.product, property: "dimLevel", on: state.value > 0, valueFor: level};
    }
    if (kind === "hue" && hueParts(device).length === 1) {
        const onOff = booleanState(device, "onOff");
        if (onOff) return {capabilityId: onOff.capabilityId, namespace: HUE_NAMESPACE, property: "onOff", on: onOff.value, valueFor: (on) => on};
        const brightness = numberState(device, "brightness");
        return brightness && {capabilityId: brightness.capabilityId, namespace: HUE_NAMESPACE, property: "brightness", on: brightness.value > 0, valueFor: level};
    }
    return undefined;
};

/** A state the user made up, like "on holiday". It is no thing in a room, but scenarios can ask for it. */
export const isUserState = (device: Device): boolean => device.type === USER_STATE;

export const userStateCommand = (device: Device): SwitchCommand | undefined => {
    const state = isUserState(device) ? booleanState(device, "value") : undefined;
    return state && {capabilityId: state.capabilityId, namespace: device.product, property: "value", on: state.value, valueFor: (on) => on};
};

/** The siren of a smoke detector can be switched, too. It is no light, so it is not in `switchCommand`. */
export const sirenCommand = (device: Device): SwitchCommand | undefined => {
    const siren = kindOf(device) === "smoke" ? booleanState(device, "onState") : undefined;
    return siren && {capabilityId: siren.capabilityId, namespace: device.product, property: "onState", on: siren.value, valueFor: (on) => on};
};
