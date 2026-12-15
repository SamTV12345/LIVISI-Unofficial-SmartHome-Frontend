import {describe, expect, it} from "vitest";
import {determineTitleAndDescription} from "@/features/messages/messageDetermining";
import type {Message} from "@/models/Messages";

const message = (type: string, properties?: Record<string, unknown>): Message => ({
    id: "m", type, timestamp: "2024-07-30T08:05:00", read: false, properties
});

describe("determineTitleAndDescription", () => {
    it("describes an unreachable device with its name and room", () => {
        expect(determineTitleAndDescription(message("DeviceUnreachable", {deviceName: "Lampe", deviceLocation: "Flur"}))).toEqual({
            title: "Gerät nicht erreichbar",
            description: "Das Gerät Lampe im Raum Flur ist nicht erreichbar"
        });
    });

    it("describes a low battery", () => {
        const result = determineTitleAndDescription(message("DeviceLowBattery", {deviceName: "Sensor", deviceLocation: "Bad"}));
        expect(result.title).toBe("Batterie schwach");
        expect(result.description).toBe("Die Batterie des Geräts Sensor im Raum Bad ist schwach");
    });

    it("describes a rebooted controller", () => {
        expect(determineTitleAndDescription(message("ShcRemoteRebooted")).title).toBe("Zentrale neu gestartet");
    });

    it("describes a changed log level with the time and duration", () => {
        const result = determineTitleAndDescription(message("LogLevelChanged", {requesterInfo: "Support", expiresAfterMinutes: 30}));
        expect(result.title).toBe("Erweiterte Fehlersuche");
        expect(result.description).toContain("um 08:05 Uhr");
        expect(result.description).toContain("durch den Support");
        expect(result.description).toContain("für 30 Minuten");
    });

    it("uses the friendly product name when it knows it", () => {
        const result = determineTitleAndDescription(message("ProductInstalled", {productType: "CosipDevices.RWE"}));
        expect(result.title).toBe("Installiert: innogy Geräte");
        expect(determineTitleAndDescription(message("AppAddedToShc", {appName: "StorageControl.RWE"})).title).toBe("Storage Control freigeschaltet");
        expect(determineTitleAndDescription(message("ProductUninstalled", {productType: "StorageControl.RWE"})).title).toBe("Gelöscht: Storage Control");
    });

    it("keeps the raw identifier of an unknown product", () => {
        expect(determineTitleAndDescription(message("ProductInstalled", {productType: "Mystery.X"})).title).toBe("Installiert: Mystery.X");
    });

    it("tolerates missing and mistyped properties", () => {
        expect(determineTitleAndDescription(message("DeviceUnreachable")).description).toBe("Das Gerät  im Raum  ist nicht erreichbar");
        expect(determineTitleAndDescription(message("DeviceUnreachable", {deviceName: 5})).description).toContain("Das Gerät  im Raum");
        expect(determineTitleAndDescription(message("LogLevelChanged", {expiresAfterMinutes: "x"})).description).toContain("für 0 Minuten");
    });

    it("has a fallback for anything else", () => {
        expect(determineTitleAndDescription(message("SomethingNew"))).toEqual({title: "Unbekannter Fehler", description: "Unbekannter Fehler"});
    });
});
