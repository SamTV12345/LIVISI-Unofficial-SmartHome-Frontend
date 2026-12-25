import type {AllThingsResponse} from "@/models/AllThings";
import type {Interaction} from "@/models/Interaction";
import {mouldProtectionFor, newMouldProtection, readMouldProtection, type MouldProtection} from "@/features/automation/mouldProtection";
import {newPresence, presenceProblem, presenceRules, presenceTags, readPresence, type Presence} from "@/features/automation/presence";
import {readWindowReduction, windowReductionRules, type WindowReduction} from "@/features/automation/roomPlans";

/** Scenarios whose rules nobody would want to write by hand; they have editors of their own. */
export type Plan =
    | {kind: "windowReduction", value: WindowReduction}
    | {kind: "presence", value: Presence}
    | {kind: "mould", value: MouldProtection};

type Parts = Pick<Interaction, "rules" | "tags">;
type Things = Pick<AllThingsResponse, "devices"> | undefined;

export const readPlan = (interaction: Interaction): Plan | undefined => {
    const windows = readWindowReduction(interaction);
    if (windows) return {kind: "windowReduction", value: windows};
    const presence = readPresence(interaction);
    if (presence) return {kind: "presence", value: presence};
    const mould = readMouldProtection(interaction);
    return mould && {kind: "mould", value: mould};
};

export const newPlan = (kind: "presence" | "mould", things: Things): Plan | undefined => {
    if (kind === "presence") {
        const value = newPresence(things);
        return value && {kind, value};
    }
    const value = newMouldProtection(things);
    return value && {kind, value};
};

/** Key of the text that says what is missing. */
export const planProblem = ({kind, value}: Plan, things: Things): string | undefined => {
    if (kind === "windowReduction") return value.windows.length === 0 || value.climates.length === 0 ? "ui_new.window_reduction.nothing_chosen" : undefined;
    if (kind === "presence") {
        const problem = presenceProblem(value);
        return problem && `ui_new.presence.${problem}`;
    }
    return mouldProtectionFor(value, things) ? undefined : "ui_new.mould.nothing_chosen";
};

/** The rules of a plan without a problem; what is stored gives the ids and what the editor does not show. */
export const planParts = ({kind, value}: Plan, things: Things, stored?: Interaction): Parts => {
    if (kind === "windowReduction") return {rules: windowReductionRules(value, stored?.rules), tags: stored?.tags ?? {}};
    if (kind === "presence") return {rules: presenceRules(value, stored?.rules), tags: {...presenceTags, ...stored?.tags}};
    return mouldProtectionFor(value, things, stored) ?? {rules: stored?.rules ?? [], tags: stored?.tags ?? {}};
};
