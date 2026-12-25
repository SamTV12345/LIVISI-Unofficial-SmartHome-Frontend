import type {Interaction, InteractionAction, InteractionRule} from "@/models/Interaction";
import {newActionId} from "@/lib/api/controllerAction";
import {newScenarioFrame} from "@/features/automation/newScenario";

/** A copy is a new scenario, so its rules and actions need ids of their own. */
const withNewIds = (rule: InteractionRule): InteractionRule => {
    return {...rule, id: newActionId(), actions: rule.actions?.map((action): InteractionAction => ({...action, id: newActionId()}))};
};

/** Scenarios the controller manages itself (isInternal) are not copied. */
export const canCopyScenario = (interaction: Interaction): boolean => !interaction.isInternal;

/** The copy starts switched off, like every new scenario, so nothing runs twice by accident. */
export const buildScenarioCopy = (source: Interaction, copySuffix: string, now: Date = new Date()): Interaction => {
    return {
        ...newScenarioFrame(now),
        name: `${source.name ?? ""} ${copySuffix}`.trim(),
        freezeTime: source.freezeTime ?? 0,
        rules: source.rules.map(withNewIds),
        tags: {...source.tags, homeScreenVisible: "false"}
    };
};
