import {Link} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {SetpointStepper} from "@/features/devices/controls/SetpointStepper";
import {climateOf} from "@/features/devices/deviceModel";
import {HUMID} from "@/features/home/homeModel";
import {formatDegrees, formatPercent} from "@/lib/format";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";

/** The climate of a room in a line: what it is, and what it shall be. */
export const ClimateRow = ({device}: {device: Device}) => {
    const {t, i18n} = useTranslation();
    const {temperature, humidity, heating} = climateOf(device);
    const room = device.locationData;
    const humid = humidity !== undefined && humidity >= HUMID;

    return <li className="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3.5">
        <p className="w-21 text-3xl font-semibold tracking-tight tabular-nums">{temperature === undefined ? "–" : formatDegrees(temperature, i18n.language)}</p>
        <div className="min-w-0 flex-1 basis-36">
            <Link to={room ? `/rooms/${room.id}` : `/devices/${device.id}`} className="text-lg font-medium hover:underline">{room?.config.name.trim() ?? device.config.name}</Link>
            <p className="flex flex-wrap gap-x-3 text-sm">
                {heating && <span className="font-semibold text-heat-ink">{t("ui_new.climate.heating")}</span>}
                {humidity !== undefined && <span className={cn(humid ? "font-semibold text-brand-text" : "text-ink-soft")}>
                    {t(humid ? "ui_new.climate.humid" : "ui_new.climate.humidity_value", {value: formatPercent(humidity)})}
                </span>}
            </p>
        </div>
        <SetpointStepper device={device} className="max-sm:w-full"/>
    </li>;
};
