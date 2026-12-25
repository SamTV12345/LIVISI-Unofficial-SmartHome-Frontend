import type {AutomationRuleDraft, CapabilityCatalog, RuleActionDraft, RuleActionLevel, RuleActionShutter, RuleTriggerDraft, RuleTriggerState} from "@/features/automation/ruleDraftTypes";
import {LEVEL_RANGES, SUN_NAMESPACE, SUN_OFFSET} from "@/features/automation/ruleDraftTypes";
import {defaultTest, stateInfoOf, testProblem} from "@/features/automation/ruleStates";
import {constant, readConstant} from "@/features/automation/ruleFunctions";
import {readCondition} from "@/features/automation/ruleConditions";
import {newRuleMessage} from "@/features/automation/ruleMessages";
import {DEFAULT_DAY_MASK, DEFAULT_RECURRENCE} from "@/features/automation/ruleDraftSupport";

const defaultSourceForTrigger = (kind: RuleTriggerDraft["kind"], catalog: CapabilityCatalog): string => {
    if (kind === "button") return catalog.buttonSources[0]?.id ?? catalog.options[0]?.id ?? "";
    if (kind === "weekly") return catalog.calendarSources[0]?.id ?? catalog.options[0]?.id ?? "";
    if (kind === "sun") return catalog.sunSources[0]?.id ?? "";
    if (kind === "state") return catalog.stateSources[0]?.id ?? "";
    return catalog.options[0]?.id ?? "";
};

