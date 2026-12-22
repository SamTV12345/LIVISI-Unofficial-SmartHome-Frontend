import {useTranslation} from "react-i18next";
import {SwitchButton} from "@/features/devices/controls/SwitchButton";
import {switchCommand} from "@/features/devices/deviceModel";
import {useSwitch} from "@/features/devices/useSwitch";
import type {Device} from "@/models/Device";

export const SwitchControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {canSwitch, on, turn, pending, failed} = useSwitch(switchCommand(device));
    if (!canSwitch) return null;
    return <div>
        <SwitchButton on={on} pending={pending} onTurn={turn}/>
        {failed && <p role="alert" className="mt-2 text-sm text-alarm-text">{t("ui_new.switching.failed")}</p>}
    </div>;
};
