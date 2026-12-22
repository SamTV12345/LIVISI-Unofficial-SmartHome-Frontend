import {useState} from "react";
import {Link} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {ChevronRight} from "lucide-react";
import {toDataPoints} from "@/components/charts/chartOptions";
import {SetpointStepper} from "@/features/devices/controls/SetpointStepper";
import {climateOf} from "@/features/devices/deviceModel";
import {historyQuery} from "@/features/devices/historyQuery";
import {HUMID} from "@/features/home/homeModel";
import {sparklinePath} from "@/features/home/sparkline";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {formatDegrees, formatPercent} from "@/lib/format";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";

const SIZE = {width: 132, height: 44};
const HALF_AN_HOUR = 30 * 60_000;

/** Blue is cold, green is mild, orange is warm. */
const courseColor = (temperature: number): string =>
    temperature < 18 ? "text-chart-cold" : temperature < 20 ? "text-chart-mild" : "text-chart-warm";

/** The last 24 hours at a glance. It comes later than the rest and nobody waits for it; without values there is none. */
const TemperatureCourse = ({device, temperature}: {device: Device, temperature: number}) => {
    const {t} = useTranslation();
    const [query] = useState(() => historyQuery(device, "RoomTemperature", "24h", new Date()));
    const {data} = apiQueryClient.useQuery("get", "/data/capability", query, {staleTime: HALF_AN_HOUR});
    const line = sparklinePath(toDataPoints(data), SIZE.width, SIZE.height);
    if (!line) return null;
    return <svg role="img" aria-label={t("ui_new.home.course")} viewBox={`0 0 ${SIZE.width} ${SIZE.height}`} className={cn("w-33 shrink", courseColor(temperature))}>
        <path d={`${line} V${SIZE.height} H0 Z`} fill="currentColor" fillOpacity={0.13}/>
        <path d={line} fill="none" stroke="currentColor" strokeWidth={2.5} strokeLinecap="round" strokeLinejoin="round"/>
    </svg>;
};

/** The climate of a room. The card is amber while the room is heated. */
export const ClimateCard = ({device}: {device: Device}) => {
    const {t, i18n} = useTranslation();
    const {temperature, humidity, heating} = climateOf(device);
    const room = device.locationData;
    const humid = humidity !== undefined && humidity >= HUMID;

    return <article className={cn("flex flex-col gap-3.5 rounded-2xl p-5", heating ? "bg-heat" : "bg-surface")}>
        <div className="flex items-baseline justify-between gap-3">
            <h2 className="min-w-0 text-lg font-semibold tracking-tight">
                <Link to={room ? `/rooms/${room.id}` : `/devices/${device.id}`} className="inline-flex items-center gap-1 hover:underline">
                    {room?.config.name ?? device.config.name}<ChevronRight size={16} aria-hidden className="shrink-0"/>
                </Link>
            </h2>
            {heating && <span className="text-sm font-semibold text-heat-ink">{t("ui_new.climate.heating")}</span>}
        </div>
        <div className="flex min-h-13 items-end justify-between gap-4">
            <p className="text-5xl leading-none font-semibold tracking-tighter tabular-nums">
                {temperature === undefined ? "–" : formatDegrees(temperature, i18n.language)}
            </p>
            {temperature !== undefined && <TemperatureCourse device={device} temperature={temperature}/>}
        </div>
        <div className="flex flex-wrap items-center justify-between gap-2">
            {humidity !== undefined && <span className={cn("text-sm", humid ? "font-semibold text-brand-text" : heating ? "text-ink" : "text-ink-soft")}>
                {t(humid ? "ui_new.climate.humid" : "ui_new.climate.humidity_value", {value: formatPercent(humidity)})}
            </span>}
            <SetpointStepper device={device} className="ml-auto"/>
        </div>
    </article>;
};
