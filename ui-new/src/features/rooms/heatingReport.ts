import type {HeatingToday} from "@/features/automation/heatingToday";
import {apiQueryClient} from "@/lib/api/openapiClient";
import type {components} from "@/lib/api/schema";

export type HeatingReport = components["schemas"]["HeatingReportDoc"];

/** The past month does not change while one looks at it. */
export const useHeatingReport = () => apiQueryClient.useQuery("get", "/heating-report", undefined, {staleTime: 5 * 60_000}).data;

export type Preheat = {time: number, start: number, target: number};

/** A shorter time is not worth a hint. */
const WORTH_MINUTES = 15;
const DAY = 24 * 60;

/** When the heating would have to begin, in minutes of the day, to be warm when the plan says so. */
export const preheatsOf = ({minutesPerDegree, usualStart}: HeatingReport, {segments}: HeatingToday): Preheat[] => {
    if (typeof minutesPerDegree !== "number" || typeof usualStart !== "number") return [];
    return segments.flatMap(({temperature, startMinutes}, index) => {
        const before = segments[index - 1];
        if (!before || temperature <= before.temperature) return [];
        const needed = minutesPerDegree * (temperature - usualStart);
        if (needed < WORTH_MINUTES) return [];
        // Nobody sets a plan to the minute.
        const start = Math.round((startMinutes - needed) / 5) * 5;
        return [{time: startMinutes, start: (start + DAY) % DAY, target: temperature}];
    });
};
