import {useState, useTransition} from "react";
import {Check} from "lucide-react";
import {useTranslation} from "react-i18next";
import {apiQueryClient} from "@/lib/api/openapiClient";
import type {Interaction} from "@/models/Interaction";

const ScenarioButton = ({scenario}: {scenario: Interaction}) => {
    const {t} = useTranslation();
    const trigger = apiQueryClient.useMutation("post", "/interaction/{id}/trigger", {meta: {failed: t("ui_new.home.scenario_failed")}});
    const [pending, startTransition] = useTransition();
    const [done, setDone] = useState(false);

    const run = () => startTransition(async () => {
        try {
            await trigger.mutateAsync({params: {path: {id: scenario.id}}});
            setDone(true);
        } catch {
            setDone(false);
        }
    });

    return <button type="button" disabled={pending} aria-busy={pending} onClick={run} className="inline-flex min-h-12 items-center gap-2 rounded-xl border border-line-strong bg-surface px-5 font-semibold disabled:opacity-60">
        {done && <Check size={18} aria-hidden/>}
        {scenario.name}
        <span role="status" className="sr-only">{done && t("ui_new.home.scenario_done")}</span>
    </button>;
};

/** Scenarios to start with one tap. */
export const ScenarioButtons = ({scenarios}: {scenarios: Interaction[]}) => {
    const {t} = useTranslation();
    if (scenarios.length === 0) return null;
    return <div role="group" aria-label={t("ui_new.home.scenarios")} className="flex flex-wrap gap-2.5">
        {scenarios.map((scenario) => <ScenarioButton key={scenario.id} scenario={scenario}/>)}
    </div>;
};
