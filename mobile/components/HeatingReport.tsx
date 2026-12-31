import {useMemo} from "react";
import {Alert, StyleSheet, Switch, Text, View} from "react-native";
import {useQueryClient} from "@tanstack/react-query";
import {AppPalette} from "@/constants/Colors";
import {useAppColors} from "@/hooks/useAppColors";
import {useGatewayApi} from "@/hooks/useGatewayApi";
import type {components} from "@/lib/openapi/schema";

export type HeatingReport = components["schemas"]["HeatingReportDoc"];

/** The past month does not change while one looks at it. */
export const useHeatingReport = () => useGatewayApi().useQuery("get", "/heating-report", undefined, {staleTime: 5 * 60_000});

const duration = (minutes: number) => minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`;

export const heatingFacts = ({minutesPerDegree, warmUps, hasWindows, windowMinutes, windowTimes}: HeatingReport): string[] => [
    typeof minutesPerDegree === "number"
        ? `Der Raum braucht etwa ${Math.round(minutesPerDegree)} Minuten für 1 °C.`
        : `Wie schnell der Raum warm wird, steht hier, sobald er dreimal nach einer höheren Zieltemperatur warm geworden ist (bisher ${warmUps}‑mal).`,
    !hasWindows ? "Kein Fensterkontakt im Raum."
        : windowTimes > 0 ? `${duration(windowMinutes)} bei offenem Fenster geheizt, ${windowTimes}‑mal.`
            : "Kein Heizen bei offenem Fenster."
];

/** What the last 30 days say about the heating of a room, and the switch to begin early. */
export const HeatingReportCard = ({report}: {report: HeatingReport}) => {
    const appColors = useAppColors();
    const styles = useMemo(() => createStyles(appColors), [appColors]);
    const gatewayApi = useGatewayApi();
    const queryClient = useQueryClient();
    const change = gatewayApi.useMutation("put", "/heating-report/{location}/preheat", {
        onSuccess: () => queryClient.invalidateQueries({queryKey: gatewayApi.queryOptions("get", "/heating-report").queryKey}),
        onError: () => Alert.alert("Nicht gespeichert", "Das Vorheizen konnte nicht umgestellt werden.")
    });
    return (
        <View>
            {heatingFacts(report).map((fact) => <Text key={fact} style={styles.fact}>{fact}</Text>)}
            <View style={styles.row}>
                <View style={styles.texts}>
                    <Text style={styles.title}>Rechtzeitig vorheizen</Text>
                    <Text style={styles.hint}>{typeof report.minutesPerDegree === "number"
                        ? "Das Gateway fängt früher an, damit der Raum zur geplanten Zeit warm ist. Nicht bei offenem Fenster und nicht, wenn ein Thermostat auf „Manuell“ steht."
                        : "Beginnt, sobald bekannt ist, wie schnell der Raum warm wird."}</Text>
                    {report.preheatedAt ? <Text style={styles.hint}>
                        Zuletzt früher angefangen: {new Date(report.preheatedAt).toLocaleString("de-DE", {dateStyle: "short", timeStyle: "short"})}
                    </Text> : null}
                </View>
                <Switch
                    accessibilityLabel={`${report.name}: rechtzeitig vorheizen`}
                    value={report.preheat}
                    disabled={change.isPending}
                    onValueChange={(enabled) => change.mutate({params: {path: {location: report.location}}, body: {enabled}})}
                    trackColor={{true: appColors.primary}}
                />
            </View>
        </View>
    );
};

const createStyles = (colors: AppPalette) => StyleSheet.create({
    fact: {
        color: colors.text,
        marginBottom: 6
    },
    row: {
        flexDirection: "row",
        alignItems: "center",
        gap: 12,
        marginTop: 6
    },
    texts: {
        flex: 1
    },
    title: {
        color: colors.text,
        fontSize: 16,
        fontWeight: "600"
    },
    hint: {
        color: colors.textMuted,
        marginTop: 2
    }
});
