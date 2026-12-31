import {Device} from "@/models/Device";

/** How much energy it was from a time on, with the costs if there is a tariff. */
export type EnergySum = {time: string, value: number, cost?: number | null};

export type EnergyMeasurement = {meter: string, flow: string, label: string};

const METERS = ["AnalogMeter", "SmartMeter", "GenerationMeter", "TwoWayMeter", "EnergyMeter", "Inverter", "Storage", "StorageClassic", "StorageBasic", "StorageExtended"];

const BOUGHT = {flow: "supply", label: "Bezogen"};
const FED_IN = {flow: "feedin", label: "Eingespeist"};
const GENERATED = [{flow: "generation", label: "Erzeugt"}, {flow: "selfconsumption", label: "Eigenverbrauch"}];

/** What the capabilities of a meter count; the UI has the same in `energySources.ts`. */
const FLOWS: Record<string, {flow: string, label: string}[]> = {
    EnergyConsumptionSensor: [BOUGHT],
    TwoWayMeterEnergyConsumptionSensor: [BOUGHT],
    SupplyEnergySensor: [BOUGHT],
    TwoWayMeterEnergyFeedSensor: [FED_IN],
    EnergyFeedSensor: [FED_IN],
    FeedInEnergySensor: [FED_IN],
    GenerationMeterEnergySensor: GENERATED,
    EnergySensor: GENERATED,
    EnergyGenerationSensor: GENERATED
};

export const energyMeasurementsOf = (device: Device): EnergyMeasurement[] => {
    if (!METERS.includes(device.type)) {
        return [];
    }
    // A meter behind a gateway of its own is asked for by its id there.
    const meter = (device.config as {meterId?: string} | undefined)?.meterId || device.serialNumber;
    return (device.capabilityData ?? []).flatMap(({type}) => (FLOWS[type] ?? []).map((entry) => ({meter, ...entry})));
};

export const ENERGY_RANGES = [
    {label: "7 Tage", step: "day", count: 7},
    {label: "30 Tage", step: "day", count: 30},
    {label: "12 Monate", step: "month", count: 12},
    {label: "10 Jahre", step: "year", count: 10}
] as const;
export type EnergyRange = typeof ENERGY_RANGES[number];

/** The beginning of the day, month or year that is this many steps after the one of `now`. */
const stepFrom = (step: EnergyRange["step"], now: Date, steps: number): Date => {
    const [year, month, day] = [now.getFullYear(), now.getMonth(), now.getDate()];
    switch (step) {
        case "day": return new Date(year, month, day + steps);
        case "month": return new Date(year, month + steps, 1);
        case "year": return new Date(year + steps, 0, 1);
    }
};

/** Whole days, months or years including the current one. */
export const calendarOf = ({step, count}: EnergyRange, now: Date) => ({
    start: stepFrom(step, now, 1 - count).toISOString(),
    end: stepFrom(step, now, 1).toISOString()
});

const NAMES = {
    day: {day: "2-digit", month: "2-digit"},
    month: {month: "short", year: "2-digit"},
    year: {year: "numeric"}
} as const;

/** The end of the axis: 1, 2 or 5 with zeros. */
const roundUp = (value: number): number => {
    const power = 10 ** Math.floor(Math.log10(value));
    return Number(([1, 2, 5, 10].find((factor) => factor * power >= value * 0.999999)! * power).toPrecision(3));
};

/** The sums as bars in a box of this size, each at the place of its day, month or year. */
export const barsOf = (sums: EnergySum[], {step, count}: EnergyRange, period: {start: string, end: string}, width: number, height: number) => {
    const most = Math.max(0, ...sums.map(({value}) => value));
    if (most <= 0 || width <= 0) {
        return undefined;
    }
    const high = roundUp(most);
    const begins = new Date(period.start);
    const starts = Array.from({length: count}, (_, index) => stepFrom(step, begins, index).getTime());
    const room = width / count;
    const bars = sums.flatMap(({time, value}) => {
        const index = starts.filter((start) => start <= Date.parse(time)).length - 1;
        if (index < 0 || value <= 0) {
            return [];
        }
        const tall = value / high * height;
        return [{x: index * room + room * 0.15, y: height - tall, width: room * 0.7, height: tall}];
    });
    const costs = sums.flatMap(({cost}) => typeof cost === "number" ? [cost] : []);
    const name = (time: number) => new Date(time).toLocaleDateString("de-DE", NAMES[step]);
    return {
        bars,
        high,
        total: sums.reduce((sum, {value}) => sum + value, 0),
        costs: costs.length > 0 ? costs.reduce((sum, cost) => sum + cost, 0) : undefined,
        first: name(starts[0]),
        last: name(starts[count - 1])
    };
};
