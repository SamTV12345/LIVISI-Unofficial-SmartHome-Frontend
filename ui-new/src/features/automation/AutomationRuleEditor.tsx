import {Plus, Trash2, TriangleAlert} from "lucide-react";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {SliderCDN} from "@/components/ui/Slider";
import {AutomationRuleDraft, CapabilityCatalog, CapabilityOption, clampLevel, LEVEL_RANGES, SUN_OFFSET, SunEvent} from "@/features/automation/ruleDraftTypes";
import {createDefaultRuleDraft, stateTrigger, switchActionKind, switchTriggerKind} from "@/features/automation/automationRuleEditor";
import {asNumber, asRecord, asString, DAY_MASK_OPTIONS, getDayMaskLabel, normalizeCapabilityId} from "@/features/automation/ruleDraftSupport";
import {stateInfoOf} from "@/features/automation/ruleStates";
import {optionLabel, RuleStateTest, useStateLabel} from "@/features/automation/RuleStateTest";
import {RuleMessageEditor} from "@/features/automation/RuleMessageEditor";
import {RuleConditions} from "@/features/automation/RuleConditions";
import {DurationField} from "@/features/automation/DurationField";
import {constant, readConstant} from "@/features/automation/ruleFunctions";
import {FIELD} from "@/components/ui/TextInput";
import {cn} from "@/lib/utils";
import {useTranslation} from "react-i18next";
import {Link} from "react-router-dom";

type AutomationRuleEditorProps = {
    drafts: AutomationRuleDraft[],
    catalog: CapabilityCatalog,
    onChange: (nextDrafts: AutomationRuleDraft[]) => void
};

const selectClassName = cn(FIELD, "text-base");
const inputClassName = selectClassName;

const targetOptionsForAction = (kind: AutomationRuleDraft["action"]["kind"], catalog: CapabilityCatalog) => {
    if (kind === "onState" || kind === "switchTimer") return catalog.switchTargets;
    if (kind === "setpoint") return catalog.setpointTargets;
    if (kind === "level") return catalog.levelTargets;
    if (kind === "shutter") return catalog.shutterTargets;
    if (kind === "notify") return catalog.notifyTargets;
    return catalog.options;
};

const sourceOptionsForTrigger = (kind: AutomationRuleDraft["trigger"]["kind"], catalog: CapabilityCatalog) => {
    if (kind === "button") return catalog.buttonSources;
    if (kind === "weekly") return catalog.calendarSources;
    if (kind === "sun") return catalog.sunSources;
    if (kind === "state") return catalog.stateSources;
    return catalog.options;
};

/** The device a stored rule points to stays selectable, even if it would not be offered for a new rule. */
const withCurrent = (options: CapabilityOption[], id: string, catalog: CapabilityCatalog): CapabilityOption[] => {
    const current = catalog.byId.get(id);
    return !current || options.includes(current) ? options : [current, ...options];
};

const text = (value: unknown): string => {
    const raw = readConstant(value);
    return typeof raw === "string" ? raw : "";
};

type FurtherProps<T> = {title: string, entries: T[], link: "source" | "target", catalog: CapabilityCatalog, onChange: (entries: T[]) => void};

/** The triggers or actions after the first one. They cannot be edited here, but taken out. */
const Further = <T,>({title, entries, link, catalog, onChange}: FurtherProps<T>) => {
    const {t} = useTranslation();
    if (entries.length === 0) return null;
    const nameOf = (entry: T) => {
        const id = asString(asRecord(entry)?.[link]);
        const option = id ? catalog.byId.get(normalizeCapabilityId(id)) : undefined;
        return option ? optionLabel({...option, label: option.deviceName ?? option.label}) : t("ui_new.rule_editor.unknown_device");
    };
    return <div className="mt-3">
        <p className="text-sm text-ink-soft">{title}</p>
        <ul aria-label={title} className="mt-1 divide-y rounded-xl border">
            {entries.map((entry, index) => <li key={index} className="flex min-h-12 items-center justify-between gap-3 pl-4 text-ink">
                {nameOf(entry)}
                <button type="button" className="grid size-11 shrink-0 place-items-center rounded-xl text-alarm-text hover:bg-alarm"
                        aria-label={t("ui_new.rule_editor.remove_further", {name: nameOf(entry)})} onClick={() => onChange(entries.filter((_, at) => at !== index))}>
                    <Trash2 size={14}/>
                </button>
            </li>)}
        </ul>
    </div>;
};

