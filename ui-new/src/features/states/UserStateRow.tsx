import {useTranslation} from "react-i18next";
import {Switch} from "@/components/ui/Switch";
import {userStateCommand} from "@/features/devices/deviceModel";
import {useSwitch} from "@/features/devices/useSwitch";
import type {Device} from "@/models/Device";

/** A state of the user's own with its switch. */
export const UserStateRow = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {canSwitch, on, turn, pending, failed} = useSwitch(userStateCommand(device));
    return <li className="flex min-h-17 items-center justify-between gap-4 px-4 py-2">
        <span className="min-w-0">
            <span className="block text-lg font-medium wrap-break-word">{device.config.name}</span>
            {failed && <span role="alert" className="text-sm font-semibold text-alarm-text">{t("ui_new.switching.failed")}</span>}
        </span>
        <Switch label={t("ui_new.switching.label", {name: device.config.name})} checked={on} disabled={!canSwitch || pending} onChange={turn}/>
    </li>;
};
