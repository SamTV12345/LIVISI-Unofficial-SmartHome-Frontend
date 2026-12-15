import {describe, expect, it} from "vitest";
import type {Interaction} from "@/models/Interaction";
import {
    applyHeatingSchedulesToInteraction,
    buildHeatingTimelineSegments,
    getHeatingDayLabel,
    isHeatingAutomation,
    minutesToTimeInput,
    minutesToTimeWithSeconds,
    normalizeHeatingPeriods,
    parseHeatingDaySchedules,
    timeInputToMinutes,
    validateHeatingPeriods,
    validateHeatingSchedules,
    type HeatingPeriod
} from "@/features/automation/heatingAutomation";

const TARGET = "/capability/aaaa";

const rule = (startTime: string, temperature: number, dayOfWeek = 62, extra: Record<string, unknown> = {}) => ({
    id: `rule-${dayOfWeek}-${startTime}`,
    triggers: [{
        type: "Custom",
        subtype: "WeeklyTrigger",
        source: "/capability/clock",
        namespace: "core.RWE",
        properties: {dayOfWeek, startTime, recurrenceInterval: 1, ...extra}
    }],
    actions: [{
        type: "SetState",
        namespace: "core.RWE",
        target: TARGET,
        params: {setpointTemperature: {type: "Constant", value: temperature}}
    }]
});

const interaction = (rules: Interaction["rules"], tags: Record<string, string> = {}): Interaction => ({
    id: "heating-1",
    created: "2024-01-01T00:00:00",
    modified: "2024-01-01T00:00:00",
    name: "Heizung",
    rules,
    tags
});

const period = (startMinutes: number, endMinutes: number, temperature: number, id = `${startMinutes}`): HeatingPeriod =>
    ({id, startMinutes, endMinutes, temperature});

describe("isHeatingAutomation", () => {
    it("recognises the template tag", () => {
        expect(isHeatingAutomation({...interaction([]), tags: {scenarioTemplateId: "HeatingRoom"}})).toBe(true);
    });

    it("recognises a weekly trigger with a setpoint action", () => {
        expect(isHeatingAutomation(interaction([rule("06:00:00", 21)]))).toBe(true);
    });

    it("rejects an interaction that only has a button trigger", () => {
        const other = interaction([{
            triggers: [{type: "Event", source: "/capability/x"}],
            actions: [{namespace: "core.RWE", target: TARGET, params: {onState: {value: true}}}]
        }]);
        expect(isHeatingAutomation(other)).toBe(false);
    });

    it("rejects an interaction without rules", () => {
        expect(isHeatingAutomation(interaction([]))).toBe(false);
        expect(isHeatingAutomation({...interaction([]), rules: undefined as never})).toBe(false);
    });

    it("recognises a weekly trigger by its properties even without the subtype", () => {
        const bare = interaction([{
            triggers: [{properties: {dayOfWeek: 2, startTime: "06:00:00"}}],
            actions: [{namespace: "core.RWE", target: TARGET, params: {setpointTemperature: {value: 20}}}]
        }]);
        expect(isHeatingAutomation(bare)).toBe(true);
    });
});

