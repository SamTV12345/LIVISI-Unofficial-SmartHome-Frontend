import {useMemo} from "react";
import Chart from "react-apexcharts";
import {useTranslation} from "react-i18next";
import {useIsDark} from "@/app/theme";
import {buildChartOptions, type ChartSeries} from "@/components/charts/chartOptions";

type TimeSeriesChartProps = {
    /** Their names stand in the tooltip and, if there are several, in the legend. */
    series: ChartSeries[]
};

const TimeSeriesChart = ({series}: TimeSeriesChartProps) => {
    const {i18n} = useTranslation();
    const dark = useIsDark();
    const options = useMemo(
        () => buildChartOptions(series, {language: i18n.language, dark}),
        [dark, i18n.language, series]
    );
    const lines = useMemo(
        () => series.map(({name, data, bars}) => ({name, ...(series.some((entry) => entry.bars) && {type: bars ? "column" : "line"}), data: data.map((point) => [Date.parse(point.timeString), point.value])})),
        [series]
    );

    return <Chart options={options} series={lines} type={series.some(({bars}) => bars) ? "line" : "area"} height={280}/>;
};

export default TimeSeriesChart;
