export const DEFAULT_DAY_MASK = 127;
export const DEFAULT_RECURRENCE = 1;

const dayMaskLabelMap: Record<number, string> = {
    127: "Jeder Tag",
    62: "Mo-Fr",
    65: "Sa-So",
    2: "Montag",
    4: "Dienstag",
    8: "Mittwoch",
    16: "Donnerstag",
    32: "Freitag",
    64: "Samstag",
    1: "Sonntag"
};

export const DAY_MASK_OPTIONS = [
    {value: 127, label: "Jeder Tag"},
    {value: 62, label: "Montag bis Freitag"},
    {value: 65, label: "Samstag und Sonntag"},
    {value: 2, label: "Montag"},
    {value: 4, label: "Dienstag"},
    {value: 8, label: "Mittwoch"},
    {value: 16, label: "Donnerstag"},
    {value: 32, label: "Freitag"},
    {value: 64, label: "Samstag"},
    {value: 1, label: "Sonntag"}
] as const;

export const asRecord = (value: unknown): Record<string, unknown> | undefined => {
    if (!value || typeof value !== "object" || Array.isArray(value)) return undefined;
    return value as Record<string, unknown>;
};

export const asNumber = (value: unknown): number | undefined => {
    if (typeof value === "number" && Number.isFinite(value)) return value;
    if (typeof value === "string") {
        const parsed = Number.parseFloat(value);
        return Number.isFinite(parsed) ? parsed : undefined;
    }
    return undefined;
};

export const asString = (value: unknown): string | undefined => {
    if (typeof value !== "string") return undefined;
    const trimmed = value.trim();
    return trimmed.length > 0 ? trimmed : undefined;
};

export const normalizeCapabilityId = (value: string): string => value.replace(/^\/+/, "").replace(/^capability\//i, "");
export const normalizeDeviceId = (value: string): string => value.replace(/^\/+/, "").replace(/^device\//i, "");
export const withCapabilityPrefix = (capabilityId: string): string => capabilityId.startsWith("/capability/") ? capabilityId : `/capability/${capabilityId}`;

export const normalizeTime = (timeInput: string): string => {
    const [hourRaw = "00", minuteRaw = "00"] = timeInput.split(":");
    const hour = Math.max(0, Math.min(23, Number.parseInt(hourRaw, 10) || 0));
    const minute = Math.max(0, Math.min(59, Number.parseInt(minuteRaw, 10) || 0));
    return `${String(hour).padStart(2, "0")}:${String(minute).padStart(2, "0")}:00`;
};

export const timeToInput = (timeInput?: string): string => {
    if (!timeInput) return "06:00";
    const [hour = "00", minute = "00"] = timeInput.split(":");
    return `${hour.padStart(2, "0")}:${minute.padStart(2, "0")}`;
};

export const getDayMaskLabel = (value: number): string => dayMaskLabelMap[value] ?? `Tagesmaske ${value}`;
