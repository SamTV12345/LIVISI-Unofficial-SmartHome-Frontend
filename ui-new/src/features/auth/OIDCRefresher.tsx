import {FC, PropsWithChildren, useEffect} from "react";
import {useAuth} from "react-oidc-context";
import useOnMount from "@/features/auth/useOnMount";
import {clearAuthorizationHeader, setAuthorizationHeader} from "@/lib/api/authHeaderStore";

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

    // Beim Rendern setzen, nicht erst im Effect: Die Kinder starten ihre Abfragen in eigenen
    // Effects, die vor dem Effect dieser Komponente laufen und sonst ohne Kopfzeile abgeschickt würden.
    if (auth.user?.access_token) {
        setAuthorizationHeader('Bearer ' + auth.user.access_token)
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
