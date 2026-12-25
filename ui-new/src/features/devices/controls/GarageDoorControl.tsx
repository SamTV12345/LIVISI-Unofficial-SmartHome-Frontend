import {ArrowDown, ArrowUp, Fan, Lightbulb, Square} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {useDeviceCommand} from "@/features/devices/controls/useDeviceCommand";
import {garageLightCommand, numberState, textState} from "@/features/devices/deviceModel";
import {useSwitch} from "@/features/devices/useSwitch";
import type {Device} from "@/models/Device";

const MOVING = ["opening", "closing"];

const MOVES = [
    {position: "open", Icon: ArrowUp, there: "open"},
    {position: "close", Icon: ArrowDown, there: "closed"},
    {position: "openPartially", Icon: Fan, there: "partiallyOpen"}
] as const;

export const GarageDoorControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {run, pending} = useDeviceCommand();
    const light = useSwitch(garageLightCommand(device));
    const door = textState(device, "doorState");
    if (!door) return null;
    // Without a signal the door would move later, when nobody expects it.
    const signal = device.capabilityState?.find(({state}) => state && "signalStrength" in state);
    const reachable = !signal || numberState(device, "signalStrength") !== undefined;
    const moving = MOVING.includes(door.value);
    const go = (position: string) => void run({capabilityId: door.capabilityId, namespace: device.product, type: "controlDoor", params: {position}});

    return <div className="flex flex-col gap-2">
        {!reachable && <p className="text-ink-soft">{t("ui_new.device_controls.garage_no_signal")}</p>}
        {moving
            ? <PrimaryButton filled disabled={pending || !reachable} onClick={() => go("stop")}><Square size={18} aria-hidden/>{t("ui_new.device_controls.garage_stop")}</PrimaryButton>
            : MOVES.filter(({there}) => there !== door.value).map(({position, Icon}) => (
                <PrimaryButton key={position} disabled={pending || !reachable} onClick={() => go(position)}>
                    <Icon size={18} aria-hidden/>{t(`ui_new.device_controls.garage_${position}`)}
                </PrimaryButton>
            ))}
        {light.canSwitch && <PrimaryButton aria-pressed={light.on} disabled={light.pending || !reachable} onClick={() => light.turn(!light.on)}>
            <Lightbulb size={18} aria-hidden/>{t(light.on ? "ui_new.device_controls.garage_light_off" : "ui_new.device_controls.garage_light_on")}
        </PrimaryButton>}
    </div>;
};
