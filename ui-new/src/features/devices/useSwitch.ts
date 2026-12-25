import {useOptimistic, useTransition} from "react";
import {useTranslation} from "react-i18next";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {patchCapabilityState} from "@/app/allThings";
import {CAPABILITY_PREFIX} from "@/lib/FieldConstants";
import type {SwitchCommand} from "@/features/devices/deviceModel";

/**
 * Switches what a `SwitchCommand` describes. The new state shows at once; when the
 * controller refuses, React goes back to the state in the cache by itself.
 */
export const useSwitch = (command: SwitchCommand | undefined) => {
    const {t} = useTranslation();
    const action = useAction({failed: t("ui_new.switching.failed")});
    const [on, showOn] = useOptimistic(command?.on ?? false);
    const [pending, startTransition] = useTransition();

    const turn = (next: boolean) => {
        if (!command) return;
        const {capabilityId, namespace, property} = command;
        const value = command.valueFor(next);
        startTransition(async () => {
            showOn(next);
            try {
                await action.mutateAsync(actionRequest({
                    id: capabilityId,
                    target: CAPABILITY_PREFIX + capabilityId,
                    type: "SetState",
                    namespace,
                    params: {[property]: {type: "Constant", value}}
                }));
                patchCapabilityState(capabilityId, {[property]: value});
            } catch {
                // A toast tells it; thrown on, it would end in the error page.
            }
        });
    };

    return {canSwitch: command !== undefined, on, turn, pending};
};