const updateRule = (drafts: AutomationRuleDraft[], index: number, nextRule: AutomationRuleDraft): AutomationRuleDraft[] => {
    return drafts.map((entry, currentIndex) => currentIndex === index ? nextRule : entry);
};

export const AutomationRuleEditor = ({drafts, catalog, onChange}: AutomationRuleEditorProps) => {
    const {t} = useTranslation();
    const stateLabel = useStateLabel();
    const addRule = () => {
        onChange([...drafts, createDefaultRuleDraft(catalog)]);
    };

    if (drafts.length === 0) {
        return (
            <div className="space-y-3">
                <div className="rounded-xl border border-dashed border-line-strong bg-surface-soft p-4 text-sm text-ink-soft">
                    {t("ui_new.rule_editor.no_rules")}
                </div>
                <PrimaryButton onClick={addRule}>
                    <span className="inline-flex items-center gap-2"><Plus size={14}/>{t("ui_new.rule_editor.add_rule")}</span>
                </PrimaryButton>
            </div>
        );
    }

    return (
        <div className="space-y-4">
            {drafts.map((draft, ruleIndex) => {
                const triggerSourceValue = draft.trigger.kind !== "unknown" ? draft.trigger.source : "";
                const actionTargetValue = "target" in draft.action ? draft.action.target : "";
                const sourceOptions = withCurrent(sourceOptionsForTrigger(draft.trigger.kind, catalog), triggerSourceValue, catalog);
                const targetOptions = withCurrent(targetOptionsForAction(draft.action.kind, catalog), actionTargetValue, catalog);
                const stateInfo = draft.trigger.kind === "state" ? stateInfoOf(catalog.byId.get(draft.trigger.source)) : undefined;

                return (
                    <div key={`rule-editor-${ruleIndex}`} className="rounded-2xl border border-line-strong p-4 md:p-5">
                        <div className="flex items-center gap-2">
                            <div className="text-sm font-semibold text-ink">{t("ui_new.rule_editor.rule_number", {index: ruleIndex + 1})}</div>
                            <button
                                type="button"
                                className="ml-auto grid size-11 place-items-center rounded-xl text-alarm-text hover:bg-alarm"
                                onClick={() => onChange(drafts.filter((_, index) => index !== ruleIndex))}
                                aria-label={t("ui_new.rule_editor.remove_rule")}
                            >
                                <Trash2 size={14}/>
                            </button>
                        </div>

                        {!draft.editable && (
                            <div className="mt-3 rounded-lg border border-warn bg-warn p-3 text-sm text-warn-ink">
                                <div className="inline-flex items-center gap-2"><TriangleAlert size={14}/>{t("ui_new.rule_editor.complex_rule_readonly")}</div>
                            </div>
                        )}

                        {draft.editable && (
                            <div className="mt-2 space-y-5">
                                <div className="grid gap-x-6 md:grid-cols-[6rem_1fr] md:[&>*:not(:first-child)]:col-start-2">
                                    <div className="text-xl font-semibold tracking-tight md:row-span-2">{t("ui_new.automation.when")}</div>
                                    <div className="mt-3 grid gap-3 md:grid-cols-2">
                                        <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                            {t("ui_new.rule_editor.trigger_label")}
                                            <select
                                                className={selectClassName}
                                                value={draft.trigger.kind}
                                                onChange={(event) => {
                                                    const nextKind = event.target.value as "button" | "weekly" | "sun" | "state";
                                                    onChange(updateRule(drafts, ruleIndex, switchTriggerKind(draft, nextKind, catalog)));
                                                }}
                                            >
                                                <option value="button">{t("ui_new.rule_editor.trigger_button_press")}</option>
                                                <option value="weekly">{t("ui_new.rule_editor.trigger_time")}</option>
                                                {(catalog.sunSources.length > 0 || draft.trigger.kind === "sun") && (
                                                    <option value="sun">{t("ui_new.rule_editor.trigger_sun")}</option>
                                                )}
                                                {(catalog.stateSources.length > 0 || draft.trigger.kind === "state") && (
                                                    <option value="state">{t("ui_new.rule_editor.trigger_state")}</option>
                                                )}
                                            </select>
                                        </label>

                                        <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                            {t("ui_new.rule_editor.source_label")}
                                            <select
                                                className={selectClassName}
                                                value={triggerSourceValue}
                                                onChange={(event) => {
                                                    if (draft.trigger.kind === "button") {
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            trigger: {
                                                                kind: "button",
                                                                source: event.target.value,
                                                                buttonIndex: draft.trigger.buttonIndex,
                                                                namespace: draft.trigger.namespace
                                                            }
                                                        }));
                                                        return;
                                                    }

                                                    if (draft.trigger.kind === "state") {
                                                        onChange(updateRule(drafts, ruleIndex, {...draft, trigger: stateTrigger(catalog, event.target.value)}));
                                                        return;
                                                    }

                                                    if (draft.trigger.kind === "sun") {
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            trigger: {...draft.trigger, source: event.target.value}
                                                        }));
                                                        return;
                                                    }

                                                    if (draft.trigger.kind === "weekly") {
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            trigger: {
                                                                kind: "weekly",
                                                                source: event.target.value
                                                                ,
                                                                startTime: draft.trigger.startTime,
                                                                dayOfWeek: draft.trigger.dayOfWeek,
                                                                recurrenceInterval: draft.trigger.recurrenceInterval,
                                                                namespace: draft.trigger.namespace
                                                            }
                                                        }));
                                                    }
                                                }}
                                            >
                                                {sourceOptions.map((option) => (
                                                    <option key={option.id} value={option.id}>
                                                        {draft.trigger.kind === "state" ? stateLabel(option, stateInfoOf(option)) : optionLabel(option)}
                                                    </option>
                                                ))}
                                            </select>
                                        </label>
                                    </div>

                                    {draft.trigger.kind === "button" && (
                                        <div className="mt-3 grid gap-3 md:grid-cols-2">
                                            <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                                {t("ui_new.rule_editor.button_label")}
                                                <select
                                                    className={selectClassName}
                                                    value={draft.trigger.buttonIndex}
                                                    onChange={(event) => {
                                                        if (draft.trigger.kind !== "button") return;
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            trigger: {
                                                                kind: "button",
                                                                source: draft.trigger.source,
                                                                namespace: draft.trigger.namespace,
                                                                buttonIndex: Number.parseInt(event.target.value, 10)
                                                            }
                                                        }));
                                                    }}
                                                >
                                                    {[1, 2, 3, 4].map((buttonIndex) => (
                                                        <option key={buttonIndex} value={buttonIndex}>{t("ui_new.rule_editor.button_pressed", {index: buttonIndex})}</option>
                                                    ))}
                                                </select>
                                            </label>
                                        </div>
                                    )}

                                    {draft.trigger.kind === "state" && stateInfo && (
                                        <div>
                                            <RuleStateTest
                                                info={stateInfo}
                                                test={draft.trigger.test}
                                                mood="when"
                                                onChange={(test) => {
                                                    if (draft.trigger.kind !== "state") return;
                                                    const property = stateInfo.kind !== "event" ? stateInfo.property : test.operator === "Changed" ? undefined : stateInfo.limit.property;
                                                    onChange(updateRule(drafts, ruleIndex, {...draft, trigger: {...draft.trigger, property, test}}));
                                                }}
                                            />
                                        </div>
                                    )}

                                    {draft.trigger.kind === "sun" && (
                                        <div className="mt-3 grid gap-3 md:grid-cols-2">
                                            <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                                {t("ui_new.rule_editor.sun_event")}
                                                <select
                                                    className={selectClassName}
                                                    value={draft.trigger.event}
                                                    onChange={(event) => {
                                                        if (draft.trigger.kind !== "sun") return;
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            trigger: {...draft.trigger, event: event.target.value as SunEvent}
                                                        }));
                                                    }}
                                                >
                                                    <option value="Sunrise">{t("ui_new.rule_editor.sun_rise")}</option>
                                                    <option value="Sunset">{t("ui_new.rule_editor.sun_set")}</option>
                                                </select>
                                            </label>
                                            <div className="flex flex-col gap-1 text-sm text-ink-soft">
                                                <div className="flex items-center justify-between">
                                                    <span>{t("ui_new.rule_editor.sun_offset")}</span>
                                                    <span className="text-sm font-semibold text-ink">{draft.trigger.offsetMinutes} {t("ui_new.rule_editor.sun_minutes")}</span>
                                                </div>
                                                <div className="mt-3">
                                                    <SliderCDN
                                                        min={SUN_OFFSET.min}
                                                        max={SUN_OFFSET.max}
                                                        step={SUN_OFFSET.step}
                                                        variant="default"
                                                        value={[draft.trigger.offsetMinutes]}
                                                        onValueChange={(values) => {
                                                            if (draft.trigger.kind !== "sun") return;
                                                            onChange(updateRule(drafts, ruleIndex, {
                                                                ...draft,
                                                                trigger: {...draft.trigger, offsetMinutes: values[0]}
                                                            }));
                                                        }}
                                                    />
                                                </div>
                                            </div>
                                        </div>
                                    )}

                                    {draft.trigger.kind === "weekly" && (
                                        <div className="mt-3 grid gap-3 md:grid-cols-2">
                                            <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                                {t("ui_new.common.time")}
                                                <input
                                                    type="time"
                                                    className={inputClassName}
                                                    value={draft.trigger.startTime}
                                                    onChange={(event) => {
                                                        if (draft.trigger.kind !== "weekly") return;
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            trigger: {
                                                                kind: "weekly",
                                                                source: draft.trigger.source,
                                                                dayOfWeek: draft.trigger.dayOfWeek,
                                                                recurrenceInterval: draft.trigger.recurrenceInterval,
                                                                namespace: draft.trigger.namespace,
                                                                startTime: event.target.value
                                                            }
                                                        }));
                                                    }}
                                                />
                                            </label>
                                            <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                                {t("ui_new.rule_editor.days_label")}
                                                <select
                                                    className={selectClassName}
                                                    value={draft.trigger.dayOfWeek}
                                                    onChange={(event) => {
                                                        if (draft.trigger.kind !== "weekly") return;
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            trigger: {
                                                                kind: "weekly",
                                                                source: draft.trigger.source,
                                                                startTime: draft.trigger.startTime,
                                                                recurrenceInterval: draft.trigger.recurrenceInterval,
                                                                namespace: draft.trigger.namespace,
                                                                dayOfWeek: Number.parseInt(event.target.value, 10)
                                                            }
                                                        }));
                                                    }}
                                                >
                                                    {DAY_MASK_OPTIONS.map((day) => (
                                                        <option key={day.value} value={day.value}>{day.label}</option>
                                                    ))}
                                                </select>
                                            </label>
                                        </div>
                                    )}
                                    <Further title={t("ui_new.rule_editor.more_triggers")} entries={draft.moreTriggers ?? []} link="source" catalog={catalog}
                                             onChange={(moreTriggers) => onChange(updateRule(drafts, ruleIndex, {...draft, moreTriggers}))}/>
                                </div>

                                <div className="grid gap-x-6 border-t pt-5 md:grid-cols-[6rem_1fr]">
                                    <div className="text-xl font-semibold tracking-tight">{t("ui_new.rule_editor.only_if")}</div>
                                    <div>
                                        <RuleConditions
                                            constraints={draft.constraints ?? []}
                                            catalog={catalog}
                                            onChange={(constraints) => onChange(updateRule(drafts, ruleIndex, {...draft, constraints}))}
                                        />
                                        <div className="mt-4 md:w-1/2 md:pr-1.5">
                                            <DurationField
                                                label={t("ui_new.rule_editor.delay")}
                                                hint={t("ui_new.rule_editor.delay_hint")}
                                                seconds={draft.delaySeconds ?? 0}
                                                onChange={(delaySeconds) => onChange(updateRule(drafts, ruleIndex, {...draft, delaySeconds}))}
                                            />
                                        </div>
                                    </div>
                                </div>

                                <div className="grid gap-x-6 border-t pt-5 md:grid-cols-[6rem_1fr] md:[&>*:not(:first-child)]:col-start-2">
                                    <div className="text-xl font-semibold tracking-tight md:row-span-2">{t("ui_new.automation.then")}</div>
                                    <div className="mt-3 grid gap-3 md:grid-cols-2">
                                        <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                            {t("ui_new.rule_editor.action_label")}
                                            <select
                                                className={selectClassName}
                                                value={draft.action.kind}
                                                onChange={(event) => {
                                                    const nextKind = event.target.value as "switchTimer" | "onState" | "level" | "setpoint" | "shutter" | "notify" | "none";
                                                    onChange(updateRule(drafts, ruleIndex, switchActionKind(draft, nextKind, catalog)));
                                                }}
                                            >
                                                <option value="onState">{t("ui_new.rule_editor.action_on_off")}</option>
                                                <option value="switchTimer">{t("ui_new.rule_editor.action_switch_timer")}</option>
                                                <option value="level">{t("ui_new.rule_editor.action_level")}</option>
                                                <option value="setpoint">{t("ui_new.rule_editor.action_setpoint")}</option>
                                                {(catalog.shutterTargets.length > 0 || draft.action.kind === "shutter") && (
                                                    <option value="shutter">{t("ui_new.rule_editor.action_shutter")}</option>
                                                )}
                                                <option value="none">{t("ui_new.rule_editor.action_message")}</option>
                                                {draft.action.kind === "notify" && <option value="notify">{t("ui_new.rule_editor.action_notify")}</option>}
                                            </select>
                                        </label>

                                        {draft.action.kind !== "none" && <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                            {t("ui_new.rule_editor.target_label")}
                                            <select
                                                className={selectClassName}
                                                value={actionTargetValue}
                                                onChange={(event) => {
                                                    if (draft.action.kind === "unknown" || draft.action.kind === "none") return;
                                                    const selected = catalog.byId.get(event.target.value);
                                                    const nextNamespace = selected?.namespace ?? draft.action.namespace;

                                                    if (draft.action.kind === "onState") {
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            action: {
                                                                kind: "onState",
                                                                target: event.target.value,
                                                                namespace: nextNamespace,
                                                                value: draft.action.value
                                                            }
                                                        }));
                                                        return;
                                                    }
                                                    if (draft.action.kind === "switchTimer") {
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            action: {
                                                                kind: "switchTimer",
                                                                target: event.target.value,
                                                                namespace: nextNamespace,
                                                                delaySeconds: draft.action.delaySeconds
                                                            }
                                                        }));
                                                        return;
                                                    }
                                                    if (draft.action.kind === "shutter") {
                                                        onChange(updateRule(drafts, ruleIndex, {...draft, action: {...draft.action, target: event.target.value, namespace: nextNamespace}}));
                                                        return;
                                                    }
                                                    if (draft.action.kind === "level") {
                                                        const property = selected?.levelProperty ?? draft.action.property;
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            action: {
                                                                kind: "level",
                                                                target: event.target.value,
                                                                namespace: nextNamespace,
                                                                property,
                                                                value: clampLevel(property, draft.action.value)
                                                            }
                                                        }));
                                                        return;
                                                    }
                                                    if (draft.action.kind === "setpoint") {
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            action: {
                                                                kind: "setpoint",
                                                                target: event.target.value,
                                                                namespace: nextNamespace,
                                                                temperature: draft.action.temperature
                                                            }
                                                        }));
                                                        return;
                                                    }
                                                    onChange(updateRule(drafts, ruleIndex, {
                                                        ...draft,
                                                        action: {
                                                            kind: "notify",
                                                            target: event.target.value,
                                                            namespace: nextNamespace,
                                                            params: draft.action.params
                                                        }
                                                    }));
                                                }}
                                            >
                                                {targetOptions.map((option) => (
                                                    <option key={option.id} value={option.id}>{optionLabel(option)}</option>
                                                ))}
                                            </select>
                                        </label>}
                                    </div>

                                    {draft.action.kind === "onState" && (
                                        <div className="mt-3 grid gap-3 md:grid-cols-2">
                                            <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                                {t("ui_new.common.status")}
                                                <select
                                                    className={selectClassName}
                                                    value={draft.action.value ? "on" : "off"}
                                                    onChange={(event) => {
                                                        if (draft.action.kind !== "onState") return;
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            action: {
                                                                kind: "onState",
                                                                target: draft.action.target,
                                                                namespace: draft.action.namespace,
                                                                params: draft.action.params,
                                                                value: event.target.value === "on"
                                                            }
                                                        }));
                                                    }}
                                                >
                                                    <option value="on">{t("ui_new.device_detail.turn_on")}</option>
                                                    <option value="off">{t("ui_new.device_detail.turn_off")}</option>
                                                </select>
                                            </label>
                                            {catalog.byId.get(draft.action.target)?.type === "BooleanStateActuator" && <DurationField
                                                label={t("ui_new.rule_editor.state_delay")}
                                                seconds={asNumber(readConstant(draft.action.params?.delayTime)) ?? 0}
                                                onChange={(seconds) => {
                                                    if (draft.action.kind !== "onState") return;
                                                    const params = {...draft.action.params, delayTime: constant(seconds)};
                                                    onChange(updateRule(drafts, ruleIndex, {...draft, action: {...draft.action, params}}));
                                                }}
                                            />}
                                        </div>
                                    )}

                                    {draft.action.kind === "switchTimer" && (
                                        <div className="mt-3 grid gap-3 md:grid-cols-2">
                                            <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                                {t("ui_new.rule_editor.timer_seconds")}
                                                <input
                                                    type="number"
                                                    min={0}
                                                    className={inputClassName}
                                                    value={draft.action.delaySeconds}
                                                    onChange={(event) => {
                                                        if (draft.action.kind !== "switchTimer") return;
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            action: {
                                                                kind: "switchTimer",
                                                                target: draft.action.target,
                                                                namespace: draft.action.namespace,
                                                                delaySeconds: Math.max(0, Number.parseInt(event.target.value, 10) || 0)
                                                            }
                                                        }));
                                                    }}
                                                />
                                            </label>
                                        </div>
                                    )}

                                    {draft.action.kind === "setpoint" && (
                                        <div className="mt-3 rounded-lg border border-line bg-surface p-3">
                                            <div className="flex items-center justify-between gap-3">
                                                <div className="flex flex-col gap-1 text-sm text-ink-soft">{t("ui_new.device_detail.setpoint_temperature")}</div>
                                                <div className="text-sm font-semibold text-ink">{draft.action.temperature.toFixed(1)} °C</div>
                                            </div>
                                            <div className="mt-3">
                                                <SliderCDN
                                                    min={6}
                                                    max={30}
                                                    step={0.5}
                                                    variant="climate"
                                                    value={[draft.action.temperature]}
                                                    onValueChange={(values) => {
                                                        if (draft.action.kind !== "setpoint") return;
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            action: {
                                                                kind: "setpoint",
                                                                target: draft.action.target,
                                                                namespace: draft.action.namespace,
                                                                temperature: values[0]
                                                            }
                                                        }));
                                                    }}
                                                />
                                            </div>
                                        </div>
                                    )}

                                    {draft.action.kind === "level" && (
                                        <div className="mt-3 rounded-lg border border-line bg-surface p-3">
                                            <div className="flex items-center justify-between gap-3">
                                                <div className="flex flex-col gap-1 text-sm text-ink-soft">{t(`ui_new.rule_editor.level_${draft.action.property}`)}</div>
                                                <div className="text-sm font-semibold text-ink">{draft.action.value} {draft.action.property === "colorTemperature" ? "K" : "%"}</div>
                                            </div>
                                            <div className="mt-3">
                                                <SliderCDN
                                                    min={LEVEL_RANGES[draft.action.property].min}
                                                    max={LEVEL_RANGES[draft.action.property].max}
                                                    step={LEVEL_RANGES[draft.action.property].step}
                                                    variant="default"
                                                    value={[draft.action.value]}
                                                    onValueChange={(values) => {
                                                        if (draft.action.kind !== "level") return;
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            action: {...draft.action, value: values[0]}
                                                        }));
                                                    }}
                                                />
                                            </div>
                                        </div>
                                    )}

                                    {draft.action.kind === "shutter" && (
                                        <div className="mt-3 rounded-lg border border-line bg-surface p-3">
                                            <div className="flex items-center justify-between gap-3 text-sm">
                                                <span className="text-ink-soft">{t("ui_new.rule_editor.shutter_level")}</span>
                                                <span className="font-semibold text-ink">{draft.action.value} %</span>
                                            </div>
                                            <div className="mt-3">
                                                <SliderCDN
                                                    min={0}
                                                    max={100}
                                                    step={1}
                                                    variant="default"
                                                    value={[draft.action.value]}
                                                    onValueChange={([value]) => {
                                                        if (draft.action.kind !== "shutter") return;
                                                        onChange(updateRule(drafts, ruleIndex, {...draft, action: {...draft.action, value}}));
                                                    }}
                                                />
                                            </div>
                                        </div>
                                    )}

                                    {draft.action.kind === "notify" && (
                                        <div className="mt-3 grid gap-3">
                                            <p className="text-sm text-ink-soft">
                                                {t("ui_new.rule_editor.notify_cloud")} <Link className="font-semibold text-brand-text underline" to="/settings/notifications">{t("ui_new.notifications.title")}</Link>
                                            </p>
                                            {(["notificationBody", "customRecipients"] as const).map((param) => (
                                                <label key={param} className="flex flex-col gap-1 text-sm text-ink-soft">
                                                    {t(`ui_new.rule_editor.notify_${param}`)}
                                                    <input
                                                        className={inputClassName}
                                                        value={draft.action.kind === "notify" ? text(draft.action.params[param]) : ""}
                                                        onChange={(event) => {
                                                            if (draft.action.kind !== "notify") return;
                                                            const params = {...draft.action.params, [param]: constant(event.target.value)};
                                                            onChange(updateRule(drafts, ruleIndex, {...draft, action: {...draft.action, params}}));
                                                        }}
                                                    />
                                                </label>
                                            ))}
                                        </div>
                                    )}
                                    <RuleMessageEditor message={draft.message} only={draft.action.kind === "none"}
                                                       onChange={(message) => onChange(updateRule(drafts, ruleIndex, {...draft, message}))}/>
                                    <Further title={t("ui_new.rule_editor.more_actions")} entries={draft.moreActions ?? []} link="target" catalog={catalog}
                                             onChange={(moreActions) => onChange(updateRule(drafts, ruleIndex, {...draft, moreActions}))}/>
                                </div>
                            </div>
                        )}

                        {draft.editable && (
                            <div className="mt-3 text-xs text-ink-soft">
                                {draft.trigger.kind === "sun"
                                    ? t("ui_new.rule_editor.trigger_sun_summary", {event: t(draft.trigger.event === "Sunrise" ? "ui_new.rule_editor.sun_rise" : "ui_new.rule_editor.sun_set"), offset: draft.trigger.offsetMinutes})
                                    : draft.trigger.kind === "weekly"
                                    ? t("ui_new.rule_editor.trigger_weekly_summary", {days: getDayMaskLabel(draft.trigger.dayOfWeek), time: draft.trigger.startTime})
                                    : draft.trigger.kind === "button" && t("ui_new.rule_editor.trigger_button_summary")}
                            </div>
                        )}
                    </div>
                );
            })}

            <PrimaryButton onClick={addRule}>
                <span className="inline-flex items-center gap-2"><Plus size={14}/>{t("ui_new.rule_editor.add_rule")}</span>
            </PrimaryButton>
        </div>
    );
};
