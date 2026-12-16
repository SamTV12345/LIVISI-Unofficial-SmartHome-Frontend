import {useMemo, useState} from "react";
import {useAllThings} from "@/app/allThings";
import {Accordion, AccordionContent, AccordionItem, AccordionTrigger} from "@/components/ui/Accordion";
import {BEWEGUNGSMELDER, BEWEGUNGSMELDER_OUTDOOR, LICHTSCHALTER, LICHTSCHALTER_2, TYPES, ZWISCHENSTECKER, ZWISCHENSTECKER_OUTDOOR} from "@/lib/FieldConstants";
import {DeviceDecider} from "@/features/devices/DeviceDecider";
import {useTranslation} from "react-i18next";
import {Device} from "@/models/Device";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernHero, ModernSection} from "@/components/ui/ModernSurface";
import {House, Layers, MapPin, Plus} from "lucide-react";
import {Link} from "react-router-dom";
import {cn} from "@/lib/utils";

export const DeviceScreen = () => {
    const [selectedTab, setSelectedTab] = useState<"location" | "type">("location");
    const allDevices = useAllThings();
    const {t} = useTranslation();

    const mappedDevicesToType = useMemo(() => {
        if (!allDevices?.devices) return undefined;
        const map = new Map<string, Device[]>();
        TYPES.forEach((type) => {
            if (type !== ZWISCHENSTECKER_OUTDOOR && type !== LICHTSCHALTER_2 && type !== BEWEGUNGSMELDER_OUTDOOR) {
                map.set(type, []);
            }
        });
        for (const devDevice of Object.values(allDevices.devices)) {
            if (devDevice.type === ZWISCHENSTECKER_OUTDOOR) {
                map.get(ZWISCHENSTECKER)?.push(devDevice);
                continue;
            }
            if (devDevice.type === LICHTSCHALTER_2) {
                map.get(LICHTSCHALTER)?.push(devDevice);
                continue;
            }
            if (devDevice.type === BEWEGUNGSMELDER_OUTDOOR) {
                map.get(BEWEGUNGSMELDER)?.push(devDevice);
                continue;
            }
            map.get(devDevice.type)?.push(devDevice);
        }
        return map;
    }, [allDevices?.devices]);

    const locationCount = allDevices?.locations?.length ?? 0;
    const deviceCount = Object.values(allDevices?.devices ?? {}).length;
    const typeCount = mappedDevicesToType ? [...mappedDevicesToType.values()].filter((devices) => devices.length > 0).length : 0;

    return <PageComponent title={t('HouseholdIdDevicesTag')}>
        <div className="space-y-5 p-4 md:p-6">
            <ModernHero
                title={t("ui_new.devices.hero_title")}
                subtitle={t("ui_new.devices.hero_subtitle")}
                actionSlot={<Link to="/devices/add" className="inline-flex items-center gap-2 rounded-lg border border-white/30 bg-white/15 px-4 py-2 text-sm font-semibold text-white transition hover:bg-white/25">
                    <Plus size={16}/>{t("ui_new.add_device.open")}
                </Link>}
                badges={[
                    {label: t("ui_new.devices.devices_count", {count: deviceCount}), icon: <House size={14}/>},
                    {label: t("ui_new.devices.rooms_count", {count: locationCount}), icon: <MapPin size={14}/>},
                    {label: t("ui_new.devices.active_types_count", {count: typeCount}), icon: <Layers size={14}/>}
                ]}
                stats={[
                    {label: t("ui_new.devices.stats_view"), value: selectedTab === "location" ? t("ui_new.devices.view_by_location") : t("ui_new.devices.view_by_type")},
                    {label: t("ui_new.devices.stats_rooms"), value: locationCount},
                    {label: t("ui_new.devices.stats_devices"), value: deviceCount},
                    {label: t("ui_new.devices.stats_types"), value: typeCount}
                ]}
            />

            <div className="inline-flex rounded-lg border border-gray-200 bg-white p-1 dark:border-slate-700 dark:bg-slate-900">
                <button
                    type="button"
                    className={cn(
                        "rounded-md px-4 py-2 text-sm font-semibold transition",
                        selectedTab === "location"
                            ? "bg-cyan-100 text-cyan-800 dark:bg-cyan-900/60 dark:text-cyan-100"
                            : "text-slate-600 hover:bg-gray-100 dark:text-slate-300 dark:hover:bg-slate-800"
                    )}
                    onClick={() => setSelectedTab("location")}
                >
                    {t("ui_new.devices.tab_location")}
                </button>
                <button
                    type="button"
                    className={cn(
                        "rounded-md px-4 py-2 text-sm font-semibold transition",
                        selectedTab === "type"
                            ? "bg-cyan-100 text-cyan-800 dark:bg-cyan-900/60 dark:text-cyan-100"
                            : "text-slate-600 hover:bg-gray-100 dark:text-slate-300 dark:hover:bg-slate-800"
                    )}
                    onClick={() => setSelectedTab("type")}
                >
                    {t("ui_new.devices.tab_type")}
                </button>
            </div>

            {selectedTab === "location" && (
                <ModernSection title={t("ui_new.devices.by_location_title")} description={t("ui_new.devices.by_location_description")}>
                    <Accordion type="multiple" className="space-y-2">
                        {allDevices?.locations?.map((location) => {
                            const matchingDevices = (location.devices ?? [])
                                .filter((deviceId) => TYPES.includes(allDevices?.devices[deviceId].type))
                                .map((deviceId) => allDevices?.devices[deviceId])
                                .filter((device): device is Device => Boolean(device));

                            return <AccordionItem key={location.id} value={location.id} className="overflow-hidden rounded-lg border border-gray-200 bg-gray-50">
                                <AccordionTrigger className="px-4 py-3 hover:no-underline">
                                    <div className="flex w-full items-center gap-2 pr-2">
                                        <span className="font-semibold text-slate-900">{location.config.name}</span>
                                        <span className="ml-auto rounded-full bg-white px-2 py-0.5 text-xs font-semibold text-slate-700">
                                            {matchingDevices.length}
                                        </span>
                                    </div>
                                </AccordionTrigger>
                                <AccordionContent className="bg-white px-3 pb-3">
                                    {matchingDevices.length === 0 && <div className="rounded-lg border border-dashed border-gray-300 bg-gray-50 p-3 text-sm text-gray-500">{t("ui_new.devices.none_in_location")}</div>}
                                    {matchingDevices.length > 0 && <div className="grid grid-cols-1 gap-3 md:grid-cols-2">{matchingDevices.map((device) => <DeviceDecider device={device} key={device.id}/>)}</div>}
                                </AccordionContent>
                            </AccordionItem>
                        })}
                    </Accordion>
                </ModernSection>
            )}

            {selectedTab === "type" && (
                <ModernSection title={t("ui_new.devices.by_type_title")} description={t("ui_new.devices.by_type_description")}>
                    <Accordion type="multiple" className="space-y-2">
                        {mappedDevicesToType && [...mappedDevicesToType.entries()].map(([key, devices]) => (
                            <AccordionItem key={key} value={key} className="overflow-hidden rounded-lg border border-gray-200 bg-gray-50">
                                <AccordionTrigger className="px-4 py-3 hover:no-underline">
                                    <div className="flex w-full items-center gap-2 pr-2">
                                        <span className="font-semibold text-slate-900">{t(key)}</span>
                                        <span className="ml-auto rounded-full bg-white px-2 py-0.5 text-xs font-semibold text-slate-700">
                                            {devices.length}
                                        </span>
                                    </div>
                                </AccordionTrigger>
                                <AccordionContent className="bg-white px-3 pb-3">
                                    {devices.length === 0 && <div className="rounded-lg border border-dashed border-gray-300 bg-gray-50 p-3 text-sm text-gray-500">{t("ui_new.devices.none_of_type")}</div>}
                                    {devices.length > 0 && <div className="grid grid-cols-1 gap-3 md:grid-cols-2">{devices.map((device) => <DeviceDecider device={device} key={device.id}/>)}</div>}
                                </AccordionContent>
                            </AccordionItem>
                        ))}
                    </Accordion>
                </ModernSection>
            )}
        </div>
    </PageComponent>
}
