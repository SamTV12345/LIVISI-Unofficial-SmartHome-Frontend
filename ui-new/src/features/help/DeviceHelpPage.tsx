import {useMemo, useState} from "react";
import {Link} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {Search} from "lucide-react";
import {PageComponent} from "@/components/ui/PageComponent";
import {PageBox} from "@/components/ui/PageBox";
import {Accordion, AccordionContent, AccordionItem, AccordionTrigger} from "@/components/ui/Accordion";
import {
    DEVICE_HELP,
    DEVICE_HELP_SOURCES,
    DeviceHelpEntry,
    filterDeviceHelp,
    RESET_METHOD_STEPS,
    ResetMethodId
} from "@/features/help/deviceHelp";

const ResetMethod = ({method}: { method: ResetMethodId }) => {
    const {t} = useTranslation();
    const steps = Array.from({length: RESET_METHOD_STEPS[method]}, (_, index) => index + 1);

    return <div>
        <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">{t(`ui_new.device_help.methods.${method}.title`)}</h3>
        <ol className="mt-2 list-decimal space-y-1 pl-5 text-slate-700 dark:text-slate-300">
            {steps.map((step) => <li key={step}>{t(`ui_new.device_help.methods.${method}.step_${step}`)}</li>)}
        </ol>
    </div>
}

const DeviceHelpDetails = ({entry}: { entry: DeviceHelpEntry }) => {
    const {t} = useTranslation();

    return <div className="space-y-4 px-1">
        {entry.types.length > 0 && <p className="text-xs text-slate-500 dark:text-slate-400">
            {t("ui_new.device_help.type_label")}: {entry.types.join(", ")}
        </p>}
        {entry.general && <p className="rounded-lg bg-amber-50 p-3 text-amber-900 dark:bg-amber-950/40 dark:text-amber-200">
            {t("ui_new.device_help.general_hint")}
        </p>}
        {entry.methods.map((method) => <ResetMethod key={method} method={method}/>)}
        {entry.note && <p className="text-slate-700 dark:text-slate-300">{t(`ui_new.device_help.notes.${entry.note}`)}</p>}
        {entry.readdable && <p className="text-slate-700 dark:text-slate-300">
            {t("ui_new.device_help.after_reset")}{" "}
            <Link to="/devices/add" className="font-medium text-cyan-700 underline dark:text-cyan-300">{t("ui_new.device_help.add_device")}</Link>
        </p>}
    </div>
}

export const DeviceHelpPage = () => {
    const {t} = useTranslation();
    const [query, setQuery] = useState("");
    const entries = useMemo(
        () => filterDeviceHelp(DEVICE_HELP, query, (entry) => t(`ui_new.device_help.devices.${entry.id}`)),
        [query, t]
    );

    return <PageComponent title={t("ui_new.device_help.title")} to="/help">
        <div className="space-y-4 p-4 md:p-6">
            <p className="text-sm text-slate-600 dark:text-slate-300">{t("ui_new.device_help.intro")}</p>
            <label className="relative block">
                <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400"/>
                <input
                    type="search"
                    value={query}
                    onChange={(event) => setQuery(event.target.value)}
                    aria-label={t("ui_new.device_help.search_label")}
                    placeholder={t("ui_new.device_help.search_placeholder")}
                    className="w-full rounded-2xl border border-gray-200 bg-white p-2 pl-10 dark:border-slate-700 dark:bg-slate-900"
                />
            </label>
            {entries.length === 0
                ? <p className="text-sm text-slate-500 dark:text-slate-400">{t("ui_new.device_help.no_results")}</p>
                : <PageBox>
                    <Accordion type="multiple">
                        {entries.map((entry) => <AccordionItem key={entry.id} value={entry.id}>
                            <AccordionTrigger>{t(`ui_new.device_help.devices.${entry.id}`)}</AccordionTrigger>
                            <AccordionContent><DeviceHelpDetails entry={entry}/></AccordionContent>
                        </AccordionItem>)}
                    </Accordion>
                </PageBox>}
            <PageBox variant="gray" title={t("ui_new.device_help.sources_title")} description={t("ui_new.device_help.disclaimer")}>
                <ul className="list-disc space-y-1 pl-5 text-sm">
                    {DEVICE_HELP_SOURCES.map((source) => <li key={source.id}>
                        <a href={source.url} target="_blank" rel="noopener noreferrer" className="text-cyan-700 underline dark:text-cyan-300">
                            {t(`ui_new.device_help.sources.${source.id}`)}
                        </a>
                    </li>)}
                </ul>
            </PageBox>
        </div>
    </PageComponent>
}
