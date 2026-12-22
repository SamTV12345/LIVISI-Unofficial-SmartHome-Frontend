import {useTranslation} from "react-i18next";
import {AlertTriangle, Check, Hand, Loader2, RotateCcw, type LucideIcon} from "lucide-react";
import {groupByRoom, statusOf, type RestoreDevice, type RestoreStatus} from "@/features/settings/restore/restoreModel";

const ICONS: Record<RestoreStatus, LucideIcon> = {
    present: Check, configured: Check, waiting: RotateCcw, including: Loader2, failed: AlertTriangle, manual: Hand
};

const TONES: Record<RestoreStatus, string> = {
    present: "text-ink-soft",
    configured: "text-ok-ink",
    waiting: "text-brand-text",
    including: "text-brand-text",
    failed: "text-alarm-text",
    manual: "text-warn-ink"
};

/** The devices of the saved configuration by room, each with where it stands. */
export const RestoreDeviceList = ({devices}: {devices: RestoreDevice[]}) => {
    const {t} = useTranslation();
    return <div className="space-y-4">
        {groupByRoom(devices).map((group) => (
            <section key={group.room ?? "none"} aria-label={group.room ?? t("ui_new.restore.no_room")}>
                <h3 className="mb-1 text-xs font-semibold uppercase tracking-wide text-ink-soft">
                    {group.room ?? t("ui_new.restore.no_room")}
                </h3>
                <ul className="divide-y divide-line rounded-lg border border-line">
                    {group.devices.map((device) => {
                        const status = statusOf(device);
                        const Icon = ICONS[status];
                        return <li key={device.serial} className="flex items-center gap-3 px-3 py-2.5">
                            <Icon size={16} aria-hidden className={`shrink-0 ${TONES[status]} ${status === "including" ? "animate-spin" : ""}`}/>
                            <div className="min-w-0 flex-1">
                                <div className="truncate text-sm text-ink">{device.name}</div>
                                <div className="truncate text-xs text-ink-soft">{device.type}</div>
                            </div>
                            <span className={`shrink-0 text-xs font-medium ${TONES[status]}`}>{t(`ui_new.restore.status_${status}`)}</span>
                        </li>;
                    })}
                </ul>
            </section>
        ))}
    </div>;
};
