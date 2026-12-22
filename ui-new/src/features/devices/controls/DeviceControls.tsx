import type {ComponentType} from "react";
import {DimmerControl} from "@/features/devices/controls/DimmerControl";
import {HeatingMode} from "@/features/devices/controls/HeatingMode";
import {HueLightControl} from "@/features/devices/controls/HueLightControl";
import {SetpointStepper} from "@/features/devices/controls/SetpointStepper";
import {ShutterControl} from "@/features/devices/controls/ShutterControl";
import {SirenControl} from "@/features/devices/controls/SirenControl";
import {SwitchControl} from "@/features/devices/controls/SwitchControl";
import {kindOf, type DeviceKind} from "@/features/devices/deviceModel";
import type {Device} from "@/models/Device";

/** Sensors and the like are not in here: there is nothing to set. */
const CONTROLS: Partial<Record<DeviceKind, ComponentType<{device: Device}>>> = {
    climate: ({device}) => <SetpointStepper slider device={device}/>,
    radiator: HeatingMode,
    plug: SwitchControl,
    lightSwitch: SwitchControl,
    dimmer: DimmerControl,
    hue: HueLightControl,
    shutter: ShutterControl,
    smoke: SirenControl
};

/** Everything a device can be told to do. */
export const DeviceControls = ({device}: {device: Device}) => {
    const Control = CONTROLS[kindOf(device)];
    return Control ? <Control device={device}/> : null;
};
