import {Power, Send} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {useDeviceCommand} from "@/features/devices/controls/useDeviceCommand";
import type {Device} from "@/models/Device";

/** Wakes a computer up or sends the web request that was set up. */
export const TriggerControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {run, setState, pending} = useDeviceCommand();
    // Each of them has a single capability.
    const capabilityId = device.capabilities?.[0]?.replace("/capability/", "");
    if (!capabilityId) return null;
    if (device.type === "WakeOnLan") return <PrimaryButton filled disabled={pending} onClick={() => void setState(capabilityId, "value", true)}>
        <Power size={18} aria-hidden/>{t("ui_new.device_controls.wake_up")}
    </PrimaryButton>;
    return <PrimaryButton filled disabled={pending} onClick={() => void run({capabilityId, namespace: device.product, type: "SendRequest"})}>
        <Send size={18} aria-hidden/>{t("ui_new.device_controls.send_request")}
    </PrimaryButton>;
};
