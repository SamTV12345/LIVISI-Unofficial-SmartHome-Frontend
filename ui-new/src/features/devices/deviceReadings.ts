import type {TFunction} from "i18next";
import {textState, type DeviceKind} from "@/features/devices/deviceModel";
import {formatDecimal} from "@/lib/format";
import {formatTime} from "@/lib/timeUtils";
import type {Device} from "@/models/Device";

/** One value a device reports. */
export type Reading = {capabilityId: string, capabilityType: string, property: string, value: unknown};

export const readingsOf = (device: Device): Reading[] =>
    (device.capabilityState ?? []).flatMap(({id, state}) => {
        const capabilityType = device.capabilityData?.find((capability) => capability.id === id)?.type ?? "";
        return Object.entries((state ?? {}) as Record<string, {value?: unknown} | null>)
            .map(([property, entry]) => ({capabilityId: id, capabilityType, property, value: entry?.value}));
    });

/** `energyPerMonthInKWh`, `energyConsumptionDayEuro` and the like, as every driver spells it its own way. */
const ENERGY = /^energy.*(Day|Month).*(kwh|euro)$/i;

/** The unit of a value, by its name. */
export const unitOfProperty = (property: string): string | undefined => {
    const name = property.toLowerCase();
    if (name.includes("temperature")) return "°C";
    if (name === "carbondioxidelevel") return "ppm";
    if (name === "noiselevel") return "dB";
    if (name === "rainfall") return "mm";
    if (name === "signalstrength") return "dBm";
    if (name.endsWith("kwh")) return "kWh";
    if (name.endsWith("euro")) return "€";
    if (name.includes("watt") || name === "charge" || name.endsWith("waypower") || name.endsWith("generationpower")) return "W";
    if (["humidity", "luminance", "power", "batterylevel", "dimlevel", "shutterlevel", "brightness", "valveposition"].includes(name) || name.includes("perc")) return "%";
    return undefined;
};

const temperatureLabel = (type: string): string => {
    if (type.startsWith("Outside")) return "outside_temperature";
    if (type.startsWith("Water")) return "water_temperature";
    if (type.startsWith("Collector")) return "collector_temperature";
    return "temperature";
};

const LABELS: Record<string, string> = {
    roomTemperature: "temperature", humidity: "humidity", carbonDioxideLevel: "co2", noiseLevel: "noise", rainfall: "rain",
    windStrength: "wind_strength", windDirection: "wind_direction", gustStrength: "gust_strength", gustDirection: "gust_direction",
    twoWayPower: "two_way_power", generationPower: "generated_power", maximumGenerationPower: "maximum_power", power: "system_power",
    SOCkWh: "charged_energy", SOCperc: "charge_level", stateOfChargePercent: "charge_level", charge: "battery_power",
    batteryLevel: "charge_level", signalStrength: "signal", nextOperationStartTime: "next_start"
};

/** Which direction the energy of a meter goes. */
const energyFlow = (device: Device, type: string): string => {
    if (/feed/i.test(type)) return "fed_in";
    return /generation/i.test(type) || device.type === "GenerationMeter" || device.type === "Inverter" ? "generated" : "purchased";
};

/** The name of a value under `ui_new.reading`; undefined for what means nothing to a person. */
export const labelKeyOf = (device: Device, {capabilityType, property}: Pick<Reading, "capabilityType" | "property">): string | undefined => {
    if (property === "temperature") return device.type === "OutdoorModule" ? "outside_temperature" : temperatureLabel(capabilityType);
    if (property === "powerInWatt" && device.type === "TwoWayMeter") return "two_way_power";
    if (property === "powerInWatt") return `${energyFlow(device, capabilityType)}_power`;
    if (property === "powerConsumptionWatt") return "purchased_power";
    const energy = ENERGY.exec(property);
    if (energy) return `${energyFlow(device, capabilityType)}_${energy[1].toLowerCase()}`;
    return LABELS[property];
};

const DIRECTIONS = 8;

/** A value as a person reads it. */
export const readingText = ({property, value}: Pick<Reading, "property" | "value">, t: TFunction, language: string): string | undefined => {
    if (property === "nextOperationStartTime") return typeof value === "string" && Date.parse(value) > 0 ? formatTime(value) : undefined;
    if (typeof value !== "number") return undefined;
    if (property === "windDirection" || property === "gustDirection") return value >= 0 && value < DIRECTIONS ? t(`ui_new.wind.direction_${value}`) : undefined;
    if ((property === "windStrength" || property === "gustStrength")) return t(`ui_new.wind.strength_${value}`, {defaultValue: String(value)});
    const unit = unitOfProperty(property);
    const exact = unit === "°C" || unit === "kWh" || unit === "mm";
    const digits = unit === "€" ? 2 : 0;
    const shown = exact ? formatDecimal(value, language) : new Intl.NumberFormat(language, {minimumFractionDigits: digits, maximumFractionDigits: digits}).format(value);
    return unit === "°C" ? `${shown}°` : unit ? `${shown} ${unit}` : shown;
};

/** The kinds whose values are all listed by name. The others have texts of their own. */
const LISTED: ReadonlySet<DeviceKind> = new Set(["weather", "meter", "storage", "boiler", "mower", "garage"]);

export const isListed = (kind: DeviceKind): boolean => LISTED.has(kind);

/** What a device measures, one line per value. Costs of 0 mean that nobody entered a tariff. */
export const readingFacts = (device: Device, t: TFunction, language: string): Array<{label: string, value: string}> =>
    readingsOf(device).flatMap((reading) => {
        const label = labelKeyOf(device, reading);
        const value = readingText(reading, t, language);
        if (!label || !value || (unitOfProperty(reading.property) === "€" && reading.value === 0)) return [];
        return [{label: unitOfProperty(reading.property) === "€" ? t("ui_new.reading.costs", {name: t(`ui_new.reading.${label}`)}) : t(`ui_new.reading.${label}`), value}];
    });

/** `STAND_BY` and `Standby` are the same. */
export const mowerStatus = (device: Device): string | undefined =>
    textState(device, "mowerStatus")?.value.replaceAll("_", "").toLowerCase();
