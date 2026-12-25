import {
    BatteryCharging, Blinds, Bot, Cctv, CircleDot, CloudSun, DoorClosed, DoorOpen, Flame, Gauge, Heater, Lightbulb, Lock, LockOpen, Plug, Power, Radar,
    Router, Siren, Thermometer, ToggleRight, Vibrate, Warehouse, WashingMachine, type LucideIcon
} from "lucide-react";
import {booleanState, climateOf, isOn, kindOf, problemOf, type DeviceKind} from "@/features/devices/deviceModel";
import {iconOfUse} from "@/features/devices/deviceUseIcons";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";

const ICONS: Record<DeviceKind, LucideIcon> = {
    climate: Thermometer,
    radiator: Heater,
    plug: Plug,
    lightSwitch: ToggleRight,
    dimmer: Lightbulb,
    hue: Lightbulb,
    shutter: Blinds,
    contact: DoorClosed,
    motion: Radar,
    smoke: Siren,
    remote: CircleDot,
    siren: Siren,
    lock: Lock,
    garage: Warehouse,
    mower: Bot,
    appliance: WashingMachine,
    weather: CloudSun,
    meter: Gauge,
    storage: BatteryCharging,
    boiler: Flame,
    camera: Cctv,
    shock: Vibrate,
    trigger: Power,
    helper: Router
};

/** The colour says how the device is: a problem first, then heating, then on. */
const toneOf = (device: Device, on: boolean | undefined): string => {
    const problem = problemOf(device);
    if (problem === "batteryLow") return "bg-warn text-warn-ink";
    if (problem) return "bg-alarm text-alarm-ink";
    if (kindOf(device) === "climate" && climateOf(device).heating) return "bg-heat text-heat-ink";
    return on ? "bg-on text-on-ink" : "bg-surface-soft text-ink-soft";
};

type DeviceIconProps = {
    device: Device,
    /** The state to show while a switch is still on its way to the controller. */
    on?: boolean,
    className?: string
};

/** Doors keep the picture that shows whether they are open; the radiators and room climates have no use to choose. */
const pictureOf = (device: Device, kind: DeviceKind): LucideIcon | undefined => {
    const chosen = device.tags && iconOfUse(device.tags);
    return kind === "climate" || kind === "radiator" || kind === "lock" || (kind === "contact" && chosen === DoorClosed) ? undefined : chosen;
};

/** An open door looks open. */
const openPictureOf = (device: Device, kind: DeviceKind): LucideIcon | undefined => {
    if (kind === "contact" && booleanState(device, "isOpen")?.value) return DoorOpen;
    if (kind === "lock" && booleanState(device, "lockState")?.value === false) return LockOpen;
    return undefined;
};

export const DeviceIcon = ({device, on = isOn(device), className}: DeviceIconProps) => {
    const kind = kindOf(device);
    const Icon = pictureOf(device, kind) ?? openPictureOf(device, kind) ?? ICONS[kind];
    return <span aria-hidden className={cn("grid size-10 shrink-0 place-items-center rounded-xl", toneOf(device, on), className)}>
        <Icon size={22} strokeWidth={1.8}/>
    </span>;
};
