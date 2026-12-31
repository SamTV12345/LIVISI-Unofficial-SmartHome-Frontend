import {barsOf, calendarOf, ENERGY_RANGES, energyMeasurementsOf} from "../energy";
import type {Device} from "@/models/Device";

const [WEEK, , YEAR] = ENERGY_RANGES;
const now = new Date(2026, 11, 31, 20, 15);

describe("the energy of a meter", () => {
    const meter = {type: "TwoWayMeter", serialNumber: "sn-1", config: {}, capabilityData: [
        {type: "TwoWayMeterEnergyConsumptionSensor"}, {type: "TwoWayMeterEnergyFeedSensor"}, {type: "TwoWayMeterPowerConsumptionSensor"}
    ]} as unknown as Device;

    it("is what its capabilities count, asked for by the number of the meter", () => {
        expect(energyMeasurementsOf(meter)).toEqual([{meter: "sn-1", flow: "supply", label: "Bezogen"}, {meter: "sn-1", flow: "feedin", label: "Eingespeist"}]);
        expect(energyMeasurementsOf({...meter, config: {meterId: "42"}} as unknown as Device)[0].meter).toBe("42");
        expect(energyMeasurementsOf({...meter, type: "PSS"})).toEqual([]);
    });

    it("is asked for in whole days and months", () => {
        expect(calendarOf(WEEK, now)).toEqual({start: new Date(2026, 11, 25).toISOString(), end: new Date(2027, 0, 1).toISOString()});
        expect(calendarOf(YEAR, now)).toEqual({start: new Date(2026, 0, 1).toISOString(), end: new Date(2027, 0, 1).toISOString()});
    });

    it("is drawn at its day, also when days are missing", () => {
        const chart = barsOf([
            {time: new Date(2026, 11, 25).toISOString(), value: 4, cost: 1.2}, {time: new Date(2026, 11, 31).toISOString(), value: 2, cost: null}
        ], WEEK, calendarOf(WEEK, now), 700, 100)!;
        expect(chart.high).toBe(5);
        expect(chart.bars.map(({x, y, height}) => [x, y, height].map(Math.round))).toEqual([[15, 20, 80], [615, 60, 40]]);
        expect(chart).toMatchObject({total: 6, costs: 1.2, first: "25.12.", last: "31.12."});
    });

    it("has no costs without a tariff, and no chart without energy", () => {
        const time = new Date(2026, 11, 31).toISOString();
        expect(barsOf([{time, value: 0.03}], WEEK, calendarOf(WEEK, now), 700, 100)).toMatchObject({high: 0.05, costs: undefined});
        expect(barsOf([{time, value: 0}], WEEK, calendarOf(WEEK, now), 700, 100)).toBeUndefined();
        expect(barsOf([], WEEK, calendarOf(WEEK, now), 700, 100)).toBeUndefined();
    });
});
