import {Suspense, useMemo} from "react";
import {useNavigate} from "react-router-dom";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {ModernHero, ModernSection} from "@/components/ui/ModernSurface";
import {Activity, Blocks, Cpu, DatabaseBackup, HardDrive, House, KeyRound, LogOut, Mail, MapPin, MemoryStick, Network, RotateCcw, Router, Settings2, Shield, Wifi} from "lucide-react";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {clearAuthorizationHeader} from "@/lib/api/authHeaderStore";
import {useTranslation} from "react-i18next";
import {BellRing, Home, ListChecks} from "lucide-react";
import {useControllerDiagnostics} from "@/features/settings/useControllerDiagnostics";

const clampPercent = (value: number) => Math.min(100, Math.max(0, value));

const SettingsPageContent = () => {
    const navigate = useNavigate();
    const {t} = useTranslation();
    const {data: usbStorage} = apiQueryClient.useSuspenseQuery("get", "/usb_storage");
    const diagnostics = useControllerDiagnostics();

    const diagnosticTiles = useMemo(() => {
        const candidates = [
            {label: t("ui_new.controller.cpu", {defaultValue: "CPU"}), value: diagnostics?.cpu, icon: <Cpu size={18}/>},
            {label: t("ui_new.controller.memory", {defaultValue: "RAM"}), value: diagnostics?.memory, icon: <MemoryStick size={18}/>},
            {label: t("ui_new.controller.disk", {defaultValue: "Disk"}), value: diagnostics?.disk, icon: <HardDrive size={18}/>}
        ];
        return candidates.filter((tile): tile is typeof tile & {value: number} => typeof tile.value === "number");
    }, [diagnostics, t]);

    const settingsCards = useMemo(() => [
        {title: t("ui_new.settings.card_general"), to: "/settings/general", icon: <Home size={18}/>},
        {title: t("ui_new.settings.card_device_drivers"), to: "/settings/deviceDrivers", icon: <Settings2 size={18}/>},
        {title: t("ui_new.settings.card_device_locations"), to: "/settings/deviceLocations", icon: <MapPin size={18}/>},
        {title: t("ui_new.settings.card_network"), to: "/settings/network", icon: <Network size={18}/>},
        {title: t("ui_new.lan.title"), to: "/settings/lan", icon: <Router size={18}/>},
        {title: t("ui_new.wlan.title"), to: "/settings/wlan", icon: <Wifi size={18}/>},
        {title: t("ui_new.settings.card_email"), to: "/settings/email", icon: <Mail size={18}/>},
        {title: t("ui_new.settings.card_matter"), to: "/settings/matter", icon: <Blocks size={18}/>},
        {title: t("ui_new.settings.card_homekit"), to: "/settings/homekit", icon: <House size={18}/>},
        {title: t("ui_new.settings.card_restore"), to: "/settings/restore", icon: <DatabaseBackup size={18}/>},
        {title: t("ui_new.settings.card_device_keys"), to: "/settings/keys", icon: <KeyRound size={18}/>},
        {title: t("ui_new.settings.card_factory_reset"), to: "/settings/factory-reset", icon: <RotateCcw size={18}/>},
        {title: t("ui_new.settings.card_sentry"), to: "/settings/sentry", icon: <BellRing size={18}/>},
        {title: t("ui_new.settings.card_events"), to: "/settings/events", icon: <ListChecks size={18}/>},
        {title: t("ui_new.settings.card_imprint"), to: "/settings/imprint", icon: <Shield size={18}/>}
    ], [t]);

    const logout = () => {
        localStorage.removeItem("auth");
        sessionStorage.removeItem("auth");
        clearAuthorizationHeader();
        navigate("/logincom");
    };

    const unmount = apiQueryClient.useMutation("get", "/unmount", {
        onSuccess: () => {
            queryClient.setQueryData(apiQueryClient.queryOptions("get", "/usb_storage").queryKey, {external_storage: false});
        }
    });
    const unmountUSBStorage = () => unmount.mutate({});

    return <PageComponent title={t("ui_new.settings.page_title")}>
        <div className="space-y-5 p-4 md:p-6">
            <ModernHero
                title={t("ui_new.settings.hero_title")}
                subtitle={t("ui_new.settings.hero_subtitle")}
                badges={[
                    {label: t("ui_new.settings.areas_count", {count: settingsCards.length}), icon: <Settings2 size={14}/>},
                    {label: usbStorage?.external_storage ? t("ui_new.settings.usb_connected") : t("ui_new.settings.no_usb"), icon: <HardDrive size={14}/>}
                ]}
                stats={[
                    {label: t("ui_new.settings.stats_areas"), value: settingsCards.length},
                    {label: "USB", value: usbStorage?.external_storage ? t("ui_new.common.connected") : t("ui_new.common.not_connected")},
                    {label: t("ui_new.settings.stats_network"), value: t("ui_new.settings.configurable")},
                    {label: t("ui_new.settings.stats_session"), value: t("ui_new.common.active")}
                ]}
            />

            {diagnosticTiles.length > 0 && (
                <ModernSection
                    title={t("ui_new.controller.title", {defaultValue: "Controller"})}
                    description={t("ui_new.controller.description", {defaultValue: "System load of the SmartHome Controller"})}
                    icon={<Activity size={16}/>}
                >
                    <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
                        {diagnosticTiles.map((tile) => (
                            <div key={tile.label} className="rounded-xl border border-gray-200 bg-white p-4 dark:border-slate-700 dark:bg-slate-900">
                                <div className="inline-flex items-center gap-2 text-sm text-cyan-700">{tile.icon}{tile.label}</div>
                                <div className="mt-2 text-lg font-semibold text-gray-900 dark:text-slate-100">{Math.round(tile.value)} %</div>
                                <div className="mt-2 h-1.5 rounded-full bg-gray-100 dark:bg-slate-700">
                                    <div
                                        className="h-1.5 rounded-full bg-cyan-600"
                                        style={{width: `${clampPercent(tile.value)}%`}}
                                    />
                                </div>
                            </div>
                        ))}
                    </div>
                </ModernSection>
            )}

            <ModernSection title={t("ui_new.settings.section_areas")} description={t("ui_new.settings.section_areas_description")}>
                <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                    {settingsCards.map((card) => (
                        <button
                            key={card.title}
                            type="button"
                            onClick={() => navigate(card.to)}
                            className="rounded-xl border border-gray-200 bg-white p-4 text-left transition hover:-translate-y-[1px] hover:border-cyan-200 hover:bg-cyan-50/30"
                        >
                            <div className="inline-flex items-center gap-2 text-sm text-cyan-700">{card.icon}{card.title}</div>
                            <div className="mt-2 text-xs text-slate-500">{t("ui_new.settings.open")}</div>
                        </button>
                    ))}
                </div>
            </ModernSection>

            <ModernSection title={t("ui_new.settings.system_actions_title")} description={t("ui_new.settings.system_actions_description")}>
                <div className="grid grid-cols-1 gap-2 md:grid-cols-2">
                    <PrimaryButton
                        disabled={!usbStorage?.external_storage}
                        filled
                        onClick={() => usbStorage?.external_storage && unmountUSBStorage()}
                    >
                        <span className="inline-flex items-center gap-2"><HardDrive size={14}/> {t("ui_new.settings.eject_usb")}</span>
                    </PrimaryButton>
                    <PrimaryButton filled status="error" onClick={logout}>
                        <span className="inline-flex items-center gap-2"><LogOut size={14}/> {t("ui_new.settings.logout")}</span>
                    </PrimaryButton>
                </div>
            </ModernSection>
        </div>
    </PageComponent>;
};

export const SettingsPage = () => {
    return (
        <Suspense fallback={<PageSkeleton cards={8}/>}>
            <SettingsPageContent/>
        </Suspense>
    );
};
