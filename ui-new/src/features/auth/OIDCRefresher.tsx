import {FC, PropsWithChildren, useEffect} from "react";
import type {UserManager} from "oidc-client-ts";
import {useAuth} from "react-oidc-context";
import {renewSession} from "@/features/auth/renewSession";
import {clearAuthorizationHeader, ensureFreshToken, setAuthorizationHeader, setSilentRenew} from "@/lib/api/authHeaderStore";

const CHECK_EVERY_MS = 60_000;
/** A little more than the time between two checks, so that none comes too late. */
const RENEW_BEFORE_MS = 70_000;

export const OIDCRefresher: FC<PropsWithChildren<{manager: UserManager}>> = ({manager, children}) => {
    const auth = useAuth()

    // The timer and a request that finds its token stale renew the same way and share a renewal
    // under way: Keycloak may accept a refresh token only once.
    useEffect(() => {
        setSilentRenew(() => renewSession(manager));
        const interval = setInterval(() => void ensureFreshToken(RENEW_BEFORE_MS), CHECK_EVERY_MS);
        return () => {
            clearInterval(interval);
            setSilentRenew(undefined);
        };
    }, [manager]);

    // Beim Rendern setzen, nicht erst im Effect, auch das Erneuern: Die Kinder starten ihre Abfragen in eigenen
    // Effects, die vor dem Effect dieser Komponente laufen und sonst ohne Kopfzeile abgeschickt würden.
    setSilentRenew(() => renewSession(manager));
    if (auth.user?.access_token) {
        setAuthorizationHeader('Bearer ' + auth.user.access_token, auth.user.expires_at)
    }

    useEffect(() => {
        if (auth.user?.access_token) {
            return;
        }
        if (!auth.isLoading) {
            clearAuthorizationHeader();
        }
    }, [auth.user?.access_token, auth.isLoading])

    return <>
            {children}
        </>
}
