import {describe, expect, it} from "vitest";
import {ApiError} from "@/lib/api/openapiClient";
import {countOf, problemCode, groupByRoom, isOpen, nextToReset, scenariosToShow, scenariosWaiting, stageOf, type RestoreDevice, type RestoreState} from "@/features/settings/restore/restoreModel";

const device = (serial: string, status: string, extra: Partial<RestoreDevice> = {}): RestoreDevice => ({
    serial, type: "PSS", name: `Gerät ${serial}`, room: "Küche", status, reason: null, ...extra
});

describe("restoreModel", () => {
    it("counts the open devices and picks the one to reset next, failed ones first", () => {
        const devices = [device("a", "present"), device("b", "waiting"), device("c", "failed"), device("d", "manual")];
        expect(devices.filter(isOpen).map((entry) => entry.serial)).toEqual(["b", "c"]);
        expect(nextToReset(devices)?.serial).toBe("c");
        expect(nextToReset([device("a", "present")])).toBeUndefined();
        expect(countOf(devices, "manual")).toBe(1);
    });

    it("treats a status it does not know as waiting", () => {
        expect(isOpen(device("a", "something-new"))).toBe(true);
    });

    it("groups by room, rooms alphabetically and no room last, open devices first", () => {
        const groups = groupByRoom([
            device("a", "configured", {room: "Bad"}),
            device("b", "waiting", {room: "Bad", name: "Zeta"}),
            device("c", "waiting", {room: null}),
            device("d", "waiting", {room: "Arbeitszimmer"})
        ]);
        expect(groups.map((group) => group.room)).toEqual(["Arbeitszimmer", "Bad", null]);
        expect(groups[1].devices.map((entry) => entry.serial)).toEqual(["b", "a"]);
    });

    it("knows the stage from the state", () => {
        const base: RestoreState = {id: null, running: false, open: 2, devices: [], scenarios: []};
        expect(stageOf(base)).toBe("plan");
        expect(stageOf({...base, id: 1, running: true})).toBe("running");
        expect(stageOf({...base, id: 1, open: 0})).toBe("done");
        // Nothing open before any restore ran is not "done": there is just nothing to do.
        expect(stageOf({...base, open: 0})).toBe("plan");
    });

    it("reads the code the gateway sent with an error, and nothing else", () => {
        expect(problemCode(new ApiError(404, '{"error":"x","code":"NOTHING_SAVED"}'))).toBe("NOTHING_SAVED");
        expect(problemCode(new ApiError(502, "not json"))).toBeUndefined();
        expect(problemCode(new ApiError(500, '{"code":7}'))).toBeUndefined();
        expect(problemCode(new Error("x"))).toBeUndefined();
    });

    it("lists the scenarios that are not on the controller, the failed first", () => {
        const scenarios = [
            {name: "Zuhause", status: "present", reason: null},
            {name: "Morgens", status: "waiting", reason: null},
            {name: "Abends", status: "failed", reason: "kaputt"},
            {name: "Alarm", status: "waiting", reason: null}
        ];
        expect(scenariosToShow(scenarios).map((scenario) => scenario.name)).toEqual(["Abends", "Alarm", "Morgens"]);
        expect(scenariosWaiting(scenarios)).toBe(2);
    });
});
