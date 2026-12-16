import {useEffect, useRef, useState} from "react";
import {Link} from "react-router-dom";
import {Loader2, Radar, TriangleAlert} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernHero, ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {invalidateAllThings, useAllThings} from "@/app/allThings";
import {subscribeToSocketMessages} from "@/app/realtime/socketMessages";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {
    type DetectedDevice,
    type InclusionOutcome,
    inclusionOutcome
} from "@/features/devices/discovery/discoveryEvents";
import {useDeviceDiscovery} from "@/features/devices/discovery/useDeviceDiscovery";

/** How long the controller gets to confirm a saved device, like the original app. */
export const INCLUSION_TIMEOUT_MS = 120_000;

const selectClassName = "w-full rounded-lg border border-slate-300 bg-white p-2 text-sm focus:border-cyan-300 focus:outline-none focus:ring-2 focus:ring-cyan-100 dark:border-slate-600 dark:bg-slate-950 dark:text-slate-100";

const deviceLabel = (device: DetectedDevice) =>
    device.config?.name || [device.manufacturer, device.type].filter(Boolean).join(" ") || device.id;

/** Waits for the controller to confirm the saved device (or to report that it could not be included). */
const useInclusionOutcome = (deviceId: string | undefined) => {
    const [result, setResult] = useState<{deviceId: string, outcome: InclusionOutcome | "timeout"} | undefined>(undefined);

    useEffect(() => {
        if (!deviceId) {
            return;
        }
        const timeout = setTimeout(() => setResult({deviceId, outcome: "timeout"}), INCLUSION_TIMEOUT_MS);
        const unsubscribe = subscribeToSocketMessages((message) => {
            const outcome = inclusionOutcome(message, deviceId);
            if (outcome) {
                setResult({deviceId, outcome});
            }
        });
        return () => {
            clearTimeout(timeout);
            unsubscribe();
        };
    }, [deviceId]);

    return result?.deviceId === deviceId ? result?.outcome : undefined;
};

const DeviceForm = ({device, onCancel}: {device: DetectedDevice, onCancel: () => void}) => {
    const {t} = useTranslation();
    const locations = useAllThings().locations ?? [];
    const [nameDraft, setName] = useState<string | undefined>(undefined);
    const [locationDraft, setLocation] = useState<string | undefined>(undefined);
    const [savedId, setSavedId] = useState<string | undefined>(undefined);
    const save = apiQueryClient.useMutation("put", "/device/{id}");
    const outcome = useInclusionOutcome(savedId);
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
        save.mutate({params: {path: {id: device.id}}, body}, {onSuccess: () => setSavedId(device.id)});
    };

    if (savedId) {
        return <div className="space-y-3" role="status">
            {outcome === undefined && <div className="flex items-center gap-2 text-sm text-slate-700 dark:text-slate-200">
                <Loader2 className="animate-spin" size={16}/>{t("ui_new.add_device.including")}
            </div>}
            {outcome === "included" && <>
                <div className="rounded-lg border border-emerald-200 bg-emerald-50 p-3 text-sm text-emerald-800">{t("ui_new.add_device.included")}</div>
                <Link to="/devices" className="text-sm font-semibold text-cyan-700 underline">{t("ui_new.add_device.to_devices")}</Link>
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
    const [selectedId, setSelectedId] = useState<string | undefined>(undefined);
    const selected = discovery.devices.find((device) => device.id === selectedId);
    const searching = discovery.active;

    return <PageComponent title={t("ui_new.add_device.page_title")} to="/devices">
        <div className="space-y-5 p-4 md:p-6">
            <ModernHero
                title={t("ui_new.add_device.hero_title")}
                subtitle={t("ui_new.add_device.hero_subtitle")}
                badges={[{label: t("ui_new.add_device.found_count", {count: discovery.devices.length}), icon: <Radar size={14}/>}]}
            />

            {!discovery.hasController && <div className="flex items-center gap-2 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-800">
                <TriangleAlert size={16}/>{t("ui_new.add_device.no_controller")}
            </div>}

            {selected
                ? <ModernSection title={deviceLabel(selected)} description={[selected.manufacturer, selected.type, selected.serialNumber].filter(Boolean).join(" · ")}>
                    <DeviceForm device={selected} onCancel={() => setSelectedId(undefined)}/>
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
                        {discovery.devices.length === 0 && !searching && <div className="rounded-lg border border-dashed border-gray-300 bg-gray-50 p-4 text-sm text-gray-500">{t("ui_new.add_device.none_found")}</div>}
                        <div className="grid gap-2 md:grid-cols-2">
                            {discovery.devices.map((device) => <button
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
