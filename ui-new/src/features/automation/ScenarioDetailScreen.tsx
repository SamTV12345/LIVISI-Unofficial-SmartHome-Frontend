import {Suspense, useCallback, useMemo, useState} from "react";
import {useParams} from "react-router-dom";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Interaction} from "@/models/Interaction";
import {patchAllThings, useAllThings} from "@/app/allThings";
import {ModernSection} from "@/components/ui/ModernSurface";
import {Bolt, Calendar, Save, Workflow} from "lucide-react";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {HeatingAutomationEditor} from "@/features/automation/HeatingAutomationEditor";
import {AutomationRuleEditor} from "@/features/automation/AutomationRuleEditor";
import {
    readAutomationState,
    readAutomationWritableStateBinding
} from "@/features/automation/automationPresentation";
import {AutomationRuleDraft} from "@/features/automation/ruleDraftTypes";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {buildInteractionRulesFromDrafts} from "@/features/automation/ruleDraftBuilding";
import {createRuleDraftsFromInteraction} from "@/features/automation/ruleDraftParsing";
import {validateAutomationRuleDrafts} from "@/features/automation/automationRuleEditor";
import {
    applyHeatingSchedulesToInteraction,
    HeatingDaySchedule,
    isHeatingAutomation,
    parseHeatingDaySchedules,
    validateHeatingSchedules
} from "@/features/automation/heatingAutomation";
import {disabledTimestamp} from "@/features/automation/newScenario";
import {useTranslation} from "react-i18next";
import {planParts, planProblem, readPlan, type Plan} from "@/features/automation/plans";
import {PlanEditor} from "@/features/automation/PlanEditor";
import {DurationField} from "@/features/automation/DurationField";
import {DeleteScenario} from "@/features/automation/DeleteScenario";
// The form starts anew with what was saved, so a message inside of it would be gone at once.
import {toast} from "@/lib/useToast";
import {showFailure} from "@/lib/api/failure";
import type {Message} from "@/features/notifications/messages";
import {useNotifications} from "@/features/notifications/useNotifications";
import {prepareMessages, storeMessages} from "@/features/automation/useScenarioMessages";
import {CopyScenario} from "@/features/automation/CopyScenario";

const toDateTimeInput = (isoDateTime?: string): string => {
    if (!isoDateTime) return "";
    const date = new Date(isoDateTime);
    if (Number.isNaN(date.getTime())) return "";
    const offsetMs = date.getTimezoneOffset() * 60_000;
    const localDate = new Date(date.getTime() - offsetMs);
    return localDate.toISOString().slice(0, 16);
};

const toISOStringOrUndefined = (localDateTime: string): string | undefined => {
    if (!localDateTime) return undefined;
    const parsed = new Date(localDateTime);
    if (Number.isNaN(parsed.getTime())) return undefined;
    return parsed.toISOString();
};

const isLegacyDisabledWindow = (validFromInput: string, validToInput: string): boolean => {
    if (!validFromInput || !validToInput) {
        return false;
    }

    const validFromDate = new Date(validFromInput);
    const validToDate = new Date(validToInput);
    if (Number.isNaN(validFromDate.getTime()) || Number.isNaN(validToDate.getTime())) {
        return false;
    }

    return validFromDate.getFullYear() === 2000 && validToDate.getFullYear() === 2000;
};

const PLAN_TITLES: Record<Plan["kind"], string> = {
    windowReduction: "ui_new.window_reduction.title", presence: "ui_new.presence.title", mould: "ui_new.mould.title"
};

