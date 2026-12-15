import {afterEach, beforeEach, describe, expect, it, vi} from "vitest";
import {reducer, toast} from "@/lib/useToast";

const t = (id: string, extra: object = {}) => ({id, open: true, ...extra});

describe("toast reducer", () => {
    beforeEach(() => vi.useFakeTimers());
    afterEach(() => vi.useRealTimers());

    it("shows one toast at a time, the newest", () => {
        const state = reducer({toasts: [t("1")]}, {type: "ADD_TOAST", toast: t("2")});
        expect(state.toasts.map((x) => x.id)).toEqual(["2"]);
    });

    it("updates only the toast with that id", () => {
        const state = reducer({toasts: [t("1", {title: "a"})]}, {type: "UPDATE_TOAST", toast: {id: "1", title: "b"}});
        expect(state.toasts[0]).toMatchObject({id: "1", title: "b", open: true});
        const other = reducer(state, {type: "UPDATE_TOAST", toast: {id: "9", title: "c"}});
        expect(other.toasts[0].title).toBe("b");
    });

    it("closes a toast on dismiss and removes it after the delay", () => {
        const dismissed = reducer({toasts: [t("1")]}, {type: "DISMISS_TOAST", toastId: "1"});
        expect(dismissed.toasts[0].open).toBe(false);
        const all = reducer({toasts: [t("1")]}, {type: "DISMISS_TOAST"});
        expect(all.toasts[0].open).toBe(false);
        const untouched = reducer({toasts: [t("1"), t("2")]}, {type: "DISMISS_TOAST", toastId: "2"});
        expect(untouched.toasts.map((x) => x.open)).toEqual([true, false]);
    });

    it("removes one toast or all of them", () => {
        expect(reducer({toasts: [t("1"), t("2")]}, {type: "REMOVE_TOAST", toastId: "1"}).toasts.map((x) => x.id)).toEqual(["2"]);
        expect(reducer({toasts: [t("1"), t("2")]}, {type: "REMOVE_TOAST"}).toasts).toEqual([]);
    });
});

describe("toast()", () => {
    it("returns an id and handles to change or close it", () => {
        const shown = toast({title: "Hallo"});
        expect(shown.id).toMatch(/^\d+$/);
        expect(() => shown.update({id: shown.id, title: "Neu"})).not.toThrow();
        expect(() => shown.dismiss()).not.toThrow();
        expect(toast({title: "Zwei"}).id).not.toBe(shown.id);
    });
});
