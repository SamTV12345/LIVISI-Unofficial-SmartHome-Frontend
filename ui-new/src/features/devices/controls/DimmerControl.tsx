import {useTranslation} from "react-i18next";
import {LevelSlider} from "@/features/devices/controls/LevelSlider";
import {SwitchControl} from "@/features/devices/controls/SwitchControl";
import {useCapabilitySetting} from "@/features/devices/controls/useCapabilitySetting";
import {namespaceOf, numberState} from "@/features/devices/deviceModel";
import {formatPercent} from "@/lib/format";
import type {Device} from "@/models/Device";

export const DimmerControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const level = numberState(device, "dimLevel");
    const {value, setValue} = useCapabilitySetting({
        failedText: t("ui_new.dimmer.save_failed"),
        capabilityId: level?.capabilityId,
        namespace: namespaceOf(device),
        property: "dimLevel",
        serverValue: level?.value,
        transform: Math.round
    });
    if (!level) return null;
    return <div className="flex flex-col gap-4">
        <SwitchControl device={device}/>
        <LevelSlider label={t("ui_new.dimmer.brightness")} shown={formatPercent(value)} min={0} max={100} value={value} onChange={setValue}/>
    </div>;
};
