let authorizationHeader: string | undefined;
/** When the current OIDC access token expires, in epoch milliseconds. `undefined` outside OIDC auth. */
let expiresAtMs: number | undefined;
/** Set once by the OIDC refresher; awaited by a request that finds its token already stale. */
let silentRenew: (() => Promise<void>) | undefined;
/** A renew already under way, shared so concurrent requests do not each start their own. */
let renewInFlight: Promise<void> | undefined;

/** How much earlier than the real expiry a token counts as due for renewal. */
const EXPIRY_MARGIN_MS = 10_000;

const readStoredBasicAuth = (): string | null => {
    if (typeof window === "undefined") {
        return null;
    }

    return localStorage.getItem("auth") ?? sessionStorage.getItem("auth");
};

export const getAuthorizationHeader = (): string | undefined => {
    if (authorizationHeader) {
        return authorizationHeader;
    }

    const basicAuth = readStoredBasicAuth();
    if (basicAuth) {
        return "Basic " + basicAuth;
    }

    return undefined;
};

/** `expiresAt` is the OIDC user's `expires_at`, in epoch seconds; omit it outside OIDC auth. */
export const setAuthorizationHeader = (value: string | undefined, expiresAt?: number) => {
    authorizationHeader = value;
    expiresAtMs = expiresAt !== undefined ? expiresAt * 1000 : undefined;
};

export const clearAuthorizationHeader = () => {
    authorizationHeader = undefined;
    expiresAtMs = undefined;
};

/** Registered once by the OIDC refresher: how to silently renew the current token. */
export const setSilentRenew = (renew: (() => Promise<void>) | undefined) => {
    silentRenew = renew;
};

/**
 * Renews the token first when it is already due, so a request is never sent with one the
 * gateway will reject as expired. A renewal already in flight is shared, not repeated, so a
 * burst of requests around the same expiry triggers only one silent renew.
 */
export const ensureFreshToken = async (marginMs = EXPIRY_MARGIN_MS): Promise<void> => {
    if (!silentRenew || expiresAtMs === undefined || Date.now() < expiresAtMs - marginMs) {
        return;
    }
    if (!renewInFlight) {
        renewInFlight = silentRenew().finally(() => {
            renewInFlight = undefined;
        });
    }
    await renewInFlight;
};
