import {useMemo} from "react";
import {Alert, RefreshControl, ScrollView, StyleSheet, Switch, Text, View} from "react-native";
import {useQueryClient} from "@tanstack/react-query";
import {ErrorBanner} from "@/components/ErrorBanner";
import {ActionButton} from "@/components/ui/ActionButton";
import {AppScreen} from "@/components/ui/AppScreen";
import {StatusPill} from "@/components/ui/StatusPill";
import {SurfaceCard} from "@/components/ui/SurfaceCard";
import {AppPalette} from "@/constants/Colors";
import {useAppColors} from "@/hooks/useAppColors";
import {useGatewayApi} from "@/hooks/useGatewayApi";
import {useContentModel} from "@/store/store";
import {actionText, type RuleState, stateOf, triggerText} from "@/utils/gatewayRules";

const POLL_MS = 30_000;

export default function GatewayRulesScreen() {
    const appColors = useAppColors();
    const styles = useMemo(() => createStyles(appColors), [appColors]);
    const allThings = useContentModel((state) => state.allThings);
    const gatewayApi = useGatewayApi();
    const queryClient = useQueryClient();
    const query = gatewayApi.useQuery("get", "/rules", undefined, {refetchInterval: POLL_MS});
    const refresh = () => queryClient.invalidateQueries({queryKey: gatewayApi.queryOptions("get", "/rules").queryKey});
    const save = gatewayApi.useMutation("put", "/rules/{id}", {
        onSuccess: refresh,
        onError: () => Alert.alert("Nicht gespeichert", "Die Regel konnte nicht umgestellt werden.")
    });
    const run = gatewayApi.useMutation("post", "/rules/{id}/run", {
        onSettled: refresh,
        onError: () => Alert.alert("Nicht alles hat geklappt", "Die Regel wurde nicht vollständig ausgeführt.")
    });

    const card = (entry: RuleState) => {
        const {rule, actedAt, error} = entry;
        const state = stateOf(entry);
        return (
            <SurfaceCard key={rule.id} style={styles.card}>
                <View style={styles.head}>
                    <Text style={styles.title}>{rule.name}</Text>
                    <Switch
                        accessibilityLabel={rule.name}
                        value={rule.enabled}
                        disabled={save.isPending}
                        onValueChange={(enabled) => save.mutate({params: {path: {id: rule.id}}, body: {...rule, enabled}})}
                        trackColor={{true: appColors.primary}}
                    />
                </View>
                {state && <StatusPill label={state.label} tone={state.tone}/>}
                <Text style={styles.text}>Wenn: {triggerText(rule.trigger)}</Text>
                <Text style={styles.text}>Dann: {rule.actions.map((action) => actionText(action, allThings)).join(", ")}</Text>
                {rule.afterwards.length > 0 && <Text style={styles.text}>Danach: {rule.afterwards.map((action) => actionText(action, allThings)).join(", ")}</Text>}
                {actedAt ? <Text style={styles.hint}>Zuletzt ausgeführt {new Date(actedAt).toLocaleString("de-DE", {dateStyle: "short", timeStyle: "short"})}</Text> : null}
                {error ? <Text style={styles.error}>Fehler: {error}</Text> : null}
                <View style={styles.run}>
                    <ActionButton
                        title="Jetzt ausführen"
                        variant="ghost"
                        disabled={run.isPending}
                        onPress={() => run.mutate({params: {path: {id: rule.id}}})}
                    />
                </View>
            </SurfaceCard>
        );
    };

    return (
        <AppScreen title="Regeln im Gateway" subtitle="Wetter, Strompreis, Kalender und Aufrufe von außen" scroll={false}>
            <ScrollView
                refreshControl={<RefreshControl refreshing={query.isRefetching} onRefresh={() => {
                    void query.refetch();
                }}/>}
                showsVerticalScrollIndicator={false}
            >
                {query.isError && <ErrorBanner message="Die Regeln konnten nicht geladen werden." onRetry={() => {
                    void query.refetch();
                }}/>}
                {query.data?.problems.map((problem) => <ErrorBanner key={problem} message={problem}/>)}
                {query.isPending && <Text style={styles.hint}>Wird geladen …</Text>}
                {query.data?.rules.map(card)}
                {query.isSuccess && <Text style={styles.hint}>
                    {query.data.rules.length === 0 ? "Noch keine Regel. " : ""}Anlegen und ändern kannst du Regeln in der Weboberfläche des Gateways.
                </Text>}
            </ScrollView>
        </AppScreen>
    );
}

const createStyles = (colors: AppPalette) => StyleSheet.create({
    card: {
        marginBottom: 14
    },
    head: {
        flexDirection: "row",
        alignItems: "center",
        gap: 12,
        marginBottom: 6
    },
    title: {
        flex: 1,
        color: colors.text,
        fontSize: 17,
        fontWeight: "700"
    },
    text: {
        color: colors.text,
        marginTop: 6
    },
    hint: {
        color: colors.textMuted,
        marginTop: 6
    },
    error: {
        color: colors.danger,
        marginTop: 6
    },
    run: {
        marginTop: 12
    }
});
