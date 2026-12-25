import {useEffect, useEffectEvent, useState} from "react";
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
    debounceMs?: number,
    /** What the toast says when the controller refuses. */
    failedText: string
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
    debounceMs = 700,
    failedText
}: CapabilitySettingOptions) => {
    const [draft, setDraft] = useState<number | undefined>(undefined);
    const action = useAction({failed: failedText});

    // Sees the newest props without being a reason to start the timer again.
    const send = useEffectEvent((id: string, value: number) => {
        const sent = transform(value);
        // Whoever went on dragging while the command was under way keeps the newer value.
        const settle = () => setDraft((current) => current === value ? undefined : current);
        action.mutate(actionRequest({
            id,
            target: CAPABILITY_PREFIX + id,
            type: "SetState",
            namespace,
            params: {[property]: {type: "Constant", value: sent}}
        }), {
            onSuccess: () => {
                patchCapabilityState(id, {[property]: sent});
                settle();
            },
            onError: settle
        });
    });

    useEffect(() => {
        if (!capabilityId || draft === undefined || draft === serverValue) return;
        const timeout = setTimeout(() => send(capabilityId, draft), debounceMs);
        return () => clearTimeout(timeout);
    }, [capabilityId, draft, serverValue, debounceMs]);

    return {
        value: draft ?? serverValue ?? 0,
        setValue: (next: number) => setDraft(next),
        pending: action.isPending
    };
};
