import {splitMessage} from "@/features/automation/ruleMessages";
import type {components} from "@/lib/api/schema";
import type {Interaction, InteractionRule} from "@/models/Interaction";
import {
    clampLevel,
    clampSunOffset,
    LEVEL_PROPERTIES,
    SUN_NAMESPACE,
    sunOffsetProperty,
    type AutomationRuleDraft,
    type RuleActionDraft,
    type RuleTriggerDraft
} from "@/features/automation/ruleDraftTypes";
import {timerUnits, readEventProperty, readFunction, readNumber, readTestValue} from "@/features/automation/ruleFunctions";
import type {StateTest} from "@/features/automation/ruleStates";
import {
    asNumber,
    asRecord,
    asString,
    DEFAULT_DAY_MASK,
    DEFAULT_RECURRENCE,
    normalizeCapabilityId,
    timeToInput
} from "@/features/automation/ruleDraftSupport";

const extractButtonIndex = (trigger: Record<string, unknown>): number => {
    const conditions = trigger.conditions;
    if (!Array.isArray(conditions)) return 1;

    for (const condition of conditions) {
        const conditionRecord = asRecord(condition);
        const params = asRecord(conditionRecord?.params);
        const leftOp = asRecord(params?.leftOp);
        const leftParams = asRecord(leftOp?.params);
        const propertyNameObject = asRecord(leftParams?.eventPropertyName);
        const propertyName = asString(propertyNameObject?.value);
        if (propertyName !== "index") continue;

        const rightOp = asRecord(params?.rightOp);
        const rawValue = asNumber(rightOp?.value);
        if (rawValue === undefined) continue;
        return Math.max(1, Math.min(8, Math.round(rawValue) + 1));
    }

    return 1;
};

/** The original app compares with "Between" as two conditions, above one value and below the other. */
const parseStateTest = (conditions: unknown[]): {property?: string, test: StateTest} | undefined => {
    if (conditions.length === 0) return {test: {operator: "Changed"}};
    const parts = conditions.map((condition) => {
        const comparison = readFunction(condition);
        const property = readEventProperty(comparison?.params.leftOp);
        return comparison && property ? {type: comparison.type, property, rightOp: comparison.params.rightOp} : undefined;
    });
    const [first, second] = parts;
    if (!first) return undefined;

    if (parts.length === 2 && second?.property === first.property) {
        const min = readNumber(parts.find((part) => part?.type === "Greater")?.rightOp);
        const max = readNumber(parts.find((part) => part?.type === "Less")?.rightOp);
        return min === undefined || max === undefined ? undefined : {property: first.property, test: {operator: "Between", min, max}};
    }
    if (parts.length !== 1) return undefined;
    const value = readTestValue(first.rightOp);
    if (first.type === "Equal" && value !== undefined) return {property: first.property, test: {operator: "Equal", value}};
    if ((first.type === "Greater" || first.type === "Less") && typeof value === "number") return {property: first.property, test: {operator: first.type, value}};
    return undefined;
};

const parseTriggerDraft = (rule: InteractionRule): RuleTriggerDraft => {
    const triggers = Array.isArray(rule.triggers) ? rule.triggers : [];
    if (triggers.length === 0) {
        return {kind: "unknown", rawTriggers: []};
    }

    const firstTrigger = asRecord(triggers[0]);
    if (!firstTrigger) {
        return {kind: "unknown", rawTriggers: triggers};
    }

    const subtype = asString(firstTrigger.subtype);
    if (subtype === "WeeklyTrigger") {
        const properties = asRecord(firstTrigger.properties);
        const source = asString(firstTrigger.source);
        if (!source) {
            return {kind: "unknown", rawTriggers: triggers};
        }
        return {
            kind: "weekly",
            source: normalizeCapabilityId(source),
            namespace: asString(firstTrigger.namespace) ?? "core.RWE",
            startTime: timeToInput(asString(properties?.startTime)),
            dayOfWeek: Math.round(asNumber(properties?.dayOfWeek) ?? DEFAULT_DAY_MASK),
            recurrenceInterval: Math.max(1, Math.round(asNumber(properties?.recurrenceInterval) ?? DEFAULT_RECURRENCE))
        };
    }

    if (subtype === "Sunrise" || subtype === "Sunset") {
        const source = asString(firstTrigger.source);
        if (!source) {
            return {kind: "unknown", rawTriggers: triggers};
        }
        const offset = asNumber(asRecord(firstTrigger.properties)?.[sunOffsetProperty(subtype)]);
        return {
            kind: "sun",
            source: normalizeCapabilityId(source),
            namespace: asString(firstTrigger.namespace) ?? SUN_NAMESPACE,
            event: subtype,
            offsetMinutes: clampSunOffset(offset ?? 0)
        };
    }

    const eventType = asString(firstTrigger.eventType);
    if (eventType === "ButtonPressed") {
        const source = asString(firstTrigger.source);
        if (!source) {
            return {kind: "unknown", rawTriggers: triggers};
        }
        return {
            kind: "button",
            source: normalizeCapabilityId(source),
            namespace: asString(firstTrigger.namespace) ?? "core.RWE",
            buttonIndex: extractButtonIndex(firstTrigger)
        };
    }

    if (eventType === "StateChanged" || eventType === "MotionDetected") {
        const source = asString(firstTrigger.source);
        const parsed = parseStateTest(Array.isArray(firstTrigger.conditions) ? firstTrigger.conditions : []);
        if (source && parsed) return {kind: "state", source: normalizeCapabilityId(source), eventType, ...parsed};
    }

    return {kind: "unknown", rawTriggers: triggers};
};

