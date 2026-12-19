import {useEffect, useRef, useState} from "react";
import {Link, useNavigate, useParams} from "react-router-dom";
import {Loader2, Radar, TriangleAlert} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernHero, ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {invalidateAllThings, useAllThings, useAllThingsSelect} from "@/app/allThings";
import {subscribeToSocketMessages} from "@/app/realtime/socketMessages";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {
    type DetectedDevice,
    type InclusionOutcome,
    inclusionOutcome
} from "@/features/devices/discovery/discoveryEvents";
import {useDeviceDiscovery} from "@/features/devices/discovery/useDeviceDiscovery";
import {deviceTypeOf, productOf} from "@/features/devices/wizard/catalog";
import {RichText} from "@/features/devices/wizard/richText";
import {useCatalogEntry} from "@/features/devices/wizard/useCatalog";

/** How long the controller gets to confirm a saved device, like the original app. */
export const INCLUSION_TIMEOUT_MS = 120_000;

const selectClassName = "w-full rounded-lg border border-slate-300 bg-white p-2 text-sm focus:border-cyan-300 focus:outline-none focus:ring-2 focus:ring-cyan-100 dark:border-slate-600 dark:bg-slate-950 dark:text-slate-100";

const deviceLabel = (device: DetectedDevice) =>
    device.config?.name || [device.manufacturer, device.type].filter(Boolean).join(" ") || device.id;

/**
 * What the controller reports about the inclusion of a device. Listening starts as soon as the form
 * is open, so an answer that comes before the save call has returned is not missed; the controller
 * only gets `INCLUSION_TIMEOUT_MS` once the device was saved.
 */
const useInclusionOutcome = (deviceId: string, saved: boolean) => {
    const [reported, setReported] = useState<InclusionOutcome | undefined>(undefined);
    const [timedOut, setTimedOut] = useState(false);

    useEffect(() => subscribeToSocketMessages((message) => {
        const outcome = inclusionOutcome(message, deviceId);
        if (outcome) {
            setReported(outcome);
        }
    }), [deviceId]);

    useEffect(() => {
        if (!saved) {
            return;
        }
        const timeout = setTimeout(() => setTimedOut(true), INCLUSION_TIMEOUT_MS);
        return () => clearTimeout(timeout);
    }, [saved]);

    return reported ?? (timedOut ? "timeout" : undefined);
};

const DeviceForm = ({device, onCancel, onAddAnother}: {device: DetectedDevice, onCancel: () => void, onAddAnother: () => void}) => {
    const {t} = useTranslation();
    const locations = useAllThings().locations ?? [];
    const [nameDraft, setName] = useState<string | undefined>(undefined);
    const [locationDraft, setLocation] = useState<string | undefined>(undefined);
    const [savedId, setSavedId] = useState<string | undefined>(undefined);
    const known = useAllThingsSelect((allThings) => device.id in (allThings.devices ?? {}));
    const update = apiQueryClient.useMutation("put", "/device/{id}");
    const create = apiQueryClient.useMutation("post", "/device");
    const save = known ? update : create;
    const outcome = useInclusionOutcome(device.id, savedId !== undefined);
    const refreshed = useRef(false);

    const name = nameDraft ?? device.config?.name ?? "";
    const location = locationDraft ?? locations[0]?.id ?? "";

    useEffect(() => {
        if (outcome === "included" && !refreshed.current) {
            refreshed.current = true;
            void invalidateAllThings();
        }
    }, [outcome]);

    const submit = () => {
        const body = {
            ...device,
            config: {...device.config, name},
            ...(location ? {location: "/location/" + location} : {})
        };
        const onSuccess = () => setSavedId(device.id);
        // Like the original app: a device the controller does not know yet is added, a known one is updated.
        if (known) {
            update.mutate({params: {path: {id: device.id}}, body}, {onSuccess});
        } else {
            create.mutate({body}, {onSuccess});
        }
    };

    if (savedId) {
        return <div className="space-y-3" role="status">
            {outcome === undefined && <div className="flex items-center gap-2 text-sm text-slate-700 dark:text-slate-200">
                <Loader2 className="animate-spin" size={16}/>{t("ui_new.add_device.including")}
            </div>}
            {outcome === "included" && <>
                <div className="rounded-lg border border-emerald-200 bg-emerald-50 p-3 text-sm text-emerald-800">{t("ui_new.add_device.included")}</div>
                <div className="flex flex-col gap-2 sm:flex-row">
                    <PrimaryButton filled onClick={onAddAnother}>{t("ui_new.add_device.add_another")}</PrimaryButton>
                    <Link to="/devices" className="text-sm font-semibold text-cyan-700 underline">{t("ui_new.add_device.to_devices")}</Link>
                </div>
            </>}
            {outcome === "failed" && <div className="rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700">{t("ui_new.add_device.inclusion_failed")}</div>}
            {outcome === "timeout" && <div className="rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-800">{t("ui_new.add_device.inclusion_timeout")}</div>}
        </div>;
    }

    return <div className="space-y-3">
        <label className="block text-xs font-medium text-slate-700 dark:text-slate-300">
            {t("ui_new.add_device.name")}
            <Input value={name} onChange={(event) => setName(event.target.value)}/>
        </label>
        <label className="block text-xs font-medium text-slate-700 dark:text-slate-300">
            {t("ui_new.add_device.room")}
            <select className={selectClassName} value={location} onChange={(event) => setLocation(event.target.value)}>
                {locations.map((entry) => <option key={entry.id} value={entry.id}>{entry.config.name}</option>)}
            </select>
        </label>
        {save.isError && <div className="rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700">{t("ui_new.add_device.save_failed")}</div>}
        <div className="flex flex-col gap-2 sm:flex-row">
            <PrimaryButton filled disabled={!name.trim() || save.isPending} onClick={submit}>{t("ui_new.add_device.save")}</PrimaryButton>
            <PrimaryButton status="warning" onClick={onCancel}>{t("ui_new.add_device.back")}</PrimaryButton>
        </div>
    </div>;
};

