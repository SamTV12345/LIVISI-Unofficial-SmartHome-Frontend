import {FC, PropsWithChildren, useCallback, useEffect, useRef} from "react";
import {useAuth} from "react-oidc-context";
import useOnMount from "@/features/auth/useOnMount";
import {rememberReturnTo} from "@/features/auth/returnTo";
import {clearAuthorizationHeader, setAuthorizationHeader, setSilentRenew} from "@/lib/api/authHeaderStore";

export const OIDCRefresher:FC<PropsWithChildren> = ({children})=>{
    const auth = useAuth()
    const refreshInterval = 1000*60

    // A silent renew cannot succeed once the refresh token itself is gone: Keycloak answers the
    // token endpoint with "Token is not active" (HTTP 400), and react-oidc-context keeps the now
    // useless user around. Without this the app went on sending the dead access token, got 401 after
    // 401, and only a hand-cleared sessionStorage recovered. So drop the dead session and start a
    // fresh sign-in; with a live Keycloak SSO session that bounces straight back without a prompt,
    // otherwise the login screen appears. The ref keeps a burst of failing requests from each
    // kicking off its own redirect.
    const recovering = useRef(false)
    const recoverFromDeadSession = useCallback(() => {
        if (recovering.current) {
            return
        }
        recovering.current = true
        rememberReturnTo(window.location.pathname + window.location.search)
        clearAuthorizationHeader()
        void auth.removeUser().finally(() => void auth.signinRedirect())
    }, [auth])

    useOnMount(()=>{
        const interval = setInterval(()=> {
            if (auth.user &&auth.user.expires_in&& auth.user.expires_in<70){
                auth.signinSilent()
                    .then(()=>{
                    })
                    .catch(() => recoverFromDeadSession())
            }
        }, refreshInterval)

        return ()=>clearInterval(interval)
    })

    // Lets a request that finds the token already stale (the timer above has not ticked yet,
    // or a renew is already under way) wait for a fresh one instead of being sent and rejected.
    // When the refresh token is dead the renew cannot help, so recover instead of letting every
    // request keep failing.
    useEffect(() => {
        setSilentRenew(() => auth.signinSilent().then(() => {}).catch(() => recoverFromDeadSession()));
        return () => setSilentRenew(undefined);
    }, [auth, recoverFromDeadSession]);

    // Beim Rendern setzen, nicht erst im Effect: Die Kinder starten ihre Abfragen in eigenen
    // Effects, die vor dem Effect dieser Komponente laufen und sonst ohne Kopfzeile abgeschickt würden.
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
