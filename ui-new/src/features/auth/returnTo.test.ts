import {beforeEach, describe, expect, it, vi} from "vitest";
import {oidcGate, rememberReturnTo, takeReturnTo} from "./returnTo";

describe("returnTo", () => {
    beforeEach(() => {
        const store = new Map<string, string>();
        vi.stubGlobal("sessionStorage", {
            getItem: (key: string) => store.get(key) ?? null,
            setItem: (key: string, value: string) => void store.set(key, value),
            removeItem: (key: string) => void store.delete(key),
        });
    });

    it("gibt die gemerkte Seite einmalig zurück", () => {
        rememberReturnTo("/messages?tab=2");
        expect(takeReturnTo()).toBe("/messages?tab=2");
        expect(takeReturnTo()).toBe("/");
    });

    it("merkt sich weder die Anmeldeseite noch fremde Adressen", () => {
        rememberReturnTo("/logincom");
        expect(takeReturnTo()).toBe("/");
        rememberReturnTo("//evil.example/x");
        expect(takeReturnTo()).toBe("/");
        rememberReturnTo("https://evil.example");
        expect(takeReturnTo()).toBe("/");
    });
});

describe("oidcGate", () => {
    it("wartet, solange die Sitzung geladen wird oder ein Rücksprung läuft", () => {
        expect(oidcGate({isLoading: true, isAuthenticated: false, busy: false})).toBe("wait");
        expect(oidcGate({isLoading: false, isAuthenticated: false, busy: true})).toBe("wait");
    });

    it("geht erst zur Anmeldung, wenn feststeht, dass keine Sitzung da ist", () => {
        expect(oidcGate({isLoading: false, isAuthenticated: false, busy: false})).toBe("login");
        expect(oidcGate({isLoading: false, isAuthenticated: true, busy: false})).toBe("ready");
    });
});
