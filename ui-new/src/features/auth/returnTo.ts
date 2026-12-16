const KEY = "returnTo";
const LOGIN_PATH = "/logincom";

/** Nur Pfade innerhalb der App; verhindert, dass ein Link auf eine fremde Adresse umleitet. */
const isSafePath = (path: string | null): path is string =>
    Boolean(path) && path!.startsWith("/") && !path!.startsWith("//") && !path!.startsWith(LOGIN_PATH);

export const rememberReturnTo = (path: string) => {
    if (isSafePath(path)) {
        try {
            sessionStorage.setItem(KEY, path);
        } catch {
            // Ohne Speicher bleibt es beim Start auf der Startseite.
        }
    }
};

/** Liefert die vor der Anmeldung besuchte Seite einmalig und vergisst sie danach. */
export const takeReturnTo = (): string => {
    try {
        const path = sessionStorage.getItem(KEY);
        sessionStorage.removeItem(KEY);
        return isSafePath(path) ? path : "/";
    } catch {
        return "/";
    }
};

export type OidcGate = "wait" | "login" | "ready";

/**
 * Entscheidet, was bei OIDC angezeigt wird. Solange die Sitzung aus dem Speicher gelesen wird
 * oder ein Rücksprung von Keycloak verarbeitet wird, darf nicht zur Anmeldung gewechselt werden:
 * sonst gehen Seite und Rücksprung-Parameter verloren.
 */
export const oidcGate = (state: {isLoading: boolean; isAuthenticated: boolean; busy: boolean}): OidcGate => {
    if (state.isLoading || state.busy) return "wait";
    return state.isAuthenticated ? "ready" : "login";
};
