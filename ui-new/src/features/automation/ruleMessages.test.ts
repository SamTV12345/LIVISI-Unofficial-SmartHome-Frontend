import {describe, expect, it, vi} from "vitest";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {buildInteractionRulesFromDrafts} from "@/features/automation/ruleDraftBuilding";
import {createRuleDraftsFromInteraction} from "@/features/automation/ruleDraftParsing";
import {messageAction, messagesOf, newRuleMessage, withSignals} from "@/features/automation/ruleMessages";
import {createDefaultRuleDraft, switchActionKind, validateAutomationRuleDrafts} from "@/features/automation/automationRuleEditor";
import type {Interaction, InteractionRule} from "@/models/Interaction";

const catalog = buildCapabilityCatalog({devices: {}} as never);
const light = {type: "SetState", namespace: "CosipDevices.RWE", target: "/capability/lamp", params: {onState: {type: "Constant", value: true}}};
const trigger = {type: "Event", eventType: "StateChanged", source: "/capability/door", conditions: []};
const scenario = (actions: InteractionRule["actions"]): Interaction => ({id: "s", created: "", modified: "", rules: [{id: "r", triggers: [trigger], constraints: [], tags: {}, actions}]});
const draft = {...createDefaultRuleDraft(catalog), message: {...newRuleMessage(), text: "Hello"}};
const stored = messagesOf([{...draft, message: {...draft.message, id: "d", capability: "signal"}}], "s", "Door");

describe("the message of a rule", () => {
    it("is found among the actions and written back", () => {
        const interaction = scenario([messageAction("signal"), light]);
        const [read] = createRuleDraftsFromInteraction(interaction, stored);
        expect(read).toMatchObject({editable: true, action: {kind: "onState", target: "lamp"}, message: {id: "d", capability: "signal", text: "Hello", push: true, sms: false}});
        expect(buildInteractionRulesFromDrafts([read], catalog)[0].actions).toEqual([light, messageAction("signal")]);
        expect(buildInteractionRulesFromDrafts([{...read, message: undefined}], catalog)[0].actions).toEqual([light]);
    });

    it("can be all that a rule does", () => {
        const [read] = createRuleDraftsFromInteraction(scenario([messageAction("signal")]), stored);
        expect(read).toMatchObject({editable: true, action: {kind: "none"}});
        expect(buildInteractionRulesFromDrafts([read], catalog)[0].actions).toEqual([messageAction("signal")]);
        expect(switchActionKind(createDefaultRuleDraft(catalog), "none", catalog).message).toEqual({text: "", push: true, sms: false, enabled: true});
    });

    it("leaves a rule alone that the editor cannot show", () => {
        const odd = scenario([messageAction("signal"), {type: "SomethingNew", namespace: "x", target: "/capability/y", params: {}}]);
        const drafts = createRuleDraftsFromInteraction(odd, stored);
        expect(drafts[0].editable).toBe(false);
        expect(buildInteractionRulesFromDrafts(drafts, catalog)).toEqual(odd.rules);
    });

    it("needs a text and a way to be sent", () => {
        const valid = {...draft, trigger: {...draft.trigger, source: "key"} as typeof draft.trigger, action: {kind: "none" as const}};
        expect(validateAutomationRuleDrafts([valid])).toBeUndefined();
        expect(validateAutomationRuleDrafts([{...valid, message: {...valid.message, text: " "}}])).toMatch(/leer/);
        expect(validateAutomationRuleDrafts([{...valid, message: {...valid.message, push: false}}])).toMatch(/Push-Nachricht oder SMS/);
    });

    it("gets a state of its own once, and a copied scenario another one", async () => {
        const create = vi.fn(async () => ({device: "new", capability: "new-signal"}));
        const [made] = await withSignals([draft], "", create);
        expect(made.message).toMatchObject({id: "new", capability: "new-signal", text: "Hello"});
        expect(await withSignals([made, createDefaultRuleDraft(catalog)], "", create)).toHaveLength(2);
        expect(create).toHaveBeenCalledTimes(1);
        await withSignals([made], "…/capability/new-signal…", create);
        expect(create).toHaveBeenCalledTimes(2);
    });
});
