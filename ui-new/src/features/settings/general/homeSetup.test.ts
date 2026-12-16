import {describe, expect, it} from "vitest";
import {isHomeSetupChanged, isHomeSetupValid, parseCount, type HomeSetupConfig} from "@/features/settings/general/homeSetup";

const config: HomeSetupConfig = {name: "Zuhause", country: "DE", postCode: "66359", householdType: "Family", livingArea: 1, numberOfFloors: 1, numberOfPersons: 1, geoLocation: "1,2"};

describe("homeSetup", () => {
    it("reads counts and rejects negative or broken text", () => {
        expect(parseCount("12")).toBe(12);
        expect(parseCount("-4")).toBe(0);
        expect(parseCount("abc")).toBe(0);
        expect(parseCount("")).toBe(0);
    });
    it("needs a name and a short post code", () => {
        expect(isHomeSetupValid(config)).toBe(true);
        expect(isHomeSetupValid({...config, name: "  "})).toBe(false);
        expect(isHomeSetupValid({...config, postCode: "1234567890123"})).toBe(false);
    });
    it("sees a change", () => {
        expect(isHomeSetupChanged(config, {...config})).toBe(false);
        expect(isHomeSetupChanged(config, {...config, livingArea: 2})).toBe(true);
    });
});
