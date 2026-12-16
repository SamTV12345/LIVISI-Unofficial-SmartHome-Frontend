import type {Interaction, InteractionAction, InteractionRule} from "@/models/Interaction";
import {disabledTimestamp} from "@/features/automation/newScenario";

/** A copy is a new scenario, so the controller must assign the ids of its rules and actions. */
const withoutIds = (rule: InteractionRule): InteractionRule => {
    const {id: _ruleId, actions, ...rest} = rule;
    return {...rest, actions: actions?.map(({id: _actionId, ...action}): InteractionAction => action)};
};

/** Scenarios the controller manages itself (isInternal) are not copied. */
export const canCopyScenario = (interaction: Interaction): boolean => !interaction.isInternal;

/** The copy starts switched off, like every new scenario, so nothing runs twice by accident. */
export const buildScenarioCopy = (source: Interaction, copySuffix: string, now: Date = new Date()): Omit<Interaction, "created" | "modified"> => {
    const disabled = disabledTimestamp(now);
    return {
        id: "",
        name: `${source.name ?? ""} ${copySuffix}`.trim(),
        freezeTime: source.freezeTime ?? 0,
        rules: source.rules.map(withoutIds),
        tags: {...source.tags, homeScreenVisible: "false"},
        validFrom: disabled,
        validTo: disabled
    };
};
