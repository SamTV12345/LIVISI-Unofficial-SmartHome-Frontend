import {courseOf, measurementsOf, periodOf} from "../history";
import type {Device} from "@/models/Device";

const period = {start: "2026-12-31T00:00:00Z", end: "2026-12-31T10:00:00Z"};

describe("the history of a device", () => {
    it("has what is a number and worth seeing, with its unit", () => {
        const device = {capabilityState: [
            {id: "h", state: {humidity: {value: 48}}},
            {id: "t", state: {temperature: {value: 20.5}, isOk: {value: true}}},
            {id: "s", state: {setpointTemperature: {value: 21}, operationMode: {value: "Auto"}}},
            {id: "x", state: {onState: {value: true}, unknownNumber: {value: 7}}}
        ]} as unknown as Device;
        expect(measurementsOf(device).map(({capability, label, unit}) => [capability, label, unit]))
            .toEqual([["t", "Temperatur", "°C"], ["s", "Zieltemperatur", "°C"], ["h", "Luftfeuchte", "%"]]);
        expect(measurementsOf({} as Device)).toEqual([]);
    });

    it("asks for the same period within five minutes", () => {
        const first = periodOf(24, new Date("2026-12-31T10:01:00Z"));
        expect(first).toEqual({start: "2026-12-30T10:05:00.000Z", end: "2026-12-31T10:05:00.000Z"});
        expect(periodOf(24, new Date("2026-12-31T10:04:59Z"))).toEqual(first);
    });

    it("is drawn from left to right and from low to high", () => {
        const course = courseOf([
            {time: "2026-12-31T00:00:00Z", value: 10}, {time: "2026-12-31T05:00:00Z", value: 20}, {time: "2026-12-31T10:00:00Z", value: 15}
        ], period, 100, 50);
        expect(course).toEqual({path: "M0.0 50.0 L50.0 0.0 L100.0 25.0", low: 10, high: 20});
    });

    it("does not make a mountain out of noise", () => {
        const course = courseOf([{time: "2026-12-31T00:00:00Z", value: 20}, {time: "2026-12-31T10:00:00Z", value: 20.2}], period, 100, 50);
        expect(course).toMatchObject({low: 18, high: 23});
        expect(courseOf([], period, 100, 50)).toBeUndefined();
    });
});
