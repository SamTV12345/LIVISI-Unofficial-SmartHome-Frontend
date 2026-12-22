import {readAutomationState} from "@/features/automation/automationPresentation";
import {buildHeatingTimelineSegments, isHeatingAutomation, parseHeatingDaySchedules, type HeatingTimelineSegment} from "@/features/automation/heatingAutomation";
import type {Device} from "@/models/Device";
import type {Interaction} from "@/models/Interaction";

export type HeatingToday = {
    interaction: Interaction,
    segments: HeatingTimelineSegment[]
};

/** The controller's days are bits: Sunday is 1, Monday 2, … Saturday 64. */
const dayBit = (date: Date): number => 1 << date.getDay();

/** The heating plan that sets the temperature of this climate device today, if one is switched on. */
export const heatingToday = (interactions: Interaction[], device: Device, now: Date): HeatingToday | undefined => {
    const capabilities = new Set((device.capabilities ?? []).map((path) => path.split("/").pop()));
    for (const interaction of interactions) {
        if (!isHeatingAutomation(interaction) || readAutomationState(interaction) !== "Aktiv") continue;
        const plan = parseHeatingDaySchedules(interaction).find((schedule) =>
            (schedule.dayMask & dayBit(now)) !== 0 && capabilities.has(schedule.targetCapability?.split("/").pop()));
        if (plan) return {interaction, segments: buildHeatingTimelineSegments(plan.baseTemperature, plan.periods)};
    }
    return undefined;
};
