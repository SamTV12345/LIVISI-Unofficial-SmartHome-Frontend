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

    return <div className="mt-4 space-y-3 rounded-xl border border-red-200 bg-red-50/50 p-4">
        {!confirming && <PrimaryButton status="error" onClick={() => setConfirming(true)}>{t("ui_new.automation.delete")}</PrimaryButton>}
        {confirming && <>
            <p className="text-sm text-red-700">{t("ui_new.automation.delete_confirm")}</p>
            {remove.isError && <p className="text-sm text-red-700" role="alert">{t("ui_new.automation.delete_failed")}</p>}
            <div className="flex flex-col gap-2 sm:flex-row">
                <PrimaryButton status="error" filled disabled={remove.isPending} onClick={() => remove.mutate({params: {path: {id: interactionId}}})}>{t("ui_new.automation.delete_yes")}</PrimaryButton>
                <PrimaryButton status="warning" onClick={() => setConfirming(false)}>{t("ui_new.automation.delete_cancel")}</PrimaryButton>
            </div>
        </>}
    </div>;
};
