import {useTranslation} from "react-i18next";
import {Switch} from "@/components/ui/Switch";
import {DeviceIcon} from "@/features/devices/DeviceIcon";
import {problemOf, switchCommand} from "@/features/devices/deviceModel";
import {statusText} from "@/features/devices/deviceTexts";
import {useSwitch} from "@/features/devices/useSwitch";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";

type DeviceTileProps = {
    device: Device,
    selected: boolean,
    onSelect: () => void
};

/** A device to tap on. What can be switched has its switch in the corner, next to and not inside the button. */
export const DeviceTile = ({device, selected, onSelect}: DeviceTileProps) => {
    const {t, i18n} = useTranslation();
    const command = switchCommand(device);
    const {canSwitch, on, turn, pending, failed} = useSwitch(command);
    const problem = problemOf(device);
    // Between the tap and the controller's answer the tile says what was asked for.
    const status = canSwitch && !problem ? t(on ? "ui_new.common.on" : "ui_new.common.off") : statusText(device, t, i18n.language);

    return <div className="relative">
        <button
            type="button"
            aria-pressed={selected}
            onClick={onSelect}
            className="flex h-full min-h-32 w-full flex-col justify-between gap-3.5 rounded-2xl bg-surface p-4 text-left outline-line-strong hover:outline-2 aria-pressed:outline-3 aria-pressed:-outline-offset-3 aria-pressed:outline-brand-text"
        >
            <DeviceIcon device={device} on={canSwitch ? on : undefined}/>
            <span className="min-w-0">
                <span className="block font-semibold wrap-break-word hyphens-auto">{device.config.name}</span>
                <span className={cn("block text-sm tabular-nums text-ink-soft", problem && "font-semibold", problem && (problem === "batteryLow" ? "text-heat-ink" : "text-alarm-text"))}>
                    {status}
                </span>
            </span>
        </button>
        {canSwitch && <Switch
            className="absolute top-3.5 right-3.5"
            label={t("ui_new.switching.label", {name: device.config.name})}
            checked={on}
            disabled={pending}
            onChange={turn}
        />}
        {failed && <p role="alert" className="mt-1.5 px-1 text-sm font-semibold text-alarm-text">{t("ui_new.switching.failed")}</p>}
    </div>;
};