const parseActionDraft = (rule: InteractionRule): RuleActionDraft => {
    const actions = Array.isArray(rule.actions) ? rule.actions : [];
    if (actions.length === 0) {
        return {kind: "unknown", rawActions: []};
    }

    const firstAction = actions[0];
    const actionType = asString(firstAction.type);
    const target = asString(firstAction.target);
    if (!actionType || !target) {
        return {kind: "unknown", rawActions: actions};
    }

    const targetId = normalizeCapabilityId(target);
    const namespace = asString(firstAction.namespace) ?? "core.RWE";
    const params = asRecord(firstAction.params) ?? {};

    if (actionType === "SwitchOnWithOffTimer") {
        const timer = asRecord(params.switchOffDelayTime);
        return {
            kind: "switchTimer",
            target: targetId,
            namespace,
            delaySeconds: Math.max(0, Math.round((asNumber(timer?.value) ?? 0) / timerUnits(namespace)))
        };
    }

    if (actionType === "SetState") {
        const onState = asRecord(params.onState);
        if (typeof onState?.value === "boolean") {
            return {
                kind: "onState",
                target: targetId,
                namespace,
                value: Boolean(onState.value)
            };
        }
    }

    if (actionType === "SetState") {
        const temperature = asNumber(asRecord(params.setpointTemperature ?? params.pointTemperature)?.value);
        if (temperature !== undefined) return {kind: "setpoint", target: targetId, namespace, temperature};
    }

    // The user's own states are set by an action of their own.
    if (actionType === "SwitchWithOffTimer") {
        const value = asRecord(params.targetState)?.value;
        if (typeof value === "boolean") return {kind: "onState", target: targetId, namespace, value, params};
    }

    if (actionType === "SetStateWithBehavior") {
        const value = asNumber(asRecord(params.shutterLevel)?.value);
        if (value !== undefined) return {kind: "shutter", target: targetId, namespace, value, params};
    }

    if (actionType === "SendNotification") return {kind: "notify", target: targetId, namespace, params};

    if (actionType === "SetState") {
        for (const property of LEVEL_PROPERTIES) {
            const level = asNumber(asRecord(params[property])?.value);
            if (level !== undefined) {
                return {kind: "level", target: targetId, namespace, property, value: clampLevel(property, level)};
            }
        }
    }

    return {kind: "unknown", rawActions: actions};
};

type Message = components["schemas"]["MessageDoc"];

const parseRuleDraft = (whole: InteractionRule, messages: Message[]): AutomationRuleDraft => {
    const {message, others} = splitMessage(whole.actions ?? [], messages);
    const rule = message ? {...whole, actions: others} : whole;
    const trigger = parseTriggerDraft(rule);
    const action: RuleActionDraft = message && others.length === 0 ? {kind: "none"} : parseActionDraft(rule);
    const editable = trigger.kind !== "unknown" && action.kind !== "unknown";

    return {
        id: rule.id,
        delaySeconds: rule.conditionsEvaluationDelay ?? rule.conditionEvaluationDelay,
        constraints: Array.isArray(rule.constraints) ? rule.constraints : [],
        tags: rule.tags ?? {},
        trigger,
        action,
        editable,
        message: editable ? message : undefined,
        moreTriggers: (rule.triggers ?? []).slice(1),
        moreActions: (rule.actions ?? []).slice(1),
        rawRule: editable ? undefined : whole,
        original: {rule, trigger, action}
    };
};

export const createRuleDraftsFromInteraction = (interaction: Interaction, messages: Message[] = []): AutomationRuleDraft[] => {
    return (interaction.rules ?? []).map((rule) => parseRuleDraft(rule, messages));
};
