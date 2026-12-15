import {afterEach, beforeEach, describe, expect, it, vi} from "vitest";
import {clearAuthorizationHeader, getAuthorizationHeader, setAuthorizationHeader} from "@/lib/api/authHeaderStore";

const storage = () => {
    const items = new Map<string, string>();
    return {
        getItem: (key: string) => items.get(key) ?? null,
        setItem: (key: string, value: string) => void items.set(key, value),
        removeItem: (key: string) => void items.delete(key)
    };
};

describe("authorization header store", () => {
    beforeEach(() => {
        vi.stubGlobal("window", {});
        vi.stubGlobal("localStorage", storage());
        vi.stubGlobal("sessionStorage", storage());
        clearAuthorizationHeader();
    });
    afterEach(() => vi.unstubAllGlobals());

    it("has no header by default", () => {
        expect(getAuthorizationHeader()).toBeUndefined();
    });

    it("returns what was set, and forgets it when cleared", () => {
        setAuthorizationHeader("Bearer abc");
        expect(getAuthorizationHeader()).toBe("Bearer abc");
        clearAuthorizationHeader();
        expect(getAuthorizationHeader()).toBeUndefined();
    });

    it("builds a basic header from the stored login", () => {
        localStorage.setItem("auth", "c2FtOmdlaGVpbQ==");
        expect(getAuthorizationHeader()).toBe("Basic c2FtOmdlaGVpbQ==");
    });

    it("prefers the long-lived login over the session one", () => {
        localStorage.setItem("auth", "local");
        sessionStorage.setItem("auth", "session");
        expect(getAuthorizationHeader()).toBe("Basic local");
        localStorage.removeItem("auth");
        expect(getAuthorizationHeader()).toBe("Basic session");
    });

    it("prefers an explicit header over a stored login", () => {
        localStorage.setItem("auth", "local");
        setAuthorizationHeader("Bearer token");
        expect(getAuthorizationHeader()).toBe("Bearer token");
    });

    it("does not touch storage without a window", () => {
        vi.stubGlobal("window", undefined);
        expect(getAuthorizationHeader()).toBeUndefined();
    });
});
