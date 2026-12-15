import {describe, expect, it} from "vitest";
import {cn} from "@/lib/utils";
import {isHEATING} from "@/features/devices/StaticChecks";
import {HEATING, TYPES} from "@/lib/FieldConstants";
import type {Device} from "@/models/Device";

describe("cn", () => {
    it("joins class names and skips falsy ones", () => {
        expect(cn("a", false && "b", undefined, "c")).toBe("a c");
    });
    it("lets the later tailwind class win", () => {
        expect(cn("p-2", "p-4")).toBe("p-4");
        expect(cn("text-red-500", {"text-blue-500": true})).toBe("text-blue-500");
    });
});

describe("device type checks", () => {
    it("recognises a heating device", () => {
        expect(isHEATING({type: HEATING} as Device)).toBe(true);
        expect(isHEATING({type: "ISS"} as Device)).toBe(false);
    });
    it("knows the heating type among the supported types", () => {
        expect(TYPES).toContain(HEATING);
        expect(new Set(TYPES).size).toBe(TYPES.length);
    });
});
