import {SwitchButton} from "@/features/devices/controls/SwitchButton";
import {switchCommand} from "@/features/devices/deviceModel";
import {useSwitch} from "@/features/devices/useSwitch";
import type {Device} from "@/models/Device";

export const SwitchControl = ({device}: {device: Device}) => {
    const {canSwitch, on, turn, pending} = useSwitch(switchCommand(device));
    if (!canSwitch) return null;
    return <SwitchButton on={on} pending={pending} onTurn={turn}/>;
};
