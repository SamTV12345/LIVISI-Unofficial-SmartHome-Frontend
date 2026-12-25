import type {TFunction} from "i18next";
import {Link, useParams} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {ChevronRight, LineChart} from "lucide-react";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernSection} from "@/components/ui/ModernSurface";
import {useAllThings} from "@/app/allThings";
import {DeviceProblemNotice} from "@/features/devices/DeviceDetails";
import {EditDevice} from "@/features/devices/EditDevice";
import {RemoveDevice} from "@/features/devices/RemoveDevice";
import {DeviceControls} from "@/features/devices/controls/DeviceControls";
import {isShown, kindOf} from "@/features/devices/deviceModel";
import {automationsOf, linkedDeviceIds, stateRows, type StateRow} from "@/features/devices/deviceRelations";
import {isListed, labelKeyOf, readingText} from "@/features/devices/deviceReadings";
import {statusText} from "@/features/devices/deviceTexts";
import {formatDecimal, formatPercent} from "@/lib/format";
import {formatTime} from "@/lib/timeUtils";
import type {Device} from "@/models/Device";

const STATE_LABELS: Record<string, string> = {
    onState: "ui_new.device_detail.state.on_state",
    isOpen: "ui_new.device_detail.state.contact",
    isSmokeAlarm: "ui_new.device_detail.state.smoke_alarm",
    temperature: "ui_new.device_detail.state.temperature",
    humidity: "ui_new.device_detail.state.humidity",
    setpointTemperature: "ui_new.device_detail.state.setpoint_temperature",
    isReachable: "ui_new.device_detail.state.reachability",
    batteryStatus: "ui_new.device_detail.state.battery"
};

const useStateText = () => {
    const {t, i18n} = useTranslation();
    return ({key, value}: StateRow): string => {
        const name = key.toLowerCase();
        if (typeof value === "boolean") {
            if (key === "isOpen") return t(value ? "ui_new.device_detail.bool.open" : "ui_new.device_detail.bool.closed");
            if (key === "isSmokeAlarm") return t(value ? "ui_new.device_detail.bool.alarm" : "ui_new.device_detail.bool.no_alarm");
            return t(value ? "ui_new.common.yes" : "ui_new.common.no");
        }
        if (typeof value === "number") {
            if (name.includes("temperature")) return `${formatDecimal(value, i18n.language)} °C`;
            if (name.includes("humidity")) return formatPercent(value);
            return new Intl.NumberFormat(i18n.language, {maximumFractionDigits: 2}).format(value);
        }
        if (typeof value === "object" && value !== null) return JSON.stringify(value);
        return value === undefined || value === null || value === "" ? "–" : String(value);
    };
};

/** Weather stations, meters and the like have names and units for what they measure. */
const measuredRow = (device: Device, {capabilityId, key, value}: StateRow, t: TFunction, language: string): {label: string, value: string} | undefined => {
    if (!isListed(kindOf(device))) return undefined;
    const capabilityType = device.capabilityData?.find(({id}) => id === capabilityId)?.type ?? "";
    const label = labelKeyOf(device, {capabilityType, property: key});
    const text = readingText({property: key, value}, t, language);
    return label && text ? {label: t(`ui_new.reading.${label}`), value: text} : undefined;
};

const ROW = "flex min-h-12 items-center justify-between gap-4 py-2.5";

const Rows = ({rows}: {rows: Array<{label: string, value: string, note?: string}>}) => (
    <dl className="divide-y">
        {rows.map((row, index) => <div key={`${row.label}-${index}`} className={ROW}>
            <dt className="min-w-0 text-ink-soft">{row.label}{row.note && <span className="block text-sm">{row.note}</span>}</dt>
            <dd className="min-w-0 text-right font-semibold wrap-anywhere">{row.value || "–"}</dd>
        </div>)}
    </dl>
);

const Links = ({entries}: {entries: Array<{to: string, label: string}>}) => (
    <ul className="divide-y">
        {entries.map((entry) => <li key={entry.to}>
            <Link to={entry.to} className={`${ROW} font-semibold`}>{entry.label}<ChevronRight size={18} aria-hidden className="shrink-0 text-ink-soft"/></Link>
        </li>)}
    </ul>
);

