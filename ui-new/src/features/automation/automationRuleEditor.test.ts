import {describe, expect, it} from "vitest";
import type {Interaction, InteractionRule} from "@/models/Interaction";
import type {AllThingsResponse} from "@/models/AllThings";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {buildInteractionRulesFromDrafts} from "@/features/automation/ruleDraftBuilding";
import {createDefaultRuleDraft, switchActionKind, switchTriggerKind, validateAutomationRuleDrafts} from "@/features/automation/automationRuleEditor";
import {createRuleDraftsFromInteraction} from "@/features/automation/ruleDraftParsing";
import {DAY_MASK_OPTIONS, getDayMaskLabel} from "@/features/automation/ruleDraftSupport";
import {type AutomationRuleDraft, type CapabilityCatalog} from "@/features/automation/ruleDraftTypes";

const buttonRule = (index = 0): InteractionRule => ({
    id: "r-button",
    conditionEvaluationDelay: 5,
    constraints: [{type: "Equal"}],
    tags: {k: "v"},
    triggers: [{
        type: "Event", eventType: "ButtonPressed", namespace: "core.RWE", source: "/capability/button-1",
        conditions: [{type: "Equal", params: {
            leftOp: {params: {eventPropertyName: {value: "index"}}},
            rightOp: {value: index}
        }}]
    }],
    actions: [{type: "SetState", namespace: "core.RWE", target: "/capability/lamp-1", params: {onState: {type: "Constant", value: true}}}]
});

const weeklyRule = (): InteractionRule => ({
    id: "r-weekly",
    triggers: [{type: "Custom", subtype: "WeeklyTrigger", source: "/capability/clock", namespace: "core.RWE",
        properties: {startTime: "07:30:00", dayOfWeek: 62, recurrenceInterval: 2}}],
    actions: [{type: "SwitchOnWithOffTimer", namespace: "core.RWE", target: "/capability/lamp-1",
        params: {switchOffDelayTime: {type: "Constant", value: 120}}}]
});

const interaction = (rules: InteractionRule[]): Interaction => ({
    id: "i", created: "c", modified: "m", rules
});

const things = (): AllThingsResponse => ({
    devices: {
        d1: {id: "d1", type: "WSC2", product: "Wall.RWE", config: {name: "Wandsender"}, capabilities: ["/capability/button-1"],
            capabilityData: [{id: "button-1", type: "PushButtonSensor", device: "d1", config: {activityLogActive: false, name: "Taste"}}]} as never,
        d2: {id: "d2", type: "ISS", product: "Switch.RWE", config: {name: "Lampe"}, capabilities: ["/capability/lamp-1", "/capability/clock"],
            capabilityData: [{id: "lamp-1", type: "SwitchActuator", device: "d2", config: {activityLogActive: false, name: "Lampe"}}]} as never
    },
    capabilities: [
        {id: "clock", type: "Calendar", config: {name: "Uhr"}, device: "/device/d2"},
        {id: "", type: "Calendar"},
        {id: "sun-1", type: "SunriseSunsetSensor", config: {name: "Sonne"}},
        {id: "therm", type: "RoomSetpoint", config: {name: "Soll"}}
    ]
} as unknown as AllThingsResponse);

const catalog = (): CapabilityCatalog => buildCapabilityCatalog(things());
const emptyCatalog = (): CapabilityCatalog => buildCapabilityCatalog(undefined);

