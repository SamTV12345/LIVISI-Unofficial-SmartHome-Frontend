import {useEffect} from "react";
import {useQueries, useQueryClient} from "@tanstack/react-query";
import {invalidateAllThings, useAllThingsSelect} from "@/app/allThings";
import {apiQueryClient} from "@/lib/api/openapiClient";

/** A capability with all its settings; the list in `/api/all` only has the common ones. */
export type FullCapability = {id: string, type: string, config: Record<string, unknown>};

const RETRY_MS = 2_000;

const queryOf = (id: string) => apiQueryClient.queryOptions("get", "/capability/{id}", {params: {path: {id}}});

/**
 * The capabilities of a device that was just included. The controller sets them up on its own time, so
 * this keeps asking until they are there; until then the answer is `undefined`.
 */
export const useCapabilities = (deviceId: string): FullCapability[] | undefined => {
    const paths = useAllThingsSelect((allThings) => allThings.devices?.[deviceId]?.capabilities);
    const missing = !paths?.length;

    useEffect(() => {
        if (!missing) {
            return;
        }
        const timer = setInterval(() => void invalidateAllThings(), RETRY_MS);
        return () => clearInterval(timer);
    }, [missing]);

    const answers = useQueries({
        queries: (paths ?? []).map((path) => ({...queryOf(path.replace("/capability/", "")), retryDelay: RETRY_MS}))
    });
    return missing || answers.some((answer) => answer.data === undefined)
        ? undefined
        : answers.map((answer) => answer.data as unknown as FullCapability);
};

/** Changes settings of a capability, leaving its others alone. */
export const useConfigureCapability = () => {
    const {mutateAsync} = apiQueryClient.useMutation("put", "/capability/{id}/config", {meta: {failed: false}});
    const client = useQueryClient();
    return async (id: string, changes: Record<string, unknown>) => {
        await mutateAsync({params: {path: {id}}, body: changes});
        await client.invalidateQueries({queryKey: queryOf(id).queryKey});
    };
};
