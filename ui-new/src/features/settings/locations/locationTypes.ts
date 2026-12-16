/** The room types the controller knows (taken from the official app). */
export const LOCATION_TYPES = [
    "Livingroom", "WinterGarden", "Laundry", "StorageRoom", "Staircase", "Terrace", "FamilyRoom", "Bedroom", "Pool",
    "PartyRoom", "MusicRoom", "Mobile", "Kitchen", "Nursery", "Cellar", "Hobby", "UtilityRoom", "Greenhouse", "GuestRoom",
    "SummerHouse", "Garden", "Garage", "Hall", "TvRoom", "Diningroom", "Gallery", "Entrance", "Attic", "Office", "Library",
    "Balcony", "Bath", "Other"
] as const;

export type LocationType = typeof LOCATION_TYPES[number];

export const DEFAULT_LOCATION_TYPE: LocationType = "Other";

export const isLocationType = (value: string): value is LocationType =>
    (LOCATION_TYPES as readonly string[]).includes(value);

/** The room as the controller expects it when it is created. */
export const buildNewLocation = (name: string, type: string) => ({
    id: "",
    config: {name: name.trim(), type: isLocationType(type) ? type : DEFAULT_LOCATION_TYPE}
});

export const isLocationNameValid = (name: string): boolean => name.trim().length > 0;
