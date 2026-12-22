import {useState, useTransition} from "react";
import {Check} from "lucide-react";
import {useTranslation} from "react-i18next";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {cn} from "@/lib/utils";
import type {Interaction} from "@/models/Interaction";

const ScenarioButton = ({scenario}: {scenario: Interaction}) => {
    const {t} = useTranslation();
    const trigger = apiQueryClient.useMutation("post", "/interaction/{id}/trigger");
    const [pending, startTransition] = useTransition();
    const [result, setResult] = useState<"done" | "failed">();

    const run = () => startTransition(async () => {
        try {
            await trigger.mutateAsync({params: {path: {id: scenario.id}}});
            setResult("done");
        } catch {
            setResult("failed");
        }
    });

    return <button type="button" disabled={pending} aria-busy={pending} onClick={run} className={cn(
        "inline-flex min-h-12 items-center gap-2 rounded-xl border border-line-strong bg-surface px-5 font-semibold disabled:opacity-60",
        result === "failed" && "border-alarm-text text-alarm-text"
    )}>
        {result === "done" && <Check size={18} aria-hidden/>}
        {scenario.name}
        <span role="status" className={result === "failed" ? "font-normal" : "sr-only"}>
            {result && t(result === "done" ? "ui_new.home.scenario_done" : "ui_new.home.scenario_failed")}
        </span>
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
