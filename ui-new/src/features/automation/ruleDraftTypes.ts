import type {InteractionAction, InteractionRule} from "@/models/Interaction";
import type {StateTest} from "@/features/automation/ruleStates";

export type CapabilityOption = {
    id: string,
    label: string,
    type?: string,
    deviceName?: string,
    capabilityName?: string,
    room?: string,
    /** What the user says the device is, e.g. a front door. */
    use?: {type?: string, typeCategory?: string},
    /** Set for the two states the controller brings along: "HomeAway" and "Vacation". */
    internalState?: string,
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
    sunSources: CapabilityOption[],
    /** Everything whose state a rule can react to: sensors, but also switches and heaters. */
    stateSources: CapabilityOption[],
    /** Everything whose state a rule can ask for before it acts. */
    askableSources: CapabilityOption[],
    switchTargets: CapabilityOption[],
    setpointTargets: CapabilityOption[],
    levelTargets: CapabilityOption[],
    shutterTargets: CapabilityOption[],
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

/** Product of the sunrise/sunset service; sun triggers belong to it. */
export const SUN_NAMESPACE = "SunriseSunsetSensor.RWE";

export const sunOffsetProperty = (event: "Sunrise" | "Sunset"): "timeToSunrise" | "timeToSunset" =>
    event === "Sunrise" ? "timeToSunrise" : "timeToSunset";

export const clampSunOffset = (minutes: number): number => {
    const stepped = Math.round(minutes / SUN_OFFSET.step) * SUN_OFFSET.step;
    return Math.min(SUN_OFFSET.max, Math.max(SUN_OFFSET.min, stepped));
};

export type SunEvent = "Sunrise" | "Sunset";

/** The controller takes the shift of a sun trigger in minutes, at most two hours either way. */
export const SUN_OFFSET = {min: -120, max: 120, step: 15} as const;

type RuleTriggerSun = {
    kind: "sun",
    source: string,
    namespace: string,
    event: SunEvent,
    offsetMinutes: number
};

/** A sensor or device reports something: a window is opened, somebody moves, it gets colder than … */
export type RuleTriggerState = {
    kind: "state",
    source: string,
    eventType: string,
    /** Unknown when a stored rule reacts to any change. */
    property?: string,
    test: StateTest
};

type RuleTriggerUnknown = {
    kind: "unknown",
    rawTriggers: unknown[]
};

export type RuleTriggerDraft = RuleTriggerButton | RuleTriggerWeekly | RuleTriggerSun | RuleTriggerState | RuleTriggerUnknown;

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
    value: boolean,
    /** What else is set for one of the user's own states, like a delay. */
    params?: Record<string, unknown>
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

/** A roller shutter; 100 is fully open. */
export type RuleActionShutter = {
    kind: "shutter",
    target: string,
    namespace: string,
    value: number,
    /** How it drives there: in one go or step by step. */
    params: Record<string, unknown>
};

type RuleActionNotify = {
    kind: "notify",
    target: string,
    namespace: string,
    params: Record<string, unknown>
};

/** Nothing but the message. */
type RuleActionNone = {kind: "none"};

/** A message that the gateway sends when the rule runs. */
export type RuleMessage = {
    /** Both are missing until the scenario is saved for the first time. */
    id?: string,
    capability?: string,
    text: string,
    push: boolean,
    sms: boolean,
    enabled: boolean
};

type RuleActionUnknown = {
    kind: "unknown",
    rawActions: InteractionAction[]
};

export type RuleActionDraft = RuleActionSwitchTimer | RuleActionOnState | RuleActionSetpoint | RuleActionLevel | RuleActionShutter | RuleActionNotify | RuleActionNone | RuleActionUnknown;

export type AutomationRuleDraft = {
    id?: string,
    /** Seconds between the trigger and the look at the conditions. */
    delaySeconds?: number,
    /** The conditions in the controller's own format, so that what the editor cannot show stays as it is. */
    constraints?: unknown[],
    tags?: Record<string, string>,
    trigger: RuleTriggerDraft,
    action: RuleActionDraft,
    message?: RuleMessage,
    /** A rule can have several of each. The first one is edited, the others can be taken out. */
    moreTriggers?: unknown[],
    moreActions?: InteractionAction[],
    editable: boolean,
    rawRule?: InteractionRule,
    /** What was read. Everything that is not changed goes back exactly like this. */
    original?: {rule: InteractionRule, trigger: RuleTriggerDraft, action: RuleActionDraft}
};
