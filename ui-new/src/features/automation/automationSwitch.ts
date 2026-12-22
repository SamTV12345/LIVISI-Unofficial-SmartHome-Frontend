import {readAutomationState, readAutomationWritableStateBinding} from "@/features/automation/automationPresentation";
import {disabledTimestamp} from "@/features/automation/newScenario";
import type {Interaction} from "@/models/Interaction";

/** An automation that is off was valid in the year 2000 only, see `disabledTimestamp`. */
const OFF_YEAR = 2000;

const isOffWindow = ({validFrom, validTo}: Interaction): boolean =>
    [validFrom, validTo].every((date) => date !== undefined && new Date(date).getUTCFullYear() === OFF_YEAR);

export const isAutomationOn = (interaction: Interaction): boolean => readAutomationState(interaction) === "Aktiv";

/**
 * Whether the list may switch it. An automation with a period that somebody chose is left alone,
 * because switching would overwrite the period.
 */
export const canSwitchAutomation = (interaction: Interaction): boolean => {
    if (readAutomationWritableStateBinding(interaction)) return true;
    if (interaction.isInternal) return false;
    return (!interaction.validFrom && !interaction.validTo) || isOffWindow(interaction);
};

/** The automation as it has to be saved to be on or off. */
export const withAutomationSwitched = (interaction: Interaction, on: boolean, now = new Date()): Interaction => {
    const binding = readAutomationWritableStateBinding(interaction);
    if (binding?.container === "tags") return {...interaction, tags: {...interaction.tags, [binding.key]: String(on)}};
    if (binding) return {...interaction, [binding.key]: on};
    const off = on ? undefined : disabledTimestamp(now);
    return {...interaction, validFrom: off, validTo: off};
};

/** Without a trigger it only runs when somebody starts it: a scene. */
export const isScene = (interaction: Interaction): boolean =>
    (interaction.rules ?? []).length > 0 && interaction.rules.every((rule) => (rule.triggers ?? []).length === 0);
