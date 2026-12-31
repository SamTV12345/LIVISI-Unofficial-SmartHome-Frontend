import {describe, expect, it} from "vitest";
import {automationsOf, linkedDeviceIds, stateRows} from "@/features/devices/deviceRelations";
import {historyQuery} from "@/features/devices/historyQuery";
import {aDevice} from "@/test/devices";
import type {Interaction} from "@/models/Interaction";

const plug = aDevice("p", "PSS", {states: {onState: true}, changed: "2026-12-21T10:00:00Z"});

describe("what belongs to a device", () => {
    it("finds the automations that act on it", () => {
        const acting = (id: string, target: string, tags?: Record<string, string>) =>
            ({id, rules: [{actions: [{namespace: "x", params: {}, target, tags}]}]}) as unknown as Interaction;
        const found = automationsOf([
            acting("capability", "/capability/p-onState"),
            acting("device", "/device/p"),
            acting("tagged", "", {deviceBySelected: "/device/p"}),
            acting("other", "/capability/q-onState"),
            {id: "empty"} as unknown as Interaction
        ], plug);
        expect(found.map((entry) => entry.id)).toEqual(["capability", "device", "tagged"]);
    });

    it("reads linked devices from a list and from a text", () => {
        const linked = (underlyingDeviceIds: unknown) => linkedDeviceIds({...plug, config: {...plug.config, underlyingDeviceIds}} as unknown as typeof plug);
        expect(linked(["a", "b"])).toEqual(["a", "b"]);
        expect(linked("a, b,")).toEqual(["a", "b"]);
        expect(linked(undefined)).toEqual([]);
    });

    it("lists every value under the name of its capability", () => {
        expect(stateRows({...plug, capabilityData: [{id: "p-onState", type: "SwitchActuator", device: "p", config: {name: "Schalter", activityLogActive: false}}]}))
            .toEqual([{capabilityId: "p-onState", capabilityName: "Schalter", key: "onState", value: true, lastChanged: "2026-12-21T10:00:00Z"}]);
    });
});

describe("the question for a history", () => {
    const query = (now: string) => historyQuery({capabilityId: "p-onState", property: "onState"}, "24h", new Date(now)).params.query;

    it("covers a day and names the measurement", () => {
        const {start, end, capability, property} = query("2026-12-21T10:03:00Z");
        expect({capability, property}).toEqual({capability: "p-onState", property: "onState"});
        expect(Date.parse(end) - Date.parse(start)).toBe(24 * 60 * 60_000);
        expect(Date.parse(end)).toBeGreaterThanOrEqual(Date.parse("2026-12-21T10:03:00Z"));
    });

    it("is the same for pages opened shortly after another, so that they share the answer", () => {
        expect(query("2026-12-21T10:01:00Z")).toEqual(query("2026-12-21T10:04:59Z"));
    });
});
