import {useOptimistic, useState, useTransition} from "react";
import {Link} from "react-router-dom";
import {Play} from "lucide-react";
import {useTranslation} from "react-i18next";
import {patchAllThings} from "@/app/allThings";
import {queryClient} from "@/app/queryClient";
import {Switch} from "@/components/ui/Switch";
import {summarizeInteraction, type AutomationPresentationLookup} from "@/features/automation/automationPresentation";
import {canSwitchAutomation, isAutomationOn, withAutomationSwitched} from "@/features/automation/automationSwitch";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {cn} from "@/lib/utils";
import type {Interaction} from "@/models/Interaction";

type AutomationRowProps = {
    automation: Interaction,
    lookup: AutomationPresentationLookup
};

const remember = (saved: Interaction) => {
    queryClient.setQueryData(apiQueryClient.queryOptions("get", "/interaction/{id}", {params: {path: {id: saved.id}}}).queryKey, saved);
    patchAllThings((current) => ({
        ...current,
        interactions: (current.interactions ?? []).map((entry) => entry.id === saved.id ? saved : entry)
    }));
};

/** What is left of a device that is gone; nobody can read that. */
const BARE_ID = /^[0-9a-f]{16,}/;

/** What the user wrote about it, or what its first rule does. */
const useDescription = ({automation, lookup}: AutomationRowProps): string => {
    const {t} = useTranslation();
    const written = automation.tags?.description?.trim();
    if (written) return written;
    const {rulePreviews: [first, ...others]} = summarizeInteraction(automation, lookup);
    if (!first) return t("ui_new.automation.no_action");
    const words = (chips: string[]) => chips.map((chip) => BARE_ID.test(chip) ? t("ui_new.automation.missing_device") : chip).join(", ");
    const rule = `${words(first.whenChips) || t("ui_new.automation.no_trigger")} → ${words(first.thenChips) || t("ui_new.automation.no_action")}`;
    return others.length > 0 ? `${rule} ${t("ui_new.automation.more_rules", {count: others.length})}` : rule;
};

/** An automation in the list: opens on a tap, runs at once, or is switched on and off. */
export const AutomationRow = ({automation, lookup}: AutomationRowProps) => {
    const {t} = useTranslation();
    const description = useDescription({automation, lookup});
    const save = apiQueryClient.useMutation("put", "/interaction/{id}", {meta: {failed: t("ui_new.automation.save_failed")}});
    const trigger = apiQueryClient.useMutation("post", "/interaction/{id}/trigger", {meta: {failed: t("ui_new.automation.trigger_failed")}});
    const [on, showOn] = useOptimistic(isAutomationOn(automation));
    const [pending, startTransition] = useTransition();
    const [started, setStarted] = useState(false);
    const name = automation.name ?? automation.id;
    const path = {params: {path: {id: automation.id}}};

    const turn = (next: boolean) => startTransition(async () => {
        showOn(next);
        setStarted(false);
        const switched = withAutomationSwitched(automation, next);
        try {
            await save.mutateAsync({...path, body: switched});
            remember(switched);
        } catch {
            // Told by a toast; thrown on, it would end in the error page.
        }
    });
    const run = () => startTransition(async () => {
        try {
            await trigger.mutateAsync(path);
            setStarted(true);
        } catch {
            setStarted(false);
        }
    });

    return <li className="flex items-center gap-2 py-3.5 sm:gap-4">
        <Link to={`/automation/${automation.id}`} className="group min-w-0 flex-1">
            <span className={cn("block font-semibold group-hover:underline", !on && "text-ink-soft")}>{name}</span>
            <span className="line-clamp-2 text-sm text-ink-soft">{description}</span>
        </Link>
        {started && <span role="status" className="text-right text-sm font-semibold text-ok-ink">{t("ui_new.automation.trigger_success")}</span>}
        <button type="button" disabled={pending} onClick={run} aria-label={t("ui_new.automation.run_now", {name})} title={t("ui_new.automation.execute_now")} className="grid size-11 shrink-0 place-items-center rounded-xl text-ink-soft hover:bg-surface-soft hover:text-ink disabled:opacity-50">
            <Play size={20} aria-hidden/>
        </button>
        <Switch
            label={t("ui_new.automation.switch_label", {name})}
            checked={on}
            disabled={pending || !canSwitchAutomation(automation)}
            onChange={turn}
        />
    </li>;
};
