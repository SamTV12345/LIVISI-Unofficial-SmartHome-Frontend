import {describe, expect, it} from "vitest";
import {isResetConfirmed} from "@/features/settings/factoryReset/factoryReset";

describe("isResetConfirmed", () => {
    it("accepts the word whatever its case and with spaces around it", () => {
        expect(isResetConfirmed(" zurücksetzen ", "ZURÜCKSETZEN")).toBe(true);
    });

    it("refuses anything else, including nothing", () => {
        expect(isResetConfirmed("", "ZURÜCKSETZEN")).toBe(false);
        expect(isResetConfirmed("zurück", "ZURÜCKSETZEN")).toBe(false);
        expect(isResetConfirmed("", "")).toBe(false);
    });
});
