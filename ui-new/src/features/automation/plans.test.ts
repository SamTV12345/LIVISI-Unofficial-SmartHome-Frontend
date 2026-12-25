import {createHash} from "node:crypto";
import {describe, expect, it} from "vitest";
import type {AllThingsResponse} from "@/models/AllThings";
import type {Interaction} from "@/models/Interaction";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {mouldProtectionFor, mouldRule, newMouldProtection, readMouldProtection} from "@/features/automation/mouldProtection";
import {buildNewInteraction} from "@/features/automation/newScenario";
import {newPlan, planParts, planProblem, readPlan} from "@/features/automation/plans";
import {presenceProblem, presenceRules, readPresence, type Presence} from "@/features/automation/presence";
import {createRuleDraftsFromInteraction} from "@/features/automation/ruleDraftParsing";
import {isTemplateAvailable} from "@/features/automation/scenarioTemplates";

const device = (id: string, type: string, product: string, capabilities: Record<string, string>, tags?: object) => [id, {
    id, type, product, config: {name: id}, tags, capabilities: [],
    capabilityData: Object.entries(capabilities).map(([capability, kind]) => ({id: capability, type: kind, device: id, config: {name: kind}}))
}] as const;

const things = {devices: Object.fromEntries([
    device("shc", "SHCA", "core.RWE", {vr: "VirtualResident", cal: "Calendar"}),
    device("lamp", "ISS2", "CosipDevices.RWE", {lampCap: "SwitchActuator"}),
    device("fridge", "PSS", "CosipDevices.RWE", {fridgeCap: "SwitchActuator"}, {type: "TOtherId", typeCategory: "TCOtherId"}),
    device("hue", "ColorLight", "Hue.Philips", {hueB: "Brightness", hueS: "Saturation"}),
    device("climate", "VRCC", "VRCC.RWE", {set: "RoomSetpoint", temp: "RoomTemperature", hum: "RoomHumidity"}),
    device("rst", "RST", "CosipDevices.RWE", {rs: "ThermostatActuator", rt: "TemperatureSensor", rh: "HumiditySensor"}),
    device("weather", "OutdoorModule", "WeatherStation.Netatmo", {ot: "TemperatureSensor", oh: "HumiditySensor"}),
    device("home", "VariableActuator", "VariableActuator.RWE", {homeCap: "BooleanStateActuator"}, {internalStateId: "HomeAway"}),
    device("vacation", "VariableActuator", "VariableActuator.RWE", {vacCap: "BooleanStateActuator"}, {internalStateId: "Vacation"}),
    device("mould", "VariableActuator", "VariableActuator.RWE", {mouldCap: "BooleanStateActuator"}),
    device("front", "WDS", "CosipDevices.RWE", {frontCap: "WindowDoorSensor"}, {type: "TFrontDoorId", typeCategory: "TCDoorId"}),
    device("kitchen", "WDS", "CosipDevices.RWE", {kitchenCap: "WindowDoorSensor"}, {type: "TInteriorDoorId", typeCategory: "TCDoorId"}),
    device("hall", "WMD", "CosipDevices.RWE", {move: "MotionDetectionSensor"}),
    device("smoke", "WSD2", "CosipDevices.RWE", {siren: "AlarmActuator"}),
    device("keys", "WSC2", "CosipDevices.RWE", {key: "PushButtonSensor"})
])} as unknown as AllThingsResponse;
const catalog = buildCapabilityCatalog(things);
const stored = (patch: Partial<Interaction>): Interaction => ({id: "i", created: "", modified: "", rules: [], ...patch});

