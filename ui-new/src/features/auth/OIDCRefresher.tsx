import {FC, PropsWithChildren, useEffect} from "react";
import {useAuth} from "react-oidc-context";
import useOnMount from "@/features/auth/useOnMount";
import {clearAuthorizationHeader, setAuthorizationHeader, setSilentRenew} from "@/lib/api/authHeaderStore";

export const OIDCRefresher:FC<PropsWithChildren> = ({children})=>{
    const auth = useAuth()
    const refreshInterval = 1000*60

    useOnMount(()=>{
        const interval = setInterval(()=> {
            if (auth.user &&auth.user.expires_in&& auth.user.expires_in<70){
                auth.signinSilent()
                    .then(()=>{
                    })
            }
        }, refreshInterval)

        return ()=>clearInterval(interval)
    })

    // Lets a request that finds the token already stale (the timer above has not ticked yet,
    // or a renew is already under way) wait for a fresh one instead of being sent and rejected.
    useEffect(() => {
        setSilentRenew(() => auth.signinSilent().then(() => {}));
        return () => setSilentRenew(undefined);
    }, [auth]);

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
