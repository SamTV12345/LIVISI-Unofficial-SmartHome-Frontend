import {useState} from "react";
import {Link, useNavigate, useParams} from "react-router-dom";
import {Loader2} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {driverState, productOf} from "@/features/devices/wizard/catalog";
import {RichText} from "@/features/devices/wizard/richText";
import {useCatalogEntry} from "@/features/devices/wizard/useCatalog";

/** `/deviceIntro/...` in the original app: what the device is, the driver check and "Add now". */
export const DeviceIntroPage = () => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const {deviceId} = useParams();
    const {entry, language, loading} = useCatalogEntry(deviceId);
    const products = apiQueryClient.useQuery("get", "/product");
    const install = apiQueryClient.useMutation("post", "/product/{product_type}/install");
    const [installed, setInstalled] = useState(false);

    if (loading) {
        return <PageComponent title={t("ui_new.device_wizard.page_title")} to="/devices/add"><div className="p-6"><Loader2 className="animate-spin"/></div></PageComponent>;
    }
    if (!entry) {
        return <PageComponent title={t("ui_new.device_wizard.page_title")} to="/devices/add">
            <div className="p-6 text-sm text-slate-600">{t("ui_new.device_wizard.unknown_device")}</div>
        </PageComponent>;
    }

    const text = entry[language];
    const product = productOf(entry);
    const needsDriver = !installed && driverState(products.data, product) === "missing";
    const firstStep = text.pages.length > 0 ? `/devices/add/${entry.id}/step/0` : `/devices/add/${entry.id}/search`;

    const installDriver = () => {
        if (product) {
            install.mutate({params: {path: {product_type: product}}}, {
                onSuccess: () => {
                    setInstalled(true);
                    void products.refetch();
                }
            });
        }
    };

    return <PageComponent title={`${text.name} ${text.manufacturer}`.trim()} to="/devices/add">
        <div className="space-y-5 p-4 md:p-6">
            <ModernSection title={text.name} description={text.manufacturer}>
                <RichText html={text.intro}/>
                {needsDriver && <div className="mt-4 space-y-3 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-800" role="alert">
                    <div>{t("ui_new.device_wizard.driver_needed")}</div>
                    {install.isError && <div className="text-red-700">{t("ui_new.device_wizard.driver_failed")}</div>}
                    <PrimaryButton filled disabled={install.isPending} onClick={installDriver}>
                        {install.isPending ? t("ui_new.device_wizard.driver_installing") : t("ui_new.device_wizard.driver_install")}
                    </PrimaryButton>
                </div>}
                {installed && <div className="mt-4 rounded-lg border border-emerald-200 bg-emerald-50 p-3 text-sm text-emerald-800" role="status">
                    {t("ui_new.device_wizard.driver_installed")}
                </div>}
                <div className="mt-4 flex flex-col gap-2 sm:flex-row">
                    <PrimaryButton filled disabled={needsDriver} onClick={() => navigate(firstStep)}>{t("ui_new.device_wizard.add_now")}</PrimaryButton>
                    <Link to="/devices/add" className="self-center text-sm font-semibold text-cyan-700 underline">{t("ui_new.add_device.back")}</Link>
                </div>
            </ModernSection>
        </div>
    </PageComponent>;
};