describe("simulated presence", () => {
    const plan = newPlan("presence", things)!;
    const presence = plan.value as Presence;

    it("starts with the lights and the times of the original app", () => {
        expect(presence.lights).toEqual([{target: "hueB", property: "brightness", on: 100, off: 0}, {target: "lampCap", property: "onState", on: true, off: false}]);
        expect(presence).toMatchObject({morning: {from: 360, to: 480}, evening: {from: 1080, to: 1380}, minOn: 300, maxOn: 1800, maxSwitchCount: 1});
    });

    it("writes a rule that switches on at random and one that follows it", () => {
        const [on, off, ...others] = presenceRules(presence) as any[];
        expect(others).toHaveLength(2);
        expect(on.triggers[0]).toMatchObject({
            type: "Custom", subtype: "Initiator", namespace: "core.RWE", source: "/capability/vr",
            properties: {startTime: "06:00:00", endTime: "08:00:00", maxSwitchCount: 1}, tags: {virtualResidentMorningTimespan: "true"}
        });
        expect(on.triggers[1]).toMatchObject({properties: {startTime: "18:00:00", endTime: "23:00:00"}, tags: {}});
        expect(off.triggers).toMatchObject(on.triggers.map((trigger: any) => ({subtype: "Follower", properties: {masterTriggerId: trigger.properties.id, minDelayTime: 300, maxDelayTime: 1800}})));
        expect([on, off].map((rule) => rule.actions[0])).toMatchObject([100, 0].map((value) => ({type: "SetState", namespace: "core.RWE", target: "/capability/hueB", params: {brightness: {value}}})));
    });

    it("reads back what it wrote, until midnight and with conditions it does not know", () => {
        const changed: Presence = {...presence, morning: {...presence.morning, active: false}, evening: {active: true, from: 1200, to: 1440}, constraints: [{type: "SomethingNew"}]};
        const interaction = stored(planParts({kind: "presence", value: changed}, things));
        expect(readPlan(interaction)).toEqual({kind: "presence", value: changed});
        expect(planParts(plan, things, interaction).rules.map((rule) => rule.id).slice(0, 4)).toEqual(interaction.rules.map((rule) => rule.id));
    });

    it("leaves rules alone that were changed by hand", () => {
        const {rules, tags} = planParts(plan, things);
        expect(readPresence(stored({rules: rules.slice(0, 3), tags}))).toBeUndefined();
        expect(readPresence(stored({rules: [rules[1], rules[0]], tags}))).toBeUndefined();
        expect(readPresence(stored({rules, tags: {}}))).toBeUndefined();
    });

    it("says what is wrong", () => {
        const problem = (patch: Partial<Presence>) => presenceProblem({...presence, ...patch});
        expect(problem({})).toBeUndefined();
        expect(problem({lights: []})).toBe("no_lights");
        expect(problem({morning: {...presence.morning, active: false}, evening: {...presence.evening, active: false}})).toBe("no_span");
        expect(problem({evening: {active: true, from: 1380, to: 60}})).toBe("span_order");
        expect(problem({morning: {active: true, from: 360, to: 1100}})).toBe("overlap");
        expect(problem({minOn: 3600})).toBe("on_order");
    });
});

