import {useTranslation} from "react-i18next";
import {AlertTriangle, Check, Hourglass, Loader2, type LucideIcon} from "lucide-react";
import {scenariosToShow, type RestoreScenario} from "@/features/settings/restore/restoreModel";

const ICONS: Record<string, LucideIcon> = {
    waiting: Hourglass, including: Loader2, configured: Check, failed: AlertTriangle
};

const TONES: Record<string, string> = {
    waiting: "text-cyan-700 dark:text-cyan-300",
    including: "text-cyan-700 dark:text-cyan-300",
    configured: "text-emerald-700 dark:text-emerald-400",
    failed: "text-red-700 dark:text-red-400"
};

/** The scenarios that are not on the controller yet. They come back by themselves once their devices are there. */
export const RestoreScenarioList = ({scenarios}: {scenarios: RestoreScenario[]}) => {
    const {t} = useTranslation();
    const shown = scenariosToShow(scenarios);
    if (shown.length === 0) {
        return null;
    }
    return <ul aria-label={t("ui_new.restore.scenarios_title")}
               className="divide-y divide-gray-100 rounded-lg border border-gray-200 dark:divide-slate-800 dark:border-slate-700">
        {shown.map((scenario) => {
            const status = scenario.status in ICONS ? scenario.status : "waiting";
            const Icon = ICONS[status];
            return <li key={scenario.name} className="flex items-center gap-3 px-3 py-2.5">
                <Icon size={16} aria-hidden className={`shrink-0 ${TONES[status]} ${status === "including" ? "animate-spin" : ""}`}/>
                <div className="min-w-0 flex-1">
                    <div className="truncate text-sm text-gray-900 dark:text-slate-100">{scenario.name}</div>
                    {scenario.reason && <div className="text-xs text-red-700 dark:text-red-400">{scenario.reason}</div>}
                </div>
                <span className={`shrink-0 text-xs font-medium ${TONES[status]}`}>{t(`ui_new.restore.scenario_${status}`)}</span>
            </li>;
        })}
    </ul>;
};
