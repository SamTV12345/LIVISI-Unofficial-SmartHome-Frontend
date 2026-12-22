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
    dataValue: string
}

/** The measurements of a history answer in the order of time; what is no number is left out. */
export const toDataPoints = (rows: HistoryRow[] | undefined): DataPoint[] =>
    (rows ?? [])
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
const STEPS = [1, 2, 5, 10, 20, 50, 100];

/** An axis with round numbers at its lines. */
export const axisRange = (values: number[]): {min: number, max: number, tickAmount: number} => {
    const low = Math.min(...values);
    const high = Math.max(...values);
    const missing = Math.max(0, MIN_SPAN - (high - low));
    const step = STEPS.find((candidate) => (high - low + missing) / candidate <= 5) ?? (high - low) / 5;
    const min = Math.floor((low - missing / 2) / step) * step;
    const max = Math.ceil((high + missing / 2) / step) * step;
    return {min, max, tickAmount: Math.round((max - min) / step)};
};

type ChartLook = {
    unit?: string,
    language: string,
    dark: boolean
}

/** The values of `--ink-soft`, `--line` and the chart colours in index.css; ApexCharts cannot read CSS variables. */
const LIGHT = {text: "#52607c", line: "#dce6f6", warm: "#d24e00", cold: "#2b78e4"};
const DARK = {text: "#a9b5d0", line: "#303d63", warm: "#ffa45c", cold: "#7fb1ff"};

export const buildChartOptions = (data: DataPoint[], {unit, language, dark}: ChartLook): ApexOptions => {
    const colors = dark ? DARK : LIGHT;
    const number = new Intl.NumberFormat(language, {maximumFractionDigits: 1});
    const withUnit = (value: number) => (unit ? `${number.format(value)} ${unit}` : number.format(value));
    const locales = [de, en, fr];

    return {
        chart: {
            type: "area",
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
        colors: [unit === "°C" ? colors.warm : colors.cold],
        dataLabels: {enabled: false},
        // The line joins what was measured. A smoothed one shows values that never were.
        stroke: {curve: "straight", width: 2},
        fill: {type: "gradient", gradient: {opacityFrom: 0.3, opacityTo: 0.03, stops: [0, 100]}},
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
        yaxis: {
            ...axisRange(data.map((point) => point.value)),
            labels: {formatter: withUnit}
        },
        tooltip: {theme: dark ? "dark" : "light", x: {format: "dd. MMM, HH:mm"}}
    };
};
