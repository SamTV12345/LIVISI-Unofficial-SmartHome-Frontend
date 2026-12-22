import {PageComponent} from "@/components/ui/PageComponent";
import {ModernSection} from "@/components/ui/ModernSurface";
import {CheckCircle2, Globe, Smartphone} from "lucide-react";
import {useTranslation} from "react-i18next";

export const MobileAccessScreen = () => {
    const {t} = useTranslation();
    return <PageComponent title={t("ui_new.mobile_access.title")} to="/services" subtitle={t("ui_new.mobile_access.subtitle")}>
        <div className="space-y-5">
            <ModernSection title={t("ui_new.mobile_access.description_title")} description={t("ui_new.mobile_access.description_subtitle")} icon={<Smartphone size={18}/>}>
                <div className="space-y-2 text-sm text-ink">
                    <p>{t("ui_new.mobile_access.description_p1")}</p>
                    <p>{t("ui_new.mobile_access.description_p2")}</p>
                </div>
            </ModernSection>

            <ModernSection title={t("ui_new.mobile_access.features_title")} description={t("ui_new.mobile_access.features_subtitle")} icon={<Globe size={18}/>}>
                <div className="grid grid-cols-1 gap-2 md:grid-cols-2">
                    {[
                        t("ui_new.mobile_access.feature_secure_access"),
                        t("ui_new.mobile_access.feature_realtime_status"),
                        t("ui_new.mobile_access.feature_mobile_control"),
                        t("ui_new.mobile_access.feature_no_extra_cost")
                    ].map((entry) => (
                        <div key={entry} className="inline-flex items-center gap-2 rounded-lg border border-line bg-surface-soft px-3 py-2 text-sm text-ink">
                            <CheckCircle2 size={14} className="text-ok-ink"/>
                            {entry}
                        </div>
                    ))}
                </div>
            </ModernSection>
        </div>
    </PageComponent>
}
