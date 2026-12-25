import {useTranslation} from "react-i18next";
import {ModeChoice} from "@/features/devices/controls/ModeChoice";
import {useDeviceCommand} from "@/features/devices/controls/useDeviceCommand";
import {textState} from "@/features/devices/deviceModel";
import type {Device} from "@/models/Device";

const MODES = ["Automatik", "ChargeThenAutomatic", "StandBy", "ChargeThenStandBy"];
const CLASSIC_MODES = ["Automatik", "Grid", "Charge", "Battery"];

/** How a battery at home works. That of SMA only says so; it cannot be told. */
export const StorageControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {setState, pending} = useDeviceCommand();
    const mode = textState(device, "operatingMode");
    if (!mode) return null;
    return <ModeChoice
        title={t("ui_new.device_controls.storage_mode")}
        modes={(device.type === "StorageClassic" ? CLASSIC_MODES : MODES).map((value) => ({value, label: t(`ui_new.device_state.storage_mode.${value}`)}))}
        value={mode.value}
        disabled={pending}
        onChoose={(next) => void setState(mode.capabilityId, "operatingMode", next)}
    />;
};
