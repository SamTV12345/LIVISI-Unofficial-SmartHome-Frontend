import {describe, expect, it} from "vitest";
import type {AllThingsResponse} from "@/models/AllThings";
import type {Interaction} from "@/models/Interaction";
import {isHeatingAutomation, parseHeatingDaySchedules} from "@/features/automation/heatingAutomation";
import {climateRooms, daySplitOf, heatingPlanFor, readWindowReduction, roomsForWindowReduction, splitDays, windowReductionFor, windowReductionRules} from "@/features/automation/roomPlans";

const device = (id: string, room: string, name: string, type: string, underlyingDeviceIds?: string[]) => ({
    id, location: `/location/${room}`, locationData: {id: room, config: {name: room.toUpperCase()}}, config: {name, underlyingDeviceIds},
    capabilities: [], capabilityData: [{id: `${id}-cap`, type, device: id, config: {name}}]
});
const things = {devices: Object.fromEntries([
    device("c1", "bad", "Raumklima", "RoomSetpoint", ["rst"]), device("w1", "bad", "Fenster links", "WindowDoorSensor"), device("w2", "bad", "Fenster rechts", "WindowDoorSensor"),
    device("c2", "flur", "Raumklima", "RoomSetpoint"), device("c3", "keller", "Raumklima", "RoomSetpoint", []), device("w3", "keller", "Luke", "WindowDoorSensor")
].map((entry) => [entry.id, entry]))} as unknown as AllThingsResponse;
const stored = (patch: Partial<Interaction>): Interaction => ({id: "i", created: "", modified: "", rules: [], ...patch});

describe("rooms", () => {
    const rooms = climateRooms(things);

    it("lists the rooms with a heating and leaves out a climate without a thermostat", () => {
        expect(rooms.map((room) => [room.name, room.windows.length])).toEqual([["BAD", 2], ["FLUR", 0]]);
    });

    it("offers window reduction where there are windows and none yet", () => {
        expect(roomsForWindowReduction(rooms).map((room) => room.id)).toEqual(["bad"]);
        expect(roomsForWindowReduction(rooms, [stored(windowReductionFor(rooms[0]))])).toEqual([]);
    });
});

describe("window reduction", () => {
    const [room] = climateRooms(things);
    const plan = windowReductionFor(room);

    it("turns down on the first open window and goes on once all are closed", () => {
        const [open, close] = plan.rules as {triggers: {source: string, conditions: unknown[]}[], constraints: unknown[], actions: {target: string, params: unknown}[]}[];
        expect(open.triggers.map((trigger) => trigger.source)).toEqual(["/capability/w1-cap", "/capability/w2-cap"]);
        expect(open.triggers.every((trigger) => trigger.conditions.length === 1)).toBe(true);
        expect(open.actions).toMatchObject([{type: "SetState", target: "/capability/c1-cap", params: {windowReductionActive: {type: "Constant", value: true}}}]);
        expect(close.triggers.every((trigger) => trigger.conditions.length === 0)).toBe(true);
        expect(close.constraints).toHaveLength(2);
        expect(close.actions).toMatchObject([{params: {windowReductionActive: {value: false}}}]);
        expect(plan.tags).toEqual({scenarioTemplateId: "WindowReduction", locationId: "bad", category: "ClimateId"});
    });

    it("reads back what it wrote and keeps ids and delays when it is changed", () => {
        expect(readWindowReduction(stored(plan))).toEqual({windows: ["w1-cap", "w2-cap"], climates: ["c1-cap"]});
        const old = plan.rules.map((rule) => ({...rule, conditionsEvaluationDelay: 30}));
        const changed = windowReductionRules({windows: ["w2-cap"], climates: ["c1-cap"]}, old);
        expect(changed.map((rule) => [rule.id, rule.conditionsEvaluationDelay])).toEqual(old.map((rule) => [rule.id, 30]));
    });

    it("is shown as ordinary rules after somebody has changed it by hand", () => {
        expect(readWindowReduction(stored({...plan, rules: [plan.rules[0]]}))).toBeUndefined();
        expect(readWindowReduction(stored({...plan, rules: [plan.rules[0], {...plan.rules[1], constraints: []}]}))).toBeUndefined();
        expect(readWindowReduction(stored({...plan, tags: {}}))).toBeUndefined();
    });
});

describe("heating plan", () => {
    const [room] = climateRooms(things);
    const plan = stored(heatingPlanFor(room, "clock"));

    it("is a heating plan of the room that runs on the controller's calendar", () => {
        expect(isHeatingAutomation(plan)).toBe(true);
        expect(plan.tags).toMatchObject({scenarioTemplateId: "HeatingRoom", baseTemperatureId_62: "18", baseTemperatureId_65: "18"});
        const schedules = parseHeatingDaySchedules(plan);
        expect(schedules).toMatchObject([{dayMask: 62, triggerSource: "/capability/clock", targetCapability: "/capability/c1-cap"}, {dayMask: 65}]);
        expect(schedules[0].periods).toMatchObject([{startMinutes: 360, endMinutes: 1320, temperature: 21}]);
        expect(plan.rules.every((rule) => typeof rule.id === "string")).toBe(true);
    });

    it("divides the days differently without losing the plan", () => {
        const two = parseHeatingDaySchedules(plan);
        expect(daySplitOf(two)).toBe("weekend");
        const seven = splitDays(two, "single");
        expect(daySplitOf(seven)).toBe("single");
        expect(seven.find((schedule) => schedule.dayMask === 64)!.periods[0].startMinutes).toBe(480);
        expect(seven.find((schedule) => schedule.dayMask === 2)!.periods[0].startMinutes).toBe(360);
        expect(daySplitOf(splitDays(seven, "same"))).toBe("same");
        expect(daySplitOf([{...two[0], dayMask: 3}])).toBeUndefined();
    });
});
