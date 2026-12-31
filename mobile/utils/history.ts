import {Device} from "@/models/Device";

export type HistoryPoint = {time: string, value: number};

/** Something of a device whose course can be drawn. */
export type Measurement = {
    capability: string;
    property: string;
    label: string;
    unit: string;
};

const HOUR = 3_600_000;
export const RANGES = [
    {label: "24 h", hours: 24},
    {label: "7 Tage", hours: 24 * 7},
    {label: "30 Tage", hours: 24 * 30},
    {label: "1 Jahr", hours: 24 * 365}
] as const;

/** What people want to see over time, in this order. */
const KNOWN: Record<string, {label: string, unit: string}> = {
    temperature: {label: "Temperatur", unit: "°C"},
    setpointTemperature: {label: "Zieltemperatur", unit: "°C"},
    humidity: {label: "Luftfeuchte", unit: "%"},
    powerConsumptionWatt: {label: "Leistung", unit: "W"},
    powerInWatt: {label: "Leistung", unit: "W"},
    luminance: {label: "Helligkeit", unit: "%"},
    dimLevel: {label: "Helligkeit", unit: "%"},
    shutterLevel: {label: "Rollladen", unit: "%"},
    carbonDioxideLevel: {label: "CO₂", unit: "ppm"},
    noiseLevel: {label: "Lautstärke", unit: "dB"}
};

export const measurementsOf = (device: Device): Measurement[] => {
    const entries = (device.capabilityState ?? []).flatMap(({id, state}) =>
        Object.entries((state ?? {}) as Record<string, {value?: unknown} | null>).map(([property, entry]) => ({id, property, value: entry?.value})));
    return Object.entries(KNOWN).flatMap(([property, texts]) => {
        const entry = entries.find((candidate) => candidate.property === property && typeof candidate.value === "number");
        return entry ? [{capability: entry.id, property, ...texts}] : [];
    });
};

/** The period up to now, by five minutes, so that opening the page again can use the last answer. */
export const periodOf = (hours: number, now: Date) => {
    const end = Math.ceil(now.getTime() / (HOUR / 12)) * (HOUR / 12);
    return {start: new Date(end - hours * HOUR).toISOString(), end: new Date(end).toISOString()};
};

/** Below this the noise of a sensor would look like a mountain. */
const SMALLEST_SPAN = 4;

export type Course = {
    /** The `d` of an SVG path. */
    path: string;
    low: number;
    high: number;
};

/** The points as a line in a box of this size. */
export const courseOf = (points: HistoryPoint[], period: {start: string, end: string}, width: number, height: number): Course | undefined => {
    if (points.length === 0 || width <= 0) {
        return undefined;
    }
    const values = points.map(({value}) => value);
    const missing = Math.max(0, SMALLEST_SPAN - (Math.max(...values) - Math.min(...values))) / 2;
    const low = Math.floor(Math.min(...values) - missing);
    const high = Math.ceil(Math.max(...values) + missing);
    const start = Date.parse(period.start);
    const span = Date.parse(period.end) - start;
    const path = points.map(({time, value}, index) => {
        const x = Math.min(1, Math.max(0, (Date.parse(time) - start) / span)) * width;
        const y = height - (value - low) / (high - low) * height;
        return `${index === 0 ? "M" : "L"}${x.toFixed(1)} ${y.toFixed(1)}`;
    }).join(" ");
    return {path, low, high};
};
