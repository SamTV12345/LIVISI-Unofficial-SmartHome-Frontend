import {useTranslation} from "react-i18next";
import {ChevronRight} from "lucide-react";
import {OnOffButton} from "@/components/ui/OnOffButton";
import {DeviceIcon} from "@/features/devices/DeviceIcon";
import {problemOf, switchCommand} from "@/features/devices/deviceModel";
import {statusText} from "@/features/devices/deviceTexts";
import {useSwitch} from "@/features/devices/useSwitch";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";

type DeviceTileProps = {
    device: Device,
    selected?: boolean,
    /** Whether the room is worth a line; under its own heading it is not. */
    showRoom?: boolean,
    onSelect: () => void
};

/** A device in a list. What can be switched has its button at the end, next to and not inside the row's own. */
export const DeviceTile = ({device, selected = false, showRoom = false, onSelect}: DeviceTileProps) => {
    const {t, i18n} = useTranslation();
    const command = switchCommand(device);
    const {canSwitch, on, turn, pending, failed} = useSwitch(command);
    const problem = problemOf(device);
    // Between the tap and the controller's answer the tile says what was asked for.
    const status = canSwitch && !problem ? t(on ? "ui_new.common.on" : "ui_new.common.off") : statusText(device, t, i18n.language);

    return <li className="relative flex items-center gap-2 pr-4 has-aria-pressed:bg-surface-soft">
        <button
            type="button"
            aria-pressed={selected}
            onClick={onSelect}
            className="flex min-h-19 min-w-0 flex-1 items-center gap-4 py-3 pl-4 text-left hover:underline"
        >
            <DeviceIcon device={device} on={canSwitch ? on : undefined}/>
            <span className="min-w-0">
                <span className="block text-lg leading-snug font-medium wrap-break-word hyphens-auto">{device.config.name}</span>
                {showRoom && device.locationData && <span className="block text-sm text-ink-soft">{device.locationData.config.name.trim()}</span>}
                <span className={cn("block text-sm font-semibold tabular-nums text-brand-text", problem && (problem === "batteryLow" ? "text-heat-ink" : "text-alarm-text"))}>
                    {status}
                </span>
                {failed && <span role="alert" className="block text-sm font-semibold text-alarm-text">{t("ui_new.switching.failed")}</span>}
            </span>
        </button>
        {canSwitch
            ? <OnOffButton label={t("ui_new.switching.label", {name: device.config.name})} on={on} disabled={pending} onTurn={turn}/>
            : <ChevronRight size={20} aria-hidden className="shrink-0 text-ink-soft"/>}
    </li>;
};
