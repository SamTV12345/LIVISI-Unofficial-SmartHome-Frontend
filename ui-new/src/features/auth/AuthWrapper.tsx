import {FC, PropsWithChildren, useEffect} from 'react'
import {useContentModel} from "@/app/store";
import {AuthProvider} from "react-oidc-context";
import {OIDCRefresher} from "@/features/auth/OIDCRefresher";
import {ConfigModel} from "@/models/ConfigModel";
import {apiQueryClient} from "@/lib/api/openapiClient";

export const AuthWrapper:FC<PropsWithChildren> = ({children})=>{
    const configModel = useContentModel(state=>state.loginConfig)
    const setLoginData = useContentModel(state=>state.setLoginConfig)
    const {data: serverConfig} = apiQueryClient.useSuspenseQuery("get", "/api/server");
    const normalizedConfig: ConfigModel | undefined = serverConfig ? {
        authMode: serverConfig.authMode,
        basicAuth: serverConfig.basicAuth,
        oidcConfigured: serverConfig.oidcConfigured,
        oidcConfig: serverConfig.oidcConfig ? {
            authority: serverConfig.oidcConfig.authority,
            clientId: serverConfig.oidcConfig.clientId,
            redirectUri: serverConfig.oidcConfig.redirectUri,
            scope: serverConfig.oidcConfig.scope
        } : undefined
    } : undefined;

    useEffect(()=>{
        if (!configModel && normalizedConfig) {
            setLoginData(normalizedConfig)
        }
    },[configModel, normalizedConfig, setLoginData])

    const activeConfig = (configModel ?? normalizedConfig);
    if (!activeConfig) return children;

    if(activeConfig.authMode === "oidc" && activeConfig.oidcConfig){
        return <AuthProvider client_id={activeConfig.oidcConfig!.clientId}
                             authority={activeConfig.oidcConfig!.authority} scope={activeConfig.oidcConfig!.scope}
                             redirect_uri={activeConfig.oidcConfig!.redirectUri}>
            <OIDCRefresher>
                {children}
            </OIDCRefresher>
        </AuthProvider>
    }

    return children
}
