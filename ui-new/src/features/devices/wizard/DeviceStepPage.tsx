import {useNavigate, useParams} from "react-router-dom";
import {Loader2, TriangleAlert} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {RichText} from "@/features/devices/wizard/richText";
import {useCatalogEntry} from "@/features/devices/wizard/useCatalog";

/** The pages before the search (`predetection` in the original app): how to put the device into pairing mode. */
export const DeviceStepPage = () => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const {deviceId, step} = useParams();
    const {entry, language, loading} = useCatalogEntry(deviceId);
    const index = Number(step ?? "0");

    if (loading) {
        return <PageComponent title={t("ui_new.device_wizard.page_title")} to="/devices/add"><div className="p-6"><Loader2 className="animate-spin"/></div></PageComponent>;
    }
    const text = entry?.[language];
    const page = text?.pages[index];
    if (!entry || !text || !page) {
        return <PageComponent title={t("ui_new.device_wizard.page_title")} to="/devices/add">
            <div className="p-6 text-sm text-slate-600">{t("ui_new.device_wizard.unknown_device")}</div>
        </PageComponent>;
    }

    const last = index >= text.pages.length - 1;
    const next = () => navigate(last ? `/devices/add/${entry.id}/search` : `/devices/add/${entry.id}/step/${index + 1}`);

    return <PageComponent
        title={t("ui_new.device_wizard.integrate", {device: `${entry.en.manufacturer ? text.manufacturer : ""} ${text.name}`.trim()})}
        to={index > 0 ? `/devices/add/${entry.id}/step/${index - 1}` : `/devices/add/${entry.id}`}
    >
        <div className="space-y-5 p-4 md:p-6">
            <ModernSection title={t("ui_new.device_wizard.step_of", {step: index + 1, count: text.pages.length})}>
                {"html" in page
                    ? <RichText html={page.html}/>
                    : <div className="flex items-start gap-2 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-800" role="alert">
                        <TriangleAlert size={16} className="mt-0.5 shrink-0"/>
                        <span>{t("ui_new.device_wizard.custom_step", {page: page.custom})}</span>
                    </div>}
                <div className="mt-4">
                    <PrimaryButton filled onClick={next}>{t("ui_new.device_wizard.next")}</PrimaryButton>
                </div>
            </ModernSection>
        </div>
    </PageComponent>;
};
