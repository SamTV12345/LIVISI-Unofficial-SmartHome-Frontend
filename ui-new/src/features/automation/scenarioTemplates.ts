import type {AutomationRuleDraft, CapabilityCatalog, RuleActionDraft, RuleTriggerDraft} from "@/features/automation/ruleDraftTypes";
import type {CapabilityOption} from "@/features/automation/ruleDraftTypes";
import type {InteractionAction} from "@/models/Interaction";
import {buildActions, buildTriggers} from "@/features/automation/ruleDraftBuilding";
import {buildCondition} from "@/features/automation/ruleConditions";
import {constant, timerUnits} from "@/features/automation/ruleFunctions";
import {stateInfoOf} from "@/features/automation/ruleStates";
import {SUN_NAMESPACE} from "@/features/automation/ruleDraftTypes";
import {createDefaultRuleDraft, shutterDraft, stateTrigger} from "@/features/automation/automationRuleEditor";
import {DEFAULT_DAY_MASK, DEFAULT_RECURRENCE} from "@/features/automation/ruleDraftSupport";

export const SCENARIO_TEMPLATES = ["blank", "timedLight", "sunsetLight", "motionLight", "shutters", "saveEnergy", "vacationHeating", "alarm", "heatingPlan", "windowReduction", "presence", "mould"] as const;
export type ScenarioTemplate = typeof SCENARIO_TEMPLATES[number];

/** These have an editor of their own and are put together from the devices, not from rules … */
export const PLAN_TEMPLATES: readonly ScenarioTemplate[] = ["presence", "mould"];

/** … and these for one room, so the form asks for it. */
export const ROOM_TEMPLATES: readonly ScenarioTemplate[] = ["heatingPlan", "windowReduction"];

/** Times the user then adjusts; they are only a starting point. */
const TIMED_ON = "07:00";
const TIMED_OFF = "22:00";
const SUNSET_OFF = "23:00";
/** The original template switches on 30 minutes after sunset. */
const SUNSET_OFFSET = 30;
const AWAY_TEMPERATURE = 16;
/** The rest are the values of the original app. */
const MOTION_SECONDS = 180;
const VACATION_TEMPERATURE = 14;
const ALARM_DELAY = 10;
const ALARM_SECONDS = 1800;
/** Time to leave the house before the alarm is armed. */
const LEAVING_SECONDS = 120;
const SIREN_MILLISECONDS = 120_000;

/** Doors within the house set off no alarm. */
const OUTER_DOORS = ["TFrontDoorId", "TTerraceDoorId", "TBalconyDoorId", "TBasementDoorId", "TExteriorDoorId", "TOtherId"];
const isOuter = ({use}: CapabilityOption): boolean => !use?.type || use.typeCategory !== "TCDoorId" || OUTER_DOORS.includes(use.type);

const stateOf = (catalog: CapabilityCatalog, internalState: string) => catalog.options.find((option) => option.type === "BooleanStateActuator" && option.internalState === internalState);
const sirensOf = (catalog: CapabilityCatalog) => catalog.options.filter((option) => option.type === "AlarmActuator" || (option.type === "SirenActuator" && option.namespace?.startsWith("CosipDevices.")));
const intrusionSources = (catalog: CapabilityCatalog) => catalog.stateSources.filter((option) =>
    (option.type === "WindowDoorSensor" && isOuter(option)) || option.type === "MotionDetectionSensor");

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
    if (PLAN_TEMPLATES.includes(template)) return true;
    if (ROOM_TEMPLATES.includes(template)) return template === "windowReduction" || catalog.calendarSources.length > 0;
    if (template === "shutters") return catalog.shutterTargets.length > 0 && hasType(catalog, catalog.calendarSources[0]?.id, ["Calendar"]) && catalog.sunSources.length > 0;
    if (template === "vacationHeating") return stateOf(catalog, "Vacation") !== undefined && hasType(catalog, catalog.setpointTargets[0]?.id, ["RoomSetpoint"]);
    if (template === "alarm") return stateOf(catalog, "HomeAway") !== undefined && sirensOf(catalog).length > 0 && intrusionSources(catalog).length > 0
        && hasType(catalog, catalog.buttonSources[0]?.id, ["PushButtonSensor"]);
    if (!hasTarget(catalog)) return false;
    if (template === "motionLight") return motionSource(catalog) !== undefined && hasType(catalog, catalog.switchTargets[0]?.id, ["SwitchActuator"]);
    if (template === "saveEnergy") return hasButtonAndSetpoint(catalog);
    if (template === "timedLight") return catalog.calendarSources.length > 0;
    return catalog.sunSources.length > 0 && catalog.calendarSources.length > 0;
};

