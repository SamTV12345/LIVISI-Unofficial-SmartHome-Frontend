import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {invalidateAllThings} from "@/app/allThings";
import type {Interaction} from "@/models/Interaction";
import {buildScenarioCopy, canCopyScenario} from "@/features/automation/copyScenario";

/** Creates a switched-off copy of a scenario and opens it. */
export const CopyScenario = ({interaction}: {interaction: Interaction}) => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const copy = apiQueryClient.useMutation("post", "/interaction", {
        onSuccess: (created) => {
            void invalidateAllThings();
            const id = (created as {id?: string} | undefined)?.id;
            if (id) navigate(`/automation/${id}`);
        }
    });

    if (!canCopyScenario(interaction)) return null;

    return <div className="mt-4 space-y-2">
        <PrimaryButton status="success" disabled={copy.isPending}
                       onClick={() => copy.mutate({body: buildScenarioCopy(interaction, t("ui_new.automation.copy_suffix"))})}>
            {t("ui_new.automation.copy")}
        </PrimaryButton>
        {copy.isError && <p className="text-sm text-alarm-text" role="alert">{t("ui_new.automation.copy_failed")}</p>}
    </div>;
};
