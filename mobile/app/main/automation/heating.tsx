import {RefreshControl, ScrollView, Text} from "react-native";
import {ErrorBanner} from "@/components/ErrorBanner";
import {HeatingReportCard, useHeatingReport} from "@/components/HeatingReport";
import {AppScreen} from "@/components/ui/AppScreen";
import {SectionHeader} from "@/components/ui/SectionHeader";
import {SurfaceCard} from "@/components/ui/SurfaceCard";
import {useAppColors} from "@/hooks/useAppColors";

export default function HeatingScreen() {
    const appColors = useAppColors();
    const query = useHeatingReport();
    const rooms = query.data ?? [];
    return (
        <AppScreen title="Heizverhalten" subtitle="Was die letzten 30 Tage über die Heizung jedes Raums sagen" scroll={false}>
            <ScrollView
                refreshControl={<RefreshControl refreshing={query.isRefetching} onRefresh={() => {
                    void query.refetch();
                }}/>}
                showsVerticalScrollIndicator={false}
            >
                {query.isError && <ErrorBanner message="Das Heizverhalten konnte nicht geladen werden." onRetry={() => {
                    void query.refetch();
                }}/>}
                {query.isPending && <Text style={{color: appColors.textMuted}}>Wird geladen …</Text>}
                {query.isSuccess && rooms.length === 0 && <Text style={{color: appColors.textMuted}}>Es gibt keinen Raum mit einer Heizung.</Text>}
                {rooms.map((report) => (
                    <SurfaceCard key={report.location} style={{marginBottom: 14}}>
                        <SectionHeader title={report.name}/>
                        <HeatingReportCard report={report}/>
                    </SurfaceCard>
                ))}
            </ScrollView>
        </AppScreen>
    );
}
