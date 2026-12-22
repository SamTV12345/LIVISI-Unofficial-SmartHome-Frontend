import {useTranslation} from "react-i18next";
import {LevelSlider} from "@/features/devices/controls/LevelSlider";
import {SwitchControl} from "@/features/devices/controls/SwitchControl";
import {useCapabilitySetting} from "@/features/devices/controls/useCapabilitySetting";
import {numberState} from "@/features/devices/deviceModel";
import {formatPercent} from "@/lib/format";
import type {Device} from "@/models/Device";

export const DimmerControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const level = numberState(device, "dimLevel");
    // ponytail: same CoSIP actuator family as the switch, so device.product ("CosipDevices.RWE") is the namespace. Adjust here if a real ISD2 rejects it.
    const {value, setValue, failed} = useCapabilitySetting({
        capabilityId: level?.capabilityId,
        namespace: device.product,
        property: "dimLevel",
        serverValue: level?.value,
        transform: Math.round
    });
    if (!level) return null;
    return <div className="flex flex-col gap-4">
        <SwitchControl device={device}/>
        <LevelSlider label={t("ui_new.dimmer.brightness")} shown={formatPercent(value)} min={0} max={100} value={value} onChange={setValue}/>
        {failed && <p role="alert" className="text-sm text-alarm-text">{t("ui_new.dimmer.save_failed")}</p>}
    </div>;
};
