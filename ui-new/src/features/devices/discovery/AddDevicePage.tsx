import {useState} from "react";
import {Link, useNavigate, useParams, useSearchParams} from "react-router-dom";
import {ChevronRight, Loader2} from "lucide-react";
import {useTranslation} from "react-i18next";
import {Choice, ChoiceList} from "@/components/ui/ChoiceList";
import {ModernSection} from "@/components/ui/ModernSurface";
import {Notice} from "@/components/ui/Notice";
import {reasonOf} from "@/lib/api/failure";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {detectedDeviceManufacturer, detectedDeviceName} from "@/features/devices/discovery/detectedDevice";
import {DeviceInclusion} from "@/features/devices/discovery/DeviceInclusion";
import type {DetectedDevice, DiscoveryFailure} from "@/features/devices/discovery/discoveryEvents";
import {useDeviceDiscovery} from "@/features/devices/discovery/useDeviceDiscovery";
import {deviceTypeOf, productOf} from "@/features/devices/wizard/catalog";
import {useInclusionData} from "@/features/devices/wizard/useInclusionData";
import {RichText} from "@/features/devices/wizard/richText";
import {useCatalog} from "@/features/devices/wizard/useCatalog";

const FailureNotice = ({failure}: {failure: DiscoveryFailure}) => {
    const {t} = useTranslation();
    return <Notice tone="alarm">
        {failure.failureCode === "MaximumNumberOfDevicesReached"
            ? t("ui_new.add_device.maximum_reached")
            : t("ui_new.add_device.discovery_failure", {device: [failure.manufacturer, failure.type].filter(Boolean).join(" ") || "?", code: failure.failureCode})}
    </Notice>;
};

/**
 * `/addDevice` in the original app: the search runs as soon as the page is open. Without a device picked
 * beforehand everything that is found is listed, with one only devices of that type.
 */
export const AddDevicePage = () => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const {deviceId} = useParams();
    const [searchParams, setSearchParams] = useSearchParams();
    const {catalog, language} = useCatalog();
    const data = useInclusionData();
    const [selected, setSelected] = useState<DetectedDevice | undefined>(undefined);
    const [cancelling, setCancelling] = useState(false);

    // The first step has an address too, so the way back out of it leads to the list again.
    const including = selected !== undefined && data !== undefined && searchParams.has("step");
    const entry = catalog?.find((candidate) => candidate.id === deviceId);
    const wantedType = entry && deviceTypeOf(entry);
    const wantedProduct = entry && productOf(entry);
    const discovery = useDeviceDiscovery({
        enabled: !including,
        ready: deviceId === undefined || (data !== undefined && catalog !== undefined),
        product: entry && data?.searches[entry.plugin],
        searchOnWhenNotFound: deviceId !== undefined,
        isWanted: (device) => (!wantedType || device.type === wantedType) && (!wantedProduct || !device.product || device.product === wantedProduct)
    });

    if (including) {
        return <DeviceInclusion
            key={selected.id}
            device={selected}
            data={data}
            language={language}
            deviceName={detectedDeviceName(data, selected, language)}
            onFailed={() => {
                discovery.reset();
                setSelected(undefined);
                setSearchParams({}, {replace: true});
            }}
            onAddAnother={() => {
                discovery.reset();
                setSelected(undefined);
                navigate("/devices/add");
            }}
        />;
    }

    const cancelSearch = cancelling && <ModernSection title={t("ui_new.add_device.cancel_title")}>
        <div className="space-y-4">
            <p>{t("ui_new.add_device.cancel_question")}</p>
            <div className="flex flex-col gap-2 sm:flex-row">
                <PrimaryButton filled onClick={() => setCancelling(false)}>{t("ui_new.add_device.cancel_no")}</PrimaryButton>
                <PrimaryButton onClick={() => navigate("/devices")}>{t("ui_new.add_device.cancel_yes")}</PrimaryButton>
            </div>
        </div>
    </ModernSection>;
    const wayBack = deviceId ? {onBack: () => setCancelling(true)} : {to: "/devices"};

    if (discovery.notFound && entry?.[language].timeout) {
        return <PageComponent title={t("ui_new.add_device.page_title")} {...wayBack}>
            {cancelSearch}
            <section className="space-y-4 rounded-2xl bg-surface p-5 md:p-6" role="alert">
                <RichText html={entry[language].timeout}/>
                <PrimaryButton filled onClick={discovery.restart}>{t("ui_new.device_wizard.next")}</PrimaryButton>
            </section>
        </PageComponent>;
    }

    return <PageComponent title={t("ui_new.add_device.page_title")} {...wayBack}>
        {cancelSearch}
        {!discovery.hasController && <Notice tone="warn">{t("ui_new.add_device.no_controller")}</Notice>}
        {discovery.error !== null && <Notice tone="alarm">
            <p>{t("ui_new.add_device.search_failed")}</p>
            <p className="mt-2 text-sm whitespace-pre-line">{reasonOf(discovery.error)}</p>
        </Notice>}
        {discovery.failures.map((failure, index) => <FailureNotice key={index} failure={failure}/>)}
        <section className="space-y-4 rounded-2xl bg-surface p-5 md:p-6">
            {data && catalog && discovery.devices.length > 0 && <>
                <h2 className="text-lg font-semibold tracking-tight">{t("ui_new.add_device.select_found")}</h2>
                <ChoiceList>
                    {[...discovery.devices].reverse().map((device) => <Choice
                        key={device.id}
                        label={detectedDeviceName(data, device, language)}
                        detail={[detectedDeviceManufacturer(catalog, device, language), device.serialNumber].filter(Boolean).join(" · ")}
                        onSelect={() => {
                            setSelected(device);
                            setSearchParams({step: "0"});
                        }}
                    />)}
                </ChoiceList>
            </>}
            {discovery.searching && <div className="flex items-center gap-3" role="status">
                <Loader2 className="animate-spin" size={20} aria-hidden/>{t("ui_new.add_device.searching")}
            </div>}
            {!discovery.searching && discovery.hasController && <>
                {discovery.devices.length === 0 && <p className="font-semibold">{t("ui_new.add_device.none_found")}</p>}
                <PrimaryButton onClick={discovery.restart}>{t("ui_new.add_device.search_again")}</PrimaryButton>
            </>}
        </section>
        {!deviceId && <Link to="/devices/add/select" className="flex min-h-12 items-center justify-between rounded-2xl bg-surface p-5 font-semibold">
            {t("ui_new.device_wizard.page_title")}<ChevronRight size={18} aria-hidden/>
        </Link>}
    </PageComponent>;
};
