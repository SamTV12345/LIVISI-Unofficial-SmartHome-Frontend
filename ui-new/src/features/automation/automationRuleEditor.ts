import type {AutomationRuleDraft, CapabilityCatalog, RuleActionDraft, RuleActionLevel, RuleTriggerDraft} from "@/features/automation/ruleDraftTypes";
import {LEVEL_RANGES} from "@/features/automation/ruleDraftTypes";
import {DEFAULT_DAY_MASK, DEFAULT_RECURRENCE} from "@/features/automation/ruleDraftSupport";

const defaultSourceForTrigger = (kind: RuleTriggerDraft["kind"], catalog: CapabilityCatalog): string => {
    if (kind === "button") return catalog.buttonSources[0]?.id ?? catalog.options[0]?.id ?? "";
    if (kind === "weekly") return catalog.calendarSources[0]?.id ?? catalog.options[0]?.id ?? "";
    return catalog.options[0]?.id ?? "";
};

const defaultTargetForAction = (kind: RuleActionDraft["kind"], catalog: CapabilityCatalog): string => {
    if (kind === "switchTimer" || kind === "onState") return catalog.switchTargets[0]?.id ?? catalog.options[0]?.id ?? "";
    if (kind === "setpoint") return catalog.setpointTargets[0]?.id ?? catalog.options[0]?.id ?? "";
    if (kind === "level") return catalog.levelTargets[0]?.id ?? catalog.options[0]?.id ?? "";
    if (kind === "notify") return catalog.notifyTargets[0]?.id ?? catalog.options[0]?.id ?? "";
    return catalog.options[0]?.id ?? "";
};

export const createDefaultRuleDraft = (catalog: CapabilityCatalog): AutomationRuleDraft => {
    const source = defaultSourceForTrigger("button", catalog);
    const target = defaultTargetForAction("onState", catalog);
    const targetNamespace = catalog.byId.get(target)?.namespace ?? "core.RWE";

    return {
        constraints: [],
        tags: {},
        editable: true,
        trigger: {
            kind: "button",
            source,
            namespace: "core.RWE",
            buttonIndex: 1
        },
        action: {
            kind: "onState",
            target,
            namespace: targetNamespace,
            value: false
        }
    };
};

export const switchTriggerKind = (draft: AutomationRuleDraft, kind: "button" | "weekly", catalog: CapabilityCatalog): AutomationRuleDraft => {
    const source = defaultSourceForTrigger(kind, catalog);
    const trigger: RuleTriggerDraft = kind === "button"
        ? {
            kind,
            source,
            namespace: "core.RWE",
            buttonIndex: 1
        }
        : {
            kind,
            source,
            namespace: "core.RWE",
            startTime: "06:00",
            dayOfWeek: DEFAULT_DAY_MASK,
            recurrenceInterval: DEFAULT_RECURRENCE
        };

    return {
        ...draft,
        editable: true,
        rawRule: undefined,
        trigger
    };
};

/** Starting point for a light: full brightness of whatever the chosen light can take. */
export const levelDraft = (catalog: CapabilityCatalog, target: string, namespace: string): RuleActionLevel => {
    const property = catalog.byId.get(target)?.levelProperty ?? "dimLevel";
    return {kind: "level", target, namespace, property, value: LEVEL_RANGES[property].max};
};

export const switchActionKind = (draft: AutomationRuleDraft, kind: "switchTimer" | "onState" | "setpoint" | "level" | "notify", catalog: CapabilityCatalog): AutomationRuleDraft => {
    const target = defaultTargetForAction(kind, catalog);
    const namespace = catalog.byId.get(target)?.namespace ?? "core.RWE";

    const action: RuleActionDraft =
        kind === "switchTimer"
            ? {kind, target, namespace, delaySeconds: 0}
            : kind === "onState"
                ? {kind, target, namespace, value: false}
                : kind === "setpoint"
                    ? {kind, target, namespace, temperature: 20}
                    : kind === "level"
                        ? levelDraft(catalog, target, namespace)
                        : {kind, target, namespace, params: {}};

    return {
        ...draft,
        editable: true,
        rawRule: undefined,
        action
    };
};

const validTime = (value: string): boolean => /^([01]\d|2[0-3]):[0-5]\d$/.test(value);

export const validateAutomationRuleDrafts = (drafts: AutomationRuleDraft[]): string | undefined => {
    if (drafts.length === 0) {
        return "Mindestens eine Regel ist erforderlich.";
    }

    for (let index = 0; index < drafts.length; index++) {
        const draft = drafts[index];
        if (!draft.editable) continue;

        if (draft.trigger.kind === "button") {
            if (!draft.trigger.source) return `Regel ${index + 1}: Kein Ausloeser-Geraet gewaehlt.`;
            if (draft.trigger.buttonIndex < 1 || draft.trigger.buttonIndex > 8) return `Regel ${index + 1}: Ungueltige Taste.`;
        }
        if (draft.trigger.kind === "weekly") {
            if (!draft.trigger.source) return `Regel ${index + 1}: Kein Zeit-Ausloeser gewaehlt.`;
            if (!validTime(draft.trigger.startTime)) return `Regel ${index + 1}: Zeitformat ungueltig.`;
        }

        if (draft.action.kind === "switchTimer") {
            if (!draft.action.target) return `Regel ${index + 1}: Kein Zielgeraet gewaehlt.`;
            if (draft.action.delaySeconds < 0) return `Regel ${index + 1}: Timer darf nicht negativ sein.`;
        }
        if (draft.action.kind === "onState") {
            if (!draft.action.target) return `Regel ${index + 1}: Kein Zielgeraet gewaehlt.`;
        }
        if (draft.action.kind === "setpoint") {
            if (!draft.action.target) return `Regel ${index + 1}: Kein Zielgeraet gewaehlt.`;
            if (draft.action.temperature < 6 || draft.action.temperature > 30) return `Regel ${index + 1}: Solltemperatur ausserhalb 6-30 °C.`;
        }
        if (draft.action.kind === "level") {
            if (!draft.action.target) return `Regel ${index + 1}: Kein Zielgeraet gewaehlt.`;
            const {min, max} = LEVEL_RANGES[draft.action.property];
            if (draft.action.value < min || draft.action.value > max) return `Regel ${index + 1}: Wert ausserhalb ${min}-${max}.`;
        }
        if (draft.action.kind === "notify") {
            if (!draft.action.target) return `Regel ${index + 1}: Kein Benachrichtigungsziel gewaehlt.`;
        }
    }

    return undefined;
};
