import {afterEach, beforeEach, describe, expect, it, vi} from "vitest";
import {
    clearAuthorizationHeader,
    ensureFreshToken,
    getAuthorizationHeader,
    setAuthorizationHeader,
    setSilentRenew
} from "@/lib/api/authHeaderStore";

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
    afterEach(() => {
        vi.unstubAllGlobals();
        setSilentRenew(undefined);
    });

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

describe("ensureFreshToken", () => {
    beforeEach(() => {
        vi.stubGlobal("window", {});
        vi.stubGlobal("localStorage", storage());
        vi.stubGlobal("sessionStorage", storage());
        clearAuthorizationHeader();
    });
    afterEach(() => {
        vi.unstubAllGlobals();
        setSilentRenew(undefined);
    });

    it("does nothing when the token is not due yet", async () => {
        const renew = vi.fn(() => Promise.resolve());
        setSilentRenew(renew);
        setAuthorizationHeader("Bearer abc", Date.now() / 1000 + 3600);

        await ensureFreshToken();

        expect(renew).not.toHaveBeenCalled();
    });

    it("does nothing without a token with an expiry (e.g. Basic auth)", async () => {
        const renew = vi.fn(() => Promise.resolve());
        setSilentRenew(renew);
        setAuthorizationHeader("Bearer abc");

        await ensureFreshToken();

        expect(renew).not.toHaveBeenCalled();
    });

    it("awaits a silent renew when the stored token is already due", async () => {
        const renew = vi.fn(() => Promise.resolve());
        setSilentRenew(renew);
        setAuthorizationHeader("Bearer stale", Date.now() / 1000 - 1);

        await ensureFreshToken();

        expect(renew).toHaveBeenCalledTimes(1);
    });

    it("shares one renewal across requests that arrive while it is in flight", async () => {
        let resolveRenew: () => void = () => {};
        const renew = vi.fn(() => new Promise<void>((resolve) => (resolveRenew = resolve)));
        setSilentRenew(renew);
        setAuthorizationHeader("Bearer stale", Date.now() / 1000 - 1);

        const first = ensureFreshToken();
        const second = ensureFreshToken();
        resolveRenew();
        await Promise.all([first, second]);

        expect(renew).toHaveBeenCalledTimes(1);
    });
});
