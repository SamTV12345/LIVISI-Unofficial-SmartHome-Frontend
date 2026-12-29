import {describe, expect, it} from "vitest";
import {detectedDeviceManufacturer} from "@/features/devices/discovery/detectedDevice";
import type {CatalogEntry} from "@/features/devices/wizard/catalog";
import type {DetectedDevice} from "@/features/devices/discovery/discoveryEvents";

const entry = (id: string, manufacturer: string): CatalogEntry =>
    ({
        id,
        plugin: id.split(".").slice(0, 2).join("."),
        product: null,
        de: {manufacturer},
        en: {manufacturer},
        fr: {manufacturer},
    }) as unknown as CatalogEntry;

const device = (fields: Partial<DetectedDevice>): DetectedDevice => ({id: "876ea1", ...fields});

describe("detectedDeviceManufacturer", () => {
    it("does not borrow a manufacturer for a device that reports no product", () => {
        // Regression: a typeless radio device used to match the Netatmo catalog entry (both have an
        // undefined productOf), so it was shown as "Netatmo".
        const catalog = [entry("WeatherStation.Netatmo.DescTag", "Netatmo")];
        expect(detectedDeviceManufacturer(catalog, device({serialNumber: "S"}), "de")).toBeUndefined();
    });

    it("uses the catalog manufacturer when the device reports a product", () => {
        const catalog = [entry("CosipDevices.RWE.PSS.1.0", "innogy")];
        expect(detectedDeviceManufacturer(catalog, device({product: "CosipDevices.RWE"}), "de")).toBe("innogy");
    });
});
