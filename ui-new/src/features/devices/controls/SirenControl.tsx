import {Siren} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {sirenCommand} from "@/features/devices/deviceModel";
import {useSwitch} from "@/features/devices/useSwitch";
import type {Device} from "@/models/Device";

/** Lets the siren of a smoke detector howl or be silent. */
export const SirenControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {canSwitch, on, turn, pending, failed} = useSwitch(sirenCommand(device));
    if (!canSwitch) return null;
    return <div>
        <PrimaryButton status="error" filled={on} disabled={pending} onClick={() => turn(!on)}>
            <Siren size={18} aria-hidden/>{t(on ? "ui_new.smoke_detector.siren_off" : "ui_new.smoke_detector.siren_on")}
        </PrimaryButton>
        {failed && <p role="alert" className="mt-2 text-sm text-alarm-text">{t("ui_new.switching.failed")}</p>}
    </div>;
};
