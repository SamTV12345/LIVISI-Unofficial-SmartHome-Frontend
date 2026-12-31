import {useDeferredValue, useMemo, useState} from "react";
import {useTranslation} from "react-i18next";
import {ChevronRight, Plus, Search, X} from "lucide-react";
import {Link} from "react-router-dom";
import {useAllThings} from "@/app/allThings";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {AutomationRow} from "@/features/automation/AutomationRow";
import {buildAutomationPresentationLookup} from "@/features/automation/automationPresentation";
import {isScene} from "@/features/automation/automationSwitch";
import {NewScenario} from "@/features/automation/NewScenario";
import {matchesSearch} from "@/features/devices/deviceModel";
import {ScenarioButtons} from "@/features/home/ScenarioButtons";
import type {Interaction} from "@/models/Interaction";

/** With fewer than this everything is in view anyway. */
const SEARCH_FROM = 8;

const nameOf = (interaction: Interaction) => interaction.name ?? interaction.id;

export const AutomationsPage = () => {
    const {t} = useTranslation();
    const things = useAllThings();
    const lookup = useMemo(() => buildAutomationPresentationLookup(things), [things]);
    const [creating, setCreating] = useState(false);
    const [search, setSearch] = useState("");
    const deferredSearch = useDeferredValue(search);

    const all = [...(things.interactions ?? [])].sort((a, b) => nameOf(a).localeCompare(nameOf(b)));
    const found = all.filter((entry) => matchesSearch(`${nameOf(entry)} ${entry.tags?.description ?? ""}`, deferredSearch));
    const scenes = found.filter(isScene);

    return <PageComponent
        title={t("ui_new.automation.page_title")}
        subtitle={t("ui_new.automation.page_subtitle")}
        actionButton={<PrimaryButton filled className="w-auto" aria-expanded={creating} onClick={() => setCreating(!creating)}>
            {creating ? <X size={18} aria-hidden/> : <Plus size={18} aria-hidden/>}
            {t(creating ? "ui_new.automation.new_cancel" : "ui_new.automation.new_title")}
        </PrimaryButton>}
    >
        {creating && <section aria-label={t("ui_new.automation.new_title")} className="rounded-2xl bg-surface p-5 md:p-6"><NewScenario/></section>}
        {all.length >= SEARCH_FROM && <label className="relative">
            <Search size={20} aria-hidden className="pointer-events-none absolute top-1/2 left-4 -translate-y-1/2 text-ink-soft"/>
            <Input type="search" aria-label={t("ui_new.automation.search_label")} placeholder={t("ui_new.automation.search_placeholder")} value={search} onChange={(event) => setSearch(event.target.value)} className="pl-12"/>
        </label>}
        {scenes.length > 0 && <section aria-labelledby="scenes">
            <h2 id="scenes" className="mb-3 text-lg font-semibold tracking-tight">{t("ui_new.automation.scenes")}</h2>
            <ScenarioButtons scenarios={scenes}/>
        </section>}
        {found.length > 0
            ? <section aria-labelledby="automatic">
                <h2 id="automatic" className="mb-3 text-lg font-semibold tracking-tight">{t("ui_new.automation.all")}</h2>
                <ul className="divide-y rounded-2xl bg-surface px-5 py-1">
                    {found.map((entry) => <AutomationRow key={entry.id} automation={entry} lookup={lookup}/>)}
                </ul>
            </section>
            : <p className="rounded-2xl bg-surface p-8 text-center text-ink-soft">
                {t(all.length === 0 ? "ui_new.automation.none_yet" : "ui_new.automation.none_found")}
            </p>}
        <Link to="/automation/rules" className="group flex min-h-16 items-center gap-3 rounded-2xl bg-surface px-5 py-2.5">
            <span className="min-w-0 flex-1">
                <span className="block font-semibold group-hover:underline">{t("ui_new.gateway_rules.link")}</span>
                <span className="block text-sm text-ink-soft">{t("ui_new.gateway_rules.link_hint")}</span>
            </span>
            <ChevronRight size={18} aria-hidden className="shrink-0 text-ink-soft"/>
        </Link>
    </PageComponent>;
};
