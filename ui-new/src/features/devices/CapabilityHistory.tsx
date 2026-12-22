import {Suspense, useState} from "react";
import {useTranslation} from "react-i18next";
import {Segmented} from "@/components/ui/Segmented";
import TimeSeriesChart from "@/components/charts/TimeSeriesChart";
import {toDataPoints, unitOf} from "@/components/charts/chartOptions";
import {historyQuery, RANGES, type RangeKey} from "@/features/devices/historyQuery";
import {apiQueryClient} from "@/lib/api/openapiClient";
import type {Device} from "@/models/Device";

type CapabilityHistoryProps = {
    device: Device,
    /** What is measured, e.g. `RoomTemperature`. */
    capabilityType: string,
    title: string
};

const RANGE_KEYS = Object.keys(RANGES) as RangeKey[];

const HistoryChart = ({device, capabilityType, title, range}: CapabilityHistoryProps & {range: RangeKey}) => {
    const {t} = useTranslation();
    // The window stands still while the chart is open, or every render would ask again.
    const [query] = useState(() => historyQuery(device, capabilityType, range, new Date()));
    const {data} = apiQueryClient.useSuspenseQuery("get", "/data/capability", query);
    const points = toDataPoints(data);
    return points.length > 0
        ? <TimeSeriesChart data={points} chartTitle={title} unit={unitOf(capabilityType)}/>
        : <p className="grid h-70 place-items-center text-ink-soft">{t("ui_new.history.no_data")}</p>;
};

/** The course of one measurement over a day, a week or a month. */
export const CapabilityHistory = ({device, capabilityType, title}: CapabilityHistoryProps) => {
    const {t} = useTranslation();
    const [range, setRange] = useState<RangeKey>("24h");
    return <div>
        <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
            <h2 className="text-lg font-semibold tracking-tight">{title}</h2>
            <Segmented<RangeKey>
                label={t("ui_new.history.range")}
                value={range}
                onChange={setRange}
                options={RANGE_KEYS.map((value) => ({value, label: t(`ui_new.history.range_${value}`)}))}
            />
        </div>
        <Suspense fallback={<div aria-hidden className="h-70 animate-pulse rounded-xl bg-surface-soft"/>}>
            <HistoryChart key={`${device.id}|${capabilityType}|${range}`} device={device} capabilityType={capabilityType} title={title} range={range}/>
        </Suspense>
    </div>;
};
