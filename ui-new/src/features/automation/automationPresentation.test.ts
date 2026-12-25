import {afterEach, beforeEach, describe, expect, it, vi} from "vitest";
import type {Interaction, InteractionRule} from "@/models/Interaction";
import type {AllThingsResponse} from "@/models/AllThings";
import {
    buildAutomationPresentationLookup,
    readAutomationCategory,
    readAutomationState,
    readAutomationWritableStateBinding,
    summarizeInteraction,
    summarizeRule
} from "@/features/automation/automationPresentation";

const things = {
    devices: {
        d1: {id: "d1", config: {name: "Wandsender"}, capabilities: ["/capability/button-1"],
            capabilityData: [{id: "button-1", config: {name: "Taste"}}]},
        d2: {id: "d2", config: {name: "Lampe"}, capabilities: ["/capability/lamp-1"]}
    },
    capabilities: [{id: "lamp-1", device: "/device/d2", config: {name: "Schalter"}}, {id: ""}]
} as unknown as AllThingsResponse;
const lookup = buildAutomationPresentationLookup(things);

const interaction = (patch: Partial<Interaction> = {}, rules: InteractionRule[] = []): Interaction => ({
    id: "i", created: "c", modified: "m", rules, ...patch
});

describe("buildAutomationPresentationLookup", () => {
    it("knows devices and capabilities by id", () => {
        expect(lookup.deviceNameById.get("d1")).toBe("Wandsender");
        expect(lookup.capabilityById.get("button-1")).toEqual({name: "Taste", deviceName: "Wandsender", deviceId: "d1"});
        expect(lookup.capabilityById.get("lamp-1")).toMatchObject({name: "Schalter", deviceName: "Lampe", deviceId: "d2"});
    });

    it("is empty without data", () => {
        const empty = buildAutomationPresentationLookup(undefined);
        expect(empty.capabilityById.size + empty.deviceNameById.size).toBe(0);
    });
});

