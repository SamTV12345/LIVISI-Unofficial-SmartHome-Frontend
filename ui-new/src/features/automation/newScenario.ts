import type {Interaction} from "@/models/Interaction";
import {newActionId} from "@/lib/api/controllerAction";
import {buildInteractionRulesFromDrafts} from "@/features/automation/ruleDraftBuilding";
import type {CapabilityCatalog} from "@/features/automation/ruleDraftTypes";
import {heatingPlanFor, windowReductionFor, type RoomPlace} from "@/features/automation/roomPlans";
import type {AllThingsResponse} from "@/models/AllThings";
import {newPlan, planParts} from "@/features/automation/plans";
import {buildTemplateDrafts, type ScenarioTemplate} from "@/features/automation/scenarioTemplates";

/** The controller treats a scenario whose validity window lies in the year 2000 as switched off. */
export const disabledTimestamp = (now: Date = new Date()): string => {
    const disabled = new Date(now);
    disabled.setUTCFullYear(2000);
    return disabled.toISOString();
};

/** What every new scenario brings along: id and dates are given by the app, not by the controller, and it starts switched off. */
export const newScenarioFrame = (now: Date): Pick<Interaction, "id" | "created" | "modified" | "validFrom" | "validTo"> => {
    const [today, disabled] = [now.toISOString(), disabledTimestamp(now)];
    return {id: newActionId(), created: today, modified: today, validFrom: disabled, validTo: disabled};
};

export const isScenarioNameValid = (name: string): boolean => name.trim().length > 0;

/**
 * A new scenario starts switched off with the rules of a template (one empty rule for "blank") that the user then edits, so nothing runs
 * before it has been looked at.
 */
export const buildNewInteraction = (name: string, catalog: CapabilityCatalog, now: Date = new Date(), template: ScenarioTemplate = "blank", room?: RoomPlace, things?: AllThingsResponse): Interaction => {
    const plan = template === "presence" || template === "mould" ? newPlan(template, things) : undefined;
    const {rules, tags} = plan ? planParts(plan, things)
        : room && template === "windowReduction" ? windowReductionFor(room)
        : room && template === "heatingPlan" ? heatingPlanFor(room, catalog.calendarSources[0]?.id)
        : {rules: buildInteractionRulesFromDrafts(buildTemplateDrafts(template, catalog), catalog), tags: {}};
    return {
        ...newScenarioFrame(now),
        name: name.trim(),
        freezeTime: 0,
        rules,
        tags: {...tags, description: "", homeScreenVisible: "false"}
    };
};