/** The editor drafts start from the stored interaction and start again when it changes. */
const ScenarioDetailForm = ({interaction, interactionId, messages}: {interaction: Interaction; interactionId: string; messages: Message[]}) => {
    const {t} = useTranslation();
    const allThings = useAllThings();
    const automationState = useMemo(() => readAutomationState(interaction, allThings), [allThings, interaction]);
    const writableStateBinding = useMemo(() => readAutomationWritableStateBinding(interaction), [interaction]);
    const canPersistAutomationEnabled = writableStateBinding !== undefined || !interaction?.isInternal;
    const heatingAutomation = useMemo(() => isHeatingAutomation(interaction), [interaction]);
    const capabilityCatalog = useMemo(() => buildCapabilityCatalog(allThings), [allThings]);

    const [plan, setPlan] = useState(() => readPlan(interaction));
    const [name, setName] = useState(interaction.name ?? "");
    const [description, setDescription] = useState(interaction.tags?.description ?? "");
    const [homeVisible, setHomeVisible] = useState(interaction.tags?.homeScreenVisible === "true");
    const [automationEnabled, setAutomationEnabled] = useState(automationState === "Aktiv");
    const [validFrom, setValidFrom] = useState(toDateTimeInput(interaction.validFrom));
    const [validTo, setValidTo] = useState(toDateTimeInput(interaction.validTo));
    const [heatingSchedules, setHeatingSchedules] = useState<HeatingDaySchedule[]>(() => parseHeatingDaySchedules(interaction));
    const [ruleDrafts, setRuleDrafts] = useState<AutomationRuleDraft[]>(() => createRuleDraftsFromInteraction(interaction, messages));
    const [freezeTime, setFreezeTime] = useState(interaction.freezeTime ?? 0);
    const saveMutation = apiQueryClient.useMutation("put", "/interaction/{id}", {meta: {failed: t("ui_new.automation.save_failed")}});
    const triggerMutation = apiQueryClient.useMutation("post", "/interaction/{id}/trigger", {meta: {failed: t("ui_new.automation.trigger_failed")}});
    const [preparing, setPreparing] = useState(false);
    const savePending = saveMutation.isPending || preparing;
    const triggerPending = triggerMutation.isPending;
    const [error, setError] = useState<string | undefined>(undefined);
    const heatingValidation = useMemo(() => validateHeatingSchedules(heatingSchedules), [heatingSchedules]);
    const ruleValidation = useMemo(() => validateAutomationRuleDrafts(ruleDrafts), [ruleDrafts]);

    const heatingRoomName = useMemo(() => {
        if (!heatingAutomation) return undefined;
        const firstTarget = heatingSchedules.find((schedule) => schedule.targetCapability)?.targetCapability;
        if (!firstTarget) return undefined;

        const capabilityId = firstTarget.replace("/capability/", "");
        const device = Object.values(allThings.devices ?? {}).find((entry) => {
            const capabilities = Array.isArray(entry.capabilityData) ? entry.capabilityData : [];
            if (capabilities.some((capability) => capability.id === capabilityId)) {
                return true;
            }
            return (entry.capabilities ?? []).some((capabilityRef) => capabilityRef.replace("/capability/", "") === capabilityId);
        });

        return device?.locationData?.config?.name ?? device?.config?.name;
    }, [allThings.devices, heatingAutomation, heatingSchedules]);

    const onSave = useCallback(async () => {
        if (!interaction || savePending) return;

        if (heatingAutomation) {
            if (heatingSchedules.length === 0) {
                setError(t("ui_new.automation.heating_no_rules"));
                return;
            }
            if (heatingSchedules.some((schedule) => !schedule.targetCapability)) {
                setError(t("ui_new.automation.heating_no_target"));
                return;
            }
            const validationMessage = validateHeatingSchedules(heatingSchedules);
            if (validationMessage) {
                setError(t("ui_new.automation.heating_invalid", {message: validationMessage}));
                return;
            }
        }
        const missing = plan && planProblem(plan, allThings);
        if (missing) {
            setError(t(missing));
            return;
        }
        if (!heatingAutomation && !plan) {
            const validationMessage = validateAutomationRuleDrafts(ruleDrafts);
            if (validationMessage) {
                setError(t("ui_new.automation.rules_invalid", {message: validationMessage}));
                return;
            }
        }

        const nextTags: Record<string, string> = {
            ...(interaction.tags ?? {}),
            description: description.trim(),
            homeScreenVisible: homeVisible ? "true" : "false"
        };
        if (writableStateBinding?.container === "tags") {
            nextTags[writableStateBinding.key] = automationEnabled ? "true" : "false";
        }

        let nextInteractionBase: Interaction = {
            ...interaction,
            name: name.trim(),
            tags: nextTags,
            freezeTime,
            validFrom: toISOStringOrUndefined(validFrom),
            validTo: toISOStringOrUndefined(validTo)
        };

        if (writableStateBinding?.container === "interaction") {
            nextInteractionBase = {
                ...(nextInteractionBase as unknown as Record<string, unknown>),
                [writableStateBinding.key]: automationEnabled
            } as Interaction;
        }

        if (plan) {
            nextInteractionBase = {...nextInteractionBase, ...planParts(plan, allThings, nextInteractionBase)};
        } else if (!heatingAutomation) {
            let drafts: AutomationRuleDraft[];
            setPreparing(true);
            try {
                drafts = await prepareMessages(ruleDrafts, interactionId, allThings.interactions as Interaction[] | undefined);
                // Kept, so that a second try does not ask for new states again.
                setRuleDrafts(drafts);
                await storeMessages(drafts, interactionId, nextInteractionBase.name || t("ui_new.automation.edit_title"));
            } catch (problem) {
                showFailure(t("ui_new.automation.message_failed"), problem);
                return;
            } finally {
                setPreparing(false);
            }
            nextInteractionBase = {
                ...nextInteractionBase,
                rules: buildInteractionRulesFromDrafts(drafts, capabilityCatalog)
            };
        }

        const nextInteraction = heatingAutomation
            ? applyHeatingSchedulesToInteraction(nextInteractionBase, heatingSchedules)
            : nextInteractionBase;

        setError(undefined);
        saveMutation.mutate({params: {path: {id: interactionId}}, body: nextInteraction}, {
            onSuccess: (response) => {
                const persisted = (response as Interaction | undefined) ?? nextInteraction;
                queryClient.setQueryData(
                    apiQueryClient.queryOptions("get", "/interaction/{id}", {params: {path: {id: interactionId}}}).queryKey,
                    persisted
                );
                patchAllThings((current) => {
                    const interactions = current.interactions ?? [];
                    return {
                        ...current,
                        interactions: interactions.some((entry) => entry.id === persisted.id)
                            ? interactions.map((entry) => entry.id === persisted.id ? persisted : entry)
                            : [...interactions, persisted]
                    };
                });
                toast({title: t("ui_new.automation.save_success")});
            }
        });
    }, [allThings, automationEnabled, capabilityCatalog, description, freezeTime, heatingAutomation, heatingSchedules, homeVisible, interaction, interactionId, name, plan, ruleDrafts, savePending, saveMutation, t, validFrom, validTo, writableStateBinding]);

    const onTrigger = useCallback(() => {
        if (triggerPending) return;
        setError(undefined);
        triggerMutation.mutate({params: {path: {id: interactionId}}}, {
            onSuccess: () => toast({title: t("ui_new.automation.trigger_success")})
        });
    }, [interactionId, t, triggerMutation, triggerPending]);

    return (
        <PageComponent title={interaction.name ?? t("ui_new.automation.edit_title")} to="/automation" subtitle={heatingAutomation ? t("ui_new.automation.heating_editor_subtitle") : t("ui_new.automation.edit_subtitle") }>
            <div className="space-y-5">
                {error && <div className="rounded-xl border border-alarm bg-alarm px-4 py-3 text-sm text-alarm-text">{error}</div>}
                {heatingAutomation && heatingValidation && (
                    <div className="rounded-xl border border-warn bg-warn px-4 py-3 text-sm text-warn-ink">
                        {t("ui_new.automation.heating_validation_label")}: {heatingValidation}
                    </div>
                )}
                {!heatingAutomation && !plan && ruleValidation && (
                    <div className="rounded-xl border border-warn bg-warn px-4 py-3 text-sm text-warn-ink">
                        {t("ui_new.automation.rule_validation_label")}: {ruleValidation}
                    </div>
                )}

                {heatingAutomation && (
                    <ModernSection
                        title={t("ui_new.automation.heating_plan_title")}
                        description={t("ui_new.automation.heating_plan_description")}
                        icon={<Workflow size={18}/>}
                    >
                        <HeatingAutomationEditor
                            schedules={heatingSchedules}
                            roomName={heatingRoomName}
                            onChange={setHeatingSchedules}
                        />
                    </ModernSection>
                )}

                {plan && (
                    <ModernSection title={t(PLAN_TITLES[plan.kind])} icon={<Workflow size={18}/>}>
                        <PlanEditor plan={plan} roomId={interaction.tags?.locationId} onChange={setPlan}/>
                    </ModernSection>
                )}

                {!heatingAutomation && !plan && (
                    <ModernSection
                        title={t("ui_new.automation.edit_rules_title")}
                        description={t("ui_new.automation.edit_rules_description")}
                        icon={<Workflow size={18}/>}
                    >
                        <AutomationRuleEditor drafts={ruleDrafts} catalog={capabilityCatalog} onChange={setRuleDrafts}/>
                    </ModernSection>
                )}

                <ModernSection
                    title={t("ui_new.automation.configuration_title")}
                    description={heatingAutomation
                        ? t("ui_new.automation.configuration_description_heating")
                        : t("ui_new.automation.configuration_description_default")
                    }
                    icon={<Calendar size={18}/>}
                >
                    <div className="grid gap-3">
                        <label className="text-sm text-ink">
                            <span className="mb-1 block font-medium">{t("ui_new.common.name")}</span>
                            <input
                                value={name}
                                onChange={(event) => setName(event.target.value)}
                                className="w-full rounded-lg border border-line-strong bg-surface p-2 focus:border-line-strong focus:outline-none focus:ring-2 focus:ring-line-strong"
                            />
                        </label>
                        <label className="text-sm text-ink">
                            <span className="mb-1 block font-medium">{t("ui_new.common.description")}</span>
                            <input
                                value={description}
                                onChange={(event) => setDescription(event.target.value)}
                                className="w-full rounded-lg border border-line-strong bg-surface p-2 focus:border-line-strong focus:outline-none focus:ring-2 focus:ring-line-strong"
                            />
                        </label>
                        <label className="inline-flex items-center gap-2 text-sm text-ink">
                            <input
                                type="checkbox"
                                checked={homeVisible}
                                onChange={(event) => setHomeVisible(event.target.checked)}
                                className="h-4 w-4 rounded border-line-strong"
                            />
                            {t("ui_new.automation.show_on_home")}
                        </label>
                        <label className="inline-flex items-center gap-2 text-sm text-ink">
                            <input
                                type="checkbox"
                                checked={automationEnabled}
                                onChange={(event) => {
                                    const nextEnabled = event.target.checked;
                                    setAutomationEnabled(nextEnabled);

                                    // Interactions without explicit enabled flag are toggled through validFrom/validTo.
                                    if (!writableStateBinding && !interaction?.isInternal) {
                                        if (nextEnabled) {
                                            if (heatingAutomation || isLegacyDisabledWindow(validFrom, validTo)) {
                                                setValidFrom("");
                                                setValidTo("");
                                            }
                                        } else {
                                            const disabledInput = toDateTimeInput(disabledTimestamp());
                                            setValidFrom(disabledInput);
                                            setValidTo(disabledInput);
                                        }
                                    }
                                }}
                                disabled={!canPersistAutomationEnabled}
                                className="h-4 w-4 rounded border-line-strong"
                            />
                            {t("ui_new.automation.enabled")}
                        </label>
                        {!canPersistAutomationEnabled && (
                            <div className="text-xs text-ink-soft">
                                {t("ui_new.automation.enabled_readonly_hint")}
                            </div>
                        )}
                        {!heatingAutomation && (
                            <DurationField
                                label={t("ui_new.automation.freeze_time")}
                                hint={t("ui_new.automation.freeze_time_hint")}
                                seconds={freezeTime}
                                onChange={setFreezeTime}
                            />
                        )}
                        {!heatingAutomation && (
                            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                                <label className="text-sm text-ink">
                                    <span className="mb-1 block font-medium">{t("ui_new.automation.valid_from")}</span>
                                    <input
                                        type="datetime-local"
                                        value={validFrom}
                                        onChange={(event) => setValidFrom(event.target.value)}
                                        className="w-full rounded-lg border border-line-strong bg-surface p-2 focus:border-line-strong focus:outline-none focus:ring-2 focus:ring-line-strong"
                                    />
                                </label>
                                <label className="text-sm text-ink">
                                    <span className="mb-1 block font-medium">{t("ui_new.automation.valid_to")}</span>
                                    <input
                                        type="datetime-local"
                                        value={validTo}
                                        onChange={(event) => setValidTo(event.target.value)}
                                        className="w-full rounded-lg border border-line-strong bg-surface p-2 focus:border-line-strong focus:outline-none focus:ring-2 focus:ring-line-strong"
                                    />
                                </label>
                            </div>
                        )}
                    </div>
                    <div className="mt-4 grid grid-cols-1 gap-2 md:grid-cols-2">
                        <PrimaryButton
                            filled
                            disabled={savePending}
                            onClick={() => {
                                void onSave();
                            }}
                        >
                            <span className="inline-flex items-center gap-2"><Save size={14}/>{savePending ? t("ui_new.automation.saving") : t("ui_new.automation.save")}</span>
                        </PrimaryButton>
                        <PrimaryButton
                            filled
                            status="warning"
                            disabled={triggerPending}
                            onClick={() => {
                                void onTrigger();
                            }}
                        >
                            <span className="inline-flex items-center gap-2"><Bolt size={14}/>{triggerPending ? t("ui_new.automation.running") : t("ui_new.automation.execute")}</span>
                        </PrimaryButton>
                    </div>
                </ModernSection>
                <CopyScenario interaction={interaction}/>
                <DeleteScenario interactionId={interactionId}/>
            </div>
        </PageComponent>
    );
};

const ScenarioDetailContent = ({interactionId}: {interactionId: string}) => {
    const {data} = apiQueryClient.useSuspenseQuery("get", "/interaction/{id}", {
        params: {path: {id: interactionId}}
    });
    const allThings = useAllThings();
    const {messages} = useNotifications();
    const interaction = data as Interaction;
    const stateKey = `${JSON.stringify(interaction)}|${readAutomationState(interaction, allThings)}`;
    return <ScenarioDetailForm key={stateKey} interaction={interaction} interactionId={interactionId} messages={messages}/>;
};

export const ScenarioDetailScreen = () => {
    const {t} = useTranslation();
    const params = useParams<{ id: string }>();
    const interactionId = params.id;

    if (!interactionId) {
        return (
            <PageComponent title={t("ui_new.automation.edit_title")} to="/automation">
                <div className="space-y-4">
                    <div className="rounded-xl border border-alarm bg-alarm px-4 py-3 text-sm text-alarm-text">{t("ui_new.automation.id_missing")}</div>
                </div>
            </PageComponent>
        );
    }

    return (
        <Suspense fallback={<PageSkeleton cards={3}/>}>
            <ScenarioDetailContent interactionId={interactionId}/>
        </Suspense>
    );
};
