import {describe, expect, it} from "vitest";
import {canSwitchAutomation, isAutomationOn, isScene, withAutomationSwitched} from "@/features/automation/automationSwitch";
import {heatingToday} from "@/features/automation/heatingToday";
import {aDevice} from "@/test/devices";
import type {Interaction} from "@/models/Interaction";

const automation = (rest: Partial<Interaction> = {}): Interaction => ({id: "a", created: "", modified: "", rules: [], ...rest});
const NOW = new Date("2026-12-22T08:00:00Z");

describe("switching an automation", () => {
    it("goes off and on again and is then as it was", () => {
        const off = withAutomationSwitched(automation(), false, NOW);
        expect(off.validFrom).toBe("2000-12-22T08:00:00.000Z");
        expect(isAutomationOn(off)).toBe(false);
        expect(canSwitchAutomation(off)).toBe(true);

        const on = withAutomationSwitched(off, true, NOW);
        expect(isAutomationOn(on)).toBe(true);
        expect(JSON.parse(JSON.stringify(on))).toEqual(automation());
    });

    it("uses the flag of an automation that has one", () => {
        expect(withAutomationSwitched(automation({tags: {enabled: "true", other: "x"}}), false)).toMatchObject({tags: {enabled: "false", other: "x"}});
    });

    it("does not touch a period that somebody chose", () => {
        expect(canSwitchAutomation(automation({validFrom: "2026-12-24T00:00:00Z", validTo: "2027-01-06T00:00:00Z"}))).toBe(false);
        expect(canSwitchAutomation(automation({validTo: "2027-01-06T00:00:00Z"}))).toBe(false);
    });

    it("leaves the controller's own ones alone", () => {
        expect(canSwitchAutomation(automation({isInternal: true}))).toBe(false);
    });

    it("takes one that nothing starts for a scene", () => {
        expect(isScene(automation({rules: [{actions: []}]}))).toBe(true);
        expect(isScene(automation({rules: [{triggers: [{}]}]}))).toBe(false);
        expect(isScene(automation())).toBe(false);
    });
});

describe("the heating plan of today", () => {
    const at = (startTime: string, value: number, dayOfWeek: number, capability = "c-setpointTemperature") => ({
        triggers: [{type: "CustomTrigger", subtype: "WeeklyTrigger", namespace: "Calendar.RWE", properties: {dayOfWeek, startTime, recurrenceInterval: 1}}],
        actions: [{type: "SetState", namespace: "core.RWE", target: `/capability/${capability}`, params: {setpointTemperature: {type: "Constant", value}}}]
    });
    const room = aDevice("c", "VRCC", {states: {setpointTemperature: 20}});
    const monday = new Date(2026, 11, 21, 12);
    const sunday = new Date(2026, 11, 20, 12);
    const workdays = automation({tags: {baseTemperatureId_62: "17"}, rules: [at("06:00:00", 21, 62), at("09:00:00", 17, 62)]});

    it("covers the whole day without a gap", () => {
        const segments = heatingToday([workdays], room, monday)?.segments ?? [];
        expect(segments[0].startMinutes).toBe(0);
        expect(segments.at(-1)?.endMinutes).toBe(24 * 60);
        segments.slice(1).forEach((segment, index) => expect(segment.startMinutes).toBe(segments[index].endMinutes));
        expect(segments.find((segment) => segment.startMinutes === 6 * 60)?.temperature).toBe(21);
    });

    it("is for this day and this room only", () => {
        expect(heatingToday([workdays], room, sunday)).toBeUndefined();
        expect(heatingToday([workdays], aDevice("x", "VRCC", {states: {setpointTemperature: 20}}), monday)).toBeUndefined();
    });

    it("ignores a plan that is off", () => {
        expect(heatingToday([withAutomationSwitched(workdays, false, NOW)], room, monday)).toBeUndefined();
    });
});
