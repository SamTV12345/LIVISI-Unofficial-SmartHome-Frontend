import {useMemo, useState} from "react";
import {Pressable, StyleSheet, Text, View} from "react-native";
import Svg, {Line, Path} from "react-native-svg";
import {AppPalette} from "@/constants/Colors";
import {SectionHeader} from "@/components/ui/SectionHeader";
import {SurfaceCard} from "@/components/ui/SurfaceCard";
import {useAppColors} from "@/hooks/useAppColors";
import {useGatewayApi} from "@/hooks/useGatewayApi";
import {Device} from "@/models/Device";
import {courseOf, type HistoryPoint, type Measurement, measurementsOf, periodOf, RANGES} from "@/utils/history";

const HEIGHT = 160;

type ChoiceProps = {
    options: readonly string[];
    chosen: number;
    onChoose: (index: number) => void;
};

const Choice = ({options, chosen, onChoose}: ChoiceProps) => {
    const appColors = useAppColors();
    const styles = useMemo(() => createStyles(appColors), [appColors]);
    return (
        <View style={styles.choices}>
            {options.map((option, index) => (
                <Pressable
                    key={option}
                    onPress={() => onChoose(index)}
                    accessibilityRole="button"
                    accessibilityState={{selected: index === chosen}}
                    hitSlop={6}
                    style={[styles.choice, index === chosen && styles.choiceChosen]}
                >
                    <Text style={[styles.choiceLabel, index === chosen && styles.choiceLabelChosen]}>{option}</Text>
                </Pressable>
            ))}
        </View>
    );
};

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

/** The course of what a device measures, from the gateway's own history. */
export const DeviceHistory = ({device}: {device: Device}) => {
    const measurements = measurementsOf(device);
    const [chosen, setChosen] = useState(0);
    const [range, setRange] = useState(0);
    const measurement = measurements[chosen] ?? measurements[0];
    if (!measurement) {
        return null;
    }
    return (
        <>
            <SectionHeader title="Verlauf"/>
            <SurfaceCard style={{marginBottom: 14}}>
                {measurements.length > 1 && <Choice options={measurements.map(({label}) => label)} chosen={measurements.indexOf(measurement)} onChoose={setChosen}/>}
                <Choice options={RANGES.map(({label}) => label)} chosen={range} onChoose={setRange}/>
                <Chart key={`${measurement.capability}.${measurement.property}.${range}`} measurement={measurement} hours={RANGES[range].hours}/>
            </SurfaceCard>
        </>
    );
};

const createStyles = (colors: AppPalette) => StyleSheet.create({
    choices: {
        flexDirection: "row",
        flexWrap: "wrap",
        gap: 8,
        marginBottom: 12
    },
    choice: {
        borderRadius: 999,
        borderWidth: 1,
        borderColor: colors.border,
        backgroundColor: colors.surfaceSoft,
        paddingHorizontal: 12,
        paddingVertical: 7
    },
    choiceChosen: {
        backgroundColor: colors.primarySoft,
        borderColor: colors.primary
    },
    choiceLabel: {
        color: colors.textMuted,
        fontWeight: "600"
    },
    choiceLabelChosen: {
        color: colors.primary
    },
    axis: {
        color: colors.textMuted,
        fontSize: 12,
        marginVertical: 2
    },
    times: {
        flexDirection: "row",
        justifyContent: "space-between"
    },
    text: {
        color: colors.textMuted,
        paddingVertical: 24,
        textAlign: "center"
    }
});
