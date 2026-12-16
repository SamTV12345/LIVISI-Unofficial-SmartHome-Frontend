import type {AutomationRuleDraft, CapabilityCatalog, RuleActionDraft, RuleTriggerDraft} from "@/features/automation/ruleDraftTypes";
import {SUN_NAMESPACE} from "@/features/automation/ruleDraftTypes";
import {createDefaultRuleDraft} from "@/features/automation/automationRuleEditor";
import {DEFAULT_DAY_MASK, DEFAULT_RECURRENCE} from "@/features/automation/ruleDraftSupport";

export const SCENARIO_TEMPLATES = ["blank", "timedLight", "sunsetLight"] as const;
export type ScenarioTemplate = typeof SCENARIO_TEMPLATES[number];

/** Times the user then adjusts; they are only a starting point. */
const TIMED_ON = "07:00";
const TIMED_OFF = "22:00";
const SUNSET_OFF = "23:00";

const hasTarget = (catalog: CapabilityCatalog): boolean => Boolean(createDefaultRuleDraft(catalog).action.kind !== "unknown" && catalog.options.length > 0);

/** A template is offered only when the controller has the building blocks it needs. */
export const isTemplateAvailable = (template: ScenarioTemplate, catalog: CapabilityCatalog): boolean => {
    if (template === "blank") return true;
    if (!hasTarget(catalog)) return false;
    if (template === "timedLight") return catalog.calendarSources.length > 0;
    return catalog.sunSources.length > 0 && catalog.calendarSources.length > 0;
};

const rule = (trigger: RuleTriggerDraft, action: RuleActionDraft): AutomationRuleDraft => ({constraints: [], tags: {}, editable: true, trigger, action});

/** The template is assembled from the same drafts the editor produces, so it can be edited like any rule. */
export const buildTemplateDrafts = (template: ScenarioTemplate, catalog: CapabilityCatalog): AutomationRuleDraft[] => {
    const base = createDefaultRuleDraft(catalog);
    if (template === "blank" || !isTemplateAvailable(template, catalog) || base.action.kind !== "onState") return [base];

    const clock = catalog.calendarSources[0].id;
    const weekly = (startTime: string): RuleTriggerDraft => ({
        kind: "weekly", source: clock, namespace: "core.RWE", startTime, dayOfWeek: DEFAULT_DAY_MASK, recurrenceInterval: DEFAULT_RECURRENCE
    });
    const lamp = (value: boolean): RuleActionDraft => ({...base.action as Extract<RuleActionDraft, {kind: "onState"}>, value});

    if (template === "timedLight") {
        return [rule(weekly(TIMED_ON), lamp(true)), rule(weekly(TIMED_OFF), lamp(false))];
    }
    const sunset: RuleTriggerDraft = {kind: "sun", source: catalog.sunSources[0].id, namespace: SUN_NAMESPACE, event: "Sunset", offsetMinutes: 0};
    return [rule(sunset, lamp(true)), rule(weekly(SUNSET_OFF), lamp(false))];
};