const setState = (option: CapabilityOption, value: boolean, delaySeconds: number): RuleActionDraft =>
    ({kind: "onState", target: option.id, namespace: option.namespace ?? "", value, params: {delayTime: constant(delaySeconds)}});

const whileState = (option: CapabilityOption, value: boolean) => buildCondition({kind: "state", source: option.id, property: "value", test: {operator: "Equal", value}});

/** While the user is on holiday every room goes down to 14 degrees and is turned back down whenever something changes it. */
const vacationDrafts = (catalog: CapabilityCatalog, vacation: CapabilityOption): AutomationRuleDraft[] => {
    const actions = buildActions(catalog.setpointTargets.map((option): RuleActionDraft => ({kind: "setpoint", target: option.id, namespace: "core.RWE", temperature: VACATION_TEMPERATURE})), catalog);
    const [first] = catalog.setpointTargets;
    return [{
        ...rule(stateTrigger(catalog, vacation.id), {kind: "setpoint", target: first.id, namespace: "core.RWE", temperature: VACATION_TEMPERATURE}),
        moreTriggers: buildTriggers(catalog.setpointTargets.map((option) => ({...stateTrigger(catalog, option.id), property: undefined, test: {operator: "Changed"}}))),
        moreActions: actions.slice(1),
        constraints: [whileState(vacation, true)]
    }];
};

/** Detect somebody while nobody is at home, arm with the first key of a switch and disarm with the second. */
const alarmDrafts = (catalog: CapabilityCatalog, home: CapabilityOption): AutomationRuleDraft[] => {
    const [first, ...others] = intrusionSources(catalog).map((option): RuleTriggerDraft => stateTrigger(catalog, option.id));
    const sirens = sirensOf(catalog);
    const on = sirens.map(({id, type, namespace = "CosipDevices.RWE"}): InteractionAction => type === "SirenActuator"
        ? {type: "ActivateSiren", namespace, target: `/capability/${id}`, params: {channel: constant("Alarm"), offTimer: constant(SIREN_MILLISECONDS)}}
        : {type: "SwitchOnWithOffTimer", namespace, target: `/capability/${id}`, params: {switchOffDelayTime: constant(ALARM_SECONDS * timerUnits(namespace))}});
    const off = sirens.map(({id, type}): InteractionAction => ({
        type: "SetState", namespace: "core.RWE", target: `/capability/${id}`,
        params: type === "SirenActuator" ? {activeChannel: constant("None")} : {onState: constant(false)}
    }));
    const key = (buttonIndex: number): RuleTriggerDraft => ({kind: "button", source: catalog.buttonSources[0].id, namespace: "core.RWE", buttonIndex});
    return [
        {...rule(first, {kind: "unknown", rawActions: on}), moreTriggers: buildTriggers(others), constraints: [whileState(home, false)], delaySeconds: ALARM_DELAY},
        rule(key(1), setState(home, false, LEAVING_SECONDS)),
        {...rule(key(2), setState(home, true, 0)), moreActions: off}
    ];
};

const rule = (trigger: RuleTriggerDraft, action: RuleActionDraft): AutomationRuleDraft => ({constraints: [], tags: {}, editable: true, trigger, action});

/** The template is assembled from the same drafts the editor produces, so it can be edited like any rule. */
export const buildTemplateDrafts = (template: ScenarioTemplate, catalog: CapabilityCatalog): AutomationRuleDraft[] => {
    const base = createDefaultRuleDraft(catalog);
    if (template === "blank" || ROOM_TEMPLATES.includes(template) || PLAN_TEMPLATES.includes(template) || !isTemplateAvailable(template, catalog) || base.action.kind !== "onState") return [base];

    const vacation = stateOf(catalog, "Vacation");
    if (template === "vacationHeating" && vacation) return vacationDrafts(catalog, vacation);
    const home = stateOf(catalog, "HomeAway");
    if (template === "alarm" && home) return alarmDrafts(catalog, home);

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
        const dark = stateInfoOf(motion)?.kind === "event" ? {property: "luminance", test: {operator: "Less" as const, value: 50}} : {};
        return [rule({...stateTrigger(catalog, motion.id), ...dark}, {kind: "switchTimer", target, namespace, delaySeconds: MOTION_SECONDS})];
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
