import {describe, expect, it} from "vitest";
import type {AllThingsResponse} from "@/models/AllThings";
import type {Interaction, InteractionRule} from "@/models/Interaction";
import {validateAutomationRuleDrafts, switchTriggerKind, createDefaultRuleDraft, switchActionKind} from "@/features/automation/automationRuleEditor";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {isHeatingAutomation} from "@/features/automation/heatingAutomation";
import {buildCondition, newStateCondition, readCondition, type ConditionDraft} from "@/features/automation/ruleConditions";
import {buildInteractionRulesFromDrafts} from "@/features/automation/ruleDraftBuilding";
import {createRuleDraftsFromInteraction} from "@/features/automation/ruleDraftParsing";
import {constant} from "@/features/automation/ruleFunctions";

const capability = (id: string, type: string) => ({id, type, device: "d", config: {name: id}});
const catalog = buildCapabilityCatalog({
    devices: {
        window: {id: "window", product: "CosipDevices.RWE", config: {name: "Fenster"}, capabilities: [], capabilityData: [capability("win", "WindowDoorSensor")]},
        motion: {id: "motion", product: "CosipDevices.RWE", config: {name: "Flur"}, capabilities: [], capabilityData: [capability("move", "MotionDetectionSensor"), capability("lux", "LuminanceSensor")]},
        blue: {id: "blue", product: "BLEDevices.Medion", config: {name: "Keller"}, capabilities: [], capabilityData: [capability("ble-move", "MotionDetectionSensor")]},
        holiday: {id: "holiday", product: "VariableActuator.RWE", config: {name: "Urlaub"}, capabilities: [], capabilityData: [capability("away", "BooleanStateActuator")]},
        heater: {id: "heater", product: "CosipDevices.RWE", config: {name: "Heizung"}, capabilities: [], capabilityData: [capability("rst", "ThermostatActuator")]},
        sun: {id: "sun", product: "SunriseSunsetSensor.RWE", config: {name: "Sonne"}, capabilities: [], capabilityData: [capability("sun-cap", "SunriseSunsetSensor")]}
    }, locations: [], capabilities: [], messages: [], interactions: []
} as unknown as AllThingsResponse);

const wrap = (rule: InteractionRule): Interaction => ({id: "i", created: "", modified: "", rules: [rule]});
const lamp = {type: "SetState", namespace: "core.RWE", target: "/capability/lamp", params: {onState: constant(true)}};
const event = (conditions: unknown[], source = "/capability/win", eventType = "StateChanged") => ({type: "Event", eventType, source, conditions});
const eventIs = (type: string, property: string, value: unknown) =>
    ({type, params: {leftOp: {type: "GetEventProperty", params: {eventPropertyName: constant(property)}}, rightOp: constant(value)}});

describe("conditions", () => {
    it("writes a night the way the original app does: the day as a bit, the time in two spans", () => {
        const now = {dateTime: {type: "GetCurrentDateTime", params: {}}};
        const span = (from: number, to: number) => ({type: "InBetween", params: {operand: {type: "GetMinuteOfDay", params: now}, leftOp: constant(from), rightOp: constant(to)}});
        expect(buildCondition({kind: "time", dayOfWeek: 62, from: 1320, to: 360})).toEqual({
            type: "NotEqual", params: {
                leftOp: {type: "And", params: {
                    operand_1: {type: "NotEqual", params: {
                        leftOp: {type: "BitwiseAnd", params: {leftOp: {type: "GetDayOfWeek", params: now}, rightOp: constant(62)}},
                        rightOp: constant(0)
                    }},
                    operand_2: {type: "Or", params: {operand_1: span(1320, 1440), operand_2: span(0, 360)}}
                }},
                rightOp: constant(false)
            }
        });
    });

    it("asks for the state of a device", () => {
        expect(buildCondition({kind: "state", source: "win", property: "isOpen", test: {operator: "Equal", value: false}})).toEqual({
            type: "Equal", params: {
                leftOp: {type: "GetEntityStateProperty", params: {entityId: constant("/capability/win"), targetPropertyName: constant("isOpen")}},
                rightOp: constant(false)
            }
        });
    });

    it.each<[string, ConditionDraft]>([
        ["a day span", {kind: "time", dayOfWeek: 127, from: 480, to: 1020}],
        ["a span past midnight", {kind: "time", dayOfWeek: 65, from: 1320, to: 360}],
        ["yes or no", {kind: "state", source: "win", property: "isOpen", test: {operator: "Equal", value: true}}],
        ["above", {kind: "state", source: "lux", property: "luminance", test: {operator: "Greater", value: 20}}],
        ["below", {kind: "state", source: "lux", property: "luminance", test: {operator: "Less", value: 20.5}}],
        ["between", {kind: "state", source: "lux", property: "luminance", test: {operator: "Between", min: 10, max: 30}}]
    ])("reads back what it wrote: %s", (_name, draft) => {
        expect(readCondition(JSON.parse(JSON.stringify(buildCondition(draft))))).toEqual(draft);
    });

    it("does not pretend to understand what it does not know", () => {
        const twoSpans = buildCondition({kind: "time", dayOfWeek: 127, from: 1320, to: 360}) as {params: {leftOp: {params: {operand_2: {params: Record<string, {params: {rightOp: unknown}}>}}}}};
        twoSpans.params.leftOp.params.operand_2.params.operand_1.params.rightOp = constant(1400);
        for (const raw of [undefined, "x", {type: "Equal"}, {type: "Or", params: {}}, eventIs("Equal", "isOpen", true), twoSpans]) expect(readCondition(raw)).toBeUndefined();
    });

    it("can ask whether it is night, but not whether somebody is moving", () => {
        expect(newStateCondition(catalog, "sun-cap")).toMatchObject({property: "isDay"});
        expect(newStateCondition(catalog, "move")).toBeUndefined();
        expect(catalog.askableSources.map((option) => option.id)).not.toContain("move");
    });
});

