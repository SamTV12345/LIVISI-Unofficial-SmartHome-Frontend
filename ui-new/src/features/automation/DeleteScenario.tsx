import {useState} from "react";
import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {invalidateAllThings, patchAllThings} from "@/app/allThings";

/** Deletes a scenario for good, after a second confirmation. */
export const DeleteScenario = ({interactionId}: {interactionId: string}) => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const [confirming, setConfirming] = useState(false);
    const remove = apiQueryClient.useMutation("delete", "/interaction/{id}", {
        onSuccess: () => {
            patchAllThings((current) => ({
                ...current,
                interactions: (current.interactions ?? []).filter((entry) => entry.id !== interactionId)
            }));
            void invalidateAllThings();
            navigate("/automation");
        }
    });

    return <div className="space-y-3 rounded-2xl bg-surface p-5 md:p-6">
        {!confirming && <PrimaryButton status="error" onClick={() => setConfirming(true)}>{t("ui_new.automation.delete")}</PrimaryButton>}
        {confirming && <>
            <p className="text-sm text-alarm-text">{t("ui_new.automation.delete_confirm")}</p>
            {remove.isError && <p className="text-sm text-alarm-text" role="alert">{t("ui_new.automation.delete_failed")}</p>}
            <div className="flex flex-col gap-2 sm:flex-row">
                <PrimaryButton status="error" filled disabled={remove.isPending} onClick={() => remove.mutate({params: {path: {id: interactionId}}})}>{t("ui_new.automation.delete_yes")}</PrimaryButton>
                <PrimaryButton status="warning" onClick={() => setConfirming(false)}>{t("ui_new.automation.delete_cancel")}</PrimaryButton>
            </div>
        </>}
    </div>;
};
