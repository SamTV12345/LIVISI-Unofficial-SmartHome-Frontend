import {useMemo, useState} from "react";
import {useQueries} from "@tanstack/react-query";
import {useTranslation} from "react-i18next";
import {Notice} from "@/components/ui/Notice";
import {Segmented} from "@/components/ui/Segmented";
import TimeSeriesChart from "@/components/charts/TimeSeriesChart";
import {toDataPoints, type ChartSeries} from "@/components/charts/chartOptions";
import {energyQuery, historyQuery, isAddedUp, rangesOf, type RangeKey} from "@/features/devices/historyQuery";
import {idOf, type Measurement} from "@/features/devices/measurements";
import {apiQueryClient} from "@/lib/api/openapiClient";

type CapabilityHistoryProps = {
    /** One or, to compare them, several. */
    measurements: Measurement[],
    title: string
};

type Course = {data: ChartSeries["data"], costs?: number};

/** Two devices may measure the same thing, so in a comparison the device belongs to the name. */
const lineName = ({device, name}: Measurement, alone: boolean) => alone ? name : `${device.config.name}: ${name}`;

/** Asks for one measurement, wherever the controller keeps it. */
const courseQuery = (measurement: Measurement, range: RangeKey, now: Date) => {
    if (!measurement.energy) {
        const query = apiQueryClient.queryOptions("get", "/data/capability", historyQuery(measurement.device, measurement.capabilityType, range, now));
        return {...query, select: (rows: NonNullable<Parameters<typeof toDataPoints>[0]>): Course => ({data: toDataPoints(rows, measurement.property)})};
    }
    const query = apiQueryClient.queryOptions("get", "/energy-history", energyQuery(measurement, range, now));
    return {
        ...query,
        select: (points: Array<{time: string, value: number, cost?: number | null}>): Course => ({
            data: points.map(({time, value}) => ({timeString: time, value})),
            costs: points.reduce((sum, {cost}) => sum + (cost ?? 0), 0)
        })
    };
};

const BARS = {"7d": "day", "30d": "day", "1y": "month", "10y": "year"} as const;
const barsOf = (measurement: Measurement, range: RangeKey) =>
    isAddedUp(measurement, range) ? (BARS as Partial<Record<RangeKey, ChartSeries["bars"]>>)[range] : undefined;

const Hint = ({text}: {text: string}) => <p className="mt-2 text-sm text-ink-soft">{text}</p>;

const HistoryChart = ({measurements, range}: {measurements: Measurement[], range: RangeKey}) => {
    const {t, i18n} = useTranslation();
    // The window stands still while the chart is open, or every render would ask again.
    const [now] = useState(() => new Date());
    const answers = useQueries({queries: measurements.map((measurement) => courseQuery(measurement, range, now) as ReturnType<typeof apiQueryClient.queryOptions>)});
    const lines = measurements.map((measurement, index) => {
        const course = answers[index].data as Course | undefined;
        return {
            failed: answers[index].isError,
            costs: course?.costs ?? 0,
            series: {name: lineName(measurement, measurements.length === 1), unit: measurement.unit, data: course?.data ?? [], bars: barsOf(measurement, range)}
        };
    });
    const series = lines.flatMap((line) => line.series.data.length > 0 ? [line.series] : []);
    // The chart draws anew for a new array, and a page renders for every message of the controller.
    const drawn = JSON.stringify(series);
    const stable = useMemo(() => JSON.parse(drawn) as ChartSeries[], [drawn]);
    if (answers.some(({isPending}) => isPending)) return <div aria-hidden className="h-70 animate-pulse rounded-xl bg-surface-soft"/>;

    const failed = lines.filter((line) => line.failed).map((line) => line.series.name);
    const empty = lines.filter((line) => !line.failed && line.series.data.length === 0).map((line) => line.series.name);
    const euros = new Intl.NumberFormat(i18n.language, {style: "currency", currency: "EUR"});
    return <>
        {series.length > 0 && <TimeSeriesChart series={stable}/>}
        {lines.filter(({costs}) => costs !== 0).map((line) => <Hint key={line.series.name} text={t("ui_new.history.costs", {name: line.series.name, value: euros.format(line.costs)})}/>)}
        {series.length === 0 && failed.length === 0 && <p className="grid h-70 place-items-center text-ink-soft">{t("ui_new.history.no_data")}</p>}
        {series.length > 0 && empty.length > 0 && <Hint text={t("ui_new.history.no_data_for", {names: empty.join(", ")})}/>}
        {failed.length > 0 && <Notice tone="warn" className="mt-3">{t("ui_new.history.failed", {names: failed.join(", ")})}</Notice>}
    </>;
};

/** The course of measurements over the hours, days or years that the controller keeps them. */
export const CapabilityHistory = ({measurements, title}: CapabilityHistoryProps) => {
    const {t} = useTranslation();
    const ranges = rangesOf(measurements);
    const [chosen, setChosen] = useState<RangeKey>("24h");
    const range = ranges.includes(chosen) ? chosen : ranges[0];
    return <div>
        <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
            <h2 className="text-lg font-semibold tracking-tight">{title}</h2>
            <Segmented<RangeKey>
                label={t("ui_new.history.range")}
                value={range}
                onChange={setChosen}
                options={ranges.map((value) => ({value, label: t(`ui_new.history.range_${value}`)}))}
            />
        </div>
        <HistoryChart key={`${measurements.map(idOf).join("|")}|${range}`} measurements={measurements} range={range}/>
    </div>;
};
