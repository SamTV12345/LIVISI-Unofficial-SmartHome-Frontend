import type {Device} from "@/models/Device";

export type HueLightState = {
    /** Only set when the controller reports a boolean `onState` (OnOffLight); the name of that state is unverified. */
    on?: boolean,
    brightness?: number,
    colorTemperature?: number,
    hue?: number,
    saturation?: number
}

const readNumber = (device: Device, key: string): number | undefined => {
    for (const capability of device.capabilityState ?? []) {
        const value = capability.state?.[key]?.value;
        if (typeof value === "number") {
            return value;
        }
    }
    return undefined;
};

/**
 * Reads what the Hue capabilities report. The state names (brightness, colorTemperature, hue, saturation) come from
 * a public dump of an ExtendedColorLight; their value ranges are not documented, so the values are not scaled.
 */
export const readHueLightState = (device: Device): HueLightState => {
    let on: boolean | undefined;
    for (const capability of device.capabilityState ?? []) {
        const value = capability.state?.onState?.value;
        if (typeof value === "boolean") {
            on = value;
            break;
        }
    }
    return {
        on,
        brightness: readNumber(device, "brightness"),
        colorTemperature: readNumber(device, "colorTemperature"),
        hue: readNumber(device, "hue"),
        saturation: readNumber(device, "saturation")
    };
};
