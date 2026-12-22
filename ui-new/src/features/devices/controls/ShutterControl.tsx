import {ArrowDown, ArrowUp, Square} from "lucide-react";
import {useTranslation} from "react-i18next";
import {LevelSlider} from "@/features/devices/controls/LevelSlider";
import {useCapabilitySetting} from "@/features/devices/controls/useCapabilitySetting";
import {numberState} from "@/features/devices/deviceModel";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {CAPABILITY_PREFIX} from "@/lib/FieldConstants";
import {formatPercent} from "@/lib/format";
import type {Device} from "@/models/Device";

const MOVES = [
    {label: "ui_new.shutter.open", Icon: ArrowUp, type: "StartRamp", direction: "RampUp"},
    {label: "ui_new.shutter.stop", Icon: Square, type: "StopRamp", direction: undefined},
    {label: "ui_new.shutter.close", Icon: ArrowDown, type: "StartRamp", direction: "RampDown"}
] as const;

// LIVISI RollerShutterActuator: shutterLevel 0-100 (100 = fully open). Up/Down via StartRamp, precise position via SetState.
export const ShutterControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const level = numberState(device, "shutterLevel");
    // ponytail: device.product is the namespace (same CoSIP actuator family as the switch). Adjust here if a real ISR2 rejects it.
    const namespace = device.product;
    const {value, setValue, failed} = useCapabilitySetting({
        capabilityId: level?.capabilityId,
        namespace,
        property: "shutterLevel",
        serverValue: level?.value,
        transform: Math.round
    });
    const ramp = useAction();
    if (!level) return null;

    const move = ({type, direction}: typeof MOVES[number]) => ramp.mutate(actionRequest({
        id: level.capabilityId,
        target: CAPABILITY_PREFIX + level.capabilityId,
        type,
        namespace,
        ...(direction && {params: {rampDirection: {type: "Constant", value: direction}}})
    }));

    return <div className="flex flex-col gap-4">
        <div className="grid grid-cols-3 gap-2">
            {MOVES.map((entry) => (
                <button key={entry.label} type="button" onClick={() => move(entry)} className="flex min-h-13 items-center justify-center gap-2 rounded-xl bg-surface-soft font-semibold">
                    <entry.Icon size={18} aria-hidden/>{t(entry.label)}
                </button>
            ))}
        </div>
        <LevelSlider label={t("ui_new.shutter.position")} shown={formatPercent(value)} min={0} max={100} value={value} onChange={setValue}/>
        {(failed || ramp.isError) && <p role="alert" className="text-sm text-alarm-text">
            {t(failed ? "ui_new.shutter.position_save_failed" : "ui_new.shutter.move_failed")}
        </p>}
    </div>;
};
