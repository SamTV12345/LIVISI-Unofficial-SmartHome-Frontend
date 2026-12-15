import {describe, expect, it} from "vitest";
import {canRetry, formatEventDate, needsAttention, STATUSES} from "@/features/admin/deliveries";

describe("event deliveries", () => {
    it("flags failed and dead deliveries", () => {
        expect(needsAttention("dead")).toBe(true);
        expect(needsAttention("failed")).toBe(true);
        for (const status of ["pending", "processing", "done", "", "unknown"]) expect(needsAttention(status)).toBe(false);
    });

    it("lets exactly those be retried", () => {
        for (const status of STATUSES) expect(canRetry(status)).toBe(needsAttention(status));
    });

    it("lists the statuses the gateway knows, most urgent first", () => {
        expect(STATUSES).toEqual(["dead", "failed", "pending", "processing", "done"]);
    });

    it("formats dates in the locale of the page", () => {
        const iso = "2026-12-15T10:30:15+00:00";
        expect(formatEventDate(iso, "en-GB")).toContain("2026");
        expect(formatEventDate(iso, "de-DE")).toMatch(/15\.12\.26/);
        expect(formatEventDate(iso, "de-DE")).not.toBe(formatEventDate(iso, "en-US"));
    });
});