describe("sensor triggers", () => {
    it.each([
        ["a window that is opened", [eventIs("Equal", "isOpen", true)], {operator: "Equal", value: true}],
        ["a value that is exceeded", [eventIs("Greater", "luminance", 40)], {operator: "Greater", value: 40}],
        ["two limits", [eventIs("Greater", "luminance", 10), eventIs("Less", "luminance", 20)], {operator: "Between", min: 10, max: 20}],
        ["any change", [], {operator: "Changed"}]
    ])("reads %s and writes the same again", (_name, conditions, test) => {
        const [draft] = createRuleDraftsFromInteraction(wrap({id: "r", triggers: [event(conditions)], actions: [lamp]}));
        expect(draft.editable).toBe(true);
        expect(draft.trigger).toMatchObject({kind: "state", source: "win", test});
        // A copy counts as changed and is written anew.
        const [rule] = buildInteractionRulesFromDrafts([{...draft, trigger: {...draft.trigger}}], catalog);
        expect(rule.triggers).toEqual([event(conditions)]);
    });

    it("leaves comparisons between two devices alone", () => {
        const other = {type: "Greater", params: {leftOp: eventIs("Greater", "temperature", 1).params.leftOp, rightOp: {type: "GetEntityStateProperty", params: {}}}};
        expect(createRuleDraftsFromInteraction(wrap({id: "r", triggers: [event([other])], actions: [lamp]}))[0].editable).toBe(false);
    });

    it("listens to the event of a wireless motion detector and to the state of a Bluetooth one", () => {
        const pick = (source: string) => switchTriggerKind(createDefaultRuleDraft(catalog), "state", {...catalog, stateSources: [catalog.byId.get(source)!]}).trigger;
        expect(pick("move")).toMatchObject({eventType: "MotionDetected", test: {operator: "Changed"}});
        expect(pick("ble-move")).toMatchObject({eventType: "StateChanged", property: "motionDetected", test: {operator: "Equal", value: true}});
    });
});

