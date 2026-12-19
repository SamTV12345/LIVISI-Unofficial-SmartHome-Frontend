import type {components} from "@/lib/api/schema";
import {ApiError} from "@/lib/api/openapiClient";

export type RestoreState = components["schemas"]["RestoreDoc"];
export type RestoreDevice = components["schemas"]["RestoreDeviceDoc"];
export type RestoreScenario = components["schemas"]["RestoreScenarioDoc"];

export type RestoreStatus = "present" | "waiting" | "including" | "configured" | "failed" | "manual";

/** The statuses the gateway reports, in the order a person cares about them. */
const ORDER: RestoreStatus[] = ["failed", "including", "waiting", "manual", "configured", "present"];

export const statusOf = (device: RestoreDevice): RestoreStatus =>
    (ORDER as string[]).includes(device.status) ? (device.status as RestoreStatus) : "waiting";

/** Still to be reset: what has not been found yet and what went wrong. */
export const isOpen = (device: RestoreDevice) => statusOf(device) === "waiting" || statusOf(device) === "failed";

export const countOf = (devices: RestoreDevice[], status: RestoreStatus) =>
    devices.filter((device) => statusOf(device) === status).length;

/** Devices the person can do something about: they are reset one after the other, the open ones first. */
export const nextToReset = (devices: RestoreDevice[]): RestoreDevice | undefined =>
    devices.find((device) => statusOf(device) === "failed") ?? devices.find((device) => statusOf(device) === "waiting");

/** Scenarios the controller already has need no mention; the others are listed, the ones in trouble first. */
export const scenariosToShow = (scenarios: RestoreScenario[]): RestoreScenario[] =>
    scenarios
        .filter((scenario) => scenario.status !== "present")
        .sort((a, b) => Number(b.status === "failed") - Number(a.status === "failed") || a.name.localeCompare(b.name));

export const scenariosWaiting = (scenarios: RestoreScenario[]) =>
    scenarios.filter((scenario) => scenario.status === "waiting").length;

export type RoomGroup = {
    /** `null` for devices without a room; shown last. */
    room: string | null,
    devices: RestoreDevice[]
};

/** Rooms in alphabetical order, the devices without a room at the end; the open devices lead in each room. */
export const groupByRoom = (devices: RestoreDevice[]): RoomGroup[] => {
    const rooms = new Map<string | null, RestoreDevice[]>();
    for (const device of devices) {
        const room = device.room?.trim() ? device.room : null;
        rooms.set(room, [...(rooms.get(room) ?? []), device]);
    }
    const rank = (device: RestoreDevice) => ORDER.indexOf(statusOf(device));
    return [...rooms.entries()]
        .map(([room, inRoom]) => ({
            room,
            devices: [...inRoom].sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name))
        }))
        .sort((a, b) => {
            if (a.room === null || b.room === null) {
                return a.room === b.room ? 0 : a.room === null ? 1 : -1;
            }
            return a.room.localeCompare(b.room);
        });
};

/** What the page shows: the plan, the search running, or all done. */
export type Stage = "plan" | "running" | "done";

export const stageOf = (state: RestoreState): Stage => {
    if (state.running) {
        return "running";
    }
    return state.open === 0 && state.id !== null ? "done" : "plan";
};

/** The `code` the gateway gave with an error (`NOTHING_SAVED`, ...), if it gave one. */
export const problemCode = (error: unknown): string | undefined => {
    if (!(error instanceof ApiError)) {
        return undefined;
    }
    try {
        const body: unknown = JSON.parse(error.responseText);
        const code = typeof body === "object" && body !== null ? (body as {code?: unknown}).code : undefined;
        return typeof code === "string" ? code : undefined;
    } catch {
        return undefined;
    }
};
