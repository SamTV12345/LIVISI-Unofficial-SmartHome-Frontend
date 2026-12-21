import {useState} from "react";
import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {Input} from "@/components/ui/TextInput";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {invalidateAllThings, useAllThings} from "@/app/allThings";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {buildNewInteraction, isScenarioNameValid} from "@/features/automation/newScenario";
import {isTemplateAvailable, SCENARIO_TEMPLATES, type ScenarioTemplate} from "@/features/automation/scenarioTemplates";

/** Creates a switched-off scenario and opens it for editing. */
export const NewScenario = () => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const allThings = useAllThings();
    const [name, setName] = useState("");
    const [template, setTemplate] = useState<ScenarioTemplate>("blank");
    const catalog = buildCapabilityCatalog(allThings);
    const create = apiQueryClient.useMutation("post", "/interaction", {
        onSuccess: (created) => {
            void invalidateAllThings();
            const id = (created as {id?: string} | undefined)?.id;
            if (id) navigate(`/automation/${id}`);
        }
    });

    return <div className="flex flex-col gap-2 sm:flex-row sm:items-end">
        <label className="block min-w-0 flex-1 text-sm font-medium text-slate-700 dark:text-slate-300">
            {t("ui_new.automation.new_name")}
            <span className="mt-1 block"><Input value={name} onChange={(event) => setName(event.target.value)}/></span>
        </label>
        <label className="block text-sm font-medium text-slate-700 dark:text-slate-300">
            {t("ui_new.automation.template_label")}
            <select value={template} onChange={(event) => setTemplate(event.target.value as ScenarioTemplate)}
                    className="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm dark:border-slate-600 dark:bg-slate-900">
                {SCENARIO_TEMPLATES.filter((id) => isTemplateAvailable(id, catalog)).map((id) => (
                    <option key={id} value={id}>{t(`ui_new.automation.template_${id}`)}</option>
                ))}
            </select>
        </label>
        <PrimaryButton status="success" filled className="sm:w-auto" disabled={create.isPending || !isScenarioNameValid(name)}
                       onClick={() => create.mutate({body: buildNewInteraction(name, catalog, new Date(), template)})}>
            {t("ui_new.automation.new_create")}
        </PrimaryButton>
        {create.isError && <p className="text-sm text-red-700" role="alert">{t("ui_new.automation.new_failed")}</p>}
    </div>;
};
