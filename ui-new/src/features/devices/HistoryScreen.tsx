import {useState} from "react";
import {useParams} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {FIELD} from "@/components/ui/TextInput";
import {useAllThings} from "@/app/allThings";
import {CapabilityHistory} from "@/features/devices/CapabilityHistory";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";

/** Only what is a number can be drawn. */
const numericCapabilities = (device: Device) => {
    const numericIds = new Set(
        (device.capabilityState ?? [])
            .filter((capability) => Object.values(capability.state ?? {}).some((state) => typeof (state as {value?: unknown})?.value === "number"))
            .map((capability) => capability.id)
    );
    return (device.capabilityData ?? []).filter((capability) => numericIds.has(capability.id));
};

export const HistoryScreen = () => {
    const {t} = useTranslation();
    const {deviceId = ""} = useParams<{deviceId: string}>();
    const device = useAllThings().devices?.[deviceId];
    const [selectedType, setSelectedType] = useState<string>();

    if (!device) {
        return <PageComponent title={t("ui_new.history.title")} to="/devices"><p className="text-ink-soft">{t("ui_new.device_detail.not_found")}</p></PageComponent>;
    }
    const capabilities = numericCapabilities(device);
    const selected = capabilities.find((capability) => capability.type === selectedType) ?? capabilities[0];
    const nameOf = (capability: typeof capabilities[number]) => capability.config?.name ?? capability.type;

    return <PageComponent title={device.config.name} subtitle={t("ui_new.history.title")} to={`/devices/${device.id}`}>
        {!selected && <p className="rounded-2xl bg-surface p-8 text-center text-ink-soft">{t("ui_new.history.no_capabilities")}</p>}
        {selected && <>
            <label className="flex max-w-sm flex-col gap-1 text-sm text-ink-soft">
                {t("ui_new.history.capability")}
                <select value={selected.type} onChange={(event) => setSelectedType(event.target.value)} className={cn(FIELD, "text-base")}>
                    {capabilities.map((capability) => <option key={capability.id} value={capability.type}>{nameOf(capability)}</option>)}
                </select>
            </label>
            <section className="rounded-2xl bg-surface p-5 md:p-6">
                <CapabilityHistory device={device} capabilityType={selected.type} title={nameOf(selected)}/>
            </section>
        </>}
    </PageComponent>;
};
