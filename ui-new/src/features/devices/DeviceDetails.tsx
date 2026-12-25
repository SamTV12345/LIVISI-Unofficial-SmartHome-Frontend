import {useState} from "react";
import {Link} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {Notice} from "@/components/ui/Notice";
import {DeviceIcon} from "@/features/devices/DeviceIcon";
import {ActivityLog} from "@/features/devices/ActivityLog";
import {EditDevice} from "@/features/devices/EditDevice";
import {DeviceControls} from "@/features/devices/controls/DeviceControls";
import {climateOf, isOn, kindOf, problemOf} from "@/features/devices/deviceModel";
import {factsOf} from "@/features/devices/deviceTexts";
import {formatDegrees} from "@/lib/format";
import {formatTime} from "@/lib/timeUtils";
import type {ReactNode} from "react";
import type {Device} from "@/models/Device";

/** What is wrong and what helps. */
export const DeviceProblemNotice = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const problem = problemOf(device);
    if (!problem) return null;
    const since = device.state?.isReachable?.lastChanged;
    const title = problem === "unreachable" && since && Date.parse(since) > 0
        ? t("ui_new.problem.unreachable_since", {time: formatTime(since)})
        : t(`ui_new.problem.${problem}`);
    return <Notice tone={problem === "batteryLow" ? "warn" : "alarm"}>
        <strong className="font-semibold">{title}.</strong> {t(`ui_new.problem.${problem}_help`)}
    </Notice>;
};

type DeviceDetailsProps = {
    device: Device,
    /** Stands in the corner beside the name, e.g. a button that closes. */
    corner?: ReactNode
};

const LINK = "grid min-h-12 flex-1 place-items-center rounded-xl border border-line-strong px-3 text-center font-semibold";

/** A device with everything one wants to do with it. The way to the rest is at the end. */
export const DeviceDetails = ({device, corner}: DeviceDetailsProps) => {
    const {t, i18n} = useTranslation();
    const [editing, setEditing] = useState(false);
    const kind = kindOf(device);
    const {temperature} = climateOf(device);
    const room = device.locationData;

    return <div className="flex flex-col gap-5">
        <div className="flex items-center gap-3.5">
            <DeviceIcon device={device} on={isOn(device)} className="size-12 rounded-2xl"/>
            <div className="min-w-0 flex-1">
                <h2 className="text-xl leading-tight font-semibold tracking-tight wrap-break-word">{device.config.name}</h2>
                <p className="text-ink-soft">{[room?.config.name.trim(), t(`ui_new.device_kind.${kind}`)].filter(Boolean).join(", ")}</p>
            </div>
            {corner}
        </div>
        <DeviceProblemNotice device={device}/>
        {kind === "climate" && temperature !== undefined && <p className="text-6xl leading-none font-semibold tracking-tighter tabular-nums">
            {formatDegrees(temperature, i18n.language)}
        </p>}
        <DeviceControls device={device}/>
        <dl className="divide-y border-t">
            {factsOf(device, t, i18n.language).map((fact, index) => <div key={`${fact.label}-${index}`} className="flex justify-between gap-4 py-3">
                <dt className="text-ink-soft">{fact.label}</dt>
                <dd className="text-right font-semibold tabular-nums">{fact.value}</dd>
            </div>)}
        </dl>
        {editing && <EditDevice device={device}/>}
        {editing && <ActivityLog device={device}/>}
        <div className="flex gap-2.5">
            <button type="button" aria-expanded={editing} onClick={() => setEditing(!editing)} className={LINK}>
                {t(editing ? "ui_new.device_panel.edit_close" : "ui_new.device_panel.edit")}
            </button>
            <Link to={`/devices/${device.id}`} className={LINK}>{t("ui_new.device_panel.more")}</Link>
        </div>
    </div>;
};
