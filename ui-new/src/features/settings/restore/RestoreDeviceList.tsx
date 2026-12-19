import {useTranslation} from "react-i18next";
import {AlertTriangle, Check, Hand, Loader2, RotateCcw, type LucideIcon} from "lucide-react";
import {groupByRoom, statusOf, type RestoreDevice, type RestoreStatus} from "@/features/settings/restore/restoreModel";

const ICONS: Record<RestoreStatus, LucideIcon> = {
    present: Check, configured: Check, waiting: RotateCcw, including: Loader2, failed: AlertTriangle, manual: Hand
};

const TONES: Record<RestoreStatus, string> = {
    present: "text-slate-500 dark:text-slate-400",
    configured: "text-emerald-700 dark:text-emerald-400",
    waiting: "text-cyan-700 dark:text-cyan-300",
    including: "text-cyan-700 dark:text-cyan-300",
    failed: "text-red-700 dark:text-red-400",
    manual: "text-amber-700 dark:text-amber-400"
};

/** The devices of the saved configuration by room, each with where it stands. */
export const RestoreDeviceList = ({devices}: {devices: RestoreDevice[]}) => {
    const {t} = useTranslation();
    return <div className="space-y-4">
        {groupByRoom(devices).map((group) => (
            <section key={group.room ?? "none"} aria-label={group.room ?? t("ui_new.restore.no_room")}>
                <h3 className="mb-1 text-xs font-semibold uppercase tracking-wide text-slate-500 dark:text-slate-400">
                    {group.room ?? t("ui_new.restore.no_room")}
                </h3>
                <ul className="divide-y divide-gray-100 rounded-lg border border-gray-200 dark:divide-slate-800 dark:border-slate-700">
                    {group.devices.map((device) => {
                        const status = statusOf(device);
                        const Icon = ICONS[status];
                        return <li key={device.serial} className="flex items-center gap-3 px-3 py-2.5">
                            <Icon size={16} aria-hidden className={`shrink-0 ${TONES[status]} ${status === "including" ? "animate-spin" : ""}`}/>
                            <div className="min-w-0 flex-1">
                                <div className="truncate text-sm text-gray-900 dark:text-slate-100">{device.name}</div>
                                <div className="truncate text-xs text-slate-500 dark:text-slate-400">{device.type}</div>
                            </div>
                            <span className={`shrink-0 text-xs font-medium ${TONES[status]}`}>{t(`ui_new.restore.status_${status}`)}</span>
                        </li>;
                    })}
                </ul>
            </section>
        ))}
    </div>;
};
