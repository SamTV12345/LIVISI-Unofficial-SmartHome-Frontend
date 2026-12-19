/**
 * The devices the original app offers in "Add device", read from the plugin packages of the controller
 * (build 3.44.13). The cloud that delivered the plugins is shut down, so the list does not change any more.
 * Steps that are pages of the plugin's own JavaScript (`custom`) cannot be shown here.
 */
export type CatalogLanguage = "en" | "de" | "fr";

export type CatalogPage = {html: string} | {custom: string};

export type CatalogText = {
    name: string,
    manufacturer: string,
    /** The categories the device is listed under; the original app lists it under each of them. */
    categories: string[],
    intro: string,
    pages: CatalogPage[],
    timeout: string
};

export type CatalogEntry = {
    id: string,
    plugin: string,
    product: string | null,
    icon: string
} & Record<CatalogLanguage, CatalogText>;

export type CatalogCategory = {name: string, devices: CatalogEntry[]};

export const catalogLanguage = (language: string | undefined): CatalogLanguage => {
    const base = (language ?? "en").slice(0, 2);
    return base === "de" || base === "fr" ? base : "en";
};

let loaded: Promise<CatalogEntry[]> | undefined;

export const loadCatalog = (): Promise<CatalogEntry[]> => {
    loaded ??= import("@/features/devices/wizard/catalog.json").then((module) => module.default as CatalogEntry[]);
    return loaded;
};

const compare = (a: string, b: string, language: CatalogLanguage) => a.localeCompare(b, language, {sensitivity: "base"});

/** Categories sorted by name, each with its devices sorted by name; like the original's list. */
export const categoriesOf = (catalog: CatalogEntry[], language: CatalogLanguage): CatalogCategory[] => {
    const byName = new Map<string, CatalogEntry[]>();
    for (const entry of catalog) {
        for (const category of entry[language].categories) {
            byName.set(category, [...(byName.get(category) ?? []), entry]);
        }
    }
    return [...byName.entries()]
        .sort(([a], [b]) => compare(a, b, language))
        .map(([name, devices]) => ({name, devices: [...devices].sort((a, b) => compare(a[language].name, b[language].name, language))}));
};

/** The driver (product) a device needs on the controller, e.g. `CosipDevices.RWE`. */
export const productOf = (entry: CatalogEntry): string | undefined => {
    if (entry.product) {
        return entry.product;
    }
    const parts = entry.id.split(".");
    return parts.length >= 4 ? parts.slice(0, 2).join(".") : undefined;
};

/** The device type the controller reports for it, e.g. `PSS` for `CosipDevices.RWE.PSS.1.0`. */
export const deviceTypeOf = (entry: CatalogEntry): string | undefined => {
    const parts = entry.id.split(".");
    return parts.length >= 4 ? parts[parts.length - 3] : undefined;
};

export type DriverState = "installed" | "missing" | "unknown";

type ProductLike = {type?: string, provisioned?: boolean};

/** Whether the controller already has the driver; the original app asks for the installation when it has not. */
export const driverState = (products: unknown, product: string | undefined): DriverState => {
    if (!product || !Array.isArray(products)) {
        return "unknown";
    }
    const found = (products as ProductLike[]).find((entry) => entry.type === product);
    if (!found) {
        return "missing";
    }
    return found.provisioned === false ? "missing" : "installed";
};

/**
 * The original app lists only devices whose driver the controller knows (installed or not yet provisioned);
 * on a controller without the Medion driver there are no Medion devices in its list.
 * While the product list is unknown nothing is hidden.
 */
export const offeredBy = (catalog: CatalogEntry[], products: unknown): CatalogEntry[] => {
    if (!Array.isArray(products)) {
        return catalog;
    }
    const known = new Set((products as ProductLike[]).map((entry) => entry.type));
    return catalog.filter((entry) => {
        const product = productOf(entry);
        return !product || known.has(product);
    });
};
