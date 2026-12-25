type Use = {type?: string, typeCategory?: string};
type DeviceLike = {config?: object, location?: string, tags?: object};

/** Id of the room a device is in; the controller stores it as a `/location/<id>` link. */
export const locationIdOf = (device: {location?: string}): string =>
    (device.location ?? "").replace(/^\/?location\//, "");

/** A use as the value of a form field; empty when the device has none. */
export const useValueOf = (use: Use | undefined): string => use?.type && use.typeCategory ? `${use.typeCategory}/${use.type}` : "";

export const readUse = (value: string): {type: string, typeCategory: string} | undefined => {
    const [typeCategory, type] = value.split("/");
    return typeCategory && type ? {type, typeCategory} : undefined;
};

/** The device as the controller expects it back after the name, the room or the use changed. */
export const buildDeviceUpdate = <T extends DeviceLike>(device: T, name: string, locationId: string, use?: Use): T => ({
    ...device,
    config: {...device.config, name: name.trim()},
    ...(locationId ? {location: `/location/${locationId}`} : {}),
    ...(use ? {tags: {...device.tags, ...use}} : {})
});

/** A device needs a name; the room may stay as it is. */
export const isDeviceEditValid = (name: string): boolean => name.trim().length > 0;