describe("createRuleDraftsFromInteraction", () => {
    it("reads a button rule", () => {
        const [draft] = createRuleDraftsFromInteraction(interaction([buttonRule(2)]));
        expect(draft).toMatchObject({
            id: "r-button", editable: true, delaySeconds: 5, tags: {k: "v"}, constraints: [{type: "Equal"}],
            trigger: {kind: "button", source: "button-1", namespace: "core.RWE", buttonIndex: 3},
            action: {kind: "onState", target: "lamp-1", value: true}
        });
        expect(draft.rawRule).toBeUndefined();
    });

    it("reads a weekly rule with a timer", () => {
        const [draft] = createRuleDraftsFromInteraction(interaction([weeklyRule()]));
        expect(draft.trigger).toEqual({kind: "weekly", source: "clock", namespace: "core.RWE", startTime: "07:30", dayOfWeek: 62, recurrenceInterval: 2});
        expect(draft.action).toEqual({kind: "switchTimer", target: "lamp-1", namespace: "core.RWE", delaySeconds: 120});
    });

    it("defaults the weekly values and the button index", () => {
        const rule = weeklyRule();
        rule.triggers = [{subtype: "WeeklyTrigger", source: "clock"}];
        const [weekly] = createRuleDraftsFromInteraction(interaction([rule]));
        expect(weekly.trigger).toMatchObject({startTime: "06:00", dayOfWeek: 127, recurrenceInterval: 1});
        const button = buttonRule();
        (button.triggers![0] as {conditions: unknown}).conditions = "none";
        expect(createRuleDraftsFromInteraction(interaction([button]))[0].trigger).toMatchObject({buttonIndex: 1});
    });

    it("clamps the button index to the eight keys", () => {
        expect(createRuleDraftsFromInteraction(interaction([buttonRule(20)]))[0].trigger).toMatchObject({buttonIndex: 8});
        expect(createRuleDraftsFromInteraction(interaction([buttonRule(-5)]))[0].trigger).toMatchObject({buttonIndex: 1});
    });

    it("keeps what it does not understand as raw rules that cannot be edited", () => {
        const odd: InteractionRule = {id: "odd", triggers: [{type: "Event", eventType: "SomethingElse"}], actions: [{namespace: "x", params: {}}]};
        const [draft] = createRuleDraftsFromInteraction(interaction([odd]));
        expect(draft.editable).toBe(false);
        expect(draft.rawRule).toBe(odd);
        expect(draft.trigger.kind).toBe("unknown");
        expect(draft.action.kind).toBe("unknown");
    });

    it("reads setpoint actions, so that a rule can be edited again after it was saved", () => {
        const rule = weeklyRule();
        rule.actions = [{type: "SetState", namespace: "core.RWE", target: "/capability/t", params: {setpointTemperature: {value: 21}}}];
        expect(createRuleDraftsFromInteraction(interaction([rule]))[0]).toMatchObject({editable: true, action: {kind: "setpoint", target: "t", temperature: 21}});
    });

    it("treats missing triggers, actions and sources as unknown", () => {
        const cases: InteractionRule[] = [
            {}, {triggers: [], actions: []}, {triggers: ["text"], actions: []},
            {triggers: [{subtype: "WeeklyTrigger"}], actions: []},
            {triggers: [{eventType: "ButtonPressed"}], actions: []}
        ];
        for (const rule of cases) {
            expect(createRuleDraftsFromInteraction(interaction([rule]))[0].editable).toBe(false);
        }
    });

    it("accepts an interaction without rules", () => {
        expect(createRuleDraftsFromInteraction({...interaction([]), rules: undefined as never})).toEqual([]);
    });
});

