import {describe, expect, it} from "vitest";
import catalog from "@/features/devices/wizard/catalog.json";
import {
    type CatalogEntry,
    catalogLanguage,
    categoriesOf,
    deviceTypeOf,
    driverState,
    offeredBy,
    productOf
} from "@/features/devices/wizard/catalog";

const entries = catalog as CatalogEntry[];
const pss = entries.find((entry) => entry.id === "CosipDevices.RWE.PSS.1.0") as CatalogEntry;

describe("device catalog of the original app", () => {
    it("lists the pluggable switch under the same two categories as the original app", () => {
        const categories = categoriesOf(entries, "en");
        const listedIn = categories.filter((category) => category.devices.includes(pss)).map((category) => category.name);
        expect(listedIn).toEqual(["Lamps", "Pluggable switch"]);
        const pluggable = categories.find((category) => category.name === "Pluggable switch");
        expect(pluggable?.devices.map((device) => device.en.name)).toEqual([
            "Pluggable switch (dimmable)",
            "Pluggable switch (exterior)",
            "Pluggable switch (interior)",
            "Smart Plug"
        ]);
    });

    it("sorts the categories by name in the language of the page", () => {
        const names = categoriesOf(entries, "de").map((category) => category.name);
        expect(names).toEqual([...names].sort((a, b) => a.localeCompare(b, "de", {sensitivity: "base"})));
    });

    it("every device has its name and texts in english, german and french", () => {
        for (const entry of entries) {
            for (const language of ["en", "de", "fr"] as const) {
                expect(entry[language].name, `${entry.id} ${language}`).not.toBe("");
                expect(entry[language].categories.length, `${entry.id} ${language}`).toBeGreaterThan(0);
            }
        }
    });

    it("no animation frame or script of the plugin texts is kept", () => {
        const all = JSON.stringify(catalog);
        expect(all).not.toMatch(/<iframe|<script/i);
    });

    it("reads the driver and the device type from the device id", () => {
        expect(productOf(pss)).toBe("CosipDevices.RWE");
        expect(deviceTypeOf(pss)).toBe("PSS");
    });

    it("asks for the driver only when the controller does not have it", () => {
        expect(driverState([{type: "CosipDevices.RWE", provisioned: true}], "CosipDevices.RWE")).toBe("installed");
        expect(driverState([{type: "SunriseSunsetSensor.RWE", provisioned: false}], "SunriseSunsetSensor.RWE")).toBe("missing");
        expect(driverState([], "CosipDevices.RWE")).toBe("missing");
        expect(driverState(undefined, "CosipDevices.RWE")).toBe("unknown");
    });

    it("falls back to english for languages the plugins do not have", () => {
        expect(catalogLanguage("nl-NL")).toBe("en");
        expect(catalogLanguage("de-DE")).toBe("de");
    });

    it("offers only devices of drivers the controller knows, as the original app does", () => {
        const products = [{type: "CosipDevices.RWE", provisioned: true}, {type: "VRCC.RWE", provisioned: true}];
        const offered = offeredBy(entries, products);
        expect(offered).toContain(pss);
        expect(offered.some((entry) => entry.plugin === "BLEDevices.Medion")).toBe(false);
        expect(offered.some((entry) => entry.plugin === "ENTR.Yale")).toBe(false);
        expect(offeredBy(entries, undefined)).toHaveLength(entries.length);
    });
});
