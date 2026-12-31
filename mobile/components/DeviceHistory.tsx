import {useMemo, useState} from "react";
import {StyleSheet, Text, View} from "react-native";
import Svg, {Line, Path, Rect} from "react-native-svg";
import {AppPalette} from "@/constants/Colors";
import {Choice} from "@/components/ui/Choice";
import {SectionHeader} from "@/components/ui/SectionHeader";
import {SurfaceCard} from "@/components/ui/SurfaceCard";
import {useAppColors} from "@/hooks/useAppColors";
import {useGatewayApi} from "@/hooks/useGatewayApi";
import {Device} from "@/models/Device";
import {barsOf, calendarOf, ENERGY_RANGES, type EnergyMeasurement, energyMeasurementsOf, type EnergyRange, type EnergySum} from "@/utils/energy";
import {courseOf, type HistoryPoint, type Measurement, measurementsOf, periodOf, RANGES} from "@/utils/history";

const HEIGHT = 160;

const dayText = (time: string, hours: number) => new Date(time).toLocaleString("de-DE", hours <= 24
    ? {hour: "2-digit", minute: "2-digit"}
    : {day: "2-digit", month: "2-digit", ...(hours > 24 * 30 && {year: "2-digit"})});

const Chart = ({measurement, hours}: {measurement: Measurement, hours: number}) => {
    const appColors = useAppColors();
    const styles = useMemo(() => createStyles(appColors), [appColors]);
    const [width, setWidth] = useState(0);
    // The window stands still while the chart is open, or every render would ask again.
    const [period] = useState(() => periodOf(hours, new Date()));
    const query = useGatewayApi().useQuery("get", "/history", {
        params: {query: {capability: measurement.capability, property: measurement.property, ...period}}
    });
    const points = useMemo(() => (query.data ?? []) as HistoryPoint[], [query.data]);
    const course = useMemo(() => courseOf(points, period, width, HEIGHT), [points, period, width]);

    const text = query.isPending ? "Wird geladen …"
        : query.isError ? "Der Verlauf konnte nicht geladen werden."
            : "Noch keine Werte in diesem Zeitraum.";
    const last = points.at(-1);
    const label = course && last && `${measurement.label}: ${course.low} bis ${course.high} ${measurement.unit}, zuletzt ${last.value.toLocaleString("de-DE")} ${measurement.unit}`;
    return (
        <View onLayout={({nativeEvent}) => setWidth(nativeEvent.layout.width)}>
            {course ? (
                <View accessible accessibilityRole="image" accessibilityLabel={label}>
                    <Text style={styles.axis}>{course.high} {measurement.unit}</Text>
                    <Svg width={width} height={HEIGHT}>
                        {[0.5, HEIGHT / 2, HEIGHT - 0.5].map((y) => <Line key={y} x1={0} x2={width} y1={y} y2={y} stroke={appColors.border}/>)}
                        <Path d={course.path} stroke={appColors.primary} strokeWidth={2} strokeLinejoin="round" fill="none"/>
                    </Svg>
                    <Text style={styles.axis}>{course.low} {measurement.unit}</Text>
                    <View style={styles.times}>
                        <Text style={styles.axis}>{dayText(period.start, hours)}</Text>
                        <Text style={styles.axis}>{dayText(period.end, hours)}</Text>
                    </View>
                </View>
            ) : <Text style={styles.text}>{text}</Text>}
        </View>
    );
};

