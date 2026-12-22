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

    // Sees the newest props without being a reason to start the timer again.
    const send = useEffectEvent((id: string, value: number) => {
        const sent = transform(value);
        // Whoever went on dragging while the command was under way keeps the newer value.
        const settle = () => setDraft((current) => current === value ? undefined : current);
        setFailed(false);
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
            onError: () => {
                setFailed(true);
                settle();
            }
        });
    });

    useEffect(() => {
        if (!capabilityId || draft === undefined || draft === serverValue) return;
        const timeout = setTimeout(() => send(capabilityId, draft), debounceMs);
        return () => clearTimeout(timeout);
    }, [capabilityId, draft, serverValue, debounceMs]);

    return {
        value: draft ?? serverValue ?? 0,
        setValue: (next: number) => {
            setFailed(false);
            setDraft(next);
        },
        pending: action.isPending,
        failed
    };
};
