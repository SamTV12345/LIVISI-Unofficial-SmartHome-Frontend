import type {DevicePatch, PluginForm} from "@/features/devices/pluginPages/pluginForm";
import type {CatalogLanguage, CatalogPage} from "@/features/devices/wizard/catalog";

/**
 * What the original app shows between picking a found device and "Successful", per device type; read from the
 * plugin packages of the controller (build 3.44.13), like the catalog.
 */
export type LocalText = Record<CatalogLanguage, string>;

export type InclusionPage =
    | {html: LocalText}
    /** Pages of the app itself; `grouped` says that the thermostats of the room act as one. */
    | {framework: "location" | "grouped" | "use" | "name"}
    /** A page the plugin programs itself, with its texts in every language. */
    | {custom: PluginForm["custom"], texts: Record<string, LocalText>};

export type DeviceUse = {id: string, types: {id: string, categories: string[]}[]};

export type InclusionEntry = {
    plugin: string,
    name: string,
    before: InclusionPage[],
    after: InclusionPage[],
    uses: DeviceUse[]
} & Pick<DevicePatch, "tags" | "config">;

export type InclusionData = {
    labels: Record<string, Record<string, LocalText>>,
    categories: Record<string, LocalText>,
    devices: Record<string, InclusionEntry>,
    /** Which product (with its version) the search is limited to, per plugin. */
    searches: Record<string, string>
};

type DeviceLike = {product?: string, type?: string, version?: string};

let loaded: Promise<InclusionData> | undefined;

export const loadInclusionData = (): Promise<InclusionData> => {
    loaded ??= import("@/features/devices/wizard/inclusion.json").then((module) => module.default as unknown as InclusionData);
    return loaded;
};

export const inclusionEntryOf = (data: InclusionData, device: DeviceLike): InclusionEntry | undefined =>
    data.devices[[device.product, device.type, device.version].join(".")];

export const labelOf = (data: InclusionData, entry: InclusionEntry | undefined, id: string, language: CatalogLanguage): string =>
    (entry && data.labels[entry.plugin]?.[id]?.[language]) || id;

/** A page of a plugin in one language, ready to be shown. */
export const pageIn = (page: Exclude<InclusionPage, {framework: string}>, language: CatalogLanguage): CatalogPage =>
    "html" in page
        ? {html: page.html[language]}
        : {...page, texts: Object.fromEntries(Object.entries(page.texts).map(([tag, text]) => [tag, text[language]]))} as PluginForm;

/** A device with one single use gets it without being asked. */
export const onlyUseOf = (entry: InclusionEntry | undefined): {type: string, typeCategory: string} | undefined => {
    const [use, ...others] = entry?.uses ?? [];
    return use?.types.length === 1 && others.length === 0 ? {type: use.types[0].id, typeCategory: use.id} : undefined;
};

/**
 * The pages before the device is saved. A device type either brings the complete order, or its own pages
 * come first and the room, the use and the name follow.
 */
export const pagesBefore = (entry: InclusionEntry | undefined, roomHasClimate: boolean): InclusionPage[] => {
    const own = entry?.before ?? [];
    const pages: InclusionPage[] = own.some((page) => "framework" in page)
        ? own
        : [...own, {framework: "location"}, {framework: "use"}, {framework: "name"}];
    const hasChoice = (entry?.uses.length ?? 0) > 0 && !onlyUseOf(entry);
    return pages.filter((page) => !("framework" in page)
        || (page.framework !== "use" || hasChoice) && (page.framework !== "grouped" || roomHasClimate));
};

const ROOM_CLIMATE = "VRCC";

/**
 * The categories a device is listed under. Room climates are not in the data, as nobody adds them; a use that is no
 * longer offered (e.g. the fan heater) counts like the others of its kind.
 */
export const categoryIdsOf = (data: InclusionData, device: DeviceLike & {tags?: {type?: string, typeCategory?: string}}): string[] => {
    if (device.type === ROOM_CLIMATE) {
        return ["ClimateId"];
    }
    const entry = inclusionEntryOf(data, device);
    const tags = device.tags?.type ? device.tags : onlyUseOf(entry);
    const types = entry?.uses.find((use) => use.id === tags?.typeCategory)?.types;
    return (types?.find((type) => type.id === tags?.type) ?? types?.[0])?.categories ?? [];
};

/** The categories the device is listed under once it has its use. */
export const categoriesOfUse = (data: InclusionData, entry: InclusionEntry | undefined, tags: {type?: string, typeCategory?: string}, language: CatalogLanguage): string[] =>
    (entry?.uses.find((use) => use.id === tags.typeCategory)?.types.find((type) => type.id === tags.type)?.categories ?? [])
        .flatMap((id) => data.categories[id]?.[language] ?? []);
