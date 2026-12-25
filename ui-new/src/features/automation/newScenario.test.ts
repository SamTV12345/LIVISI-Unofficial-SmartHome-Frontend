import {describe, expect, it} from "vitest";
import type {AllThingsResponse} from "@/models/AllThings";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {buildNewInteraction, disabledTimestamp, isScenarioNameValid} from "@/features/automation/newScenario";

const things = {
    devices: {
        wall: {id: "wall", config: {name: "Wandsender"}, product: "core.RWE", capabilities: ["/capability/btn"],
            capabilityData: [{id: "btn", type: "PushButtonSensor", device: "wall", config: {name: "Taste"}}]},
        plug: {id: "plug", config: {name: "Steckdose"}, product: "core.RWE", capabilities: ["/capability/sw"],
            capabilityData: [{id: "sw", type: "SwitchActuator", device: "plug", config: {name: "Schalter"}}]}
    },
    locations: [], capabilities: [], messages: [], interactions: []
} as unknown as AllThingsResponse;

describe("newScenario", () => {
    it("starts switched off, with an id and dates of its own and with a name that is trimmed", () => {
        const interaction = buildNewInteraction("  Abend ", buildCapabilityCatalog(things), new Date("2026-12-16T20:00:00Z"));
        expect(interaction).toMatchObject({id: expect.stringMatching(/^[0-9a-f]{32}$/), created: "2026-12-16T20:00:00.000Z", modified: "2026-12-16T20:00:00.000Z", name: "Abend", validFrom: "2000-12-16T20:00:00.000Z", validTo: "2000-12-16T20:00:00.000Z"});
        expect(interaction.tags).toEqual({description: "", homeScreenVisible: "false"});
    });

    it("brings one rule from the first button to the first switch", () => {
        const [rule] = buildNewInteraction("X", buildCapabilityCatalog(things)).rules;
        expect(rule.triggers).toHaveLength(1);
        expect(rule.actions).toMatchObject([{type: "SetState", target: "/capability/sw"}]);
    });

    it("marks a year-2000 window as disabled and needs a name", () => {
        expect(disabledTimestamp(new Date("2026-01-01T00:00:00Z")).startsWith("2000-")).toBe(true);
        expect(isScenarioNameValid("  ")).toBe(false);
        expect(isScenarioNameValid("A")).toBe(true);
    });
});
