import {describe, expect, it} from "vitest";
import de from "@/language/json/de.json";
import en from "@/language/json/en.json";
import fr from "@/language/json/fr.json";
import {buildNewLocation, isLocationNameValid, LOCATION_TYPES} from "@/features/settings/locations/locationTypes";

describe("locationTypes", () => {
    it("has 33 distinct types, each with a name in every language", () => {
        expect(new Set(LOCATION_TYPES).size).toBe(33);
        for (const language of [de, en, fr]) {
            const names = (language as any).ui_new.location_types as Record<string, string>;
            for (const type of LOCATION_TYPES) expect(names[type], type).toBeTruthy();
        }
    });
    it("builds a new room with a trimmed name and falls back to Other for an unknown type", () => {
        expect(buildNewLocation("  Büro ", "Office")).toEqual({id: "", config: {name: "Büro", type: "Office"}});
        expect(buildNewLocation("X", "Spaceship").config.type).toBe("Other");
    });
    it("needs a name", () => {
        expect(isLocationNameValid(" ")).toBe(false);
        expect(isLocationNameValid("Bad")).toBe(true);
    });
});
