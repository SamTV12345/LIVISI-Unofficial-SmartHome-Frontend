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

/** Reads "latitude,longitude", which is how the original app writes it. */
export const locationOf = (text: string): {latitude: number, longitude: number} | undefined => {
    const match = /^\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*$/.exec(text);
    if (!match) return undefined;
    const [latitude, longitude] = [Number(match[1]), Number(match[2])];
    return Math.abs(latitude) <= 90 && Math.abs(longitude) <= 180 ? {latitude, longitude} : undefined;
};

/** Two digits are about a kilometre: enough for the sun, and nobody needs to know the house. */
export const writeLocation = ({latitude, longitude}: {latitude: number, longitude: number}): string =>
    `${latitude.toFixed(2)},${longitude.toFixed(2)}`;

/** The home needs a name; a post code may be empty or have letters and spaces. */
export const isHomeSetupValid = (stored: Pick<HomeSetupConfig, "geoLocation">, config: Pick<HomeSetupConfig, "name" | "postCode" | "geoLocation">): boolean =>
    config.name.trim().length > 0 && config.postCode.length <= 12
    // What the controller has already is none of our business, even if we cannot read it.
    && (config.geoLocation === "" || config.geoLocation === stored.geoLocation || locationOf(config.geoLocation) !== undefined);

/** True when the user changed something worth saving. */
export const isHomeSetupChanged = (stored: HomeSetupConfig, draft: HomeSetupConfig): boolean =>
    JSON.stringify(stored) !== JSON.stringify(draft);
