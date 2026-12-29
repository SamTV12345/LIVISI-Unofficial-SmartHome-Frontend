import {type CatalogEntry, type CatalogLanguage, productOf} from "@/features/devices/wizard/catalog";
import {type InclusionData, inclusionEntryOf, labelOf} from "@/features/devices/wizard/inclusion";
import type {DetectedDevice} from "@/features/devices/discovery/discoveryEvents";

const textOf = (value: unknown) => (typeof value === "string" && value ? value : undefined);

/** Its own friendly name, else what the device is called in the app, else what the controller calls it. */
export const detectedDeviceName = (data: InclusionData, device: DetectedDevice, language: CatalogLanguage): string => {
    const entry = inclusionEntryOf(data, device);
    return textOf(device.config?.friendlyName)
        ?? (entry && labelOf(data, entry, entry.name, language))
        ?? textOf(device.config?.name)
        ?? device.type
        ?? device.id;
};

export const detectedDeviceManufacturer = (catalog: CatalogEntry[], device: DetectedDevice, language: CatalogLanguage): string | undefined =>
    textOf(device.config?.companyName)
        // Only match a product against the catalog when the device actually reports one. Without it,
        // `productOf` is undefined for both the device and some catalog entries (e.g. Netatmo), so a
        // typeless radio device would wrongly borrow that entry's manufacturer.
        ?? (device.product ? textOf(catalog.find((entry) => productOf(entry) === device.product)?.[language].manufacturer) : undefined)
        ?? device.manufacturer;
