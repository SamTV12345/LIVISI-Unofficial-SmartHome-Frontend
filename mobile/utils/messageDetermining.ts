import {components} from "@/lib/openapi/schema";
import {formatAsHourMinute} from "@/utils/timeUtils";

type MessageResponse = components["schemas"]["MessageResponseDoc"];

export type MessagePresentation = {
    title: string;
    description: string;
};

// Friendly names for the product/app install messages (same as the web UI).
// Unknown products fall back to their raw identifier.
const PRODUCT_NAMES: Record<string, string> = {
    "CosipDevices.RWE": "innogy Geräte",
    "StorageControl.RWE": "Storage Control"
};

const productName = (raw: unknown): string => {
    const value = typeof raw === "string" ? raw : "";
    return PRODUCT_NAMES[value] ?? value;
};

export const determineTitleAndDescription = (message: MessageResponse): MessagePresentation => {
    const properties = message.properties;
    // The generated schema does not list the product fields of the install messages.
    const extraProperties = (properties ?? {}) as Record<string, unknown>;

    switch (message.type) {
        case "DeviceUnreachable":
            return {
                title: "Gerät nicht erreichbar",
                description: `Das Gerät ${properties?.deviceName ?? ""} im Raum ${properties?.deviceLocation ?? ""} ist nicht erreichbar.`
            };
        case "DeviceLowBattery":
            return {
                title: "Batterie schwach",
                description: `Die Batterie des Geräts ${properties?.deviceName ?? ""} im Raum ${properties?.deviceLocation ?? ""} ist schwach.`
            };
        case "ShcRemoteRebooted":
            return {
                title: "Zentrale neu gestartet",
                description: "Die Zentrale wurde neu gestartet."
            };
        case "LogLevelChanged":
            return {
                title: "Erweiterte Fehlersuche",
                description: `Der Zeitraum für die Aktivitätsaufzeichnung wurde um ${formatAsHourMinute(message.timestamp)} Uhr angefragt und ist für ${properties?.expiresAfterMinutes ?? 0} Minuten aktiv.`
            };
        case "ProductInstalled": {
            const name = productName(extraProperties["productType"]);
            return {
                title: `Installiert: ${name}`,
                description: `${name} kann ab jetzt in Ihrem SmartHome genutzt werden.`
            };
        }
        case "AppAddedToShc": {
            const name = productName(extraProperties["appName"]);
            return {
                title: `${name} freigeschaltet`,
                description: `${name} kann ab jetzt in Ihrem SmartHome genutzt werden.`
            };
        }
        case "ProductUninstalled": {
            const name = productName(extraProperties["productType"]);
            return {
                title: `Gelöscht: ${name}`,
                description: `"${name}" und alle dazugehörigen Funktionen wurden von Ihrem SmartHome entfernt.`
            };
        }
        default:
            return {
                title: message.type || "Unbekannte Nachricht",
                description: "Keine weitere Beschreibung verfügbar."
            };
    }
};
