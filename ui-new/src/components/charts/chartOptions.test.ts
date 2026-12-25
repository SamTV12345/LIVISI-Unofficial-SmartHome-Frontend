import {describe, expect, it} from "vitest";
import {axisRange, buildChartOptions, toDataPoints, unitOf} from "@/components/charts/chartOptions";

const row = (eventTime: string, dataValue: string) => ({eventTime, dataValue});

describe("chart data", () => {
    it("puts the controller's newest-first answer into the order of time and drops what is no number", () => {
        const points = toDataPoints([
            row("2026-12-21T12:00:00Z", "21.5"),
            row("2026-12-21T11:00:00Z", "Auto"),
            row("2026-12-21T10:00:00Z", "20")
        ]);
        expect(points.map((point) => point.value)).toEqual([20, 21.5]);
        expect(toDataPoints(undefined)).toEqual([]);
    });

    it("takes only the rows of the value that is asked for, unless the controller names it differently", () => {
        const rows = [{...row("2026-12-21T10:00:00Z", "4"), dataName: "energyPerDayInKWh"}, {...row("2026-12-21T10:00:00Z", "90"), dataName: "energyPerMonthInKWh"}];
        expect(toDataPoints(rows, "EnergyPerDayInKWh").map(({value}) => value)).toEqual([4]);
        expect(toDataPoints(rows, "other")).toHaveLength(2);
    });

    it("knows the unit of the measurements of the climate devices", () => {
        for (const type of ["RoomTemperature", "TemperatureSensor", "RoomSetpoint", "ThermostatActuator"]) expect(unitOf(type)).toBe("°C");
        for (const type of ["RoomHumidity", "HumiditySensor"]) expect(unitOf(type)).toBe("%");
        expect(unitOf("DimmerActuator")).toBeUndefined();
    });
});

describe("chart axis", () => {
    it("does not blow up small changes", () => {
        const {min, max} = axisRange([21.1, 21.2]);
        expect(max - min).toBeGreaterThanOrEqual(4);
        expect(min).toBeLessThan(21.1);
        expect(max).toBeGreaterThan(21.2);
    });

    it("has round numbers at its lines", () => {
        expect(axisRange([15.2, 24.8])).toEqual({min: 14, max: 26, tickAmount: 6});
        expect(axisRange([0, 87])).toEqual({min: 0, max: 100, tickAmount: 5});
        for (const values of [[21.1, 21.2], [18, 21.5], [44, 52], [5, 5]]) {
            const {min, max, tickAmount} = axisRange(values);
            expect((max - min) / tickAmount % 1).toBe(0);
        }
    });
});

describe("chart of energy", () => {
    const axisOf = (values: number[]) => {
        const data = values.map((value, index) => ({timeString: new Date(2026, 11, 1 + index).toISOString(), value}));
        return (buildChartOptions([{name: "e", unit: "kWh", data, bars: "day"}], {language: "de", dark: false}).yaxis as Array<{min: number, max: number, tickAmount: number}>)[0];
    };

    it("begins at 0 and has round numbers, however small or large the amounts are", () => {
        expect(axisOf([0.05, 0.12])).toMatchObject({min: 0, tickAmount: 3});
        expect(axisOf([0.05, 0.12]).max).toBeCloseTo(0.15);
        expect(axisOf([2200, 3634])).toEqual(expect.objectContaining({min: 0, max: 4000, tickAmount: 4}));
    });
});

describe("chart options", () => {
    const line = (name: string, unit: string, value: number) => ({name, unit, data: [{timeString: "2026-12-21T10:00:00Z", value}]});
    const options = (language: string, dark: boolean) => buildChartOptions([line("Bad", "°C", 21.5)], {language, dark});

    it("shows local time, the reader's language and the unit", () => {
        const german = options("de-DE", false);
        expect(german.xaxis?.labels?.datetimeUTC).toBe(false);
        expect(german.chart?.defaultLocale).toBe("de");
        const format = (german.yaxis as Array<{labels: {formatter: (value: number) => string}}>)[0].labels.formatter;
        expect(format(21.5)).toBe("21,5 °C");
        expect(options("nl", false).chart?.defaultLocale).toBe("en");
    });

    it("gives the lines of one unit one axis and another unit its own on the right", () => {
        const compared = buildChartOptions([line("Bad", "°C", 22), line("Bad: Feuchte", "%", 60), line("Flur", "°C", 17)], {language: "de", dark: false});
        const axes = compared.yaxis as Array<{show: boolean, opposite: boolean, min: number, max: number}>;
        expect(axes.map(({show, opposite}) => [show, opposite])).toEqual([[true, false], [true, true], [false, false]]);
        // Both rooms are on the same scale, which holds the warmest and the coldest.
        expect([axes[0].min, axes[0].max]).toEqual([axes[2].min, axes[2].max]);
        expect(axes[0].min).toBeLessThanOrEqual(17);
        expect(axes[0].max).toBeGreaterThanOrEqual(22);
        expect(new Set(compared.colors).size).toBe(3);
        expect(compared.legend?.show).toBe(true);
        expect(options("de", false).legend?.show).toBe(false);
    });

    it("has light text in the dark and dark text in the light", () => {
        expect(options("de", true).theme?.mode).toBe("dark");
        expect(options("de", true).chart?.foreColor).not.toBe(options("de", false).chart?.foreColor);
    });
});
