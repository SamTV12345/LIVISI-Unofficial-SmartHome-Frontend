import {useOptimistic, useState, useTransition} from "react";
import {Check} from "lucide-react";
import {useTranslation} from "react-i18next";
import {patchCapabilityState} from "@/app/allThings";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {CAPABILITY_PREFIX} from "@/lib/FieldConstants";
import type {Device} from "@/models/Device";

/** As the controller calls them. */
const MODES = ["Auto", "Manu"] as const;

/** Whether a radiator follows the heating plan or keeps the temperature that was set by hand. */
export const HeatingMode = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const action = useAction();
    const [pending, startTransition] = useTransition();
    const [failed, setFailed] = useState(false);
    const capability = device.capabilityState?.find(({state}) => state && "operationMode" in state);
    const reported = (capability?.state as Record<string, {value?: unknown}> | undefined)?.operationMode?.value;
    const [mode, setMode] = useOptimistic(reported);
    if (!capability) return null;

    const choose = (next: string) => startTransition(async () => {
        setMode(next);
        setFailed(false);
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
            startTransition(() => setFailed(true));
        }
    });

    return <fieldset disabled={pending}>
        <legend className="mb-1 font-semibold">{t("ui_new.heating_mode.title")}</legend>
        <div className="divide-y border-y">
            {MODES.map((value) => (
                <label key={value} className="flex min-h-13 cursor-pointer items-center justify-between gap-3 py-2 has-focus-visible:outline-2 has-focus-visible:outline-brand-text">
                    <span>
                        <span className="block font-medium">{t(`ui_new.heating_mode.${value}`)}</span>
                        <span className="block text-sm text-ink-soft">{t(`ui_new.heating_mode.${value}_hint`)}</span>
                    </span>
                    <input type="radio" name={`mode-${device.id}`} className="sr-only" checked={mode === value} onChange={() => choose(value)}/>
                    {mode === value && <Check size={22} aria-hidden className="shrink-0 text-on-text"/>}
                </label>
            ))}
        </div>
        {failed && <p role="alert" className="mt-2 text-sm text-alarm-text">{t("ui_new.heating_mode.failed")}</p>}
    </fieldset>;
};
