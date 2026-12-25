import {Play, Square} from "lucide-react";
import {useTranslation} from "react-i18next";
import {ConfirmButton} from "@/components/ui/ConfirmButton";
import {useDeviceCommand} from "@/features/devices/controls/useDeviceCommand";
import {booleanState, textState} from "@/features/devices/deviceModel";
import type {Device} from "@/models/Device";

/** Only a machine somebody has loaded and set up can be started from afar. */
const READY = ["WaitingToStart", "Programmed"];

/** Starts the program that is set on a dishwasher, a washing machine or a dryer, and stops it. */
export const ApplianceControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {setState, pending} = useDeviceCommand();
    const actuator = booleanState(device, "isOn");
    const state = textState(device, "state")?.value ?? "";
    if (!actuator) return null;
    const turn = (on: boolean) => () => void setState(actuator.capabilityId, "isOn", on);

    if (state === "Active") return <ConfirmButton key="stop" disabled={pending} warning={t("ui_new.device_controls.appliance_stop_warning")} onConfirm={turn(false)}>
        <Square size={18} aria-hidden/>{t("ui_new.device_controls.appliance_stop")}
    </ConfirmButton>;
    if (READY.includes(state)) return <ConfirmButton key="start" disabled={pending} warning={t("ui_new.device_controls.appliance_start_warning")} onConfirm={turn(true)}>
        <Play size={18} aria-hidden/>{t("ui_new.device_controls.appliance_start")}
    </ConfirmButton>;
    return <p className="text-ink-soft">{t("ui_new.device_controls.appliance_hint")}</p>;
};
