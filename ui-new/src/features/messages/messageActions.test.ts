import {describe, expect, it} from "vitest";
import {unreadIds, withoutMessages, withReadMessages} from "@/features/messages/messageActions";

const messages = [{id: "a", read: true}, {id: "b", read: false}, {id: "c"}];

describe("messageActions", () => {
    it("lists only unread messages", () => expect(unreadIds(messages)).toEqual(["b", "c"]));
    it("drops deleted messages and keeps the rest", () => expect(withoutMessages(messages, ["b"]).map((m) => m.id)).toEqual(["a", "c"]));
    it("marks only the given messages as read", () => {
        const result = withReadMessages(messages, ["b"]);
        expect(result.find((m) => m.id === "b")?.read).toBe(true);
        expect(result.find((m) => m.id === "c")?.read).toBeUndefined();
    });
});
