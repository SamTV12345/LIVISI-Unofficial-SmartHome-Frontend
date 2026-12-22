import {useTranslation} from "react-i18next";
import {Link} from "react-router-dom";
import {minutesToTimeInput} from "@/features/automation/heatingAutomation";
import type {HeatingToday} from "@/features/automation/heatingToday";
import {formatDegrees} from "@/lib/format";
import {cn} from "@/lib/utils";

/** Today as a row of blocks, each as long as it lasts. What is running now stands out. */
export const HeatingPlanToday = ({plan, now}: {plan: HeatingToday, now: Date}) => {
    const {t, i18n} = useTranslation();
    const minute = now.getHours() * 60 + now.getMinutes();
    const coolest = Math.min(...plan.segments.map((segment) => segment.temperature));

    return <section aria-labelledby="heating-plan" className="rounded-2xl bg-surface p-5 md:p-6">
        <div className="mb-4 flex items-baseline justify-between gap-4">
            <h2 id="heating-plan" className="text-lg font-semibold tracking-tight">{t("ui_new.rooms.plan_title")}</h2>
            <Link to={`/automation/${plan.interaction.id}`} className="font-semibold text-brand-text underline underline-offset-4">{t("ui_new.rooms.plan_change")}</Link>
        </div>
        <ol className="flex flex-col gap-2 sm:flex-row sm:gap-1.5">
            {plan.segments.map((segment) => {
                const running = segment.startMinutes <= minute && minute < segment.endMinutes;
                return <li
                    key={segment.startMinutes}
                    aria-current={running ? "time" : undefined}
                    style={{flexGrow: segment.endMinutes - segment.startMinutes}}
                    className="flex min-w-0 items-center gap-3 sm:basis-0 sm:flex-col-reverse sm:items-stretch sm:gap-1"
                >
                    <span className="w-28 shrink-0 text-sm text-ink-soft sm:w-auto">
                        {minutesToTimeInput(segment.startMinutes)}{running && ` ${t("ui_new.rooms.plan_now")}`}
                    </span>
                    <span className={cn(
                        "grid min-h-11 flex-1 place-items-center rounded-lg font-semibold tabular-nums sm:flex-none",
                        running ? "bg-heat-strong" : segment.temperature > coolest ? "bg-heat" : "bg-surface-soft"
                    )}>
                        {formatDegrees(segment.temperature, i18n.language)}
                    </span>
                </li>;
            })}
        </ol>
    </section>;
};
