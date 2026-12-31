import {queryClient} from "@/app/queryClient";
import {apiQueryClient} from "@/lib/api/openapiClient";

/** The gateway looks at its rules every minute. */
const POLL_MS = 30_000;
/** After a change it looks right away, and only has to ask the weather for example. */
const SOON_MS = 3_000;

export const useGatewayRules = () => apiQueryClient.useSuspenseQuery("get", "/rules", undefined, {
    staleTime: 0,
    refetchInterval: ({state}) => state.data?.rules.some(({rule, holds}) => rule.enabled && rule.trigger.kind !== "webhook" && holds === null) ? SOON_MS : POLL_MS
}).data;

export const refreshRules = () => queryClient.invalidateQueries({queryKey: apiQueryClient.queryOptions("get", "/rules").queryKey});
