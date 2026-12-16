import type {Interaction} from "@/models/Interaction";
import {buildInteractionRulesFromDrafts} from "@/features/automation/ruleDraftBuilding";
import type {CapabilityCatalog} from "@/features/automation/ruleDraftTypes";
import {buildTemplateDrafts, type ScenarioTemplate} from "@/features/automation/scenarioTemplates";

/** The controller treats a scenario whose validity window lies in the year 2000 as switched off. */
export const disabledTimestamp = (now: Date = new Date()): string => {
    const disabled = new Date(now);
    disabled.setUTCFullYear(2000);
    return disabled.toISOString();
};

export const isScenarioNameValid = (name: string): boolean => name.trim().length > 0;

/**
 * A new scenario starts switched off with the rules of a template (one empty rule for "blank") that the user then edits, so nothing runs
 * before it has been looked at. The controller assigns the id.
 */
export const buildNewInteraction = (name: string, catalog: CapabilityCatalog, now: Date = new Date(), template: ScenarioTemplate = "blank"): Omit<Interaction, "created" | "modified"> => {
    const disabled = disabledTimestamp(now);
    return {
        id: "",
        name: name.trim(),
        freezeTime: 0,
        rules: buildInteractionRulesFromDrafts(buildTemplateDrafts(template, catalog), catalog),
        tags: {description: "", homeScreenVisible: "false"},
        validFrom: disabled,
        validTo: disabled
    };
};
