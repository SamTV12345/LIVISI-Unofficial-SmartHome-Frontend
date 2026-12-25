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
import {compare, constant, eventValue, timerUnits} from "@/features/automation/ruleFunctions";
import type {StateTest} from "@/features/automation/ruleStates";
import {messageAction} from "@/features/automation/ruleMessages";
import {newActionId} from "@/lib/api/controllerAction";

const buildStateConditions = (property: string, test: StateTest): unknown[] => {
    if (test.operator === "Changed") return [];
    if (test.operator === "Between") {
        return [compare("Greater", eventValue(property), constant(test.min)), compare("Less", eventValue(property), constant(test.max))];
    }
    return [compare(test.operator, eventValue(property), constant(test.value))];
};

const buildTrigger = (draft: RuleTriggerDraft): unknown[] => {
    if (draft.kind === "button") {
        return [{
            type: "Event",
            eventType: "ButtonPressed",
            namespace: draft.namespace || "core.RWE",
            source: withCapabilityPrefix(draft.source),
            conditions: [compare("Equal", eventValue("index"), constant(Math.max(0, draft.buttonIndex - 1)))]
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

    if (draft.kind === "state") {
        return [{
            type: "Event",
            eventType: draft.eventType,
            source: withCapabilityPrefix(draft.source),
            conditions: draft.property === undefined ? [] : buildStateConditions(draft.property, draft.test)
        }];
    }

    return draft.rawTriggers;
};

const chooseActionNamespace = (targetId: string, explicitNamespace: string, catalog: CapabilityCatalog): string => {
    if (explicitNamespace.trim().length > 0) return explicitNamespace;
    return catalog.byId.get(targetId)?.namespace ?? "core.RWE";
};

const buildAction = (draft: RuleActionDraft, catalog: CapabilityCatalog): InteractionAction[] => {
    if (draft.kind === "switchTimer") {
        const namespace = chooseActionNamespace(draft.target, draft.namespace, catalog);
        return [{
            type: "SwitchOnWithOffTimer",
            namespace,
            target: withCapabilityPrefix(draft.target),
            params: {
                switchOffDelayTime: constant(Math.max(0, Math.round(draft.delaySeconds)) * timerUnits(namespace))
            }
        }];
    }

    // The user's own states know no "onState"; they have an action of their own.
    if (draft.kind === "onState" && catalog.byId.get(draft.target)?.type === "BooleanStateActuator") {
        return [{
            type: "SwitchWithOffTimer",
            namespace: chooseActionNamespace(draft.target, draft.namespace, catalog),
            target: withCapabilityPrefix(draft.target),
            params: {...draft.params, targetState: constant(draft.value)}
        }];
    }

    if (draft.kind === "onState") {
        return [{
            type: "SetState",
            namespace: chooseActionNamespace(draft.target, draft.namespace, catalog),
            target: withCapabilityPrefix(draft.target),
            params: {
                onState: constant(draft.value)
            }
        }];
    }

    if (draft.kind === "setpoint") {
        const type = catalog.byId.get(draft.target)?.type;
        const property = type === "ThermostatActuator" ? "pointTemperature" : "setpointTemperature";
        return [{
            type: "SetState",
            // The climate of a room belongs to the controller itself, whatever product the device names.
            namespace: type === "RoomSetpoint" ? "core.RWE" : chooseActionNamespace(draft.target, draft.namespace, catalog),
            target: withCapabilityPrefix(draft.target),
            params: {
                [property]: constant(Math.max(6, Math.min(30, Math.round(draft.temperature * 2) / 2)))
            }
        }];
    }

    if (draft.kind === "level") {
        return [{
            type: "SetState",
            namespace: chooseActionNamespace(draft.target, draft.namespace, catalog),
            target: withCapabilityPrefix(draft.target),
            params: {
                [draft.property]: constant(clampLevel(draft.property, draft.value))
            }
        }];
    }

    if (draft.kind === "shutter") {
        return [{
            type: "SetStateWithBehavior",
            namespace: chooseActionNamespace(draft.target, draft.namespace, catalog),
            target: withCapabilityPrefix(draft.target),
            params: {...draft.params, shutterLevel: constant(Math.min(100, Math.max(0, Math.round(draft.value))))}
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

    if (draft.kind === "none") return [];

    return draft.rawActions;
};

export const buildTriggers = (drafts: RuleTriggerDraft[]): unknown[] => drafts.flatMap(buildTrigger);
export const buildActions = (drafts: RuleActionDraft[], catalog: CapabilityCatalog): InteractionAction[] => drafts.flatMap((draft) => buildAction(draft, catalog));

const delayOf = (seconds: number | undefined, referenceName: boolean): Pick<InteractionRule, "conditionsEvaluationDelay" | "conditionEvaluationDelay"> => {
    if (seconds === undefined) return {};
    const delay = Math.max(0, Math.round(seconds));
    return referenceName ? {conditionEvaluationDelay: delay} : {conditionsEvaluationDelay: delay};
};

export const buildInteractionRulesFromDrafts = (drafts: AutomationRuleDraft[], catalog: CapabilityCatalog): InteractionRule[] => {
    return drafts
        .map((draft) => {
            if (!draft.editable && draft.rawRule) {
                return draft.rawRule;
            }

            // Only what was changed is written anew. A rule can hold more than one trigger or action; the editor shows the first.
            const {original, moreTriggers = [], moreActions = []} = draft;
            const {conditionsEvaluationDelay, conditionEvaluationDelay, ...stored} = original?.rule ?? {};
            const message = draft.message?.capability ? [messageAction(draft.message.capability)] : [];
            const sameTrigger = original !== undefined && original.trigger === draft.trigger;
            const sameAction = original !== undefined && original.action === draft.action;
            return {
                ...stored,
                id: draft.id ?? newActionId(),
                ...delayOf(draft.delaySeconds, conditionEvaluationDelay !== undefined && conditionsEvaluationDelay === undefined),
                constraints: draft.constraints ?? [],
                tags: draft.tags ?? {},
                triggers: sameTrigger ? [...(stored.triggers ?? []).slice(0, 1), ...moreTriggers] : [...buildTrigger(draft.trigger), ...moreTriggers],
                actions: sameAction ? [...(stored.actions ?? []).slice(0, 1), ...moreActions, ...message] : [...buildAction(draft.action, catalog), ...moreActions, ...message]
            } satisfies InteractionRule;
        })
        .filter((rule) => {
            const triggers = Array.isArray(rule.triggers) ? rule.triggers : [];
            const actions = Array.isArray(rule.actions) ? rule.actions : [];
            return triggers.length > 0 && actions.length > 0;
        });
};
