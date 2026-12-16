import {FC, PropsWithChildren} from 'react'
import {AuthProvider} from "react-oidc-context";
import {OIDCRefresher} from "@/features/auth/OIDCRefresher";
import {useServerConfig} from "@/lib/api/serverConfig";
import {useNavigate} from "react-router-dom";
import {takeReturnTo} from "@/features/auth/returnTo";

export const AuthWrapper:FC<PropsWithChildren> = ({children})=>{
    const activeConfig = useServerConfig()
    const navigate = useNavigate()

    if(activeConfig.authMode === "oidc" && activeConfig.oidcConfig){
        return <AuthProvider client_id={activeConfig.oidcConfig.clientId}
                             authority={activeConfig.oidcConfig.authority} scope={activeConfig.oidcConfig.scope}
                             redirect_uri={activeConfig.oidcConfig.redirectUri}
                             onSigninCallback={()=>navigate(takeReturnTo(), {replace: true})}>
            <OIDCRefresher>
                {children}
            </OIDCRefresher>
        </AuthProvider>
    }

    return children
}
