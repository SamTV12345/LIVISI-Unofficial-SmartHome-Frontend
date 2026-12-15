import {apiQueryClient} from "@/lib/api/openapiClient";
import type {ConfigModel} from "@/models/ConfigModel";

/** What the gateway says about authentication; never changes while the UI runs. */
export const useServerConfig = (): ConfigModel =>
    apiQueryClient.useSuspenseQuery("get", "/api/server", undefined, {
        staleTime: Infinity,
        select: (serverConfig): ConfigModel => ({
            authMode: serverConfig.authMode,
            basicAuth: serverConfig.basicAuth,
            oidcConfigured: serverConfig.oidcConfigured,
            oidcConfig: serverConfig.oidcConfig
                ? {
                    authority: serverConfig.oidcConfig.authority,
                    clientId: serverConfig.oidcConfig.clientId,
                    redirectUri: serverConfig.oidcConfig.redirectUri,
                    scope: serverConfig.oidcConfig.scope
                }
                : undefined
        })
    }).data;
