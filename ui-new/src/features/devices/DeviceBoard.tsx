import type {ReactNode} from "react";
import {ChevronDown} from "lucide-react";
import {useTranslation} from "react-i18next";
import {DeviceDetails} from "@/features/devices/DeviceDetails";
import {DeviceSheet} from "@/features/devices/DeviceSheet";
import {DeviceTile} from "@/features/devices/DeviceTile";
import type {DeviceGroup} from "@/features/devices/deviceModel";
import {useSelectedDevice} from "@/features/devices/useSelectedDevice";
import {useMediaQuery} from "@/lib/useMediaQuery";

/** Tailwind's `lg`: from here on there is room for the details beside the tiles. */
const WIDE = "(min-width: 64rem)";

type DeviceBoardProps = {
    groups: DeviceGroup[],
    /** What stands over the devices of a group. */
    heading: (group: DeviceGroup) => ReactNode,
    /** For groups that are no rooms. */
    showRoom?: boolean
};

/** Devices in lists that fold, group by group. Whichever is tapped shows its details: beside the lists, or on a phone in a sheet over them. */
export const DeviceBoard = ({groups, heading, showRoom}: DeviceBoardProps) => {
    const {t} = useTranslation();
    const wide = useMediaQuery(WIDE);
    const {selectedId, select, close} = useSelectedDevice(!wide);
    const devices = groups.flatMap((group) => group.devices);
    const chosen = devices.find((device) => device.id === selectedId);
    // The place beside the lists is always there, so it is never left empty.
    const shown = chosen ?? (wide ? devices[0] : undefined);

    return <div className="flex items-start gap-8">
        <div className="flex min-w-0 flex-1 flex-col gap-4">
            {groups.map((group) => {
                const headingId = `room-${group.id || "none"}`;
                return <section key={group.id} aria-labelledby={headingId}>
                    <details open className="group overflow-hidden rounded-2xl bg-surface">
                        <summary className="flex min-h-14 cursor-pointer list-none items-center justify-between gap-3 px-4 [&::-webkit-details-marker]:hidden">
                            <h2 id={headingId} className="text-lg font-semibold text-brand-text">{heading(group)}</h2>
                            <ChevronDown size={22} aria-hidden className="shrink-0 text-brand-text transition-transform group-open:rotate-180"/>
                        </summary>
                        <ul className="divide-y border-t">
                            {group.devices.map((device) => (
                                <DeviceTile key={device.id} device={device} showRoom={showRoom} selected={device.id === shown?.id} onSelect={() => select(device.id)}/>
                            ))}
                        </ul>
                    </details>
                </section>;
            })}
        </div>
        {wide && shown && <aside aria-label={t("ui_new.device_panel.title")} className="sticky top-6 w-95 shrink-0 rounded-2xl bg-surface p-6">
            <DeviceDetails key={shown.id} device={shown}/>
        </aside>}
        {!wide && chosen && <DeviceSheet title={chosen.config.name} onClose={close}>
            {(closeButton) => <DeviceDetails key={chosen.id} device={chosen} corner={closeButton}/>}
        </DeviceSheet>}
    </div>;
};
