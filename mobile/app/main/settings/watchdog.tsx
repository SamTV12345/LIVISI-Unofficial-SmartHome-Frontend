import {useMemo} from "react";
import {Alert, RefreshControl, ScrollView, StyleSheet, Switch, Text, View} from "react-native";
import {useQueryClient} from "@tanstack/react-query";
import {ErrorBanner} from "@/components/ErrorBanner";
import {AppScreen} from "@/components/ui/AppScreen";
import {SectionHeader} from "@/components/ui/SectionHeader";
import {SurfaceCard} from "@/components/ui/SurfaceCard";
import {AppPalette} from "@/constants/Colors";
import {useAppColors} from "@/hooks/useAppColors";
import {useGatewayApi} from "@/hooks/useGatewayApi";
import type {components} from "@/lib/openapi/schema";

type Settings = components["schemas"]["WatchdogSettingsDoc"];
type Trouble = components["schemas"]["TroubleDoc"];
type Choice = {name: keyof Settings, title: string, hint: string};

const POLL_MS = 60_000;

const WATCHED: Choice[] = [
    {name: "controller", title: "Zentrale", hint: "Sie antwortet seit 10 Minuten nicht mehr."},
    {name: "devices", title: "Geräte", hint: "Die Zentrale erreicht ein Gerät seit 2 Stunden nicht."},
    {name: "heating", title: "Heizung", hint: "Ein Raum ist 3 Stunden lang deutlich zu kalt und wird nicht wärmer, obwohl kein Fenster offen ist."}
];
const WAYS: Choice[] = [
    {name: "push", title: "Push", hint: "An alle Browser, die unter Benachrichtigungen angemeldet sind."},
    {name: "sms", title: "SMS", hint: "An die Nummern unter Benachrichtigungen, auf deine Kosten."},
    {name: "sentry", title: "Telegram oder Webhook", hint: "Wie beim Sentry-Modus eingerichtet, auch wenn er aus ist."}
];

const textOf = ({kind, name, room}: Trouble) => {
    const where = room ? `${name} (${room})` : name;
    switch (kind) {
        case "controller": return "Die Zentrale antwortet nicht";
        case "device": return `${where} ist nicht erreichbar`;
        case "heating": return `${where} wird nicht warm`;
    }
};

export default function WatchdogScreen() {
    const appColors = useAppColors();
    const styles = useMemo(() => createStyles(appColors), [appColors]);
    const gatewayApi = useGatewayApi();
    const queryClient = useQueryClient();
    const query = gatewayApi.useQuery("get", "/watchdog", undefined, {refetchInterval: POLL_MS});
    const save = gatewayApi.useMutation("put", "/watchdog", {
        onSuccess: (saved) => queryClient.setQueryData(gatewayApi.queryOptions("get", "/watchdog").queryKey, saved),
        onError: () => Alert.alert("Nicht gespeichert", "Die Einstellung konnte nicht gespeichert werden.")
    });
    const settings = query.data?.settings;
    const troubles = query.data?.troubles ?? [];

    const rows = (choices: Choice[], known: Settings) => choices.map(({name, title, hint}) => (
        <View key={name} style={styles.row}>
            <View style={styles.texts}>
                <Text style={styles.title}>{title}</Text>
                <Text style={styles.hint}>{hint}</Text>
            </View>
            <Switch
                accessibilityLabel={title}
                value={known[name]}
                disabled={save.isPending}
                onValueChange={(on) => save.mutate({body: {...known, [name]: on}})}
                trackColor={{true: appColors.primary}}
            />
        </View>
    ));

    return (
        <AppScreen title="Überwachung" subtitle="Das Gateway sieht jede Minute nach, ob alles läuft." scroll={false}>
            <ScrollView
                refreshControl={<RefreshControl refreshing={query.isRefetching} onRefresh={() => {
                    void query.refetch();
                }}/>}
                showsVerticalScrollIndicator={false}
            >
                {query.isError && <ErrorBanner message="Die Überwachung konnte nicht geladen werden." onRetry={() => {
                    void query.refetch();
                }}/>}
                {query.isPending && <Text style={styles.hint}>Wird geladen …</Text>}
                {settings && (
                    <>
                        <SectionHeader title="Was gerade nicht geht"/>
                        <SurfaceCard style={styles.card}>
                            {troubles.length === 0 && <Text style={styles.title}>Alles in Ordnung.</Text>}
                            {troubles.map((trouble) => (
                                <View key={trouble.kind + trouble.device} style={styles.trouble}>
                                    <Text style={styles.title}>{textOf(trouble)}</Text>
                                    <Text style={styles.hint}>
                                        seit {new Date(trouble.since).toLocaleString("de-DE", {dateStyle: "short", timeStyle: "short"})}
                                        {trouble.told ? "" : ", noch keine Meldung, vielleicht nur kurz"}
                                    </Text>
                                </View>
                            ))}
                        </SurfaceCard>
                        <SectionHeader title="Überwachen"/>
                        <SurfaceCard style={styles.card}>{rows(WATCHED, settings)}</SurfaceCard>
                        <SectionHeader title="Benachrichtigen über"/>
                        <SurfaceCard style={styles.card}>{rows(WAYS, settings)}</SurfaceCard>
                    </>
                )}
            </ScrollView>
        </AppScreen>
    );
}

const createStyles = (colors: AppPalette) => StyleSheet.create({
    card: {
        marginBottom: 14
    },
    row: {
        flexDirection: "row",
        alignItems: "center",
        gap: 12,
        paddingVertical: 8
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
    },
    trouble: {
        paddingVertical: 6
    }
});
