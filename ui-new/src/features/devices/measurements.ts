import type {TFunction} from "i18next";
import {unitOf} from "@/components/charts/chartOptions";
import {energySourcesOf, type EnergySource} from "@/features/devices/energySources";
import {rangesOf} from "@/features/devices/historyQuery";
import {labelKeyOf, readingsOf, unitOfProperty} from "@/features/devices/deviceReadings";
import type {Device} from "@/models/Device";

/** Something of a device whose course can be drawn. */
export type Measurement = {
    /** Unique within the device, as it stands in the address. */
    key: string,
    device: Device,
    /** Missing for what only the controller adds up. */
    capabilityId: string | undefined,
    capabilityType: string,
    property: string,
    name: string,
    unit?: string,
    /** Where the controller keeps it, if it is not recorded by the gateway. */
    energy?: EnergySource
};

/** The value of a meter that is its power right now, if there is just one: the gateway records it like any other. */
const powerNow = (device: Device, capability: string) => {
    const values = readingsOf(device).filter(({capabilityType, property, value}) => capabilityType === capability && typeof value === "number" && unitOfProperty(property) === "W");
    return values.length === 1 ? values[0] : undefined;
};

const energyMeasurementsOf = (device: Device, t: TFunction): Measurement[] =>
    energySourcesOf(device).map(({capability, kind, flow, label, unit}) => {
        const recorded = kind === "power" ? powerNow(device, capability) : undefined;
        return {
            key: `${capability}.${flow ?? kind}`, device, capabilityId: recorded?.capabilityId, capabilityType: capability, property: recorded?.property ?? "",
            name: t(`ui_new.reading.${label}`), unit, energy: {kind, flow}
        };
    });

/** Only what is a number can be drawn. A capability with several values is there once for each. */
export const measurementsOf = (device: Device, t: TFunction): Measurement[] => {
    const recorded = energyMeasurementsOf(device, t);
    const elsewhere = new Set(recorded.map(({capabilityType}) => capabilityType));
    const numbers = readingsOf(device).filter(({capabilityType, value}) => capabilityType && !elsewhere.has(capabilityType) && typeof value === "number");
    return [...recorded, ...numbers.map((reading) => {
        const {capabilityId, capabilityType, property} = reading;
        const several = numbers.filter((other) => other.capabilityId === capabilityId).length > 1;
        const labelKey = labelKeyOf(device, reading);
        const label = labelKey && t(`ui_new.reading.${labelKey}`);
        const capabilityName = device.capabilityData?.find(({id}) => id === capabilityId)?.config?.name;
        return {
            key: several ? `${capabilityType}.${property}` : capabilityType,
            device,
            capabilityId,
            capabilityType,
            property,
            name: several ? label || `${capabilityName || capabilityType}: ${property}` : capabilityName || label || capabilityType,
            unit: unitOfProperty(property) ?? unitOf(capabilityType)
        };
    })];
};

/** A chart with more lines cannot be read, and it has room for two axes. */
const MOST_LINES = 5;
const MOST_UNITS = 2;

/** Whether a chart with these measurements has a place for another one, and a period that suits them all. */
export const fits = (chosen: Measurement[], candidate: Measurement): boolean => {
    if (chosen.length >= MOST_LINES || chosen.some((entry) => idOf(entry) === idOf(candidate))) return false;
    return rangesOf([...chosen, candidate]).length > 0 && new Set([...chosen, candidate].map(({unit}) => unit)).size <= MOST_UNITS;
};

export const idOf = ({device, key}: Measurement): string => `${device.id}~${key}`;
