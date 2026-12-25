import type {PriceField, TariffSpec} from "@/features/devices/pluginPages/pluginForm";
import type {PluginAnswer} from "@/features/devices/pluginPages/pluginAction";

export type StoredTariff = Record<string, unknown> & {StartDate?: string};

const PRICE = {kwh: /^\d?([.,]\d{0,4})?$/, month: /^\d{0,4}([.,]\d{0,2})?$/};

/** Whether this may be typed: up to 9.9999 per kWh, up to 9999.99 per month. */
export const isPriceInput = (value: string, unit: PriceField["unit"]): boolean => PRICE[unit].test(value);

export const parsePrice = (value: string | undefined): number | undefined =>
    value && /\d/.test(value) ? Number(value.replace(",", ".")) : undefined;

/** The tariff that applies now, out of what `GetTariffs` answers. */
export const currentTariff = (answer: PluginAnswer, now: Date): StoredTariff | undefined => {
    const raw = answer.properties?.tariff ?? answer.properties?.tariffs;
    if (typeof raw !== "string" || answer.resultCode === "UnexpectedFailure") {
        return undefined;
    }
    let stored: unknown;
    try {
        stored = JSON.parse(raw);
    } catch {
        return undefined;
    }
    if (!Array.isArray(stored)) {
        return typeof stored === "object" && stored !== null ? stored as StoredTariff : undefined;
    }
    const tariffs = stored as StoredTariff[];
    const started = tariffs
        .filter((tariff) => tariff.StartDate !== undefined && new Date(tariff.StartDate) <= now)
        .sort((a, b) => String(a.StartDate).localeCompare(String(b.StartDate)));
    return started.at(-1) ?? tariffs.at(-1);
};

/** The text for the input field; the controller gives numbers, texts or, for a prepayment, an object. */
export const storedPrice = (tariff: StoredTariff | undefined, field: PriceField): string => {
    const value = tariff?.[field.from];
    const amount = typeof value === "object" && value !== null ? (value as {Amount?: unknown}).Amount : value;
    return typeof amount === "number" || typeof amount === "string" ? String(amount) : "";
};

export const dayOf = (date: Date): string => date.toISOString().slice(0, 10);

/** The day it starts; a tariff of the battery storage that starts today has to lie a little ahead. */
export const startOf = (day: string, spec: TariffSpec, now: Date): string =>
    !spec.product && day === dayOf(now)
        ? new Date(now.getTime() + 10 * 60_000).toISOString()
        : new Date(day + "T00:00:00Z").toISOString();

export const tariffParams = (spec: TariffSpec, capabilityId: string, start: string, prices: Record<string, number | boolean>) => ({
    ...(spec.sensorParam ? {[spec.sensorParam]: capabilityId} : {}),
    [spec.dateParam ?? "StartDate"]: start,
    ...(spec.paymentDateParam ? {[spec.paymentDateParam]: start} : {}),
    ...prices
});
