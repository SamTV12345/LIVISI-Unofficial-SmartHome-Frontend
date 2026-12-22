import {describe, expect, it} from "vitest";
import {daysAgo, deviceToFix, messagesByDay} from "@/features/messages/messageList";
import {aDevice} from "@/test/devices";
import type {Message} from "@/models/Messages";

const message = (id: string, timestamp: Date, rest: Partial<Message> = {}): Message => ({id, type: "x", timestamp: timestamp.toISOString(), read: true, ...rest});

describe("messages by day", () => {
    it("starts a new day at the reader's midnight, the newest first", () => {
        const days = messagesByDay([
            message("late", new Date(2026, 11, 21, 23, 59)),
            message("early", new Date(2026, 11, 22, 0, 1)),
            message("noon", new Date(2026, 11, 21, 12, 0))
        ]);
        expect(days.map(({day, messages}) => [day, messages.map((entry) => entry.id)])).toEqual([["2026-12-22", ["early"]], ["2026-12-21", ["late", "noon"]]]);
    });

    it("counts days, not hours, also over the change of the clocks", () => {
        expect(daysAgo("2026-12-21", new Date(2026, 11, 22, 0, 5))).toBe(1);
        expect(daysAgo("2026-12-22", new Date(2026, 11, 22, 23, 55))).toBe(0);
        expect(daysAgo("2026-10-24", new Date(2026, 9, 26, 1))).toBe(2);
    });
});

describe("what is left to do", () => {
    const about = (type: string) => message("m", new Date(), {type, devices: ["/device/r"]});
    const gone = {r: aDevice("r", "RST", {state: {isReachable: false}})};
    const well = {r: aDevice("r", "RST", {state: {isReachable: true}})};

    it("is a device that still has the problem of the message", () => {
        expect(deviceToFix(about("DeviceUnreachable"), gone)?.id).toBe("r");
        expect(deviceToFix(about("core.RWE.x.DeviceUnreachable"), gone)?.id).toBe("r");
    });

    it("is nothing once the device is well, has another problem or is gone", () => {
        expect(deviceToFix(about("DeviceUnreachable"), well)).toBeUndefined();
        expect(deviceToFix(about("DeviceLowBattery"), gone)).toBeUndefined();
        expect(deviceToFix(about("DeviceUnreachable"), {})).toBeUndefined();
        expect(deviceToFix(about("ProductInstalled"), well)).toBeUndefined();
    });
});
