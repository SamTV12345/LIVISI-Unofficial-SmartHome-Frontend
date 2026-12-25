import {describe, expect, it} from "vitest";
import type {Interaction} from "@/models/Interaction";
import {buildScenarioCopy, canCopyScenario} from "@/features/automation/copyScenario";

const source = (): Interaction => ({
    id: "s1", created: "x", modified: "y", name: "Abend", freezeTime: 30, isInternal: false,
    tags: {description: "d", homeScreenVisible: "true"},
    validFrom: "2024-01-01T00:00:00Z", validTo: "2099-01-01T00:00:00Z",
    rules: [{id: "r1", conditionEvaluationDelay: 5, triggers: [{type: "Custom"}], constraints: [],
        actions: [{id: "a1", type: "SetState", namespace: "core.RWE", target: "/capability/lamp", params: {onState: {type: "Constant", value: true}}}]}]
});

describe("copyScenario", () => {
    it("starts with ids of its own, switched off and hidden from the home screen", () => {
        const copy = buildScenarioCopy(source(), "(Kopie)", new Date("2026-12-16T20:00:00Z"));
        expect(copy).toMatchObject({created: "2026-12-16T20:00:00.000Z", name: "Abend (Kopie)", freezeTime: 30, validFrom: "2000-12-16T20:00:00.000Z", validTo: "2000-12-16T20:00:00.000Z"});
        expect(copy.tags).toEqual({description: "d", homeScreenVisible: "false"});
        const ids = [copy.id, copy.rules[0].id, copy.rules[0].actions?.[0].id];
        for (const id of ids) expect(id).toMatch(/^[0-9a-f]{32}$/);
        expect(new Set(ids).size).toBe(3);
    });

    it("keeps everything else of the rules", () => {
        const [rule] = buildScenarioCopy(source(), "(Kopie)").rules;
        expect(rule).toMatchObject({conditionEvaluationDelay: 5, triggers: [{type: "Custom"}]});
        expect(rule.actions?.[0]).toMatchObject({type: "SetState", target: "/capability/lamp", params: {onState: {value: true}}});
    });

    it("does not touch the original", () => {
        const original = source();
        buildScenarioCopy(original, "(Kopie)");
        expect(original.rules[0].id).toBe("r1");
        expect(original.validFrom).toBe("2024-01-01T00:00:00Z");
    });

    it("does not copy scenarios the controller manages itself", () => {
        expect(canCopyScenario({...source(), isInternal: true})).toBe(false);
        expect(canCopyScenario(source())).toBe(true);
    });
});
