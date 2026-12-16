import {useState} from "react";
import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {Input} from "@/components/ui/TextInput";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {invalidateAllThings, useAllThings} from "@/app/allThings";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {buildNewInteraction, isScenarioNameValid} from "@/features/automation/newScenario";

/** Creates a switched-off scenario and opens it for editing. */
export const NewScenario = () => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const allThings = useAllThings();
    const [name, setName] = useState("");
    const create = apiQueryClient.useMutation("post", "/interaction", {
        onSuccess: (created) => {
            void invalidateAllThings();
            const id = (created as {id?: string} | undefined)?.id;
            if (id) navigate(`/automation/${id}`);
        }
    });

    return <div className="flex flex-col gap-2 sm:flex-row sm:items-end">
        <label className="block flex-1 text-sm font-medium text-slate-700 dark:text-slate-300">
            {t("ui_new.automation.new_name")}
            <Input value={name} onChange={(event) => setName(event.target.value)}/>
        </label>
        <PrimaryButton status="success" filled disabled={create.isPending || !isScenarioNameValid(name)}
                       onClick={() => create.mutate({body: buildNewInteraction(name, buildCapabilityCatalog(allThings))})}>
            {t("ui_new.automation.new_create")}
        </PrimaryButton>
        {create.isError && <p className="text-sm text-red-700" role="alert">{t("ui_new.automation.new_failed")}</p>}
    </div>;
};
