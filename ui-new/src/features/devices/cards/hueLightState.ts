import type {Device} from "@/models/Device";

export type HueLightState = {
    /** `onOff` (BrightnessOnOff, OnOffLight) wins; other lights are on when their brightness is above 0. */
    on?: boolean,
    brightness?: number,
    colorTemperature?: number,
    hue?: number,
    saturation?: number
}

/** Value ranges of the original LIVISI app (scenario action table and saturation slider). */
export const HUE_BRIGHTNESS_RANGE = {min: 0, max: 100} as const;
export const HUE_COLOR_TEMPERATURE_RANGE = {min: 2000, max: 6500} as const;
/** The controller reports the saturation as 0-255. */
export const HUE_SATURATION_MAX = 255;

/** A Luminaire has an upper and a lower light with capabilities of their own (`BrightnessTop`, `HueBottom` …). */
export type HuePart = "" | "Top" | "Bottom";

const partOfType = (type: string | undefined): HuePart => type?.endsWith("Top") ? "Top" : type?.endsWith("Bottom") ? "Bottom" : "";

const partOf = (device: Device, capabilityId: string): HuePart =>
    partOfType(device.capabilityData?.find((capability) => capability.id === capabilityId)?.type);

/** The parts a light has, in a fixed order; an ordinary light is one part without a name. */
export const hueParts = (device: Device): HuePart[] => {
    const found = new Set((device.capabilityState ?? []).map((capability) => partOf(device, capability.id)));
    const parts = (["", "Top", "Bottom"] as const).filter((part) => found.has(part));
    return parts.length > 0 ? parts : [""];
};

const findCapability = (device: Device, key: string, type: "number" | "boolean", part: HuePart) =>
    (device.capabilityState ?? []).find((capability) => typeof capability.state?.[key]?.value === type && partOf(device, capability.id) === part);

/** The capability that holds the state `key`, if the light has one; used to address a command. */
export const hueCapabilityId = (device: Device, key: string, type: "number" | "boolean" = "number", part: HuePart = ""): string | undefined =>
    findCapability(device, key, type, part)?.id;

const readValue = <T,>(device: Device, key: string, type: "number" | "boolean", part: HuePart): T | undefined =>
    findCapability(device, key, type, part)?.state[key].value as T | undefined;

/**
 * Reads what the Hue capabilities report. The state names are the `action` names of the original app's table
 * (onOff, brightness, colorTemperature); hue and saturation come from a public dump of an ExtendedColorLight.
 */
export const readHueLightState = (device: Device, part: HuePart = ""): HueLightState => {
    const brightness = readValue<number>(device, "brightness", "number", part);
    return {
        on: readValue<boolean>(device, "onOff", "boolean", part) ?? (brightness === undefined ? undefined : brightness > 0),
        brightness,
        colorTemperature: readValue<number>(device, "colorTemperature", "number", part),
        hue: readValue<number>(device, "hue", "number", part),
        saturation: readValue<number>(device, "saturation", "number", part)
    };
};
