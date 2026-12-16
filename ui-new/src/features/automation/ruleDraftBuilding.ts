import type {InteractionAction, InteractionRule} from "@/models/Interaction";
import {
    clampLevel,
    clampSunOffset,
    SUN_NAMESPACE,
    sunOffsetProperty,
    type AutomationRuleDraft,
    type CapabilityCatalog,
    type RuleActionDraft,
    type RuleTriggerDraft
} from "@/features/automation/ruleDraftTypes";
import {normalizeTime, withCapabilityPrefix} from "@/features/automation/ruleDraftSupport";

const buildButtonCondition = (buttonIndex: number) => ({
    type: "Equal",
    params: {
        leftOp: {
            desc: "/desc/function/GetEventProperty",
            type: "GetEventProperty",
            params: {
                eventPropertyName: {
                    desc: "/desc/function/Constant",
                    type: "Constant",
                    value: "index"
                }
            }
        },
        rightOp: {
            desc: "/desc/function/Constant",
            type: "Constant",
            value: Math.max(0, buttonIndex - 1)
        }
    }
});

const buildTrigger = (draft: RuleTriggerDraft): unknown[] => {
    if (draft.kind === "button") {
        return [{
            type: "Event",
            eventType: "ButtonPressed",
            namespace: draft.namespace || "core.RWE",
            source: withCapabilityPrefix(draft.source),
            conditions: [buildButtonCondition(draft.buttonIndex)]
        }];
    }

    if (draft.kind === "weekly") {
        return [{
            type: "Custom",
            subtype: "WeeklyTrigger",
            source: withCapabilityPrefix(draft.source),
            namespace: draft.namespace || "core.RWE",
            properties: {
                startTime: normalizeTime(draft.startTime),
                dayOfWeek: draft.dayOfWeek,
                recurrenceInterval: draft.recurrenceInterval
            }
        }];
    }

    if (draft.kind === "sun") {
        return [{
            type: "Custom",
            subtype: draft.event,
            source: withCapabilityPrefix(draft.source),
            namespace: draft.namespace || SUN_NAMESPACE,
            properties: {[sunOffsetProperty(draft.event)]: clampSunOffset(draft.offsetMinutes)}
        }];
    }

    return draft.rawTriggers;
};

const constantValue = (value: unknown) => ({
    desc: "/desc/function/Constant",
    type: "Constant",
    value
});

const chooseActionNamespace = (targetId: string, explicitNamespace: string, catalog: CapabilityCatalog): string => {
    if (explicitNamespace.trim().length > 0) return explicitNamespace;
    return catalog.byId.get(targetId)?.namespace ?? "core.RWE";
};

const buildAction = (draft: RuleActionDraft, catalog: CapabilityCatalog): InteractionAction[] => {
    if (draft.kind === "switchTimer") {
        return [{
            type: "SwitchOnWithOffTimer",
            namespace: chooseActionNamespace(draft.target, draft.namespace, catalog),
            target: withCapabilityPrefix(draft.target),
            params: {
                switchOffDelayTime: constantValue(Math.max(0, Math.round(draft.delaySeconds)))
            }
        }];
    }

    if (draft.kind === "onState") {
        return [{
            type: "SetState",
            namespace: chooseActionNamespace(draft.target, draft.namespace, catalog),
            target: withCapabilityPrefix(draft.target),
            params: {
                onState: constantValue(draft.value)
            }
        }];
    }

    if (draft.kind === "setpoint") {
        return [{
            type: "SetState",
            namespace: chooseActionNamespace(draft.target, draft.namespace, catalog),
            target: withCapabilityPrefix(draft.target),
            params: {
                setpointTemperature: constantValue(Math.max(6, Math.min(30, Math.round(draft.temperature * 2) / 2)))
            }
        }];
    }

    if (draft.kind === "level") {
        return [{
            type: "SetState",
            namespace: chooseActionNamespace(draft.target, draft.namespace, catalog),
            target: withCapabilityPrefix(draft.target),
            params: {
                [draft.property]: constantValue(clampLevel(draft.property, draft.value))
            }
        }];
    }

    if (draft.kind === "notify") {
        return [{
            type: "SendNotification",
            namespace: chooseActionNamespace(draft.target, draft.namespace, catalog),
            target: withCapabilityPrefix(draft.target),
            params: draft.params
        }];
    }

    return draft.rawActions;
};

export const buildInteractionRulesFromDrafts = (drafts: AutomationRuleDraft[], catalog: CapabilityCatalog): InteractionRule[] => {
    return drafts
        .map((draft) => {
            if (!draft.editable && draft.rawRule) {
                return draft.rawRule;
            }

            return {
                id: draft.id,
                conditionEvaluationDelay: draft.conditionEvaluationDelay,
                constraints: draft.constraints ?? [],
                tags: draft.tags ?? {},
                triggers: buildTrigger(draft.trigger),
                actions: buildAction(draft.action, catalog)
            } satisfies InteractionRule;
        })
        .filter((rule) => {
            const triggers = Array.isArray(rule.triggers) ? rule.triggers : [];
            const actions = Array.isArray(rule.actions) ? rule.actions : [];
            return triggers.length > 0 && actions.length > 0;
        });
};
