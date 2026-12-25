import type {AutomationRuleDraft} from "@/features/automation/ruleDraftTypes";
import {messagesOf, withSignals} from "@/features/automation/ruleMessages";
import {refreshNotifications} from "@/features/notifications/useNotifications";
import {openapiFetchClient} from "@/lib/api/openapiClient";
import type {Interaction} from "@/models/Interaction";

const createSignal = async () => {
    const {data} = await openapiFetchClient.POST("/notifications/signals");
    if (!data) throw new Error("no signal");
    return data;
};

/** Gives every message of the drafts the state it is sent with. `scenario` is the one that is being saved. */
export const prepareMessages = (drafts: AutomationRuleDraft[], scenario: string, interactions: Interaction[] = []) =>
    withSignals(drafts, JSON.stringify(interactions.filter(({id}) => id !== scenario).map(({rules}) => rules)), createSignal);

export const storeMessages = async (drafts: AutomationRuleDraft[], scenario: string, name: string) => {
    const messages = messagesOf(drafts, scenario, name);
    await Promise.all(messages.map((message) =>
        openapiFetchClient.PUT("/notifications/messages/{id}", {params: {path: {id: message.id}}, body: message})));
    if (messages.length > 0) await refreshNotifications();
};
