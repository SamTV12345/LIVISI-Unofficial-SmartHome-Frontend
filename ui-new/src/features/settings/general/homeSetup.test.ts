import {describe, expect, it} from "vitest";
import {isHomeSetupChanged, isHomeSetupValid, locationOf, parseCount, writeLocation, type HomeSetupConfig} from "@/features/settings/general/homeSetup";

const config: HomeSetupConfig = {name: "Zuhause", country: "DE", postCode: "66359", householdType: "Family", livingArea: 1, numberOfFloors: 1, numberOfPersons: 1, geoLocation: "1,2"};

describe("homeSetup", () => {
    it("reads counts and rejects negative or broken text", () => {
        expect(parseCount("12")).toBe(12);
        expect(parseCount("-4")).toBe(0);
        expect(parseCount("abc")).toBe(0);
        expect(parseCount("")).toBe(0);
    });
    it("needs a name and a short post code", () => {
        expect(isHomeSetupValid(config, config)).toBe(true);
        expect(isHomeSetupValid(config, {...config, name: "  "})).toBe(false);
        expect(isHomeSetupValid(config, {...config, postCode: "1234567890123"})).toBe(false);
    });
    it("takes a location the sun can be worked out from", () => {
        expect(locationOf(" 49.2, 6.7 ")).toEqual({latitude: 49.2, longitude: 6.7});
        for (const text of ["", "Bous", "49,2;6,7", "91,0", "0,181"]) expect(locationOf(text)).toBeUndefined();
        expect(writeLocation({latitude: 49.27812, longitude: -6.8})).toBe("49.28,-6.80");
        expect(isHomeSetupValid(config, {...config, geoLocation: "Bous"})).toBe(false);
        expect(isHomeSetupValid(config, {...config, geoLocation: ""})).toBe(true);
        const odd = {...config, geoLocation: "lat 49 / lon 6"};
        expect(isHomeSetupValid(odd, {...odd, name: "Neu"})).toBe(true);
    });
    it("sees a change", () => {
        expect(isHomeSetupChanged(config, {...config})).toBe(false);
        expect(isHomeSetupChanged(config, {...config, livingArea: 2})).toBe(true);
    });
});
