import {queryClient} from "@/app/queryClient";
import {apiQueryClient, useAction} from "@/lib/api/openapiClient";

export type LoggingConfig = {
    type: string,
    namespace: string,
    desc: string,
    target: string,
    properties: {
        expiresAfterMinutes: number
        module: string
    },
    resultCode: string
}

const loggingConfigRequest = (shcId: string | undefined) => ({
    body: {
        id: shcId,
        type: "GetLoggingConfig",
        target: "/device/" + shcId,
        namespace: "core.RWE"
    }
});

const LOGGING_CONFIG_QUERY = ["post", "/action"] as const;

/** The controller's logging setting; the controller only answers it through `POST /action`. */
export const useLoggingConfig = (shcId: string | undefined) =>
    apiQueryClient.useQuery("post", "/action", loggingConfigRequest(shcId), {
        enabled: shcId !== undefined,
        select: (config) => config as unknown as LoggingConfig
    });

/** An action on the controller's logging that makes the shown setting stale. */
export const useLoggingAction = () => useAction({
    onSuccess: () => queryClient.invalidateQueries({queryKey: LOGGING_CONFIG_QUERY})
});
