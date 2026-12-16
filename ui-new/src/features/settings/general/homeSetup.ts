export type HomeSetupConfig = {
    name: string,
    country: string,
    postCode: string,
    householdType: string,
    livingArea: number,
    numberOfFloors: number,
    numberOfPersons: number,
    geoLocation: string
} & Record<string, unknown>;

/** Reads a whole non-negative number from a text field; anything else counts as 0. */
export const parseCount = (text: string): number => {
    const value = Number.parseInt(text, 10);
    return Number.isFinite(value) && value > 0 ? value : 0;
};

/** The home needs a name; a post code may be empty or have letters and spaces. */
export const isHomeSetupValid = (config: Pick<HomeSetupConfig, "name" | "postCode">): boolean =>
    config.name.trim().length > 0 && config.postCode.length <= 12;

/** True when the user changed something worth saving. */
export const isHomeSetupChanged = (stored: HomeSetupConfig, draft: HomeSetupConfig): boolean =>
    JSON.stringify(stored) !== JSON.stringify(draft);
