import {patchAllThings} from "@/app/allThings";
import {queryClient} from "@/app/queryClient";
import {apiQueryClient} from "@/lib/api/openapiClient";

type Identified = {id: string, read?: boolean};

/** Messages that still need to be marked as read. */
export const unreadIds = (messages: Identified[]): string[] =>
    messages.filter((message) => !message.read).map((message) => message.id);

/** Removes deleted messages from the list and the cached home. */
export const withoutMessages = <T extends Identified>(messages: T[], removed: string[]): T[] =>
    messages.filter((message) => !removed.includes(message.id));

/** Marks the given messages as read. */
export const withReadMessages = <T extends Identified>(messages: T[], ids: string[]): T[] =>
    messages.map((message) => ids.includes(message.id) ? {...message, read: true} : message);

const messageListKey = () => apiQueryClient.queryOptions("get", "/message").queryKey;

export const forgetMessages = (removed: string[]) => {
    queryClient.setQueryData(messageListKey(), (current: unknown) =>
        Array.isArray(current) ? withoutMessages(current as Identified[], removed) : current);
    patchAllThings((current) => ({...current, messages: withoutMessages(current.messages, removed)}));
};

export const rememberRead = (ids: string[]) => {
    queryClient.setQueryData(messageListKey(), (current: unknown) =>
        Array.isArray(current) ? withReadMessages(current as Identified[], ids) : current);
    patchAllThings((current) => ({...current, messages: withReadMessages(current.messages, ids)}));
};