describe("buildInteractionRulesFromDrafts", () => {
    it("writes back what it read, in the controller's format", () => {
        const drafts = createRuleDraftsFromInteraction(interaction([buttonRule(2), weeklyRule()]));
        const rules = buildInteractionRulesFromDrafts(drafts, catalog());
        expect(rules).toHaveLength(2);
        const [button, weekly] = rules;
        expect(button).toMatchObject({id: "r-button", conditionEvaluationDelay: 5, tags: {k: "v"}});
        expect(button.triggers![0]).toMatchObject({type: "Event", eventType: "ButtonPressed", source: "/capability/button-1"});
        const condition = (button.triggers![0] as {conditions: Array<{params: {rightOp: {value: number}}}>}).conditions[0];
        expect(condition.params.rightOp.value).toBe(2);
        expect(button.actions![0]).toMatchObject({type: "SetState", target: "/capability/lamp-1", params: {onState: {type: "Constant", value: true}}});
        expect(weekly.triggers![0]).toMatchObject({subtype: "WeeklyTrigger", properties: {startTime: "07:30:00", dayOfWeek: 62, recurrenceInterval: 2}});
        expect(weekly.actions![0]).toMatchObject({type: "SwitchOnWithOffTimer", params: {switchOffDelayTime: {value: 120}}});
    });

    it("passes raw rules through untouched", () => {
        const odd: InteractionRule = {id: "odd", triggers: [{x: 1}], actions: [{namespace: "x", params: {}}]};
        const drafts = createRuleDraftsFromInteraction(interaction([odd]));
        expect(buildInteractionRulesFromDrafts(drafts, catalog())).toEqual([odd]);
    });

    it("drops rules that would have no trigger or no action", () => {
        const draft = {...createDefaultRuleDraft(catalog()), trigger: {kind: "unknown", rawTriggers: []} as never};
        expect(buildInteractionRulesFromDrafts([draft], catalog())).toEqual([]);
    });

    it("clamps timers, setpoints and times", () => {
        const base = createDefaultRuleDraft(catalog());
        const timer: AutomationRuleDraft = {...base, action: {kind: "switchTimer", target: "lamp-1", namespace: "", delaySeconds: -5.4}};
        const setpoint: AutomationRuleDraft = {...base, action: {kind: "setpoint", target: "therm", namespace: "", temperature: 35.3}};
        const low: AutomationRuleDraft = {...base, action: {kind: "setpoint", target: "therm", namespace: "", temperature: 5}};
        const odd: AutomationRuleDraft = {...base, trigger: {kind: "weekly", source: "clock", namespace: "", startTime: "99:99", dayOfWeek: 2, recurrenceInterval: 1}};
        const rules = buildInteractionRulesFromDrafts([timer, setpoint, low, odd], catalog());
        expect((rules[0].actions![0].params.switchOffDelayTime as {value: number}).value).toBe(0);
        expect((rules[1].actions![0].params.setpointTemperature as {value: number}).value).toBe(30);
        expect((rules[2].actions![0].params.setpointTemperature as {value: number}).value).toBe(6);
        expect((rules[3].triggers![0] as {properties: {startTime: string}, namespace: string}).properties.startTime).toBe("23:59:00");
        expect((rules[3].triggers![0] as {namespace: string}).namespace).toBe("core.RWE");
    });

    it("takes the namespace of the target's product when the draft has none", () => {
        const base = createDefaultRuleDraft(catalog());
        const draft: AutomationRuleDraft = {...base, action: {kind: "onState", target: "lamp-1", namespace: "", value: false}};
        expect(buildInteractionRulesFromDrafts([draft], catalog())[0].actions![0].namespace).toBe("Switch.RWE");
        const unknown: AutomationRuleDraft = {...base, action: {kind: "onState", target: "ghost", namespace: "", value: false}};
        expect(buildInteractionRulesFromDrafts([unknown], catalog())[0].actions![0].namespace).toBe("core.RWE");
    });

    it("writes notifications with their params and does not double the capability prefix", () => {
        const base = createDefaultRuleDraft(catalog());
        const draft: AutomationRuleDraft = {...base, action: {kind: "notify", target: "/capability/push", namespace: "core.RWE", params: {text: {value: "hi"}}}};
        expect(buildInteractionRulesFromDrafts([draft], catalog())[0].actions![0]).toEqual({
            type: "SendNotification", namespace: "core.RWE", target: "/capability/push", params: {text: {value: "hi"}}
        });
    });
});

describe("buildCapabilityCatalog", () => {
    it("labels capabilities with their device", () => {
        const labels = catalog().options.map((o) => o.label);
        expect(labels).toContain("Wandsender (Taste)");
        expect(labels).toContain("Lampe");
    });

    it("sorts the options by label", () => {
        const labels = catalog().options.map((o) => o.label);
        expect(labels).toEqual([...labels].sort((a, b) => a.localeCompare(b, "de")));
    });

    it("groups the options by what they can do", () => {
        const c = catalog();
        expect(c.buttonSources.map((o) => o.id)).toEqual(["button-1"]);
        expect(c.calendarSources.map((o) => o.id)).toEqual(["clock"]);
        expect(c.switchTargets.map((o) => o.id)).toEqual(["lamp-1"]);
        expect(c.setpointTargets.map((o) => o.id)).toEqual(["therm"]);
    });

    it("offers everything where no capability of the kind exists", () => {
        const c = catalog();
        expect(c.notifyTargets).toEqual(c.options);
    });

    it("merges capabilities known from the device, its data and the top level", () => {
        const c = catalog();
        expect(c.byId.get("clock")).toMatchObject({deviceName: "Lampe", type: "Calendar", namespace: "Switch.RWE"});
        expect(c.byId.get("therm")).toMatchObject({deviceName: undefined, namespace: "core.RWE"});
        expect(c.byId.has("")).toBe(false);
    });

    it("is empty for nothing", () => {
        expect(emptyCatalog().options).toEqual([]);
    });
});