const defaultTargetForAction = (kind: RuleActionDraft["kind"], catalog: CapabilityCatalog): string => {
    if (kind === "switchTimer" || kind === "onState") return catalog.switchTargets[0]?.id ?? catalog.options[0]?.id ?? "";
    if (kind === "setpoint") return catalog.setpointTargets[0]?.id ?? catalog.options[0]?.id ?? "";
    if (kind === "level") return catalog.levelTargets[0]?.id ?? catalog.options[0]?.id ?? "";
    if (kind === "shutter") return catalog.shutterTargets[0]?.id ?? "";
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

/** Starting point for a sensor: what it is mostly used for, a window that is opened or a value that is exceeded. */
export const stateTrigger = (catalog: CapabilityCatalog, source: string): RuleTriggerState => {
    const info = stateInfoOf(catalog.byId.get(source));
    if (!info || info.kind === "event") return {kind: "state", source, eventType: info?.eventType ?? "StateChanged", test: {operator: "Changed"}};
    return {kind: "state", source, eventType: "StateChanged", property: info.property, test: defaultTest(info)};
};

export const switchTriggerKind = (draft: AutomationRuleDraft, kind: "button" | "weekly" | "sun" | "state", catalog: CapabilityCatalog): AutomationRuleDraft => {
    const source = defaultSourceForTrigger(kind, catalog);
    const trigger: RuleTriggerDraft = kind === "state"
        ? stateTrigger(catalog, source)
        : kind === "sun"
        ? {kind, source, namespace: SUN_NAMESPACE, event: "Sunset", offsetMinutes: 0}
        : kind === "button"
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

/** The limit the original app starts with, so that a chattering sensor does not flood the mailbox. */
const MESSAGE_LIMIT = {count: 100, interval: "Month"};

const hasText = (value: unknown): boolean => {
    const text = readConstant(value);
    return typeof text === "string" && text.trim().length > 0;
};

/** Starting point for a light: full brightness of whatever the chosen light can take. */
export const levelDraft = (catalog: CapabilityCatalog, target: string, namespace: string): RuleActionLevel => {
    const property = catalog.byId.get(target)?.levelProperty ?? "dimLevel";
    return {kind: "level", target, namespace, property, value: LEVEL_RANGES[property].max};
};

/** The way the original app starts: straight to the position, not in steps. */
export const shutterDraft = (target: string, namespace: string, value: number): RuleActionShutter => ({
    kind: "shutter", target, namespace, value, params: {stepDriveTime: constant(100), shutterControlBehavior: constant("Normal")}
});

export const switchActionKind = (draft: AutomationRuleDraft, kind: "switchTimer" | "onState" | "setpoint" | "level" | "shutter" | "notify" | "none", catalog: CapabilityCatalog): AutomationRuleDraft => {
    if (kind === "none") return {...draft, editable: true, rawRule: undefined, action: {kind}, message: draft.message ?? newRuleMessage()};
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
                        : kind === "shutter"
                        ? shutterDraft(target, namespace, 100)
                        : {kind, target, namespace, params: {sendLimitCount: constant(MESSAGE_LIMIT.count), sendLimitInterval: constant(MESSAGE_LIMIT.interval)}};

    return {
        ...draft,
        editable: true,
        rawRule: undefined,
        action
    };
};

const TEST_PROBLEMS = {number: "Es fehlt eine Zahl.", range: "Der erste Wert muss kleiner sein als der zweite."};

const validTime = (value: string): boolean => /^([01]\d|2[0-3]):[0-5]\d$/.test(value);

export const validateAutomationRuleDrafts = (drafts: AutomationRuleDraft[]): string | undefined => {
    if (drafts.length === 0) {
        return "Mindestens eine Regel ist erforderlich.";
    }

    for (let index = 0; index < drafts.length; index++) {
        const draft = drafts[index];
        if (!draft.editable) continue;

        if (draft.trigger.kind === "button") {
            if (!draft.trigger.source) return `Regel ${index + 1}: Kein Auslöser-Gerät gewählt.`;
            if (draft.trigger.buttonIndex < 1 || draft.trigger.buttonIndex > 8) return `Regel ${index + 1}: Ungültige Taste.`;
        }
        if (draft.trigger.kind === "sun") {
            if (!draft.trigger.source) return `Regel ${index + 1}: Kein Sonnenstand-Dienst vorhanden.`;
            if (draft.trigger.offsetMinutes < SUN_OFFSET.min || draft.trigger.offsetMinutes > SUN_OFFSET.max) return `Regel ${index + 1}: Versatz ausserhalb ${SUN_OFFSET.min} bis ${SUN_OFFSET.max} Minuten.`;
        }
        if (draft.trigger.kind === "state") {
            if (!draft.trigger.source) return `Regel ${index + 1}: Kein Sensor gewählt.`;
            const problem = testProblem(draft.trigger.test);
            if (problem) return `Regel ${index + 1}: ${TEST_PROBLEMS[problem]}`;
        }
        for (const constraint of draft.constraints ?? []) {
            const condition = readCondition(constraint);
            if (condition?.kind === "time" && condition.from === condition.to) return `Regel ${index + 1}: Der Zeitraum ist leer.`;
            const problem = condition?.kind === "state" ? testProblem(condition.test) : undefined;
            if (problem) return `Regel ${index + 1}: ${TEST_PROBLEMS[problem]}`;
        }
        if (draft.trigger.kind === "weekly") {
            if (!draft.trigger.source) return `Regel ${index + 1}: Kein Zeit-Auslöser gewählt.`;
            if (!validTime(draft.trigger.startTime)) return `Regel ${index + 1}: Zeitformat ungültig.`;
        }

        if (draft.message) {
            if (!draft.message.text.trim()) return `Regel ${index + 1}: Die Nachricht ist leer.`;
            if (!draft.message.push && !draft.message.sms) return `Regel ${index + 1}: Bitte Push-Nachricht oder SMS auswählen.`;
        }
        if (draft.action.kind === "switchTimer") {
            if (!draft.action.target) return `Regel ${index + 1}: Kein Zielgerät gewählt.`;
            if (draft.action.delaySeconds < 0) return `Regel ${index + 1}: Timer darf nicht negativ sein.`;
        }
        if (draft.action.kind === "onState") {
            if (!draft.action.target) return `Regel ${index + 1}: Kein Zielgerät gewählt.`;
        }
        if (draft.action.kind === "setpoint") {
            if (!draft.action.target) return `Regel ${index + 1}: Kein Zielgerät gewählt.`;
            if (draft.action.temperature < 6 || draft.action.temperature > 30) return `Regel ${index + 1}: Solltemperatur ausserhalb 6-30 °C.`;
        }
        if (draft.action.kind === "level") {
            if (!draft.action.target) return `Regel ${index + 1}: Kein Zielgerät gewählt.`;
            const {min, max} = LEVEL_RANGES[draft.action.property];
            if (draft.action.value < min || draft.action.value > max) return `Regel ${index + 1}: Wert ausserhalb ${min}-${max}.`;
        }
        if (draft.action.kind === "shutter" && !draft.action.target) return `Regel ${index + 1}: Kein Zielgerät gewählt.`;
        if (draft.action.kind === "notify") {
            if (!draft.action.target) return `Regel ${index + 1}: Kein Benachrichtigungsziel gewählt.`;
            if (!hasText(draft.action.params.notificationBody)) return `Regel ${index + 1}: Die Nachricht ist leer.`;
            if (!hasText(draft.action.params.customRecipients) && !hasText(draft.action.params.recipientAccountNames)) return `Regel ${index + 1}: Es fehlt ein Empfänger.`;
        }
    }

    return undefined;
};
