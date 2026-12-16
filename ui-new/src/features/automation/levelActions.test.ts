import {describe, expect, it} from "vitest";
import type {InteractionRule} from "@/models/Interaction";
import type {AllThingsResponse} from "@/models/AllThings";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {buildInteractionRulesFromDrafts} from "@/features/automation/ruleDraftBuilding";
import {clampLevel} from "@/features/automation/ruleDraftTypes";
import {createRuleDraftsFromInteraction} from "@/features/automation/ruleDraftParsing";
import {switchActionKind, validateAutomationRuleDrafts} from "@/features/automation/automationRuleEditor";

const things = {
    devices: {
        dim: {id: "dim", config: {name: "Dimmer"}, product: "core.RWE", capabilities: ["/capability/dim-cap"],
            capabilityState: [{id: "dim-cap", state: {dimLevel: {value: 40}}}]},
        hue: {id: "hue", config: {name: "Hue"}, product: "Hue.Philips", capabilities: ["/capability/hue-b", "/capability/hue-t"],
            capabilityState: [{id: "hue-b", state: {brightness: {value: 10}}}, {id: "hue-t", state: {colorTemperature: {value: 3000}}}]},
        plug: {id: "plug", config: {name: "Plug"}, product: "core.RWE", capabilities: ["/capability/plug-cap"],
            capabilityState: [{id: "plug-cap", state: {onState: {value: true}}}]}
    },
    locations: [], capabilities: [], messages: [], interactions: []
} as unknown as AllThingsResponse;

const rule = (params: Record<string, unknown>, target = "/capability/hue-b"): InteractionRule => ({
    id: "r",
    triggers: [{type: "Event", eventType: "ButtonPressed", namespace: "core.RWE", source: "/capability/button-1", conditions: []}],
    actions: [{type: "SetState", namespace: "Hue.Philips", target, params}]
});

describe("light level actions", () => {
    const catalog = buildCapabilityCatalog(things);

    it("offers only lights that can be dimmed as targets and knows their setting", () => {
        expect(catalog.levelTargets.map((option) => [option.id, option.levelProperty]).sort())
            .toEqual([["dim-cap", "dimLevel"], ["hue-b", "brightness"], ["hue-t", "colorTemperature"]]);
    });

    it("cuts values to what the controller accepts", () => {
        expect(clampLevel("brightness", 140)).toBe(100);
        expect(clampLevel("dimLevel", -3)).toBe(0);
        expect(clampLevel("colorTemperature", 100)).toBe(2000);
        expect(clampLevel("colorTemperature", 9000)).toBe(6500);
    });

    it("reads a colour temperature action from the controller and writes it back unchanged", () => {
        const source = rule({colorTemperature: {type: "Constant", value: 2700}}, "/capability/hue-t");
        const [draft] = createRuleDraftsFromInteraction({id: "i", rules: [source]} as never);
        expect(draft.action).toMatchObject({kind: "level", property: "colorTemperature", value: 2700, target: "hue-t"});
        const [rebuilt] = buildInteractionRulesFromDrafts([draft], catalog);
        expect(rebuilt.actions).toEqual([{
            type: "SetState", namespace: "Hue.Philips", target: "/capability/hue-t",
            params: {colorTemperature: {desc: "/desc/function/Constant", type: "Constant", value: 2700}}
        }]);
    });

    it("starts at full brightness of the first light when the action kind is switched to level", () => {
        const [draft] = createRuleDraftsFromInteraction({id: "i", rules: [rule({onState: {type: "Constant", value: true}})]} as never);
        const switched = switchActionKind(draft, "level", catalog);
        expect(switched.action).toMatchObject({kind: "level", value: 100});
        expect(validateAutomationRuleDrafts([switched])).toBeUndefined();
    });

    it("rejects a value outside the range of the light", () => {
        const [draft] = createRuleDraftsFromInteraction({id: "i", rules: [rule({brightness: {type: "Constant", value: 50}})]} as never);
        const broken = {...draft, action: {...(draft.action as object), value: 150}} as typeof draft;
        expect(validateAutomationRuleDrafts([broken])).toMatch(/ausserhalb 0-100/);
    });

    it("keeps an action it does not know as it is", () => {
        const [draft] = createRuleDraftsFromInteraction({id: "i", rules: [rule({hue: {type: "Constant", value: 5}})]} as never);
        expect(draft.action.kind).toBe("unknown");
    });
});
