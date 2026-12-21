import {useTranslation} from "react-i18next";
import {DoorOpen, Lightbulb, Plug, Thermometer} from "lucide-react";
import {Checkbox} from "@/components/ui/CheckBox";
import {deviceKind, groupByRoom, type DeviceKind, type HomeKitDevice} from "@/features/settings/homekit/homekitModel";

const ICONS: Record<DeviceKind, typeof Plug> = {light: Lightbulb, contact: DoorOpen, thermostat: Thermometer, switch: Plug};

type HomeKitDeviceListProps = {
    devices: HomeKitDevice[],
    onToggle: (device: HomeKitDevice, selected: boolean) => void,
    /** True while a change is on its way to the gateway. */
    busy: boolean
};

/** The devices HomeKit can carry, by room, each with a tick to offer it. */
export const HomeKitDeviceList = ({devices, onToggle, busy}: HomeKitDeviceListProps) => {
    const {t} = useTranslation();
    if (devices.length === 0) {
        return <p className="text-sm text-slate-500 dark:text-slate-300">{t("ui_new.homekit.no_devices")}</p>;
    }
    return <div className="space-y-4">
        {groupByRoom(devices).map((group) => (
            <section key={group.room ?? "none"} aria-label={group.room ?? t("ui_new.homekit.no_room")}>
                <h3 className="mb-1 text-xs font-semibold uppercase tracking-wide text-slate-500 dark:text-slate-400">
                    {group.room ?? t("ui_new.homekit.no_room")}
                </h3>
                <ul className="divide-y divide-gray-100 rounded-lg border border-gray-200 dark:divide-slate-800 dark:border-slate-700">
                    {group.devices.map((device) => {
                        const Icon = ICONS[deviceKind(device)];
                        return <li key={device.id} className="flex items-center gap-3 px-3 py-2.5">
                            <Checkbox
                                aria-label={t("ui_new.homekit.toggle_label", {name: device.name})}
                                checked={device.selected}
                                disabled={busy}
                                onCheckedChange={(checked) => onToggle(device, checked === true)}
                            />
                            <Icon size={16} className="shrink-0 text-cyan-700 dark:text-cyan-300" aria-hidden/>
                            <div className="min-w-0 flex-1">
                                <div className="truncate text-sm text-gray-900 dark:text-slate-100">{device.name}</div>
                                <div className="truncate text-xs text-slate-500 dark:text-slate-400">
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
