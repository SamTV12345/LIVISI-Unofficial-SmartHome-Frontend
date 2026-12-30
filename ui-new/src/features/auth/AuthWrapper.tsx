import {FC, PropsWithChildren, useState} from 'react'
import {UserManager} from "oidc-client-ts";
import {AuthProvider} from "react-oidc-context";
import {OIDCRefresher} from "@/features/auth/OIDCRefresher";
import {useServerConfig} from "@/lib/api/serverConfig";
import {useNavigate} from "react-router-dom";
import {takeReturnTo} from "@/features/auth/returnTo";
import type {ConfigModel} from "@/models/ConfigModel";

const OIDCProvider: FC<PropsWithChildren<{config: NonNullable<ConfigModel["oidcConfig"]>}>> = ({config, children}) => {
    const navigate = useNavigate()
    const [manager] = useState(() => new UserManager({
        client_id: config.clientId,
        authority: config.authority,
        scope: config.scope,
        redirect_uri: config.redirectUri,
        // The OIDCRefresher does that; two renewals at once could use the same refresh token twice.
        automaticSilentRenew: false
    }))
    return <AuthProvider userManager={manager} onSigninCallback={()=>navigate(takeReturnTo(), {replace: true})}>
        <OIDCRefresher manager={manager}>
            {children}
        </OIDCRefresher>
    </AuthProvider>
}

export const AuthWrapper:FC<PropsWithChildren> = ({children})=>{
    const activeConfig = useServerConfig()

    if(activeConfig.authMode === "oidc" && activeConfig.oidcConfig){
        return <OIDCProvider config={activeConfig.oidcConfig}>{children}</OIDCProvider>
    }

    return children
}
