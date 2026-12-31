import {describe, expect, it} from "vitest";
import type {HeatingToday} from "@/features/automation/heatingToday";
import {preheatsOf, type HeatingReport} from "@/features/rooms/heatingReport";

const report: HeatingReport = {location: "bad", name: "Bad", minutesPerDegree: 20, usualStart: 17, warmUps: 5, hasWindows: true, windowMinutes: 0, windowTimes: 0, preheat: false};
const plan = (...segments: [number, number, number][]) =>
    ({segments: segments.map(([startMinutes, endMinutes, temperature]) => ({startMinutes, endMinutes, temperature}))}) as unknown as HeatingToday;

describe("when the heating would have to begin", () => {
    it("is told for every time the plan asks for more warmth", () => {
        const day = plan([0, 360, 17], [360, 480, 21], [480, 1020, 18], [1020, 1440, 21]);
        expect(preheatsOf(report, day)).toEqual([{time: 360, start: 280, target: 21}, {time: 1020, start: 940, target: 21}]);
    });

    it("may lie in the evening before", () => {
        expect(preheatsOf(report, plan([0, 30, 17], [30, 1440, 21]))).toEqual([{time: 30, start: 1390, target: 21}]);
    });

    it("is left out where nothing is known or the room is warm in no time", () => {
        const day = plan([0, 360, 17], [360, 1440, 21]);
        expect(preheatsOf({...report, minutesPerDegree: null}, day)).toEqual([]);
        expect(preheatsOf({...report, usualStart: 20.5}, day)).toEqual([]);
    });
});
