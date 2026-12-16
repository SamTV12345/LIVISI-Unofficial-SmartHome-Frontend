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

const findCapability = (device: Device, key: string, type: "number" | "boolean") =>
    (device.capabilityState ?? []).find((capability) => typeof capability.state?.[key]?.value === type);

/** The capability that holds the state `key`, if the light has one; used to address a command. */
export const hueCapabilityId = (device: Device, key: string, type: "number" | "boolean" = "number"): string | undefined =>
    findCapability(device, key, type)?.id;

const readValue = <T,>(device: Device, key: string, type: "number" | "boolean"): T | undefined =>
    findCapability(device, key, type)?.state[key].value as T | undefined;

/**
 * Reads what the Hue capabilities report. The state names are the `action` names of the original app's table
 * (onOff, brightness, colorTemperature); hue and saturation come from a public dump of an ExtendedColorLight.
 */
export const readHueLightState = (device: Device): HueLightState => {
    const brightness = readValue<number>(device, "brightness", "number");
    return {
        on: readValue<boolean>(device, "onOff", "boolean") ?? (brightness === undefined ? undefined : brightness > 0),
        brightness,
        colorTemperature: readValue<number>(device, "colorTemperature", "number"),
        hue: readValue<number>(device, "hue", "number"),
        saturation: readValue<number>(device, "saturation", "number")
    };
};
