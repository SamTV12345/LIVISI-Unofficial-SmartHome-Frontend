import type {ApexOptions} from "apexcharts";
import de from "apexcharts/dist/locales/de.json";
import en from "apexcharts/dist/locales/en.json";
import fr from "apexcharts/dist/locales/fr.json";

export type DataPoint = {
    timeString: string,
    value: number
}

type HistoryRow = {
    eventTime: string,
    /** Which value of the capability it is; some have several. */
    dataName?: string,
    dataValue: string
}

/** The rows of one value; all of them if the controller names it differently. */
const rowsOf = (rows: HistoryRow[], property: string | undefined): HistoryRow[] => {
    const name = property?.toLowerCase();
    const matching = rows.filter((row) => row.dataName?.toLowerCase() === name);
    return matching.length > 0 ? matching : rows;
};

/** The measurements of a history answer in the order of time; what is no number is left out. */
export const toDataPoints = (rows: HistoryRow[] | undefined, property?: string): DataPoint[] =>
    rowsOf(rows ?? [], property)
        .map((row) => ({timeString: row.eventTime, value: Number.parseFloat(row.dataValue)}))
        .filter((point) => Number.isFinite(point.value))
        .sort((a, b) => Date.parse(a.timeString) - Date.parse(b.timeString));

/** The unit of what a capability measures, by its type, e.g. `RoomTemperature`. */
export const unitOf = (capabilityType: string): string | undefined => {
    const type = capabilityType.toLowerCase();
    if (type.includes("temperature") || type.includes("setpoint") || type.includes("thermostat")) return "°C";
    if (type.includes("humidity")) return "%";
    return undefined;
};

/** The smallest range the axis shows, so that a sensor's noise does not look like a mountain. */
const MIN_SPAN = 4;
/** A quarter of an hour often needs less than 0.1 kWh. */
const MIN_ENERGY_SPAN = 0.1;
const STEPS = [0.01, 0.1, 1, 10, 100, 1_000, 10_000, 100_000].flatMap((power) => [power, 2 * power, 5 * power]);

/** An axis with round numbers at its lines. */
export const axisRange = (values: number[], minSpan = MIN_SPAN): {min: number, max: number, tickAmount: number} => {
    const low = Math.min(...values);
    const high = Math.max(...values);
    const missing = Math.max(0, minSpan - (high - low));
    const step = STEPS.find((candidate) => (high - low + missing) / candidate <= 5) ?? (high - low) / 5;
    const min = Math.floor((low - missing / 2) / step) * step;
    const max = Math.ceil((high + missing / 2) / step) * step;
    return {min, max, tickAmount: Math.round((max - min) / step)};
};

/** One line of a chart. */
export type ChartSeries = {
    name: string,
    unit?: string,
    data: DataPoint[],
    /** For amounts that belong to a whole day, month or year. */
    bars?: "day" | "month" | "year"
};

const BAR_LABELS = {day: "dd. MMM", month: "MMM yyyy", year: "yyyy"};

type ChartLook = {
    language: string,
    dark: boolean
}

/** The values of `--ink-soft`, `--line` and the chart colours in index.css; ApexCharts cannot read CSS variables. */
const LIGHT = {text: "#52607c", line: "#dce6f6", warm: "#d24e00", cold: "#2b78e4", others: ["#1f8a5b", "#8a4fd0", "#b8860b"]};
const DARK = {text: "#a9b5d0", line: "#303d63", warm: "#ffa45c", cold: "#7fb1ff", others: ["#5fd3a0", "#c9a2ff", "#f2cf63"]};

/** The first line keeps the colour of what it measures; every other one gets the next that is free. */
const colorsOf = (series: ChartSeries[], {warm, cold, others}: typeof LIGHT): string[] => {
    const first = series[0]?.unit === "°C" ? warm : cold;
    return [first, first === warm ? cold : warm, ...others].slice(0, series.length);
};

type Axis = Extract<NonNullable<ApexOptions["yaxis"]>, unknown[]>[number];

/**
 * An axis for each unit, the second one on the right. Lines of one unit share theirs, or a room of
 * 19° could stand above one of 22°. ApexCharts wants an entry per line, so the others stay hidden.
 */
const axesOf = (series: ChartSeries[], language: string): Axis[] => {
    const number = new Intl.NumberFormat(language, {maximumFractionDigits: 2});
    // Adding 0 turns the -0 of the calculation into 0.
    const plain = (value: number) => number.format(Math.round(value * 100) / 100 + 0);
    const units = [...new Set(series.map(({unit}) => unit))];
    return series.map(({name, unit}, index) => {
        const same = series.filter((entry) => entry.unit === unit);
        // An amount that does not begin at 0 looks like more than it is.
        const amount = unit === "kWh";
        return {
            seriesName: name,
            show: series.findIndex((entry) => entry.unit === unit) === index,
            opposite: units.indexOf(unit) > 0,
            ...axisRange([...(amount ? [0] : []), ...same.flatMap(({data}) => data.map((point) => point.value))], amount ? MIN_ENERGY_SPAN : MIN_SPAN),
            labels: {formatter: (value: number) => (unit ? `${plain(value)} ${unit}` : plain(value))}
        };
    });
};

export const buildChartOptions = (series: ChartSeries[], {language, dark}: ChartLook): ApexOptions => {
    const colors = dark ? DARK : LIGHT;
    const alone = series.length === 1;
    const bars = series.find((entry) => entry.bars)?.bars;
    const locales = [de, en, fr];

    return {
        chart: {
            type: bars ? "line" : "area",
            fontFamily: "inherit",
            foreColor: colors.text,
            background: "transparent",
            zoom: {enabled: false},
            toolbar: {show: false},
            animations: {enabled: false},
            locales,
            defaultLocale: locales.find((locale) => language.startsWith(locale.name))?.name ?? "en"
        },
        theme: {mode: dark ? "dark" : "light"},
        colors: colorsOf(series, colors),
        dataLabels: {enabled: false},
        // The line joins what was measured. A smoothed one shows values that never were.
        stroke: {curve: "straight", width: bars ? series.map((entry) => entry.bars ? 0 : 2) : 2},
        plotOptions: {bar: {columnWidth: "70%", borderRadius: 3}},
        // Several areas on top of each other hide what one wants to compare.
        fill: bars ? {type: "solid", opacity: 1} : alone ? {type: "gradient", gradient: {opacityFrom: 0.3, opacityTo: 0.03, stops: [0, 100]}} : {type: "solid", opacity: 0},
        legend: {show: !alone, position: "top", horizontalAlign: "left", onItemClick: {toggleDataSeries: false}},
        grid: {borderColor: colors.line},
        xaxis: {
            type: "datetime",
            labels: {
                // The time of the reader, not UTC.
                datetimeUTC: false,
                datetimeFormatter: {day: "dd. MMM", hour: "HH:mm"}
            },
            axisBorder: {color: colors.line},
            axisTicks: {color: colors.line}
        },
        yaxis: axesOf(series, language),
        // Every device measures at times of its own.
        tooltip: {shared: alone, theme: dark ? "dark" : "light", x: {format: bars ? BAR_LABELS[bars] : "dd. MMM, HH:mm"}}
    };
};
