import {useTranslation} from "react-i18next";
import {DoorOpen, Lightbulb, Plug, Radar, Siren, Thermometer} from "lucide-react";
import {Checkbox} from "@/components/ui/CheckBox";
import {deviceKind, groupByRoom, type DeviceKind, type HomeKitDevice} from "@/features/settings/homekit/homekitModel";

const ICONS: Record<DeviceKind, typeof Plug> = {
    light: Lightbulb, contact: DoorOpen, smoke: Siren, motion: Radar, thermostat: Thermometer, switch: Plug
};

type HomeKitDeviceListProps = {
    devices: HomeKitDevice[],
    onToggle: (device: HomeKitDevice, selected: boolean) => void,
    /** True while a change is on its way to the gateway. */
    busy: boolean,
    /** What the tick of a device says; for HomeKit without. */
    label?: (name: string) => string
};

/** The devices HomeKit can carry, by room, each with a tick to offer it. */
export const HomeKitDeviceList = ({devices, onToggle, busy, label}: HomeKitDeviceListProps) => {
    const {t} = useTranslation();
    if (devices.length === 0) {
        return <p className="text-sm text-ink-soft">{t("ui_new.homekit.no_devices")}</p>;
    }
    return <div className="space-y-4">
        {groupByRoom(devices).map((group) => (
            <section key={group.room ?? "none"} aria-label={group.room ?? t("ui_new.homekit.no_room")}>
                <h3 className="mb-1 font-semibold">
                    {group.room ?? t("ui_new.homekit.no_room")}
                </h3>
                <ul className="divide-y">
                    {group.devices.map((device) => {
                        const Icon = ICONS[deviceKind(device)];
                        return <li key={device.id} className="flex items-center gap-3 py-3">
                            <Checkbox
                                aria-label={label?.(device.name) ?? t("ui_new.homekit.toggle_label", {name: device.name})}
                                checked={device.selected}
                                disabled={busy}
                                onCheckedChange={(checked) => onToggle(device, checked === true)}
                            />
                            <Icon size={16} className="shrink-0 text-brand-text" aria-hidden/>
                            <div className="min-w-0 flex-1">
                                <div className="truncate font-medium">{device.name}</div>
                                <div className="truncate text-xs text-ink-soft">
                                    {t(`ui_new.homekit.kind_${deviceKind(device)}`)}
                                    {!device.reachable && ` · ${t("ui_new.homekit.unreachable")}`}
                                </div>
                            </div>
                        </li>;
                    })}
                </ul>
            </section>
        ))}
    </div>;
};