const EnergyChart = ({measurement, range}: {measurement: EnergyMeasurement, range: EnergyRange}) => {
    const appColors = useAppColors();
    const styles = useMemo(() => createStyles(appColors), [appColors]);
    const [width, setWidth] = useState(0);
    const [period] = useState(() => calendarOf(range, new Date()));
    const {meter, flow, label} = measurement;
    const query = useGatewayApi().useQuery("get", "/energy-history", {
        params: {query: {kind: "energy", flow, step: range.step, meter, ...period}}
    });
    const sums = useMemo(() => (query.data ?? []) as EnergySum[], [query.data]);
    const chart = useMemo(() => barsOf(sums, range, period, width, HEIGHT), [sums, range, period, width]);

    if (!chart) {
        return (
            <View onLayout={({nativeEvent}) => setWidth(nativeEvent.layout.width)}>
                <Text style={styles.text}>{query.isPending ? "Wird geladen …" : query.isError ? "Der Verlauf konnte nicht geladen werden." : "Noch keine Werte in diesem Zeitraum."}</Text>
            </View>
        );
    }
    const kwh = `${chart.total.toLocaleString("de-DE", {maximumFractionDigits: 1})} kWh`;
    const costs = chart.costs === undefined ? "" : `, ${chart.costs.toLocaleString("de-DE", {style: "currency", currency: "EUR"})}`;
    return (
        <View onLayout={({nativeEvent}) => setWidth(nativeEvent.layout.width)} accessible accessibilityRole="image" accessibilityLabel={`${label}: zusammen ${kwh}${costs}`}>
            <Text style={styles.axis}>{chart.high.toLocaleString("de-DE")} kWh</Text>
            <Svg width={width} height={HEIGHT}>
                {[0.5, HEIGHT / 2, HEIGHT - 0.5].map((y) => <Line key={y} x1={0} x2={width} y1={y} y2={y} stroke={appColors.border}/>)}
                {chart.bars.map((bar) => <Rect key={bar.x} {...bar} rx={2} fill={appColors.primary}/>)}
            </Svg>
            <View style={styles.times}>
                <Text style={styles.axis}>{chart.first}</Text>
                <Text style={styles.axis}>{chart.last}</Text>
            </View>
            <Text style={styles.total}>Zusammen {kwh}{costs}</Text>
        </View>
    );
};

const LineHistory = ({measurement}: {measurement: Measurement}) => {
    const [range, setRange] = useState(0);
    return (
        <>
            <Choice options={RANGES.map(({label}) => label)} chosen={range} onChoose={setRange}/>
            <Chart key={range} measurement={measurement} hours={RANGES[range].hours}/>
        </>
    );
};

const EnergyHistory = ({measurement}: {measurement: EnergyMeasurement}) => {
    const [range, setRange] = useState(0);
    return (
        <>
            <Choice options={ENERGY_RANGES.map(({label}) => label)} chosen={range} onChoose={setRange}/>
            <EnergyChart key={range} measurement={measurement} range={ENERGY_RANGES[range]}/>
        </>
    );
};

/** The course of what a device measures, from the gateway's own history. */
export const DeviceHistory = ({device}: {device: Device}) => {
    const lines = measurementsOf(device);
    const energy = energyMeasurementsOf(device);
    const [chosen, setChosen] = useState(0);
    const labels = [...energy, ...lines].map(({label}) => label);
    if (labels.length === 0) {
        return null;
    }
    const index = Math.min(chosen, labels.length - 1);
    const line = lines[index - energy.length];
    return (
        <>
            <SectionHeader title="Verlauf"/>
            <SurfaceCard style={{marginBottom: 14}}>
                {labels.length > 1 && <Choice options={labels} chosen={index} onChoose={setChosen}/>}
                {line ? <LineHistory key={index} measurement={line}/> : <EnergyHistory key={index} measurement={energy[index]}/>}
            </SurfaceCard>
        </>
    );
};

const createStyles = (colors: AppPalette) => StyleSheet.create({
    axis: {
        color: colors.textMuted,
        fontSize: 12,
        marginVertical: 2
    },
    times: {
        flexDirection: "row",
        justifyContent: "space-between"
    },
    total: {
        color: colors.text,
        fontWeight: "600",
        marginTop: 6
    },
    text: {
        color: colors.textMuted,
        paddingVertical: 24,
        textAlign: "center"
    }
});
