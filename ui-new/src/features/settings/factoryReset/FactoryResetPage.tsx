import {useState} from "react";
import {useTranslation} from "react-i18next";
import {AlertTriangle} from "lucide-react";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernHero, ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {useAllThingsSelect} from "@/app/allThings";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {controllerAction, findController} from "@/lib/api/controllerAction";
import {isResetConfirmed} from "@/features/settings/factoryReset/factoryReset";

export const FactoryResetPage = () => {
    const {t} = useTranslation();
    const controller = useAllThingsSelect((allThings) => findController(allThings.devices ?? {}));
    const [typed, setTyped] = useState("");
    const reset = useAction();
    const word = t("ui_new.factory_reset.confirm_word");
    const confirmed = isResetConfirmed(typed, word);

    return <PageComponent title={t("ui_new.factory_reset.page_title")} to="/settings">
        <div className="space-y-5 p-4 md:p-6">
            <ModernHero title={t("ui_new.factory_reset.page_title")} subtitle={t("ui_new.factory_reset.hero_subtitle")}/>
            <div className="flex gap-3 rounded-xl border border-red-200 bg-red-50 p-4 text-sm text-red-900 dark:border-red-900 dark:bg-slate-900 dark:text-red-200">
                <AlertTriangle size={18} className="mt-0.5 shrink-0" aria-hidden/>
                <div>
                    <div className="font-semibold">{t("ui_new.factory_reset.warning_title")}</div>
                    <p className="mt-1">{t("ui_new.factory_reset.warning_body")}</p>
                </div>
            </div>
            <ModernSection title={t("ui_new.factory_reset.confirm_title")}>
                {reset.isSuccess
                    ? <p role="status" className="text-sm text-gray-800 dark:text-slate-200">{t("ui_new.factory_reset.started")}</p>
                    : <>
                        <label className="block text-sm text-slate-700 dark:text-slate-300">
                            {t("ui_new.factory_reset.confirm_label", {word})}
                            <Input value={typed} onChange={(event) => setTyped(event.target.value)}/>
                        </label>
                        {reset.isError && <p role="alert" className="mt-3 text-sm text-red-600">{t("ui_new.factory_reset.failed")}</p>}
                        <div className="mt-4">
                            <PrimaryButton
                                filled
                                status="error"
                                disabled={!confirmed || !controller || reset.isPending}
                                onClick={() => controller && reset.mutate(actionRequest(controllerAction(controller, "FactoryReset")))}>
                                {t("ui_new.factory_reset.button")}
                            </PrimaryButton>
                        </div>
                    </>}
            </ModernSection>
        </div>
    </PageComponent>;
};
