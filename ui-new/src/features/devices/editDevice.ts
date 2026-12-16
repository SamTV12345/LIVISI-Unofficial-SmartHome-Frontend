type DeviceLike = {config?: Record<string, unknown>, location?: string} & Record<string, unknown>;

/** Id of the room a device is in; the controller stores it as a `/location/<id>` link. */
export const locationIdOf = (device: {location?: string}): string =>
    (device.location ?? "").replace(/^\/?location\//, "");

/** The device as the controller expects it back after the name or the room changed. */
export const buildDeviceUpdate = (device: DeviceLike, name: string, locationId: string): DeviceLike => ({
    ...device,
    config: {...device.config, name: name.trim()},
    ...(locationId ? {location: `/location/${locationId}`} : {})
});

/** A device needs a name; the room may stay as it is. */
export const isDeviceEditValid = (name: string): boolean => name.trim().length > 0;
