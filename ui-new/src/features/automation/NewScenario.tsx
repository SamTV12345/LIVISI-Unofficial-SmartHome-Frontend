import {useActionState} from "react";
import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {Notice} from "@/components/ui/Notice";
import {SubmitButton} from "@/components/ui/SubmitButton";
import {FIELD, Input} from "@/components/ui/TextInput";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {invalidateAllThings, useAllThings} from "@/app/allThings";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {buildNewInteraction, isScenarioNameValid} from "@/features/automation/newScenario";
import {isTemplateAvailable, SCENARIO_TEMPLATES, type ScenarioTemplate} from "@/features/automation/scenarioTemplates";
import {cn} from "@/lib/utils";

type FailedDraft = {name: string, template: ScenarioTemplate};

/** Creates a switched-off scenario and opens it for editing. */
export const NewScenario = () => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const catalog = buildCapabilityCatalog(useAllThings());
    const create = apiQueryClient.useMutation("post", "/interaction");

    // The state is what was typed when it failed, so that nobody has to type it again.
    const [failed, submit] = useActionState<FailedDraft | undefined, FormData>(async (_previous, form) => {
        const draft = {name: String(form.get("name")), template: String(form.get("template")) as ScenarioTemplate};
        if (!isScenarioNameValid(draft.name)) return undefined;
        try {
            const created = await create.mutateAsync({body: buildNewInteraction(draft.name, catalog, new Date(), draft.template)});
            void invalidateAllThings();
            const id = (created as {id?: string} | undefined)?.id;
            if (id) void navigate(`/automation/${id}`);
            return undefined;
        } catch {
            return draft;
        }
    }, undefined);

    return <form key={failed && `${failed.name}|${failed.template}`} action={submit} className="flex flex-col gap-3 sm:flex-row sm:flex-wrap sm:items-end">
        <label className="flex min-w-0 flex-1 flex-col gap-1 text-sm text-ink-soft">
            {t("ui_new.automation.new_name")}
            <Input name="name" defaultValue={failed?.name} required pattern=".*\S.*"/>
        </label>
        <label className="flex flex-col gap-1 text-sm text-ink-soft">
            {t("ui_new.automation.template_label")}
            <select name="template" defaultValue={failed?.template ?? "blank"} className={cn(FIELD, "text-base")}>
                {SCENARIO_TEMPLATES.filter((id) => isTemplateAvailable(id, catalog)).map((id) => (
                    <option key={id} value={id}>{t(`ui_new.automation.template_${id}`)}</option>
                ))}
            </select>
        </label>
        <SubmitButton className="sm:w-auto">{t("ui_new.automation.new_create")}</SubmitButton>
        {failed && <Notice tone="alarm" className="basis-full">{t("ui_new.automation.new_failed")}</Notice>}
    </form>;
};
