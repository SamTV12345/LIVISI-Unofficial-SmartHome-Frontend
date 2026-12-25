import type {InteractionAction} from "@/models/Interaction";
import type {AutomationRuleDraft, RuleMessage} from "@/features/automation/ruleDraftTypes";
import {normalizeCapabilityId, withCapabilityPrefix} from "@/features/automation/ruleDraftSupport";
import {constant} from "@/features/automation/ruleFunctions";
import type {components} from "@/lib/api/schema";

type Message = components["schemas"]["MessageDoc"];
type Signal = components["schemas"]["SignalDoc"];

/** Long enough for the gateway to see it, short enough for the next message. The controller switches back by itself. */
const SIGNAL_SECONDS = 10;
/** A chattering sensor does not flood the phone. */
const PAUSE_SECONDS = 60;
const TAG = "gatewayMessage";

export const isMessageAction = (action: InteractionAction): boolean => action.tags?.[TAG] !== undefined;

/** Switches the state on that stands for the message; the gateway sees it and sends. */
export const messageAction = (capability: string): InteractionAction => ({
    type: "SwitchWithOffTimer", namespace: "VariableActuator.RWE", target: withCapabilityPrefix(capability),
    params: {targetState: constant(true), switchOffTimer: constant(SIGNAL_SECONDS)}, tags: {[TAG]: "true"}
});

/** Finds the first message among the actions of a rule. */
export const splitMessage = (actions: InteractionAction[], messages: Message[]): {message?: RuleMessage, others: InteractionAction[]} => {
    for (const action of actions) {
        const capability = action.target && normalizeCapabilityId(action.target);
        const stored = messages.find(({scenario, trigger}) => scenario && trigger.capability === capability);
        if (stored) {
            return {
                message: {id: stored.id, capability: stored.trigger.capability, text: stored.text, push: stored.push, sms: stored.sms, enabled: stored.enabled},
                others: actions.filter((other) => other !== action)
            };
        }
    }
    return {others: actions};
};

export const newRuleMessage = (channels: {push: boolean, sms: boolean} = {push: true, sms: false}): RuleMessage => ({text: "", enabled: true, ...channels});

/**
 * Gets a state for every message that has none yet, or that shares one with another scenario: a copy starts with the
 * messages of its original, and changing the text here must not change it there.
 */
export const withSignals = async (drafts: AutomationRuleDraft[], usedElsewhere: string, create: () => Promise<Signal>): Promise<AutomationRuleDraft[]> => {
    const ready: AutomationRuleDraft[] = [];
    for (const draft of drafts) {
        const {message} = draft;
        if (!message || (message.capability && !usedElsewhere.includes(message.capability))) {
            ready.push(draft);
            continue;
        }
        const {device, capability} = await create();
        ready.push({...draft, message: {...message, id: device, capability}});
    }
    return ready;
};

/** What the gateway keeps for the drafts. The name of the scenario is the headline. */
export const messagesOf = (drafts: AutomationRuleDraft[], scenario: string, name: string): Message[] => drafts.flatMap(({message}) =>
    message?.id && message.capability ? [{
        id: message.id, name: name.trim().slice(0, 64), text: message.text.trim(), enabled: message.enabled, push: message.push, sms: message.sms,
        pause_seconds: PAUSE_SECONDS, scenario, trigger: {capability: message.capability, property: "value", operator: "Equal", value: true}
    }] : []);
