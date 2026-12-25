import {useCallback, useState} from "react";
import {useTranslation} from "react-i18next";
import {CORE_NAMESPACE} from "@/features/devices/deviceModel";
import {succeeded, usePluginAction, type PluginAnswer} from "@/features/devices/pluginPages/pluginAction";
import {patchCapabilityState} from "@/app/allThings";
import {CAPABILITY_PREFIX} from "@/lib/FieldConstants";
import {toast} from "@/lib/useToast";

type Command = {
    capabilityId: string,
    /** The driver on the controller, e.g. `ENTR.Yale`. */
    namespace: string,
    type: string,
    params?: Record<string, string | number | boolean>
};

/**
 * Tells a device to do something that is more than a value. A driver may refuse although the controller
 * took the command; either way a toast says so. `undefined` is the answer when nothing came back.
 */
export const useDeviceCommand = () => {
    const {t} = useTranslation();
    const act = usePluginAction();
    const [pending, setPending] = useState(false);

    const run = useCallback(async ({capabilityId, ...action}: Command, {quiet = false} = {}): Promise<PluginAnswer | undefined> => {
        setPending(true);
        let answer: PluginAnswer | undefined;
        try {
            answer = await act({...action, target: CAPABILITY_PREFIX + capabilityId});
        } catch {
            // Told below, like a refusal.
        } finally {
            setPending(false);
        }
        if (!quiet && !(answer && succeeded(answer))) toast({title: t("ui_new.device_controls.failed"), variant: "destructive"});
        return answer;
    }, [act, t]);

    /** Sets one value of a capability and shows it at once when the controller has taken it. */
    const setState = useCallback(async (capabilityId: string, property: string, value: string | number | boolean) => {
        const answer = await run({capabilityId, type: "SetState", namespace: CORE_NAMESPACE, params: {[property]: value}});
        if (answer && succeeded(answer)) patchCapabilityState(capabilityId, {[property]: value});
    }, [run]);

    return {run, setState, pending};
};
