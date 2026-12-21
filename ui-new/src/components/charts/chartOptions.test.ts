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

describe("chart options", () => {
    const data = [{timeString: "2026-12-21T10:00:00Z", value: 21.5}];
    const options = (language: string, dark: boolean) => buildChartOptions(data, {title: "Bad", unit: "°C", language, dark});

    it("shows local time, the reader's language and the unit", () => {
        const german = options("de-DE", false);
        expect(german.xaxis?.labels?.datetimeUTC).toBe(false);
        expect(german.chart?.defaultLocale).toBe("de");
        const format = (german.yaxis as {labels: {formatter: (value: number) => string}}).labels.formatter;
        expect(format(21.5)).toBe("21,5 °C");
        expect(options("nl", false).chart?.defaultLocale).toBe("en");
    });

    it("has light text in the dark and dark text in the light", () => {
        expect(options("de", true).theme?.mode).toBe("dark");
        expect(options("de", true).chart?.foreColor).not.toBe(options("de", false).chart?.foreColor);
    });
});
