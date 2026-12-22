import {Power} from "lucide-react";
import {useTranslation} from "react-i18next";
import {switchCommand} from "@/features/devices/deviceModel";
import {useSwitch} from "@/features/devices/useSwitch";
import type {Device} from "@/models/Device";

/** The whole tile is the switch. */
export const PowerTile = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {canSwitch, on, turn, pending, failed} = useSwitch(switchCommand(device));
    return <button
        type="button"
        role="switch"
        aria-checked={on}
        aria-label={t("ui_new.switching.label", {name: device.config.name})}
        disabled={!canSwitch || pending}
        onClick={() => turn(!on)}
        className="flex min-h-31 flex-col justify-between gap-4 rounded-xl bg-surface-soft p-4 text-left aria-checked:bg-brand aria-checked:text-brand-ink"
    >
        <Power size={24} strokeWidth={1.8} aria-hidden/>
        <span className="min-w-0">
            <span className="block font-semibold wrap-break-word">{device.config.name}</span>
            <span aria-live="polite" className="block text-sm">{t(failed ? "ui_new.switching.failed" : on ? "ui_new.common.on" : "ui_new.common.off")}</span>
        </span>
    </button>;
};
