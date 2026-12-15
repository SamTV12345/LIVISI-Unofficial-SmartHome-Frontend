import {FC, PropsWithChildren} from 'react'
import {AuthProvider} from "react-oidc-context";
import {OIDCRefresher} from "@/features/auth/OIDCRefresher";
import {useServerConfig} from "@/lib/api/serverConfig";

export const AuthWrapper:FC<PropsWithChildren> = ({children})=>{
    const activeConfig = useServerConfig()

    if(activeConfig.authMode === "oidc" && activeConfig.oidcConfig){
        return <AuthProvider client_id={activeConfig.oidcConfig.clientId}
                             authority={activeConfig.oidcConfig.authority} scope={activeConfig.oidcConfig.scope}
                             redirect_uri={activeConfig.oidcConfig.redirectUri}>
            <OIDCRefresher>
                {children}
            </OIDCRefresher>
        </AuthProvider>
    }

    return children
}