describe("mould protection", () => {
    it("is exactly the formula of the original app", () => {
        const rule = mouldRule(
            {temperature: "VRCCIndoor_RoomTemperature_ID", humidity: "VRCCIndoor_RoomHumidity_ID"},
            {temperature: "VRCCOutdoor_RoomTemperature_ID", humidity: "VRCCOutdoor_RoomHumidity_ID"},
            {id: "SwitchActuator_ID", property: "Rule_Action_Name"}, {rule: "RULE_ID", action: "ACTION_ID"}
        );
        const sorted = (value: unknown): unknown => Array.isArray(value) ? value.map(sorted)
            : value && typeof value === "object" ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => a < b ? -1 : 1).map(([key, entry]) => [key, sorted(entry)])) : value;
        const text = JSON.stringify(sorted(rule));
        // Length and hash of what the original app generates for the same names.
        expect(text).toHaveLength(24170);
        expect(createHash("sha256").update(text).digest("hex")).toBe("d93d240f276cab4a9ec97cd912ef3776b3b8d07144789a8b9b04f7b330600c1c");
    });

    it("takes no thermostat for the air outside and none of the controller's own states as a switch", () => {
        expect(newMouldProtection(things)).toEqual({inside: "climate", outside: "weather", target: "lamp"});
        const parts = mouldProtectionFor({inside: "climate", outside: "weather", target: "mould"}, things)!;
        expect(parts.tags).toEqual({category: "ClimateId", scenarioTemplateId: "MouldProtection", vrccInDoorId: "climate", vrccOutDoorId: "weather", variableActuatorId: "mould"});
        expect(parts.rules[0].actions![0]).toMatchObject({target: "/capability/mouldCap", params: {value: {type: "Or"}}});
        expect(readMouldProtection(stored(parts))).toEqual({inside: "climate", outside: "weather", target: "mould"});
    });

    it("keeps the message of the original app as long as the state stays the same", () => {
        const parts = mouldProtectionFor({inside: "climate", outside: "weather", target: "mould"}, things)!;
        const message = {id: "message", triggers: [{}], actions: []};
        const interaction = stored({rules: [...parts.rules, message], tags: {...parts.tags, notificationId: "n"}});
        const same = mouldProtectionFor({inside: "climate", outside: "weather", target: "mould"}, things, interaction)!;
        expect(same.rules[1]).toBe(message);
        expect(same.rules[0].id).toBe(parts.rules[0].id);
        expect(same.tags?.notificationId).toBe("n");
        const other = mouldProtectionFor({inside: "climate", outside: "weather", target: "lamp"}, things, interaction)!;
        expect(other.rules).toHaveLength(1);
        expect(other.tags).not.toHaveProperty("variableActuatorId");
        expect(other.tags).not.toHaveProperty("notificationId");
    });

    it("needs all of its devices", () => {
        expect(planProblem({kind: "mould", value: {inside: "climate", outside: "gone", target: "lamp"}}, things)).toBeDefined();
        expect(newPlan("mould", {devices: {}})).toBeUndefined();
    });
});

describe("holiday and alarm", () => {
    const create = (template: "vacationHeating" | "alarm") => buildNewInteraction("X", catalog, new Date(), template, undefined, things).rules as any[];

    it("turns every room down on holiday and back down when somebody changes it", () => {
        const [rule] = create("vacationHeating");
        expect(rule.triggers.map((trigger: any) => [trigger.source, trigger.conditions.length])).toEqual([["/capability/vacCap", 1], ["/capability/set", 0]]);
        expect(rule.constraints[0].params.rightOp.value).toBe(true);
        expect(rule.actions).toMatchObject([{target: "/capability/set", namespace: "core.RWE", params: {setpointTemperature: {value: 14}}}]);
    });

    it("detects, arms and disarms, and an inner door sets off nothing", () => {
        const [detect, arm, disarm] = create("alarm");
        expect(detect.triggers.map((trigger: any) => trigger.source).sort()).toEqual(["/capability/frontCap", "/capability/move"]);
        expect(detect.conditionsEvaluationDelay).toBe(10);
        expect(detect.constraints[0].params.rightOp.value).toBe(false);
        expect(detect.actions).toMatchObject([{type: "SwitchOnWithOffTimer", target: "/capability/siren", params: {switchOffDelayTime: {value: 18000}}}]);
        expect(arm.actions).toMatchObject([{type: "SwitchWithOffTimer", target: "/capability/homeCap", params: {targetState: {value: false}, delayTime: {value: 120}}}]);
        expect(disarm.actions).toMatchObject([{params: {targetState: {value: true}}}, {type: "SetState", target: "/capability/siren", params: {onState: {value: false}}}]);
        expect([arm, disarm].map((rule) => rule.triggers[0].conditions[0].params.rightOp.value)).toEqual([0, 1]);
        expect(createRuleDraftsFromInteraction(stored({rules: [detect, arm, disarm]})).every((draft) => draft.editable)).toBe(true);
    });

    it("is not offered without what it needs", () => {
        const {smoke: _smoke, vacation: _vacation, ...devices} = things.devices as Record<string, unknown>;
        const poor = buildCapabilityCatalog({devices} as unknown as AllThingsResponse);
        expect(isTemplateAvailable("alarm", poor)).toBe(false);
        expect(isTemplateAvailable("vacationHeating", poor)).toBe(false);
        expect(isTemplateAvailable("alarm", catalog)).toBe(true);
    });
});
