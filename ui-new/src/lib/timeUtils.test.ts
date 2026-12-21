import {afterEach, beforeEach, describe, expect, it, vi} from "vitest";
import {formatAsHourMinute, formatTime} from "@/lib/timeUtils";

describe("formatAsHourMinute", () => {
    it("pads hours and minutes", () => {
        expect(formatAsHourMinute("2024-07-30T08:05:00")).toBe("08:05");
        expect(formatAsHourMinute("2024-07-30T23:59:59")).toBe("23:59");
        expect(formatAsHourMinute("2024-07-30T00:00:00")).toBe("00:00");
    });
});

describe("formatTime", () => {
    beforeEach(() => {
        vi.useFakeTimers();
        vi.setSystemTime(new Date("2024-07-30T12:00:00"));
    });
    afterEach(() => vi.useRealTimers());

    it("shows the time for today", () => {
        expect(formatTime("2024-07-30T08:05:30")).toMatch(/^08:05$/);
    });

    it("shows the date for another day", () => {
        expect(formatTime("2024-07-29T08:05:30")).toBe("29.07.2024");
    });

    it("shows the date for the same day of another month or year", () => {
        expect(formatTime("2024-06-30T08:05:00")).toBe("30.06.2024");
        expect(formatTime("2023-07-30T08:05:00")).toBe("30.07.2023");
    });
});

describe("formatTime für nie geänderte Werte", () => {
    it("zeigt einen Strich statt 1970", () => {
        expect(formatTime("1970-01-01T00:00:00Z")).toBe("–");
    });
});