describe("summarizeRule", () => {
    it("explains a button press", () => {
        const rule: InteractionRule = {
            triggers: [{type: "Event", eventType: "ButtonPressed", source: "/capability/button-1", conditions: [{params: {
                leftOp: {params: {eventPropertyName: {value: "index"}}}, rightOp: {value: 1}
            }}]}],
            actions: [{type: "SetState", namespace: "core.RWE", target: "/capability/lamp-1", params: {onState: {value: true}}}]
        };
        expect(summarizeRule(rule, lookup)).toEqual({
            whenChips: ["Tastendruck", "Wandsender", "Taste 2 gedrueckt"],
            thenChips: ["AN/AUS", "Lampe", "Einschalten"],
            triggerCount: 1,
            actionCount: 1
        });
    });

    it("explains a weekly trigger and a setpoint", () => {
        const rule: InteractionRule = {
            triggers: [{subtype: "WeeklyTrigger", properties: {startTime: "06:30:00", dayOfWeek: 62}}],
            actions: [{type: "SetState", namespace: "x", target: "/capability/lamp-1", params: {setpointTemperature: {value: 21}}}]
        };
        const preview = summarizeRule(rule, lookup);
        expect(preview.whenChips).toEqual(["Zeitpunkt", "Zeitpunkt erreicht", "06:30", "Mo-Fr"]);
        expect(preview.thenChips).toEqual(["Temperatur", "Lampe", "Solltemperatur 21.0 °C"]);
    });

    it("explains a sun trigger with its shift", () => {
        const when = (subtype: string, properties: Record<string, unknown>) =>
            summarizeRule({triggers: [{type: "Custom", subtype, properties}]}).whenChips;
        expect(when("Sunset", {timeToSunset: -30})).toEqual(["Sonnenuntergang", "-30 Min."]);
        expect(when("Sunrise", {timeToSunrise: 0})).toEqual(["Sonnenaufgang", "genau"]);
    });

    it("explains dimming, brightness and colour temperature", () => {
        const chips = (params: Record<string, unknown>) => summarizeRule({actions: [{type: "SetState", namespace: "x", target: "/capability/lamp-1", params}]}, lookup).thenChips;
        expect(chips({dimLevel: {value: 40}})).toEqual(["Dimmen", "Lampe", "40 %"]);
        expect(chips({brightness: {value: 75.4}})).toEqual(["Helligkeit", "Lampe", "75 %"]);
        expect(chips({colorTemperature: {value: 2700}})).toEqual(["Farbtemperatur", "Lampe", "2700 K"]);
    });

    it("knows the day masks and falls back for odd ones", () => {
        const chips = (dayOfWeek: unknown) => summarizeRule({triggers: [{subtype: "WeeklyTrigger", properties: {startTime: "01:00:00", dayOfWeek}}]}).whenChips;
        expect(chips(127)).toContain("jeden Tag");
        expect(chips(65)).toContain("Sa-So");
        expect(chips(2)).toContain("Montag");
        expect(chips(3)).toContain("Tagmaske 3");
        expect(chips("x")).toEqual(["Zeitpunkt", "Zeitpunkt erreicht", "01:00"]);
        expect(summarizeRule({triggers: [{subtype: "WeeklyTrigger"}]}).whenChips).toEqual(["Zeitpunkt", "Zeitpunkt erreicht", "Zeitplan"]);
    });

    it("explains a switch timer", () => {
        const withTimer = summarizeRule({actions: [{type: "SwitchOnWithOffTimer", namespace: "x", target: "/capability/lamp-1", params: {switchOffDelayTime: {value: 90}}}]}, lookup);
        expect(withTimer.thenChips).toEqual(["AN/AUS", "Lampe", "Einschalten", "Timer 90s"]);
        const noTimer = summarizeRule({actions: [{type: "SwitchOnWithOffTimer", namespace: "x", target: "/capability/lamp-1", params: {}}]}, lookup);
        expect(noTimer.thenChips).toEqual(["AN/AUS", "Lampe", "Einschalten"]);
    });

    it("names switching off and unnamed targets", () => {
        const off = summarizeRule({actions: [{type: "SetState", namespace: "x", target: "/capability/zzz", params: {onState: {value: "off"}}}]}, lookup);
        expect(off.thenChips).toEqual(["AN/AUS", "zzz", "Ausschalten"]);
        const noTarget = summarizeRule({actions: [{type: "SetState", namespace: "x", params: {setpointTemperature: {value: "19"}}}]});
        expect(noTarget.thenChips).toEqual(["Temperatur", "Solltemperatur 19.0 °C"]);
    });

    it("uses the label of an action's tag", () => {
        expect(summarizeRule({actions: [{namespace: "x", params: {}, tags: {name: "Guten Morgen"}}]}).thenChips).toEqual(["Guten Morgen"]);
    });

    it("humanizes types it has no label for", () => {
        const preview = summarizeRule({
            triggers: [{type: "SomethingHappened"}, {eventType: "WindowOpened", source: "/device/d1"}],
            actions: [{type: "DoSomethingNew", namespace: "x", params: {}}]
        }, lookup);
        expect(preview.whenChips).toEqual(["Something Happened", "Window Opened", "Wandsender"]);
        expect(preview.thenChips).toEqual(["Do Something New"]);
    });

    it("has generic chips for what it cannot read", () => {
        const preview = summarizeRule({triggers: ["text", {}], actions: [{namespace: "x", params: {}}]});
        expect(preview.whenChips).toEqual(["Auslöser"]);
        expect(preview.thenChips).toEqual(["Aktion"]);
        expect(preview.triggerCount).toBe(2);
    });

    it("counts constraints as conditions and drops duplicate chips", () => {
        const preview = summarizeRule({
            triggers: [{eventType: "StateChanged", source: "/capability/lamp-1"}],
            constraints: [{eventType: "StateChanged", source: "/capability/lamp-1"}],
            actions: []
        }, lookup);
        expect(preview.whenChips).toEqual(["Statusänderung", "Lampe", "Bedingung"]);
        expect(preview.triggerCount).toBe(2);
    });

    it("shortens long identifiers", () => {
        const long = "x".repeat(40);
        expect(summarizeRule({triggers: [{source: `/capability/${long}`}]}).whenChips).toEqual(["x".repeat(22) + "..."]);
    });

    it("copes with an empty rule", () => {
        expect(summarizeRule({})).toEqual({whenChips: [], thenChips: [], triggerCount: 0, actionCount: 0});
    });
});

