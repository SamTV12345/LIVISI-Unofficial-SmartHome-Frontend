import type {InteractionAction, InteractionRule} from "@/models/Interaction";

export type CapabilityOption = {
    id: string,
    label: string,
    type?: string,
    deviceName?: string,
    capabilityName?: string,
    namespace?: string,
    /** The setting of a light this capability can take: dimming level, brightness or colour temperature. */
    levelProperty?: LevelProperty
};

export type LevelProperty = "dimLevel" | "brightness" | "colorTemperature";

/** Range the controller accepts per property; values outside are cut to it. */
export const LEVEL_RANGES: Record<LevelProperty, {min: number, max: number, step: number}> = {
    dimLevel: {min: 0, max: 100, step: 1},
    brightness: {min: 0, max: 100, step: 1},
    colorTemperature: {min: 2000, max: 6500, step: 100}
};

export const LEVEL_PROPERTIES = Object.keys(LEVEL_RANGES) as LevelProperty[];

export const clampLevel = (property: LevelProperty, value: number): number => {
    const {min, max} = LEVEL_RANGES[property];
    return Math.min(max, Math.max(min, Math.round(value)));
};

export type CapabilityCatalog = {
    options: CapabilityOption[],
    byId: Map<string, CapabilityOption>,
    buttonSources: CapabilityOption[],
    calendarSources: CapabilityOption[],
    switchTargets: CapabilityOption[],
    setpointTargets: CapabilityOption[],
    levelTargets: CapabilityOption[],
    notifyTargets: CapabilityOption[]
};

type RuleTriggerButton = {
    kind: "button",
    source: string,
    buttonIndex: number,
    namespace: string
};

type RuleTriggerWeekly = {
    kind: "weekly",
    source: string,
    startTime: string,
    dayOfWeek: number,
    recurrenceInterval: number,
    namespace: string
};

type RuleTriggerUnknown = {
    kind: "unknown",
    rawTriggers: unknown[]
};

export type RuleTriggerDraft = RuleTriggerButton | RuleTriggerWeekly | RuleTriggerUnknown;

type RuleActionSwitchTimer = {
    kind: "switchTimer",
    target: string,
    namespace: string,
    delaySeconds: number
};

type RuleActionOnState = {
    kind: "onState",
    target: string,
    namespace: string,
    value: boolean
};

type RuleActionSetpoint = {
    kind: "setpoint",
    target: string,
    namespace: string,
    temperature: number
};

export type RuleActionLevel = {
    kind: "level",
    target: string,
    namespace: string,
    property: LevelProperty,
    value: number
};

type RuleActionNotify = {
    kind: "notify",
    target: string,
    namespace: string,
    params: Record<string, unknown>
};

type RuleActionUnknown = {
    kind: "unknown",
    rawActions: InteractionAction[]
};

export type RuleActionDraft = RuleActionSwitchTimer | RuleActionOnState | RuleActionSetpoint | RuleActionLevel | RuleActionNotify | RuleActionUnknown;

export type AutomationRuleDraft = {
    id?: string,
    conditionEvaluationDelay?: number,
    constraints?: unknown[],
    tags?: Record<string, string>,
    trigger: RuleTriggerDraft,
    action: RuleActionDraft,
    editable: boolean,
    rawRule?: InteractionRule
};
