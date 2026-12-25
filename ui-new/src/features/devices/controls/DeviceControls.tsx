import type {ComponentType} from "react";
import {ApplianceControl} from "@/features/devices/controls/ApplianceControl";
import {BluetoothThermostatControl} from "@/features/devices/controls/BluetoothThermostatControl";
import {BoilerControl} from "@/features/devices/controls/BoilerControl";
import {DimmerControl} from "@/features/devices/controls/DimmerControl";
import {GarageDoorControl} from "@/features/devices/controls/GarageDoorControl";
import {HeatingMode} from "@/features/devices/controls/HeatingMode";
import {HueLightControl} from "@/features/devices/controls/HueLightControl";
import {LockControl} from "@/features/devices/controls/LockControl";
import {MowerControl} from "@/features/devices/controls/MowerControl";
import {SetpointStepper} from "@/features/devices/controls/SetpointStepper";
import {ShutterControl} from "@/features/devices/controls/ShutterControl";
import {SirenBoxControl} from "@/features/devices/controls/SirenBoxControl";
import {SirenControl} from "@/features/devices/controls/SirenControl";
import {StorageControl} from "@/features/devices/controls/StorageControl";
import {SwitchControl} from "@/features/devices/controls/SwitchControl";
import {TriggerControl} from "@/features/devices/controls/TriggerControl";
import {CameraPictures} from "@/features/devices/camera/CameraPictures";
import {kindOf, type DeviceKind} from "@/features/devices/deviceModel";
import type {Device} from "@/models/Device";

/** Sensors and the like are not in here: there is nothing to set. */
const CONTROLS: Partial<Record<DeviceKind, ComponentType<{device: Device}>>> = {
    climate: ({device}) => <SetpointStepper slider device={device}/>,
    radiator: ({device}) => device.type === "BT-RST" ? <BluetoothThermostatControl device={device}/> : <HeatingMode device={device}/>,
    plug: SwitchControl,
    lightSwitch: SwitchControl,
    dimmer: DimmerControl,
    hue: HueLightControl,
    shutter: ShutterControl,
    smoke: SirenControl,
    siren: SirenBoxControl,
    lock: LockControl,
    garage: GarageDoorControl,
    mower: MowerControl,
    appliance: ApplianceControl,
    storage: StorageControl,
    boiler: BoilerControl,
    trigger: TriggerControl,
    camera: CameraPictures
};

/** Everything a device can be told to do. */
export const DeviceControls = ({device}: {device: Device}) => {
    const Control = CONTROLS[kindOf(device)];
    return Control ? <Control device={device}/> : null;
};