describe("summarizeInteraction", () => {
    it("adds up its rules", () => {
        const rule: InteractionRule = {triggers: [{type: "A"}, {type: "B"}], actions: [{namespace: "x", params: {}}]};
        expect(summarizeInteraction(interaction({}, [rule, rule]))).toMatchObject({totalRuleCount: 2, totalTriggerCount: 4, totalActionCount: 2});
        expect(summarizeInteraction({...interaction(), rules: undefined as never}).totalRuleCount).toBe(0);
    });
});

describe("readAutomationCategory", () => {
    it("translates the known categories", () => {
        expect(readAutomationCategory(interaction({tags: {category: "LightingId"}}))).toBe("Beleuchtung");
        expect(readAutomationCategory(interaction({tags: {group: "ClimateId"}}))).toBe("Klima");
    });
    it("humanizes unknown ones", () => {
        expect(readAutomationCategory(interaction({tags: {uiCategory: "GardenToolsId"}}))).toBe("Garden Tools");
    });
    it("has a label for none", () => {
        expect(readAutomationCategory(interaction())).toBe("Ohne Kategorie");
        expect(readAutomationCategory(interaction({tags: {category: "  "}}))).toBe("Ohne Kategorie");
    });
});

describe("automation state", () => {
    beforeEach(() => {
        vi.useFakeTimers();
        vi.setSystemTime(new Date("2026-06-15T12:00:00Z"));
    });
    afterEach(() => vi.useRealTimers());

    it("is active when nothing says otherwise", () => {
        expect(readAutomationState(interaction())).toBe("Aktiv");
    });

    it("follows the validity period", () => {
        expect(readAutomationState(interaction({validFrom: "2026-07-01T00:00:00Z"}))).toBe("Inaktiv");
        expect(readAutomationState(interaction({validTo: "2026-06-01T00:00:00Z"}))).toBe("Inaktiv");
        expect(readAutomationState(interaction({validFrom: "2026-06-01T00:00:00Z", validTo: "2026-07-01T00:00:00Z"}))).toBe("Aktiv");
        expect(readAutomationState(interaction({validFrom: "not a date"}))).toBe("Aktiv");
    });

    it("lets an enabled flag decide when there is no validity period", () => {
        expect(readAutomationState(interaction({tags: {enabled: "false"}}))).toBe("Inaktiv");
        expect(readAutomationState(interaction({tags: {isActive: "on"}}))).toBe("Aktiv");
    });

    it("prefers the validity period over the flag", () => {
        expect(readAutomationState(interaction({validTo: "2026-06-01T00:00:00Z", tags: {enabled: "true"}}))).toBe("Inaktiv");
    });

    it("finds the flag where it can be written", () => {
        expect(readAutomationWritableStateBinding(interaction({tags: {scenarioActive: "0"}}))).toEqual({container: "tags", key: "scenarioActive", value: false});
        expect(readAutomationWritableStateBinding({...interaction(), isEnabled: true} as Interaction)).toEqual({container: "interaction", key: "isEnabled", value: true});
        expect(readAutomationWritableStateBinding(interaction({tags: {enabled: "maybe"}}))).toBeUndefined();
        expect(readAutomationWritableStateBinding(interaction())).toBeUndefined();
    });
});
