import {Suspense} from "react";
import {useTranslation} from "react-i18next";
import {CheckCircle2, DatabaseBackup, Hourglass, KeyRound, RotateCcw} from "lucide-react";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernHero, ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";
import {RestoreDeviceList} from "@/features/settings/restore/RestoreDeviceList";
import {RestoreScenarioList} from "@/features/settings/restore/RestoreScenarioList";
import {countOf, nextToReset, problemCode, scenariosToShow, scenariosWaiting, stageOf, type RestoreState} from "@/features/settings/restore/restoreModel";

// While the controller looks for devices, the page asks again for what it found.
const RUNNING_POLL_MS = 2000;

const KeysHint = () => {
    const {t} = useTranslation();
    return <div className="flex gap-3 rounded-xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900 dark:border-amber-900 dark:bg-slate-900 dark:text-amber-200">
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
        return <p className="rounded-lg bg-gray-50 p-4 text-sm text-slate-600 dark:bg-slate-950 dark:text-slate-300">{t("ui_new.restore.nothing_left")}</p>;
    }
    return <div className="rounded-lg border border-cyan-100 bg-cyan-50/60 p-4 dark:border-cyan-900 dark:bg-slate-950" data-testid="restore-next">
        <div className="text-xs uppercase tracking-wide text-slate-500 dark:text-slate-400">{t("ui_new.restore.next_title")}</div>
        <div className="mt-1 text-lg font-semibold text-gray-900 dark:text-slate-100">{next.name}</div>
        <div className="text-sm text-slate-600 dark:text-slate-300">
            {[next.type, next.room].filter(Boolean).join(" · ")}
        </div>
        <p className="mt-2 text-sm text-gray-800 dark:text-slate-200">{t("ui_new.restore.next_body")}</p>
        {next.reason && <p className="mt-2 text-sm text-red-700 dark:text-red-400">{t("ui_new.restore.failed_reason", {reason: next.reason})}</p>}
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
    const start = apiQueryClient.useMutation("post", "/restore/start", {onSuccess: accept});
    const stop = apiQueryClient.useMutation("post", "/restore/stop", {onSuccess: accept});

    const problem = problemCode(error);
    const startProblem = start.error ? (problemCode(start.error) ?? "OTHER") : undefined;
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

    return <PageComponent title={t("ui_new.restore.page_title")} to="/settings">
        <div className="space-y-5 p-4 md:p-6">
            <ModernHero
                title={t("ui_new.restore.page_title")}
                subtitle={t("ui_new.restore.hero_subtitle")}
                badges={state ? [
                    {label: t("ui_new.restore.badge_open", {count: open}), icon: <Hourglass size={14}/>},
                    {label: t("ui_new.restore.badge_restored", {count: restored}), icon: <CheckCircle2 size={14}/>}
                ] : []}
            />

            {!state && !error && <PageSkeleton cards={2}/>}

            {problem === "NOTHING_SAVED" && (
                <ModernSection title={t("ui_new.restore.nothing_saved_title")} icon={<DatabaseBackup size={16}/>}>
                    <p className="text-sm text-gray-800 dark:text-slate-200">{t("ui_new.restore.nothing_saved_body")}</p>
                </ModernSection>
            )}
            {error && problem !== "NOTHING_SAVED" && (
                <p role="alert" className="text-sm text-red-600">{t("ui_new.restore.load_failed")}</p>
            )}

            {state && stage === "plan" && <>
                <KeysHint/>
                <ModernSection title={t("ui_new.restore.plan_title")} description={t("ui_new.restore.plan_description")}>
                    <RestoreDeviceList devices={state.devices}/>
                    {startProblem && <p role="alert" className="mt-3 text-sm text-red-600">
                        {startProblem === "NOTHING_TO_RESTORE" ? t("ui_new.restore.nothing_to_restore") : t("ui_new.restore.start_failed")}
                    </p>}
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
                        {stop.isError && <p role="alert" className="mt-2 text-sm text-red-600">{t("ui_new.restore.stop_failed")}</p>}
                    </div>
                </ModernSection>
                <ModernSection title={t("ui_new.restore.progress_title")}>
                    <RestoreDeviceList devices={state.devices}/>
                </ModernSection>
                {scenarioSection}
            </>}

            {state && stage === "done" && <>
                <ModernSection title={t("ui_new.restore.done_title")} icon={<CheckCircle2 size={16}/>}>
                    <p className="text-sm text-gray-800 dark:text-slate-200">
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
