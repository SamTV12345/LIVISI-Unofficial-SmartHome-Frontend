import {useOptimistic, useTransition} from "react";
import {useTranslation} from "react-i18next";
import {ModeChoice} from "@/features/devices/controls/ModeChoice";
import {patchCapabilityState} from "@/app/allThings";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {CAPABILITY_PREFIX} from "@/lib/FieldConstants";
import type {Device} from "@/models/Device";

/** As the controller calls them. */
const MODES = ["Auto", "Manu"] as const;

/** Whether a radiator follows the heating plan or keeps the temperature that was set by hand. */
export const HeatingMode = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const action = useAction({failed: t("ui_new.heating_mode.failed")});
    const [pending, startTransition] = useTransition();
    const capability = device.capabilityState?.find(({state}) => state && "operationMode" in state);
    const reported = (capability?.state as Record<string, {value?: unknown}> | undefined)?.operationMode?.value;
    const [mode, setMode] = useOptimistic(reported);
    if (!capability) return null;

    const choose = (next: string) => startTransition(async () => {
        setMode(next);
        try {
            await action.mutateAsync(actionRequest({
                id: capability.id,
                target: CAPABILITY_PREFIX + capability.id,
                type: "SetState",
                namespace: device.product,
                params: {operationMode: {type: "Constant", value: next}}
            }));
            patchCapabilityState(capability.id, {operationMode: next});
        } catch {
            // Told by a toast; thrown on, it would end in the error page.
        }
    });

    return <ModeChoice
        title={t("ui_new.heating_mode.title")}
        modes={MODES.map((value) => ({value, label: t(`ui_new.heating_mode.${value}`), hint: t(`ui_new.heating_mode.${value}_hint`)}))}
        value={mode}
        disabled={pending}
        onChoose={choose}
    />;
};
