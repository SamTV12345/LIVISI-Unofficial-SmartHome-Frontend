import {problemOf} from "@/features/devices/deviceModel";
import type {Device} from "@/models/Device";
import type {Message} from "@/models/Messages";

/** The controller names a type with or without its namespace, e.g. `core.RWE.x.DeviceLowBattery`. */
const typeOf = (message: Message): string => message.type.split(".").pop() ?? "";

const PROBLEM_TYPES: Record<string, string> = {DeviceUnreachable: "unreachable", DeviceLowBattery: "batteryLow"};

export const deviceOfMessage = (message: Message, devices: Record<string, Device>): Device | undefined =>
    devices[message.devices?.[0]?.split("/").pop() ?? ""];

/** The device a message still wants something for. Once the device is well again there is nothing left to do. */
export const deviceToFix = (message: Message, devices: Record<string, Device>): Device | undefined => {
    const problem = PROBLEM_TYPES[typeOf(message)];
    const device = deviceOfMessage(message, devices);
    return problem && device && problemOf(device) === problem ? device : undefined;
};

export type MessageDay = {day: string, messages: Message[]};

const dayOf = (timestamp: string): string => {
    const date = new Date(timestamp);
    return [date.getFullYear(), date.getMonth() + 1, date.getDate()].map((part) => String(part).padStart(2, "0")).join("-");
};

/** The messages by day in the reader's time zone, the newest first. */
export const messagesByDay = (messages: Message[]): MessageDay[] => {
    const days: MessageDay[] = [];
    for (const message of [...messages].sort((a, b) => b.timestamp.localeCompare(a.timestamp))) {
        const day = dayOf(message.timestamp);
        const last = days.at(-1);
        if (last?.day === day) last.messages.push(message);
        else days.push({day, messages: [message]});
    }
    return days;
};

/** 0 for today, 1 for yesterday and so on. */
export const daysAgo = (day: string, now: Date): number => {
    const [year, month, date] = day.split("-").map(Number);
    // Noon, so that the hour of the clock change does not matter.
    const noon = new Date(year, month - 1, date, 12);
    const today = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 12);
    return Math.round((today.getTime() - noon.getTime()) / 86_400_000);
};
