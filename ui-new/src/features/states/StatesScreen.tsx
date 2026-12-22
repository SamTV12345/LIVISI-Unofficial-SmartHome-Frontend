import {useMemo, useState} from "react";
import {PageComponent} from "@/components/ui/PageComponent";
import {useAllThings} from "@/app/allThings";
import {ModernSection} from "@/components/ui/ModernSurface";
import {Search} from "lucide-react";
import {formatTime} from "@/lib/timeUtils";
import {useTranslation} from "react-i18next";
import {i18next} from "@/language/i18n";

type StateRow = {
    id: string,
    deviceName: string,
    locationName: string,
    key: string,
    value: string,
    lastChanged: string
}

const stringifyValue = (value: unknown): string => {
    if (typeof value === "boolean") return value ? i18next.t("ui_new.common.on") : i18next.t("ui_new.common.off");
    if (typeof value === "number") return Number.isInteger(value) ? String(value) : value.toFixed(1);
    if (value === null || value === undefined) return "-";
    return String(value);
};

const valueClassName = (value: string): string => {
    const normalized = value.toLowerCase();
    if (normalized === "an" || normalized === "online" || normalized === "geschlossen") return "border-ok bg-ok text-ok-ink";
    if (normalized === "aus" || normalized === "offline" || normalized === "offen") return "border-warn bg-warn text-warn-ink";
    return "border-line bg-surface-soft text-ink";
};

export const StatesScreen = () => {
    const allThings = useAllThings();
    const {t} = useTranslation();
    const [search, setSearch] = useState("");

    const rows = useMemo(() => {
        const devices = Object.values(allThings?.devices ?? {});
        const output: StateRow[] = [];

        for (const device of devices) {
            const deviceName = device.config?.name ?? device.id;
            const locationName = device.locationData?.config?.name ?? t("ui_new.states.unknown_location");
            for (const capabilityState of device.capabilityState ?? []) {
                const state = capabilityState.state ?? {};
                for (const [key, rawState] of Object.entries(state)) {
                    const value = (rawState as { value?: unknown })?.value;
                    const lastChanged = (rawState as { lastChanged?: string })?.lastChanged ?? "-";
                    output.push({
                        id: `${device.id}-${capabilityState.id}-${key}`,
                        deviceName,
                        locationName,
                        key,
                        value: stringifyValue(value),
                        lastChanged
                    });
                }
            }
        }

        return output.sort((a, b) => b.lastChanged.localeCompare(a.lastChanged));
    }, [allThings?.devices, t]);

    const filteredRows = useMemo(() => {
        const query = search.trim().toLowerCase();
        if (!query) return rows;
        return rows.filter((row) =>
            row.deviceName.toLowerCase().includes(query)
            || row.locationName.toLowerCase().includes(query)
            || row.key.toLowerCase().includes(query)
            || row.value.toLowerCase().includes(query));
    }, [rows, search]);

    return (
        <PageComponent title={t("ui_new.states.page_title")} to="/settings" subtitle={t("ui_new.states.hero_subtitle")}>
            <div className="space-y-5">
                <ModernSection title={t("ui_new.states.filter_title")} description={t("ui_new.states.filter_description")} icon={<Search size={18}/>}>
                    <input
                        value={search}
                        onChange={(event) => setSearch(event.target.value)}
                        placeholder={t("ui_new.states.search_placeholder")}
                        className="w-full rounded-lg border border-line-strong bg-surface p-2 text-sm text-ink placeholder:text-ink-soft focus:border-line-strong focus:outline-none focus:ring-2 focus:ring-line-strong"
                    />
                </ModernSection>

                <ModernSection title={t("ui_new.states.results_title")} description={t("ui_new.states.entries_count", {count: filteredRows.length})}>
                    {filteredRows.length === 0 && <div className="rounded-lg border border-dashed border-line-strong bg-surface-soft p-4 text-sm text-ink-soft">{t("ui_new.states.none_found")}</div>}
                    {filteredRows.length > 0 && (
                        <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
                            {filteredRows.map((row) => (
                                <div key={row.id} className="rounded-xl border border-line bg-surface-soft p-4">
                                    <div className="flex flex-wrap items-start gap-2">
                                        <div>
                                            <div className="text-base font-semibold text-ink">{row.deviceName}</div>
                                            <div className="text-xs text-ink-soft">{row.locationName} · {row.key}</div>
                                        </div>
                                        <span className={`ml-auto inline-flex rounded-full border px-2 py-1 text-sm font-semibold ${valueClassName(row.value)}`}>
                                            {row.value}
                                        </span>
                                    </div>
                                    <div className="mt-2 text-xs text-ink-soft">
                                        {row.lastChanged && row.lastChanged !== "-" ? formatTime(row.lastChanged) : "-"}
                                    </div>
                                </div>
                            ))}
                        </div>
                    )}
                </ModernSection>
            </div>
        </PageComponent>
    );
};
