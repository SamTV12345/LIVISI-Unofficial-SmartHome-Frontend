import type {AutomationRuleDraft, CapabilityCatalog, RuleActionDraft, RuleTriggerDraft} from "@/features/automation/ruleDraftTypes";
import {SUN_NAMESPACE} from "@/features/automation/ruleDraftTypes";
import {createDefaultRuleDraft, shutterDraft, stateTrigger} from "@/features/automation/automationRuleEditor";
import {DEFAULT_DAY_MASK, DEFAULT_RECURRENCE} from "@/features/automation/ruleDraftSupport";

export const SCENARIO_TEMPLATES = ["blank", "timedLight", "sunsetLight", "motionLight", "shutters", "saveEnergy", "heatingPlan", "windowReduction"] as const;
export type ScenarioTemplate = typeof SCENARIO_TEMPLATES[number];

/** These are made for one room, so the form asks for it. */
export const ROOM_TEMPLATES: readonly ScenarioTemplate[] = ["heatingPlan", "windowReduction"];

/** Times the user then adjusts; they are only a starting point. */
const TIMED_ON = "07:00";
const TIMED_OFF = "22:00";
const SUNSET_OFF = "23:00";
/** The original template switches on 30 minutes after sunset. */
const SUNSET_OFFSET = 30;
const AWAY_TEMPERATURE = 16;
/** Long enough to cross a hall; every further movement starts the time anew. */
const MOTION_SECONDS = 120;

const motionSource = (catalog: CapabilityCatalog) => catalog.stateSources.find((option) => option.type === "MotionDetectionSensor");

// The catalog falls back to every capability when a type is missing; a template needs the real types.
const hasType = (catalog: CapabilityCatalog, id: string | undefined, types: string[]): boolean => {
    const type = id ? catalog.byId.get(id)?.type : undefined;
    return type !== undefined && types.includes(type);
};
const hasButtonAndSetpoint = (catalog: CapabilityCatalog): boolean =>
    hasType(catalog, catalog.buttonSources[0]?.id, ["PushButtonSensor"])
    && hasType(catalog, catalog.setpointTargets[0]?.id, ["RoomSetpoint", "ThermostatActuator"]);

const hasTarget = (catalog: CapabilityCatalog): boolean => Boolean(createDefaultRuleDraft(catalog).action.kind !== "unknown" && catalog.options.length > 0);

/** A template is offered only when the controller has the building blocks it needs. */
export const isTemplateAvailable = (template: ScenarioTemplate, catalog: CapabilityCatalog): boolean => {
    if (template === "blank") return true;
    // Whether there is a room for them is known only to the form.
    if (ROOM_TEMPLATES.includes(template)) return template === "windowReduction" || catalog.calendarSources.length > 0;
    if (template === "shutters") return catalog.shutterTargets.length > 0 && hasType(catalog, catalog.calendarSources[0]?.id, ["Calendar"]) && catalog.sunSources.length > 0;
    if (!hasTarget(catalog)) return false;
    if (template === "motionLight") return motionSource(catalog) !== undefined && hasType(catalog, catalog.switchTargets[0]?.id, ["SwitchActuator"]);
    if (template === "saveEnergy") return hasButtonAndSetpoint(catalog);
    if (template === "timedLight") return catalog.calendarSources.length > 0;
    return catalog.sunSources.length > 0 && catalog.calendarSources.length > 0;
};

const rule = (trigger: RuleTriggerDraft, action: RuleActionDraft): AutomationRuleDraft => ({constraints: [], tags: {}, editable: true, trigger, action});

/** The template is assembled from the same drafts the editor produces, so it can be edited like any rule. */
export const buildTemplateDrafts = (template: ScenarioTemplate, catalog: CapabilityCatalog): AutomationRuleDraft[] => {
    const base = createDefaultRuleDraft(catalog);
    if (template === "blank" || ROOM_TEMPLATES.includes(template) || !isTemplateAvailable(template, catalog) || base.action.kind !== "onState") return [base];

    if (template === "saveEnergy") {
        const button: RuleTriggerDraft = {kind: "button", source: catalog.buttonSources[0].id, namespace: "core.RWE", buttonIndex: 1};
        const setpoint = catalog.setpointTargets[0];
        const heating: RuleActionDraft = {kind: "setpoint", target: setpoint.id, namespace: setpoint.namespace ?? "core.RWE", temperature: AWAY_TEMPERATURE};
        return [rule(button, heating), rule(button, {...base.action as Extract<RuleActionDraft, {kind: "onState"}>, value: false})];
    }

    const clock = catalog.calendarSources[0].id;
    const weekly = (startTime: string): RuleTriggerDraft => ({
        kind: "weekly", source: clock, namespace: "core.RWE", startTime, dayOfWeek: DEFAULT_DAY_MASK, recurrenceInterval: DEFAULT_RECURRENCE
    });
    const lamp = (value: boolean): RuleActionDraft => ({...base.action as Extract<RuleActionDraft, {kind: "onState"}>, value});

    const motion = motionSource(catalog);
    if (template === "motionLight" && motion) {
        const {target, namespace} = base.action;
        return [rule(stateTrigger(catalog, motion.id), {kind: "switchTimer", target, namespace, delaySeconds: MOTION_SECONDS})];
    }

    if (template === "timedLight") {
        return [rule(weekly(TIMED_ON), lamp(true)), rule(weekly(TIMED_OFF), lamp(false))];
    }
    const sunset: RuleTriggerDraft = {kind: "sun", source: catalog.sunSources[0].id, namespace: SUN_NAMESPACE, event: "Sunset", offsetMinutes: SUNSET_OFFSET};
    if (template === "shutters") {
        const {id, namespace} = catalog.shutterTargets[0];
        const drive = (value: number) => shutterDraft(id, namespace ?? "CosipDevices.RWE", value);
        return [rule(weekly(TIMED_ON), drive(100)), rule(sunset, drive(0))];
    }
    return [rule(sunset, lamp(true)), rule(weekly(SUNSET_OFF), lamp(false))];
};
