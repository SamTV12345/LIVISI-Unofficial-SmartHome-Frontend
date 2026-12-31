import {useTranslation} from "react-i18next";
import {Link} from "react-router-dom";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {PageComponent} from "@/components/ui/PageComponent";
import {useHeatingReport} from "@/features/rooms/heatingReport";
import {HeatingFacts} from "@/features/rooms/HeatingReportSection";

/** All rooms; those that were heated longest with a window open come first. */
export const HeatingReportPage = () => {
    const {t} = useTranslation();
    const reports = useHeatingReport();
    const sorted = [...(reports ?? [])].sort((a, b) => b.windowMinutes - a.windowMinutes);
    return <PageComponent title={t("ui_new.heating_report.title")} subtitle={t("ui_new.heating_report.subtitle")} to="/home">
        {!reports && <PageSkeleton cards={2}/>}
        {reports?.length === 0 && <p className="rounded-2xl bg-surface p-8 text-center text-ink-soft">{t("ui_new.heating_report.no_rooms")}</p>}
        <ul className="grid gap-4 lg:grid-cols-2">
            {sorted.map((report) => <li key={report.location} className="space-y-2 rounded-2xl bg-surface p-5 md:p-6">
                <h2 className="text-lg font-semibold tracking-tight">
                    <Link to={`/rooms/${report.location}`} className="hover:underline">{report.name}</Link>
                </h2>
                <HeatingFacts report={report}/>
            </li>)}
        </ul>
        {sorted.some(({hasWindows}) => hasWindows) && <p className="text-sm text-ink-soft">{t("ui_new.heating_report.window_hint")}</p>}
    </PageComponent>;
};
