import {Suspense} from "react";
import {useTranslation} from "react-i18next";
import {CheckCircle2, DatabaseBackup, KeyRound, RotateCcw} from "lucide-react";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {showFailure} from "@/lib/api/failure";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";
import {RestoreDeviceList} from "@/features/settings/restore/RestoreDeviceList";
import {RestoreScenarioList} from "@/features/settings/restore/RestoreScenarioList";
import {countOf, nextToReset, problemCode, scenariosToShow, scenariosWaiting, stageOf, type RestoreState} from "@/features/settings/restore/restoreModel";

// While the controller looks for devices, the page asks again for what it found.
const RUNNING_POLL_MS = 2000;
const NOTHING_TO_RESTORE = "NOTHING_TO_RESTORE";

const KeysHint = () => {
    const {t} = useTranslation();
    return <div className="flex gap-3 rounded-xl border border-warn bg-warn p-4 text-sm text-warn-ink">
        <KeyRound size={18} className="mt-0.5 shrink-0" aria-hidden/>
        <div>
            <div className="font-semibold">{t("ui_new.restore.keys_title")}</div>
            <p className="mt-1">{t("ui_new.restore.keys_body")}</p>
        </div>
    </div>;
};

const NextDevice = ({state}: {state: RestoreState}) => {
    const {t} = useTranslation();
    const next = nextToReset(state.devices);
    if (!next) {
        return <p className="rounded-lg bg-surface-soft p-4 text-sm text-ink-soft">{t("ui_new.restore.nothing_left")}</p>;
    }
    return <div className="rounded-lg border border-line-strong bg-surface-soft p-4" data-testid="restore-next">
        <div className="text-xs uppercase tracking-wide text-ink-soft">{t("ui_new.restore.next_title")}</div>
        <div className="mt-1 text-lg font-semibold text-ink">{next.name}</div>
        <div className="text-sm text-ink-soft">
            {[next.type, next.room].filter(Boolean).join(" · ")}
        </div>
        <p className="mt-2 text-sm text-ink">{t("ui_new.restore.next_body")}</p>
        {next.reason && <p className="mt-2 text-sm text-alarm-text">{t("ui_new.restore.failed_reason", {reason: next.reason})}</p>}
    </div>;
};

const RestorePageContent = () => {
    const {t} = useTranslation();
    const key = apiQueryClient.queryOptions("get", "/restore").queryKey;
    const {data, error} = apiQueryClient.useQuery("get", "/restore", undefined, {
        retry: false,
        refetchInterval: (query) => (query.state.data?.running ? RUNNING_POLL_MS : false)
    });
    const accept = (next: RestoreState) => queryClient.setQueryData(key, next);
    const start = apiQueryClient.useMutation("post", "/restore/start", {
        meta: {failed: false},
        onSuccess: accept,
        // That there is nothing to restore is no failure; the page says it.
        onError: (startError) => {
            if (problemCode(startError) !== NOTHING_TO_RESTORE) showFailure(t("ui_new.restore.start_failed"), startError);
        }
    });
    const stop = apiQueryClient.useMutation("post", "/restore/stop", {onSuccess: accept, meta: {failed: t("ui_new.restore.stop_failed")}});

    const problem = problemCode(error);
    const nothingToRestore = problemCode(start.error) === NOTHING_TO_RESTORE;
    const state = data;
    const stage = state ? stageOf(state) : "plan";
    const open = state?.open ?? 0;
    const restored = state ? countOf(state.devices, "configured") : 0;
    const scenarios = state ? scenariosToShow(state.scenarios) : [];
    // Scenarios that need no reset can still be waiting: the start makes them.
    const canStart = open > 0 || (state ? scenariosWaiting(state.scenarios) > 0 : false);

    const scenarioSection = scenarios.length > 0 && state && (
        <ModernSection title={t("ui_new.restore.scenarios_title")} description={t("ui_new.restore.scenarios_description")}>
            <RestoreScenarioList scenarios={state.scenarios}/>
        </ModernSection>
    );

    return <PageComponent title={t("ui_new.restore.page_title")} to="/settings" subtitle={<>
        {t("ui_new.restore.hero_subtitle")}
        {state && <span className="mt-1 flex gap-4 font-semibold text-ink">
            <span>{t("ui_new.restore.badge_open", {count: open})}</span>
            <span>{t("ui_new.restore.badge_restored", {count: restored})}</span>
        </span>}
    </>}>
        <div className="space-y-5">
            {!state && !error && <PageSkeleton cards={2}/>}

            {problem === "NOTHING_SAVED" && (
                <ModernSection title={t("ui_new.restore.nothing_saved_title")} icon={<DatabaseBackup size={16}/>}>
                    <p className="text-sm text-ink">{t("ui_new.restore.nothing_saved_body")}</p>
                </ModernSection>
            )}
            {error && problem !== "NOTHING_SAVED" && (
                <p role="alert" className="text-sm text-alarm-text">{t("ui_new.restore.load_failed")}</p>
            )}

            {state && stage === "plan" && <>
                <KeysHint/>
                <ModernSection title={t("ui_new.restore.plan_title")} description={t("ui_new.restore.plan_description")}>
                    <RestoreDeviceList devices={state.devices}/>
                    {nothingToRestore && <p role="alert" className="mt-3 text-sm text-alarm-text">{t("ui_new.restore.nothing_to_restore")}</p>}
                    <div className="mt-4">
                        <PrimaryButton filled disabled={start.isPending || !canStart} onClick={() => start.mutate({})}>
                            <RotateCcw size={14} className="mr-2 inline" aria-hidden/>{t("ui_new.restore.start")}
                        </PrimaryButton>
                    </div>
                </ModernSection>
                {scenarioSection}
            </>}

            {state && stage === "running" && <>
                <ModernSection title={t("ui_new.restore.running_title")} description={t("ui_new.restore.running_description")}>
                    <NextDevice state={state}/>
                    <div className="mt-4">
                        <PrimaryButton disabled={stop.isPending} onClick={() => stop.mutate({})}>{t("ui_new.restore.stop")}</PrimaryButton>
                    </div>
                </ModernSection>
                <ModernSection title={t("ui_new.restore.progress_title")}>
                    <RestoreDeviceList devices={state.devices}/>
                </ModernSection>
                {scenarioSection}
            </>}

            {state && stage === "done" && <>
                <ModernSection title={t("ui_new.restore.done_title")} icon={<CheckCircle2 size={16}/>}>
                    <p className="text-sm text-ink">
                        {countOf(state.devices, "manual") > 0 ? t("ui_new.restore.done_body_manual") : t("ui_new.restore.done_body")}
                    </p>
                </ModernSection>
                <ModernSection title={t("ui_new.restore.progress_title")}>
                    <RestoreDeviceList devices={state.devices}/>
                </ModernSection>
                {scenarioSection}
            </>}
        </div>
    </PageComponent>;
};

export const RestorePage = () => (
    <Suspense fallback={<PageSkeleton cards={3}/>}>
        <RestorePageContent/>
    </Suspense>
);
