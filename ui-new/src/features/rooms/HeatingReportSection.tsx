import {useTranslation} from "react-i18next";
import {Link} from "react-router-dom";
import {ModernSection} from "@/components/ui/ModernSurface";
import {minutesToTimeInput} from "@/features/automation/heatingAutomation";
import type {HeatingToday} from "@/features/automation/heatingToday";
import {Switch} from "@/components/ui/Switch";
import {preheatsOf, useHeatingReport, usePreheatSwitch, type HeatingReport} from "@/features/rooms/heatingReport";
import {formatDegrees} from "@/lib/format";

/** What the report says about one room, in sentences. */
export const HeatingFacts = ({report}: {report: HeatingReport}) => {
    const {t} = useTranslation();
    const {minutesPerDegree, warmUps, hasWindows, windowMinutes, windowTimes} = report;
    const hours = Math.floor(windowMinutes / 60);
    const duration = hours > 0
        ? t("ui_new.heating_report.hours_minutes", {hours, minutes: windowMinutes % 60})
        : t("ui_new.heating_report.minutes", {minutes: windowMinutes});
    return <>
        <p>{typeof minutesPerDegree === "number"
            ? t("ui_new.heating_report.rate", {minutes: Math.round(minutesPerDegree)})
            : t("ui_new.heating_report.rate_unknown", {count: warmUps})}</p>
        {!hasWindows && <p className="text-ink-soft">{t("ui_new.heating_report.no_window")}</p>}
        {hasWindows && <p className={windowTimes > 0 ? "font-semibold" : undefined}>{windowTimes > 0
            ? t("ui_new.heating_report.window", {duration, times: windowTimes})
            : t("ui_new.heating_report.window_none")}</p>}
    </>;
};

/** Lets the gateway begin early. It can be switched on before the room is known well enough. */
const PreheatSwitch = ({report}: {report: HeatingReport}) => {
    const {t, i18n} = useTranslation();
    const [change, busy] = usePreheatSwitch(report.location);
    return <div className="flex items-center gap-4 pt-2">
        <span className="min-w-0 flex-1">
            <span className="block font-semibold">{t("ui_new.heating_report.preheat_switch")}</span>
            <span className="block text-sm text-ink-soft">{t(typeof report.minutesPerDegree === "number" ? "ui_new.heating_report.preheat_hint" : "ui_new.heating_report.preheat_waiting")}</span>
            {report.preheatedAt && <span className="block text-sm text-ink-soft">
                {t("ui_new.heating_report.preheated", {time: new Date(report.preheatedAt).toLocaleString(i18n.language, {dateStyle: "short", timeStyle: "short"})})}
            </span>}
        </span>
        <Switch label={t("ui_new.heating_report.preheat_switch")} checked={report.preheat} disabled={busy} onChange={change}/>
    </div>;
};

/** Comes in later; the room does not wait for it. */
export const HeatingReportSection = ({room, plan}: {room: string | undefined, plan: HeatingToday | undefined}) => {
    const {t, i18n} = useTranslation();
    const report = useHeatingReport()?.find(({location}) => location === room);
    if (!report) return null;
    return <ModernSection
        title={t("ui_new.heating_report.title")}
        description={t("ui_new.heating_report.period")}
        actionSlot={<Link to="/heating-report" className="font-semibold text-brand-text underline underline-offset-4">{t("ui_new.heating_report.all_rooms")}</Link>}
    >
        <div className="space-y-2">
            <HeatingFacts report={report}/>
            {plan && preheatsOf(report, plan).map(({time, start, target}) => <p key={time}>
                {t("ui_new.heating_report.preheat", {time: minutesToTimeInput(time), start: minutesToTimeInput(start), target: formatDegrees(target, i18n.language)})}
            </p>)}
            <PreheatSwitch report={report}/>
        </div>
    </ModernSection>;
};
