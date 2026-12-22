import {useMemo} from "react";
import Chart from "react-apexcharts";
import {useTranslation} from "react-i18next";
import {useIsDark} from "@/app/theme";
import {buildChartOptions, type DataPoint} from "@/components/charts/chartOptions";

type TimeSeriesChartProps = {
    data: DataPoint[],
    /** The name of the values in the tooltip; the heading belongs to the page. */
    chartTitle: string,
    unit?: string
};

const TimeSeriesChart = ({data, chartTitle, unit}: TimeSeriesChartProps) => {
    const {i18n} = useTranslation();
    const dark = useIsDark();
    const options = useMemo(
        () => buildChartOptions(data, {unit, language: i18n.language, dark}),
        [dark, data, i18n.language, unit]
    );
    const series = useMemo(
        () => [{name: chartTitle, data: data.map((point) => [Date.parse(point.timeString), point.value])}],
        [chartTitle, data]
    );

    return <Chart options={options} series={series} type="area" height={280}/>;
};

export default TimeSeriesChart;
