import {Suspense, useMemo, useState} from "react";
import {useSuspenseQueries} from "@tanstack/react-query";
import {useTranslation} from "react-i18next";
import {Segmented} from "@/components/ui/Segmented";
import TimeSeriesChart from "@/components/charts/TimeSeriesChart";
import {toDataPoints} from "@/components/charts/chartOptions";
import {historyQuery, RANGES, type RangeKey} from "@/features/devices/historyQuery";
import {idOf, type Measurement} from "@/features/devices/measurements";
import {apiQueryClient} from "@/lib/api/openapiClient";

type CapabilityHistoryProps = {
    /** One or, to compare them, several. */
    measurements: Measurement[],
    title: string
};

const RANGE_KEYS = Object.keys(RANGES) as RangeKey[];

/** Two devices may measure the same thing, so in a comparison the device belongs to the name. */
const lineName = ({device, name}: Measurement, alone: boolean) => alone ? name : `${device.config.name}: ${name}`;

const HistoryChart = ({measurements, range}: {measurements: Measurement[], range: RangeKey}) => {
    const {t} = useTranslation();
    // The window stands still while the chart is open, or every render would ask again.
    const [now] = useState(() => new Date());
    const answers = useSuspenseQueries({
        queries: measurements.map(({device, capabilityType}) =>
            apiQueryClient.queryOptions("get", "/data/capability", historyQuery(device, capabilityType, range, now)))
    });
    const lines = measurements.map((measurement, index) => ({
        name: lineName(measurement, measurements.length === 1),
        unit: measurement.unit,
        data: toDataPoints(answers[index].data, measurement.property)
    }));
    const series = lines.filter(({data}) => data.length > 0);
    const empty = lines.filter(({data}) => data.length === 0);
    // The chart draws anew for a new array, and a page renders for every message of the controller.
    const drawn = JSON.stringify(series);
    const stable = useMemo(() => JSON.parse(drawn) as typeof series, [drawn]);
    if (series.length === 0) return <p className="grid h-70 place-items-center text-ink-soft">{t("ui_new.history.no_data")}</p>;
    return <>
        <TimeSeriesChart series={stable}/>
        {empty.length > 0 && <p className="mt-2 text-sm text-ink-soft">{t("ui_new.history.no_data_for", {names: empty.map(({name}) => name).join(", ")})}</p>}
    </>;
};

/** The course of measurements over a day, a week or a month. */
export const CapabilityHistory = ({measurements, title}: CapabilityHistoryProps) => {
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
            <HistoryChart key={`${measurements.map(idOf).join("|")}|${range}`} measurements={measurements} range={range}/>
        </Suspense>
    </div>;
};
