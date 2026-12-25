import {Siren} from "lucide-react";
import {useTranslation} from "react-i18next";
import {ConfirmButton} from "@/components/ui/ConfirmButton";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {useDeviceCommand} from "@/features/devices/controls/useDeviceCommand";
import {textState} from "@/features/devices/deviceModel";
import type {Device} from "@/models/Device";

const SILENT = "None";
/** The siren stops by itself after this. */
const SOUNDS = [{key: "siren_test", offTimer: 3_000}, {key: "siren_alarm", offTimer: 120_000}] as const;

/** The siren on its own, not the one in a smoke detector. */
export const SirenBoxControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {run, setState, pending} = useDeviceCommand();
    const channel = textState(device, "activeChannel");
    if (!channel) return null;
    if (channel.value !== SILENT) return <PrimaryButton filled status="error" disabled={pending} onClick={() => void setState(channel.capabilityId, "activeChannel", SILENT)}>
        <Siren size={18} aria-hidden/>{t("ui_new.smoke_detector.siren_off")}
    </PrimaryButton>;
    return <div className="flex flex-col gap-2">
        {SOUNDS.map(({key, offTimer}) => <ConfirmButton key={key} disabled={pending} warning={t("ui_new.device_controls.siren_warning")} onConfirm={() =>
            void run({capabilityId: channel.capabilityId, namespace: device.product, type: "ActivateSiren", params: {channel: "Alarm", offTimer}})
        }>
            <Siren size={18} aria-hidden/>{t(`ui_new.device_controls.${key}`)}
        </ConfirmButton>)}
    </div>;
};
