import type {CSSProperties, ReactNode} from "react";
import {useTranslation} from "react-i18next";
import {DeviceDetails} from "@/features/devices/DeviceDetails";
import {DeviceSheet} from "@/features/devices/DeviceSheet";
import {DeviceTile} from "@/features/devices/DeviceTile";
import type {RoomGroup} from "@/features/devices/deviceModel";
import {useSelectedDevice} from "@/features/devices/useSelectedDevice";
import {useMediaQuery} from "@/lib/useMediaQuery";

const COLUMNS = 3;
/** Tailwind's `lg`: from here on there is room for the details beside the tiles. */
const WIDE = "(min-width: 64rem)";

type DeviceBoardProps = {
    groups: RoomGroup[],
    /** What stands over the devices of a room. */
    heading: (group: RoomGroup) => ReactNode
};

/** Devices as tiles, room by room. Whichever is tapped shows its details: beside the tiles, or on a phone in a sheet over them. */
export const DeviceBoard = ({groups, heading}: DeviceBoardProps) => {
    const {t} = useTranslation();
    const wide = useMediaQuery(WIDE);
    const {selectedId, select, close} = useSelectedDevice(!wide);
    const devices = groups.flatMap((group) => group.devices);
    const chosen = devices.find((device) => device.id === selectedId);
    // The place beside the tiles is always there, so it is never left empty.
    const shown = chosen ?? (wide ? devices[0] : undefined);

    return <div className="flex items-start gap-8">
        <div className="grid min-w-0 flex-1 grid-flow-dense gap-x-3 gap-y-6 md:grid-cols-3">
            {groups.map((group) => {
                const headingId = `room-${group.id || "none"}`;
                return <section
                    key={group.id}
                    aria-labelledby={headingId}
                    style={{"--columns": Math.min(COLUMNS, group.devices.length)} as CSSProperties}
                    className="min-w-0 md:col-[span_var(--columns)]"
                >
                    <h2 id={headingId} className="mb-2.5 text-lg font-semibold tracking-tight">
                        {heading(group)}
                    </h2>
                    <div className="grid grid-cols-2 gap-3 md:grid-cols-[repeat(var(--columns),minmax(0,1fr))]">
                        {group.devices.map((device) => (
                            <DeviceTile key={device.id} device={device} selected={device.id === shown?.id} onSelect={() => select(device.id)}/>
                        ))}
                    </div>
                </section>;
            })}
        </div>
        {wide && shown && <aside aria-label={t("ui_new.device_panel.title")} className="sticky top-6 mt-9.5 w-95 shrink-0 rounded-2xl bg-surface p-6">
            <DeviceDetails key={shown.id} device={shown}/>
        </aside>}
        {!wide && chosen && <DeviceSheet title={chosen.config.name} onClose={close}>
            {(closeButton) => <DeviceDetails key={chosen.id} device={chosen} corner={closeButton}/>}
        </DeviceSheet>}
    </div>;
};