describe("a stored rule", () => {
    const stored: InteractionRule = {
        id: "r", conditionsEvaluationDelay: 600, tags: {templateRuleId: "1"},
        triggers: [{...event([]), tags: {groupedUid: "a"}}, event([], "/capability/second")],
        constraints: [{type: "SomethingNew", params: {}}],
        actions: [{...lamp, id: "act"}, {...lamp, target: "/capability/other"}]
    };

    it("goes back untouched when nothing was changed, whatever is in it", () => {
        expect(buildInteractionRulesFromDrafts(createRuleDraftsFromInteraction(wrap(stored)), catalog)).toEqual([stored]);
    });

    it("keeps its other triggers and actions when the first ones are changed", () => {
        const [draft] = createRuleDraftsFromInteraction(wrap(stored));
        const [rule] = buildInteractionRulesFromDrafts([switchTriggerKind(switchActionKind(draft, "setpoint", catalog), "button", catalog)], catalog);
        expect(rule.triggers).toHaveLength(2);
        expect(rule.triggers![1]).toBe(stored.triggers![1]);
        expect(rule.actions![0].params).toEqual({pointTemperature: constant(20)});
        expect(rule.actions![1]).toBe(stored.actions![1]);
    });

    it("keeps the name under which the delay came", () => {
        const {conditionsEvaluationDelay, ...rest} = stored;
        const [draft] = createRuleDraftsFromInteraction(wrap({...rest, conditionEvaluationDelay: conditionsEvaluationDelay}));
        const [rule] = buildInteractionRulesFromDrafts([{...draft, delaySeconds: 5}], catalog);
        expect(rule.conditionEvaluationDelay).toBe(5);
        expect(rule).not.toHaveProperty("conditionsEvaluationDelay");
    });

    it("is not mistaken for a heating plan when it does more than that", () => {
        const weekly = {type: "Custom", subtype: "WeeklyTrigger", source: "/capability/c", properties: {startTime: "06:00:00", dayOfWeek: 127}};
        const heat = {type: "SetState", namespace: "core.RWE", target: "/capability/h", params: {setpointTemperature: constant(21)}};
        const plan: InteractionRule = {id: "p", triggers: [weekly], actions: [heat]};
        expect(isHeatingAutomation(wrap(plan))).toBe(true);
        expect(isHeatingAutomation({...wrap(plan), rules: [plan, stored]})).toBe(false);
        expect(isHeatingAutomation(wrap({...plan, constraints: [{}]}))).toBe(false);
        expect(isHeatingAutomation(wrap({...plan, actions: [heat, lamp]}))).toBe(false);
    });
});

describe("actions of the original app", () => {
    const base = createDefaultRuleDraft(catalog);
    it("sets one of the user's own states", () => {
        const draft = {...base, action: {kind: "onState" as const, target: "away", namespace: "", value: true}};
        const [rule] = buildInteractionRulesFromDrafts([draft], catalog);
        expect(rule.actions).toEqual([{type: "SwitchWithOffTimer", namespace: "VariableActuator.RWE", target: "/capability/away", params: {targetState: constant(true)}}]);
        expect(createRuleDraftsFromInteraction(wrap(rule))[0].action).toMatchObject({kind: "onState", target: "away", value: true});
    });

    it("sends a message only with a text and somebody to send it to", () => {
        const draft = switchActionKind(base, "notify", catalog);
        const withParams = (params: object) => ({...draft, action: {...draft.action, params} as typeof draft.action});
        expect(validateAutomationRuleDrafts([draft])).toMatch(/Nachricht ist leer/);
        expect(validateAutomationRuleDrafts([withParams({notificationBody: constant("Fenster offen")})])).toMatch(/Empfänger/);
        expect(validateAutomationRuleDrafts([withParams({notificationBody: constant("Fenster offen"), customRecipients: constant("a@b.de")})])).toBeUndefined();
    });
});

describe("switch-off times", () => {
    const timer = (namespace: string, value: number): InteractionRule => ({id: "r", triggers: [event([])], constraints: [], tags: {},
        actions: [{type: "SwitchOnWithOffTimer", namespace, target: "/capability/lamp", params: {switchOffDelayTime: constant(value)}}]});

    it.each([["CosipDevices.RWE", 1800], ["BLEDevices.Medion", 180]])("are three minutes for %s", (namespace, value) => {
        const [draft] = createRuleDraftsFromInteraction(wrap(timer(namespace, value)));
        expect(draft.action).toMatchObject({kind: "switchTimer", delaySeconds: 180});
        // A copy counts as changed and is written anew.
        expect(buildInteractionRulesFromDrafts([{...draft, action: {...draft.action}}], catalog)[0].actions).toEqual(timer(namespace, value).actions);
    });
});

describe("validation", () => {
    it("names a missing number, a turned range and an empty span of time", () => {
        const draft = (test: object, constraints: unknown[] = []) => [{...createDefaultRuleDraft(catalog), constraints, trigger: {kind: "state", source: "lux", eventType: "StateChanged", property: "luminance", test} as never}];
        expect(validateAutomationRuleDrafts(draft({operator: "Greater", value: Number.NaN}))).toMatch(/fehlt eine Zahl/);
        expect(validateAutomationRuleDrafts(draft({operator: "Between", min: 5, max: 5}))).toMatch(/kleiner/);
        expect(validateAutomationRuleDrafts(draft({operator: "Changed"}, [buildCondition({kind: "time", dayOfWeek: 127, from: 60, to: 60})]))).toMatch(/Zeitraum ist leer/);
        expect(validateAutomationRuleDrafts(draft({operator: "Changed"}))).toBeUndefined();
    });
});
