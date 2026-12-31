import type {EnergyHistoryQuery} from "@/features/devices/energySources";
import {meterIdOf} from "@/features/devices/energySources";
import type {Measurement} from "@/features/devices/measurements";

export const RANGES = {"1h": 1, "4h": 4, "24h": 24, "7d": 24 * 7, "30d": 24 * 30, "1y": 24 * 365, "10y": 24 * 3650} as const;
export type RangeKey = keyof typeof RANGES;

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
/** Windows end at a multiple of this, so that pages opened shortly after another share an answer. */
const GRID = 5 * MINUTE;

const rolling = (range: RangeKey, now: Date) => {
    const end = Math.ceil(now.getTime() / GRID) * GRID;
    return {start: new Date(end - RANGES[range] * HOUR).toISOString(), end: new Date(end).toISOString()};
};

/** The request for what the gateway recorded of a measurement up to now. */
export const historyQuery = ({capabilityId = "", property}: Pick<Measurement, "capabilityId" | "property">, range: RangeKey, now: Date) => ({
    params: {query: {capability: capabilityId, property, ...rolling(range, now)}}
});

/** The same time a year ago. */
export const yearBefore = (time: Date) => new Date(new Date(time).setFullYear(time.getFullYear() - 1));

/** A shorter period says more about the weather of a day than about the year. */
export const hasYearBefore = ({energy}: Measurement, range: RangeKey) => !energy && (range === "30d" || range === "1y");

/** What one value of energy stands for in each range. */
const STEPS: Partial<Record<RangeKey, string>> = {"24h": "fifteenminutes", "7d": "day", "30d": "day", "1y": "month", "10y": "year"};

/** Whole days, months or years including the current one, as the first and the last bar would be too short otherwise. */
const calendar = (range: RangeKey, now: Date) => {
    const [year, month, day] = [now.getFullYear(), now.getMonth(), now.getDate()];
    const between = (start: Date, end: Date) => ({start: start.toISOString(), end: end.toISOString()});
    switch (range) {
        case "7d": return between(new Date(year, month, day - 6), new Date(year, month, day + 1));
        case "30d": return between(new Date(year, month, day - 29), new Date(year, month, day + 1));
        case "1y": return between(new Date(year, month - 11, 1), new Date(year, month + 1, 1));
        case "10y": return between(new Date(year - 9, 0, 1), new Date(year + 1, 0, 1));
        default: return rolling(range, now);
    }
};

/** Energy is added up for a while; over days and longer that is a bar for each. */
export const isAddedUp = ({energy}: Measurement, range: RangeKey): boolean => energy?.kind === "energy" && range !== "24h";

export const energyQuery = ({device, energy}: Measurement, range: RangeKey, now: Date): {params: {query: EnergyHistoryQuery}} => {
    const isEnergy = energy?.kind === "energy";
    return {
        params: {
            query: {
                kind: energy?.kind ?? "energy",
                ...(energy?.flow && {flow: energy.flow}),
                ...(isEnergy && {step: STEPS[range]}),
                meter: meterIdOf(device),
                ...(isEnergy ? calendar : rolling)(range, now)
            }
        }
    };
};

const USUAL: RangeKey[] = ["24h", "7d", "30d", "1y", "10y"];

const HOURS: RangeKey[] = ["1h", "4h"];

/** The controller has every reading of power, but only for hours. For longer the gateway has one of each minute. */
export const isRecorded = ({energy, capabilityId}: Pick<Measurement, "energy" | "capabilityId">, range: RangeKey): boolean =>
    !energy || (energy.kind === "power" && capabilityId !== undefined && !HOURS.includes(range));

const possibleRanges = ({energy, capabilityId}: Measurement): RangeKey[] => {
    switch (energy?.kind) {
        case "energy": return ["24h", "7d", "30d", "1y", "10y"];
        case "power": return capabilityId ? [...HOURS, ...USUAL] : HOURS;
        case "storage": return ["1h", "4h", "24h"];
        default: return [...HOURS, ...USUAL];
    }
};

/** The periods that all of the measurements have. */
export const rangesOf = (measurements: Measurement[]): RangeKey[] => {
    if (measurements.every(({energy}) => !energy)) return USUAL;
    return (Object.keys(RANGES) as RangeKey[]).filter((range) => measurements.every((entry) => possibleRanges(entry).includes(range)));
};