describe("defaults and switching", () => {
    it("starts with a button that sets a lamp", () => {
        const draft = createDefaultRuleDraft(catalog());
        expect(draft.trigger).toMatchObject({kind: "button", source: "button-1", buttonIndex: 1});
        expect(draft.action).toMatchObject({kind: "onState", target: "lamp-1", value: false, namespace: "Switch.RWE"});
        expect(draft.editable).toBe(true);
    });

    it("works without any capability", () => {
        const draft = createDefaultRuleDraft(emptyCatalog());
        expect(draft.trigger).toMatchObject({source: ""});
        expect(draft.action).toMatchObject({target: "", namespace: "core.RWE"});
    });

    it("switches the trigger kind and makes the rule editable again", () => {
        const raw = {...createDefaultRuleDraft(catalog()), editable: false, rawRule: {id: "x"}};
        const weekly = switchTriggerKind(raw, "weekly", catalog());
        expect(weekly.trigger).toEqual({kind: "weekly", source: "clock", namespace: "core.RWE", startTime: "06:00", dayOfWeek: 127, recurrenceInterval: 1});
        expect(weekly.editable).toBe(true);
        expect(weekly.rawRule).toBeUndefined();
        expect(switchTriggerKind(weekly, "button", catalog()).trigger).toMatchObject({kind: "button", buttonIndex: 1});
    });

    it("switches the action kind with sensible defaults", () => {
        const draft = createDefaultRuleDraft(catalog());
        expect(switchActionKind(draft, "switchTimer", catalog()).action).toMatchObject({kind: "switchTimer", delaySeconds: 0, target: "lamp-1"});
        expect(switchActionKind(draft, "setpoint", catalog()).action).toMatchObject({kind: "setpoint", temperature: 20, target: "therm"});
        expect(switchActionKind(draft, "notify", catalog()).action).toMatchObject({kind: "notify", params: {}});
        expect(switchActionKind(draft, "onState", catalog()).action).toMatchObject({kind: "onState", value: false});
    });
});

describe("validateAutomationRuleDrafts", () => {
    const valid = () => createDefaultRuleDraft(catalog());

    it("needs at least one rule", () => {
        expect(validateAutomationRuleDrafts([])).toBe("Mindestens eine Regel ist erforderlich.");
    });

    it("accepts a complete rule", () => {
        expect(validateAutomationRuleDrafts([valid()])).toBeUndefined();
    });

    it("names the rule that is wrong", () => {
        const broken = {...valid(), trigger: {kind: "button", source: "", namespace: "x", buttonIndex: 1} as never};
        expect(validateAutomationRuleDrafts([valid(), broken])).toBe("Regel 2: Kein Auslöser-Gerät gewählt.");
    });

    it("checks the button range", () => {
        for (const buttonIndex of [0, 9]) {
            const draft = {...valid(), trigger: {kind: "button", source: "a", namespace: "x", buttonIndex} as never};
            expect(validateAutomationRuleDrafts([draft])).toBe("Regel 1: Ungültige Taste.");
        }
    });

    it("checks the weekly trigger", () => {
        const weekly = (patch: object) => ({...valid(), trigger: {kind: "weekly", source: "a", namespace: "x", startTime: "06:00", dayOfWeek: 1, recurrenceInterval: 1, ...patch} as never});
        expect(validateAutomationRuleDrafts([weekly({source: ""})])).toBe("Regel 1: Kein Zeit-Auslöser gewählt.");
        for (const startTime of ["6:00", "24:00", "12:60", "", "12:00:00"]) {
            expect(validateAutomationRuleDrafts([weekly({startTime})])).toBe("Regel 1: Zeitformat ungültig.");
        }
        expect(validateAutomationRuleDrafts([weekly({startTime: "23:59"})])).toBeUndefined();
    });

    it("checks every action kind", () => {
        const withAction = (action: object) => ({...valid(), action: action as never});
        expect(validateAutomationRuleDrafts([withAction({kind: "switchTimer", target: "", delaySeconds: 1})])).toBe("Regel 1: Kein Zielgerät gewählt.");
        expect(validateAutomationRuleDrafts([withAction({kind: "switchTimer", target: "a", delaySeconds: -1})])).toBe("Regel 1: Timer darf nicht negativ sein.");
        expect(validateAutomationRuleDrafts([withAction({kind: "onState", target: "", value: true})])).toBe("Regel 1: Kein Zielgerät gewählt.");
        expect(validateAutomationRuleDrafts([withAction({kind: "setpoint", target: "", temperature: 20})])).toBe("Regel 1: Kein Zielgerät gewählt.");
        expect(validateAutomationRuleDrafts([withAction({kind: "setpoint", target: "a", temperature: 5.5})])).toBe("Regel 1: Solltemperatur ausserhalb 6-30 °C.");
        expect(validateAutomationRuleDrafts([withAction({kind: "setpoint", target: "a", temperature: 31})])).toBe("Regel 1: Solltemperatur ausserhalb 6-30 °C.");
        expect(validateAutomationRuleDrafts([withAction({kind: "notify", target: "", params: {}})])).toBe("Regel 1: Kein Benachrichtigungsziel gewählt.");
        expect(validateAutomationRuleDrafts([withAction({kind: "setpoint", target: "a", temperature: 6})])).toBeUndefined();
    });

    it("does not check rules that are kept as they are", () => {
        const raw = {...valid(), editable: false, trigger: {kind: "unknown", rawTriggers: []} as never};
        expect(validateAutomationRuleDrafts([raw])).toBeUndefined();
    });
});

