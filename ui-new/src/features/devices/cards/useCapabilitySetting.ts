import {useEffect, useState} from "react";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {patchCapabilityState} from "@/app/allThings";
import {CAPABILITY_PREFIX} from "@/lib/FieldConstants";

type CapabilitySettingOptions = {
    capabilityId: string | undefined,
    namespace: string,
    /** State property of the capability, e.g. `dimLevel`. */
    property: string,
    /** The value the controller reported; what is shown while the user is not editing. */
    serverValue: number | undefined,
    transform?: (value: number) => number,
    debounceMs?: number
};

/**
 * A number the user can drag and that is sent to the controller once they stop.
 * Only the user's own edit is local state; as soon as it is confirmed (or fails)
 * the shown value is the one in the query cache again.
 */
export const useCapabilitySetting = ({
    capabilityId,
    namespace,
    property,
    serverValue,
    transform = (value) => value,
    debounceMs = 700
}: CapabilitySettingOptions) => {
    const [draft, setDraft] = useState<number | undefined>(undefined);
    const [failed, setFailed] = useState(false);
    const action = useAction();

    const value = draft ?? serverValue ?? 0;

    useEffect(() => {
        if (!capabilityId || draft === undefined || draft === serverValue) {
            return;
        }
        const timeout = setTimeout(() => {
            const sent = transform(draft);
            setFailed(false);
            action.mutate(actionRequest({
                id: capabilityId,
                target: CAPABILITY_PREFIX + capabilityId,
                type: "SetState",
                namespace,
                params: {[property]: {type: "Constant", value: sent}}
            }), {
                onSuccess: () => {
                    patchCapabilityState(capabilityId, {[property]: sent});
                    setDraft(undefined);
                },
                onError: () => {
                    setFailed(true);
                    setDraft(undefined);
                }
            });
        }, debounceMs);
        return () => clearTimeout(timeout);
        // `action` and `transform` are new on every render; the edit and the controller's value drive this.
    }, [capabilityId, namespace, property, draft, serverValue, debounceMs]);

    return {
        value,
        setValue: (next: number) => {
            setFailed(false);
            setDraft(next);
        },
        pending: action.isPending,
        failed
    };
};
