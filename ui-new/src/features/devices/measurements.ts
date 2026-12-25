import type {TFunction} from "i18next";
import {unitOf} from "@/components/charts/chartOptions";
import {labelKeyOf, readingsOf, unitOfProperty} from "@/features/devices/deviceReadings";
import type {Device} from "@/models/Device";

/** Something of a device whose course can be drawn. */
export type Measurement = {
    /** Unique within the device, as it stands in the address. */
    key: string,
    device: Device,
    capabilityType: string,
    property: string,
    name: string,
    unit?: string
};

/** Only what is a number can be drawn. A capability with several values is there once for each. */
export const measurementsOf = (device: Device, t: TFunction): Measurement[] => {
    const numbers = readingsOf(device).filter(({capabilityType, value}) => capabilityType && typeof value === "number");
    return numbers.map((reading) => {
        const {capabilityId, capabilityType, property} = reading;
        const several = numbers.filter((other) => other.capabilityId === capabilityId).length > 1;
        const labelKey = labelKeyOf(device, reading);
        const label = labelKey && t(`ui_new.reading.${labelKey}`);
        const capabilityName = device.capabilityData?.find(({id}) => id === capabilityId)?.config?.name;
        return {
            key: several ? `${capabilityType}.${property}` : capabilityType,
            device,
            capabilityType,
            property,
            name: several ? label || `${capabilityName || capabilityType}: ${property}` : capabilityName || label || capabilityType,
            unit: unitOfProperty(property) ?? unitOf(capabilityType)
        };
    });
};

/** A chart with more lines cannot be read, and it has room for two axes. */
const MOST_LINES = 5;
const MOST_UNITS = 2;

/** Whether a chart with these measurements has a place for another one. */
export const fits = (chosen: Measurement[], candidate: Measurement): boolean => {
    if (chosen.length >= MOST_LINES || chosen.some((entry) => idOf(entry) === idOf(candidate))) return false;
    return new Set([...chosen, candidate].map(({unit}) => unit)).size <= MOST_UNITS;
};

export const idOf = ({device, key}: Measurement): string => `${device.id}~${key}`;
