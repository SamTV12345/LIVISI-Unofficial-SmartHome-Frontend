import {useNavigate, useParams} from "react-router-dom";
import {Loader2} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {CatalogPageView} from "@/features/devices/wizard/CatalogPageView";
import {useCatalogEntry, useStepsBeforeSearch} from "@/features/devices/wizard/useCatalog";

/** The pages before the search (`predetection` in the original app): how to put the device into pairing mode. */
export const DeviceStepPage = () => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const {deviceId, step} = useParams();
    const {entry, language, loading} = useCatalogEntry(deviceId);
    const pages = useStepsBeforeSearch(entry, language);
    const index = Number(step ?? "0");

    if (loading) {
        return <PageComponent title={t("ui_new.device_wizard.page_title")} to="/devices/add/select"><div className="p-6"><Loader2 className="animate-spin"/></div></PageComponent>;
    }
    const text = entry?.[language];
    const page = pages[index];
    if (!entry || !text || !page) {
        return <PageComponent title={t("ui_new.device_wizard.page_title")} to="/devices/add/select">
            <div className="p-6 text-sm text-ink-soft">{t("ui_new.device_wizard.unknown_device")}</div>
        </PageComponent>;
    }

    const goTo = (target: number) =>
        navigate(target >= pages.length ? `/devices/add/${entry.id}/search` : `/devices/add/${entry.id}/step/${target}`);

    return <PageComponent
        title={t("ui_new.device_wizard.integrate", {device: `${entry.en.manufacturer ? text.manufacturer : ""} ${text.name}`.trim()})}
        subtitle={t("ui_new.device_wizard.step_of", {step: index + 1, count: pages.length})}
        to={index > 0 ? `/devices/add/${entry.id}/step/${index - 1}` : `/devices/add/${entry.id}`}
    >
        <CatalogPageView
            key={index}
            page={page}
            deviceId=""
            refused={false}
            onChange={() => undefined}
            onNext={(count = 1) => goTo(index + count)}
            onFinish={() => goTo(pages.length)}
        />
    </PageComponent>;
};