describe("day masks", () => {
    it("has a label for every offered option", () => {
        for (const option of DAY_MASK_OPTIONS) expect(getDayMaskLabel(option.value)).not.toMatch(/^Tagesmaske/);
        expect(getDayMaskLabel(5)).toBe("Tagesmaske 5");
    });

    it("offers masks whose bits are weekdays only", () => {
        for (const option of DAY_MASK_OPTIONS) expect(option.value & ~127).toBe(0);
    });

    describe("sun trigger", () => {
        const sunRule = (subtype: string, properties: Record<string, unknown>): InteractionRule => ({
            ...weeklyRule(),
            triggers: [{type: "Custom", subtype, namespace: "SunriseSunsetSensor.RWE", source: "/capability/sun-1", properties}]
        });

        it("reads sunset with its offset and writes it back unchanged", () => {
            const rule = sunRule("Sunset", {timeToSunset: -30});
            const [draft] = createRuleDraftsFromInteraction(interaction([rule]));
            expect(draft.trigger).toEqual({kind: "sun", source: "sun-1", namespace: "SunriseSunsetSensor.RWE", event: "Sunset", offsetMinutes: -30});
            expect(buildInteractionRulesFromDrafts([draft], catalog())[0].triggers).toEqual(rule.triggers);
        });

        it("uses the sunrise property for sunrise and 0 when it is missing", () => {
            const [draft] = createRuleDraftsFromInteraction(interaction([sunRule("Sunrise", {})]));
            expect(draft.trigger).toMatchObject({event: "Sunrise", offsetMinutes: 0});
            const built = buildInteractionRulesFromDrafts([{...draft, trigger: {...draft.trigger, offsetMinutes: 45} as never}], catalog())[0];
            expect((built.triggers?.[0] as {properties?: unknown}).properties).toEqual({timeToSunrise: 45});
        });

        it("keeps the shift in range and in 15 minute steps", () => {
            const [draft] = createRuleDraftsFromInteraction(interaction([sunRule("Sunset", {timeToSunset: 500})]));
            expect(draft.trigger).toMatchObject({offsetMinutes: 120});
            const [odd] = createRuleDraftsFromInteraction(interaction([sunRule("Sunset", {timeToSunset: -22})]));
            expect(odd.trigger).toMatchObject({offsetMinutes: -15});
        });

        it("rejects a sun trigger without a sun service", () => {
            const empty = buildCapabilityCatalog({capabilities: [], devices: []} as unknown as AllThingsResponse);
            const draft = switchTriggerKind(createDefaultRuleDraft(empty), "sun", empty);
            expect(validateAutomationRuleDrafts([draft])).toMatch(/Sonnenstand/);
        });
    });
});