const LoadedDevice = ({device}: {device: Device}) => {
    const {t, i18n} = useTranslation();
    const {devices = {}, interactions = []} = useAllThings();
    const stateText = useStateText();
    const states = stateRows(device);
    const automations = automationsOf(interactions, device);
    const linked = linkedDeviceIds(device).flatMap((id) => devices[id] ?? []);
    const {config} = device;
    const info = [
        {label: t("ui_new.device_detail.serial_number"), value: device.serialNumber},
        {label: t("ui_new.common.version"), value: device.version},
        {label: t("ui_new.device_detail.protocol"), value: config.protocolId},
        {label: t("ui_new.device_detail.product"), value: device.product},
        {label: t("ui_new.device_detail.discovered"), value: config.timeOfDiscovery && formatTime(config.timeOfDiscovery)},
        {label: t("ui_new.device_detail.activated"), value: config.timeOfAcceptance && formatTime(config.timeOfAcceptance)},
        {label: "ID", value: device.id}
    ];

    return <PageComponent
        title={config.name}
        subtitle={[device.locationData?.config.name.trim(), isShown(device) && t(`ui_new.device_kind.${kindOf(device)}`)].filter(Boolean).join(", ")}
        to="/devices"
    >
        <DeviceProblemNotice device={device}/>
        <div className="grid items-start gap-4 lg:grid-cols-2">
            <div className="grid min-w-0 gap-4">
                {isShown(device) && <section aria-label={t("ui_new.device_detail.controls")} className="flex flex-col gap-5 rounded-2xl bg-surface p-5 md:p-6">
                    <p className="text-2xl font-semibold tracking-tight">{statusText(device, t, i18n.language)}</p>
                    <DeviceControls device={device}/>
                    <Link to={`/history/${device.id}`} className="inline-flex min-h-12 items-center justify-center gap-2 rounded-xl border border-line-strong font-semibold">
                        <LineChart size={18} aria-hidden/>{t("ui_new.history.title")}
                    </Link>
                </section>}
                <ModernSection title={t("ui_new.edit_device.title")}><EditDevice device={device}/></ModernSection>
                {automations.length > 0 && <ModernSection title={t("ui_new.nav.automation")}>
                    <Links entries={automations.map((entry) => ({to: `/automation/${entry.id}`, label: entry.name ?? entry.id}))}/>
                </ModernSection>}
                {linked.length > 0 && <ModernSection title={t("ui_new.device_detail.linked_devices")}>
                    <Links entries={linked.map((entry) => ({to: `/devices/${entry.id}`, label: entry.config.name}))}/>
                </ModernSection>}
            </div>
            <div className="grid min-w-0 gap-4">
                <ModernSection title={t("ui_new.device_detail.live_values")}>
                    {states.length > 0
                        ? <Rows rows={states.map((row) => ({
                            label: STATE_LABELS[row.key] ? t(STATE_LABELS[row.key]) : row.key,
                            value: stateText(row),
                            ...measuredRow(device, row, t, i18n.language),
                            note: row.lastChanged && formatTime(row.lastChanged)
                        }))}/>
                        : <p className="text-ink-soft">{t("ui_new.device_detail.no_state_data")}</p>}
                </ModernSection>
                <ModernSection title={t("ui_new.device_detail.device_info")}><Rows rows={info}/></ModernSection>
                <RemoveDevice deviceId={device.id}/>
            </div>
        </div>
    </PageComponent>;
};

/** Everything there is to know about a device, down to the serial number. */
export const DeviceDetailPage = () => {
    const {t} = useTranslation();
    const {id = ""} = useParams<{id: string}>();
    const device = useAllThings().devices?.[id];
    return device
        ? <LoadedDevice key={id} device={device}/>
        : <PageComponent title={t("ui_new.device_detail.device")} to="/devices"><p className="text-ink-soft">{t("ui_new.device_detail.not_found")}</p></PageComponent>;
};
