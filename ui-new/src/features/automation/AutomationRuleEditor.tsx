import {Plus, Trash2, TriangleAlert} from "lucide-react";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {SliderCDN} from "@/components/ui/Slider";
import {AutomationRuleDraft, CapabilityCatalog, clampLevel, LEVEL_RANGES, SUN_OFFSET, SunEvent} from "@/features/automation/ruleDraftTypes";
import {createDefaultRuleDraft, switchActionKind, switchTriggerKind} from "@/features/automation/automationRuleEditor";
import {DAY_MASK_OPTIONS, getDayMaskLabel} from "@/features/automation/ruleDraftSupport";
import {FIELD} from "@/components/ui/TextInput";
import {cn} from "@/lib/utils";
import {useTranslation} from "react-i18next";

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
    if (kind === "notify") return catalog.notifyTargets;
    return catalog.options;
};

const sourceOptionsForTrigger = (kind: AutomationRuleDraft["trigger"]["kind"], catalog: CapabilityCatalog) => {
    if (kind === "button") return catalog.buttonSources;
    if (kind === "weekly") return catalog.calendarSources;
    if (kind === "sun") return catalog.sunSources;
    return catalog.options;
};

const updateRule = (drafts: AutomationRuleDraft[], index: number, nextRule: AutomationRuleDraft): AutomationRuleDraft[] => {
    return drafts.map((entry, currentIndex) => currentIndex === index ? nextRule : entry);
};

export const AutomationRuleEditor = ({drafts, catalog, onChange}: AutomationRuleEditorProps) => {
    const {t} = useTranslation();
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
                const sourceOptions = sourceOptionsForTrigger(draft.trigger.kind, catalog);
                const targetOptions = targetOptionsForAction(draft.action.kind, catalog);
                const triggerSourceValue = draft.trigger.kind === "button" || draft.trigger.kind === "weekly" || draft.trigger.kind === "sun" ? draft.trigger.source : "";
                const actionTargetValue = draft.action.kind !== "unknown" ? draft.action.target : "";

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
                                                    const nextKind = event.target.value as "button" | "weekly" | "sun";
                                                    onChange(updateRule(drafts, ruleIndex, switchTriggerKind(draft, nextKind, catalog)));
                                                }}
                                            >
                                                <option value="button">{t("ui_new.rule_editor.trigger_button_press")}</option>
                                                <option value="weekly">{t("ui_new.rule_editor.trigger_time")}</option>
                                                {(catalog.sunSources.length > 0 || draft.trigger.kind === "sun") && (
                                                    <option value="sun">{t("ui_new.rule_editor.trigger_sun")}</option>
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
                                                    <option key={option.id} value={option.id}>{option.label}</option>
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
                                                    const nextKind = event.target.value as "switchTimer" | "onState" | "level";
                                                    onChange(updateRule(drafts, ruleIndex, switchActionKind(draft, nextKind, catalog)));
                                                }}
                                            >
                                                <option value="onState">{t("ui_new.rule_editor.action_on_off")}</option>
                                                <option value="switchTimer">{t("ui_new.rule_editor.action_switch_timer")}</option>
                                                <option value="level">{t("ui_new.rule_editor.action_level")}</option>
                                            </select>
                                        </label>

                                        <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                            {t("ui_new.rule_editor.target_label")}
                                            <select
                                                className={selectClassName}
                                                value={actionTargetValue}
                                                onChange={(event) => {
                                                    if (draft.action.kind === "unknown") return;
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
                                                    <option key={option.id} value={option.id}>{option.label}</option>
                                                ))}
                                            </select>
                                        </label>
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
                                                                value: event.target.value === "on"
                                                            }
                                                        }));
                                                    }}
                                                >
                                                    <option value="on">{t("ui_new.device_detail.turn_on")}</option>
                                                    <option value="off">{t("ui_new.device_detail.turn_off")}</option>
                                                </select>
                                            </label>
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

                                    {draft.action.kind === "notify" && (
                                        <div className="mt-3 grid gap-3">
                                            <label className="flex flex-col gap-1 text-sm text-ink-soft">
                                                {t("ui_new.rule_editor.message_optional")}
                                                <input
                                                    className={inputClassName}
                                                    value={typeof draft.action.params.message === "string" ? draft.action.params.message : ""}
                                                    onChange={(event) => {
                                                        if (draft.action.kind !== "notify") return;
                                                        onChange(updateRule(drafts, ruleIndex, {
                                                            ...draft,
                                                            action: {
                                                                kind: "notify",
                                                                target: draft.action.target,
                                                                namespace: draft.action.namespace,
                                                                params: {
                                                                    ...draft.action.params,
                                                                    message: event.target.value
                                                                }
                                                            }
                                                        }));
                                                    }}
                                                />
                                            </label>
                                        </div>
                                    )}
                                </div>
                            </div>
                        )}

                        {draft.editable && (
                            <div className="mt-3 text-xs text-ink-soft">
                                {draft.trigger.kind === "sun"
                                    ? t("ui_new.rule_editor.trigger_sun_summary", {event: t(draft.trigger.event === "Sunrise" ? "ui_new.rule_editor.sun_rise" : "ui_new.rule_editor.sun_set"), offset: draft.trigger.offsetMinutes})
                                    : draft.trigger.kind === "weekly"
                                    ? t("ui_new.rule_editor.trigger_weekly_summary", {days: getDayMaskLabel(draft.trigger.dayOfWeek), time: draft.trigger.startTime})
                                    : t("ui_new.rule_editor.trigger_button_summary")}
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
