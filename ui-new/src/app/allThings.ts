import {applyRealtimeMessage} from "@/app/realtime/applyRealtimeMessage";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";
import type {AllThingsResponse} from "@/models/AllThings";

/** The controller is also re-read completely every few minutes, whatever the socket says. */
export const FULL_SYNC_INTERVAL_MS = 5 * 60_000;

export const allThingsQueryKey = () => apiQueryClient.queryOptions("get", "/api/all").queryKey;

const asAllThings = (data: unknown) => data as AllThingsResponse;

/** The whole home as the gateway sees it; the single source of truth for the UI. */
export const useAllThings = () =>
    apiQueryClient.useSuspenseQuery("get", "/api/all", undefined, {
        refetchInterval: FULL_SYNC_INTERVAL_MS,
        select: asAllThings
    }).data;

/** A derived view; the component only re-renders when the selected value changes. */
export const useAllThingsSelect = <T>(select: (allThings: AllThingsResponse) => T) =>
    apiQueryClient.useSuspenseQuery("get", "/api/all", undefined, {
        refetchInterval: FULL_SYNC_INTERVAL_MS,
        select: (data) => select(asAllThings(data))
    }).data;

export const getAllThings = () => queryClient.getQueryData(allThingsQueryKey()) as AllThingsResponse | undefined;

/** Writes into the cache, e.g. for a realtime event; refetching stays the cache's business. */
export const patchAllThings = (update: (current: AllThingsResponse) => AllThingsResponse) => {
    queryClient.setQueryData(allThingsQueryKey(), (current) =>
        current === undefined ? current : (update(asAllThings(current)) as typeof current)
    );
};

export const invalidateAllThings = () => queryClient.invalidateQueries({queryKey: allThingsQueryKey()});

/** Writes a capability's confirmed state into the cache, as if the controller had reported it. */
export const patchCapabilityState = (capabilityId: string, properties: Record<string, unknown>) => {
    const result = applyRealtimeMessage(getAllThings(), {
        type: "StateChanged",
        namespace: "core.RWE",
        source: "/capability/" + capabilityId,
        timestamp: new Date().toISOString(),
        properties
    });
    if (result.patched && result.nextAllThings) {
        const next = result.nextAllThings;
        patchAllThings(() => next);
    }
};