export const AddDevicePage = () => {
    const {t} = useTranslation();
    const discovery = useDeviceDiscovery();
    const navigate = useNavigate();
    const {deviceId} = useParams();
    const {entry, language} = useCatalogEntry(deviceId);
    const [selectedId, setSelectedId] = useState<string | undefined>(undefined);
    // Like the original app: after picking a device in the wizard only devices of that type are offered.
    const wantedType = entry ? deviceTypeOf(entry) : undefined;
    const wantedProduct = entry ? productOf(entry) : undefined;
    const devices = discovery.devices.filter((device) =>
        (!wantedType || device.type === wantedType) && (!wantedProduct || !device.product || device.product === wantedProduct));
    const selected = devices.find((device) => device.id === selectedId);
    const searching = discovery.active;

    return <PageComponent title={t("ui_new.add_device.page_title")} to="/devices/add">
        <div className="space-y-5 p-4 md:p-6">
            <ModernHero
                title={t("ui_new.add_device.hero_title")}
                subtitle={t("ui_new.add_device.hero_subtitle")}
                badges={[{label: t("ui_new.add_device.found_count", {count: devices.length}), icon: <Radar size={14}/>}]}
            />

            {!discovery.hasController && <div className="flex items-center gap-2 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-800">
                <TriangleAlert size={16}/>{t("ui_new.add_device.no_controller")}
            </div>}

            {selected
                ? <ModernSection title={deviceLabel(selected)} description={[selected.manufacturer, selected.type, selected.serialNumber].filter(Boolean).join(" · ")}>
                    <DeviceForm device={selected} onCancel={() => setSelectedId(undefined)} onAddAnother={() => {
                        // Like the original app: "Add another device" goes to the search without a device filter.
                        setSelectedId(undefined);
                        navigate("/devices/add/search");
                        discovery.start();
                    }}/>
                </ModernSection>
                : <ModernSection title={t("ui_new.add_device.search_title")} description={t("ui_new.add_device.search_description")}>
                    <div className="space-y-3">
                        <div className="flex flex-col gap-2 sm:flex-row">
                            <PrimaryButton filled disabled={!discovery.hasController || discovery.starting || searching} onClick={discovery.start}>
                                {t("ui_new.add_device.start")}
                            </PrimaryButton>
                            <PrimaryButton status="warning" disabled={!searching} onClick={discovery.stop}>{t("ui_new.add_device.stop")}</PrimaryButton>
                        </div>
                        {searching && <div className="flex items-center gap-2 text-sm text-slate-700 dark:text-slate-200" role="status">
                            <Loader2 className="animate-spin" size={16}/>{t("ui_new.add_device.searching")}
                        </div>}
                        {discovery.error && <div className="rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700">{t("ui_new.add_device.search_failed")}</div>}
                        {discovery.failures.map((failure, index) => <div key={index} className="rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700">
                            {t("ui_new.add_device.discovery_failure", {device: [failure.manufacturer, failure.type].filter(Boolean).join(" ") || "?", code: failure.failureCode})}
                        </div>)}
                        {discovery.notFound && devices.length === 0 && <div className="rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-800" role="alert">
                            {entry?.[language].timeout
                                ? <RichText html={entry[language].timeout}/>
                                : <>
                                    <div className="font-semibold">{t("ui_new.add_device.not_found_title")}</div>
                                    <div>{t("ui_new.add_device.not_found_hint")}</div>
                                </>}
                            <div className="mt-2"><PrimaryButton onClick={discovery.start}>{t("ui_new.add_device.search_again")}</PrimaryButton></div>
                        </div>}
                        {devices.length === 0 && !searching && <div className="rounded-lg border border-dashed border-gray-300 bg-gray-50 p-4 text-sm text-gray-500">{t("ui_new.add_device.none_found")}</div>}
                        <div className="grid gap-2 md:grid-cols-2">
                            {devices.map((device) => <button
                                key={device.id}
                                type="button"
                                onClick={() => setSelectedId(device.id)}
                                className="rounded-xl border border-gray-200 bg-white p-4 text-left transition hover:border-cyan-200 hover:bg-cyan-50/30"
                            >
                                <div className="font-semibold text-slate-900">{deviceLabel(device)}</div>
                                <div className="text-xs text-slate-500">{[device.manufacturer, device.type, device.serialNumber].filter(Boolean).join(" · ")}</div>
                            </button>)}
                        </div>
                    </div>
                </ModernSection>}
        </div>
    </PageComponent>;
};