describe("parseHeatingDaySchedules", () => {
    it("turns weekly rules into a base temperature with periods", () => {
        const schedules = parseHeatingDaySchedules(interaction(
            [rule("00:00:00", 17), rule("06:00:00", 21), rule("08:00:00", 17), rule("17:00:00", 22), rule("22:00:00", 17)],
            {baseTemperatureId_62: "17"}
        ));
        expect(schedules).toHaveLength(1);
        const [day] = schedules;
        expect(day.dayMask).toBe(62);
        expect(day.baseTemperature).toBe(17);
        expect(day.targetCapability).toBe(TARGET);
        expect(day.triggerSource).toBe("/capability/clock");
        expect(day.recurrenceInterval).toBe(1);
        expect(day.periods.map((p) => [p.startMinutes, p.endMinutes, p.temperature])).toEqual([
            [360, 480, 21],
            [1020, 1320, 22]
        ]);
    });

    it("falls back to the first point when the base temperature tag is missing", () => {
        const [day] = parseHeatingDaySchedules(interaction([rule("00:00:00", 18), rule("06:00:00", 21)]));
        expect(day.baseTemperature).toBe(18);
    });

    it("falls back to 20 degrees when nothing is known", () => {
        expect(parseHeatingDaySchedules(interaction([rule("23:59:00", 20)]))[0].baseTemperature).toBe(20);
    });

    it("keeps every day mask apart and sorts them", () => {
        const schedules = parseHeatingDaySchedules(interaction([rule("06:00:00", 21, 65), rule("06:00:00", 20, 62)]));
        expect(schedules.map((s) => s.dayMask)).toEqual([62, 65]);
    });

    it("ignores rules it cannot read", () => {
        const schedules = parseHeatingDaySchedules(interaction([
            rule("not-a-time", 21),
            rule("25:00:00", 21),
            rule("06:00:00", Number.NaN),
            {triggers: [], actions: []}
        ]));
        expect(schedules).toEqual([]);
    });

    it("clamps and rounds temperatures to half degrees between 6 and 30", () => {
        const [day] = parseHeatingDaySchedules(interaction([rule("00:00:00", 3), rule("06:00:00", 35), rule("12:00:00", 20.3)]));
        const temperatures = day.periods.map((p) => p.temperature);
        expect(temperatures).toContain(30);
        expect(temperatures).toContain(20.5);
        expect(day.baseTemperature).toBe(6);
    });

    it("reads temperatures given as strings", () => {
        const [day] = parseHeatingDaySchedules(interaction([{
            ...rule("06:00:00", 0),
            actions: [{namespace: "core.RWE", target: TARGET, params: {setpointTemperature: {value: "22.5"}}}]
        }], {baseTemperatureId_62: "18"}));
        expect(day.periods[0].temperature).toBe(22.5);
    });

    it("defaults the day mask to every day", () => {
        const noDay = interaction([{
            triggers: [{subtype: "WeeklyTrigger", properties: {startTime: "06:00:00"}}],
            actions: [{namespace: "core.RWE", target: TARGET, params: {setpointTemperature: {value: 21}}}]
        }]);
        expect(parseHeatingDaySchedules(noDay)[0].dayMask).toBe(127);
    });
});

describe("applyHeatingSchedulesToInteraction", () => {
    const base = interaction([rule("00:00:00", 17), rule("06:00:00", 21), rule("08:00:00", 17)], {baseTemperatureId_62: "17", other: "keep"});

    it("round-trips what it parsed", () => {
        const schedules = parseHeatingDaySchedules(base);
        const written = applyHeatingSchedulesToInteraction(base, schedules);
        expect(parseHeatingDaySchedules(written)).toEqual(schedules);
    });

    it("reuses the ids of rules that are still needed", () => {
        const written = applyHeatingSchedulesToInteraction(base, parseHeatingDaySchedules(base));
        expect(written.rules.map((r) => r.id)).toEqual(["rule-62-00:00:00", "rule-62-06:00:00", "rule-62-08:00:00"]);
    });

    it("writes one rule per switching point and drops the others", () => {
        const [day] = parseHeatingDaySchedules(base);
        const changed = {...day, periods: [period(0, 360, 19), period(1000, 1100, 23)]};
        const written = applyHeatingSchedulesToInteraction(base, [changed]);
        const times = written.rules.map((r) => (r.triggers?.[0] as {properties: {startTime: string}}).properties.startTime);
        expect(times).toEqual(["00:00:00", "06:00:00", "16:40:00", "18:20:00"]);
        const temperatures = written.rules.map((r) => (r.actions?.[0].params.setpointTemperature as {value: number}).value);
        expect(temperatures).toEqual([19, 17, 23, 17]);
    });

    it("keeps unrelated tags and replaces the base temperature tags", () => {
        const [day] = parseHeatingDaySchedules(base);
        const written = applyHeatingSchedulesToInteraction(
            {...base, tags: {...base.tags, baseTemperatureId_1: "99"}},
            [{...day, baseTemperature: 18.2}]
        );
        expect(written.tags).toEqual({other: "keep", baseTemperatureId_62: "18"});
    });

    it("uses defaults for a schedule that has no origin", () => {
        const written = applyHeatingSchedulesToInteraction(interaction([]), [
            {dayMask: 127, baseTemperature: 20, periods: [period(60, 120, 22)], targetCapability: TARGET}
        ]);
        const trigger = written.rules[0].triggers?.[0] as {source: string, namespace: string, properties: {recurrenceInterval: number}};
        expect(trigger.source).toBe("/capability/74a80bc401bf4107b4b02c4900447f1b");
        expect(trigger.namespace).toBe("core.RWE");
        expect(trigger.properties.recurrenceInterval).toBe(1);
        expect(written.rules[0].actions?.[0].type).toBe("SetState");
    });

    it("does not modify the interaction it was given", () => {
        const copy = JSON.parse(JSON.stringify(base));
        applyHeatingSchedulesToInteraction(base, [{dayMask: 62, baseTemperature: 20, periods: [], targetCapability: TARGET}]);
        expect(base).toEqual(copy);
    });
});

