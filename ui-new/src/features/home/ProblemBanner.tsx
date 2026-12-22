import {Link} from "react-router-dom";
import {TriangleAlert} from "lucide-react";
import {useTranslation} from "react-i18next";
import {devicesWithProblem, problemOf} from "@/features/devices/deviceModel";
import {deviceLink} from "@/features/devices/useSelectedDevice";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";

/** The most urgent problem, and how many more there are. */
export const ProblemBanner = ({devices}: {devices: Device[]}) => {
    const {t} = useTranslation();
    const [first, ...others] = devicesWithProblem(devices);
    const problem = first && problemOf(first);
    if (!problem) return null;
    const name = [first.config.name, first.locationData?.config.name.trim()].filter(Boolean).join(", ");

    return <section role={problem === "smoke" ? "alert" : undefined} aria-label={t("ui_new.problem.title")} className={cn(
        "flex flex-wrap items-center gap-x-5 gap-y-3 rounded-2xl py-3.5 pr-4 pl-5",
        problem === "batteryLow" ? "bg-warn text-warn-ink" : "bg-alarm text-alarm-ink"
    )}>
        <TriangleAlert size={24} strokeWidth={1.8} aria-hidden/>
        <p className="min-w-0 flex-1 basis-56">
            <strong className="font-semibold">{name}: {t(`ui_new.problem.${problem}`)}.</strong>{" "}
            {others.length > 0 ? t("ui_new.problem.more", {count: others.length}) : t(`ui_new.problem.${problem}_help`)}
        </p>
        <Link to={deviceLink(first.id)} className="inline-flex min-h-11 items-center rounded-xl bg-surface px-4 font-semibold text-ink">{t("ui_new.problem.show")}</Link>
    </section>;
};