describe("periods", () => {
    it("normalizes, drops empty periods and sorts", () => {
        const result = normalizeHeatingPeriods([period(600, 700, 21.2), period(100, 100, 20), period(-5, 50, 40)]);
        expect(result.map((p) => [p.startMinutes, p.endMinutes, p.temperature])).toEqual([[0, 50, 30], [600, 700, 21]]);
    });

    it("sorts by end time when periods start together", () => {
        const result = normalizeHeatingPeriods([period(60, 300, 20, "a"), period(60, 120, 20, "b")]);
        expect(result.map((p) => p.id)).toEqual(["b", "a"]);
    });

    it("accepts periods that touch but do not overlap", () => {
        expect(validateHeatingPeriods([period(0, 60, 20), period(60, 120, 21)])).toBeUndefined();
    });

    it("reports an overlap between two periods", () => {
        expect(validateHeatingPeriods([period(0, 60, 20), period(30, 120, 21)])).toBe("Ueberlappung zwischen Zeitraum 1 und 2.");
    });

    it("names the day when a schedule is invalid", () => {
        const message = validateHeatingSchedules([
            {dayMask: 127, baseTemperature: 20, periods: []},
            {dayMask: 62, baseTemperature: 20, periods: [period(0, 60, 20), period(30, 90, 20)]}
        ]);
        expect(message).toBe("Mo-Fr: Ueberlappung zwischen Zeitraum 1 und 2.");
        expect(validateHeatingSchedules([{dayMask: 127, baseTemperature: 20, periods: []}])).toBeUndefined();
    });
});

describe("buildHeatingTimelineSegments", () => {
    it("fills the gaps with the base temperature", () => {
        expect(buildHeatingTimelineSegments(17, [period(360, 480, 21)])).toEqual([
            {startMinutes: 0, endMinutes: 360, temperature: 17},
            {startMinutes: 360, endMinutes: 480, temperature: 21},
            {startMinutes: 480, endMinutes: 1440, temperature: 17}
        ]);
    });

    it("is one segment for a day without periods", () => {
        expect(buildHeatingTimelineSegments(17.3, [])).toEqual([{startMinutes: 0, endMinutes: 1440, temperature: 17.5}]);
    });

    it("has no gap when a period spans the whole day", () => {
        expect(buildHeatingTimelineSegments(17, [period(0, 1440, 22)])).toEqual([{startMinutes: 0, endMinutes: 1440, temperature: 22}]);
    });
});

describe("time helpers", () => {
    it("formats minutes with and without seconds", () => {
        expect(minutesToTimeInput(0)).toBe("00:00");
        expect(minutesToTimeInput(75)).toBe("01:15");
        expect(minutesToTimeWithSeconds(1439)).toBe("23:59:00");
        expect(minutesToTimeInput(1440)).toBe("00:00");
        expect(minutesToTimeInput(-10)).toBe("00:00");
    });

    it("parses time inputs", () => {
        expect(timeInputToMinutes("06:30")).toBe(390);
        expect(timeInputToMinutes("06:30:15")).toBe(390);
        expect(timeInputToMinutes("24:00")).toBeUndefined();
        expect(timeInputToMinutes("12:60")).toBeUndefined();
        expect(timeInputToMinutes("12")).toBeUndefined();
        expect(timeInputToMinutes("ab:cd")).toBeUndefined();
    });

    it("names the common day masks", () => {
        expect(getHeatingDayLabel(127)).toBe("Jeder Tag");
        expect(getHeatingDayLabel(62)).toBe("Mo-Fr");
        expect(getHeatingDayLabel(65)).toBe("Sa-So");
        expect(getHeatingDayLabel(2)).toBe("Montag");
        expect(getHeatingDayLabel(1)).toBe("Sonntag");
        expect(getHeatingDayLabel(3)).toBe("Tagesmaske 3");
    });
});
