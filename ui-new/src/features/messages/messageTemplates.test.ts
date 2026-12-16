import {describe, expect, it} from "vitest";
import type {Message} from "@/models/Messages";
import type {Device} from "@/models/Device";
import {describeWithTemplates, findTemplate, type MessageTemplates} from "@/features/messages/messageTemplates";

const templates: MessageTemplates = {
    "Lamps.RWE-DeviceLowBattery": {
        title: {de: "Batterie schwach", en: "Battery low"},
        body: {de: "Bitte Batterie von {DeviceName} in Raum {LocationName} tauschen. Seriennummer: {SerialNumber}", en: "Replace the battery of {DeviceName}"}
    },
    "Lamps.RWE-SIR-DeviceLowBattery": {
        title: {de: "Sirene: Batterie schwach"},
        body: {de: "{DeviceName}"}
    },
    "BLEDevices.Medion-AppName": {title: {de: "MEDION Geräte", en: "MEDION devices"}, body: {}},
    "core.RWE-ProductLoadingFailed": {
        title: {de: "Installation fehlgeschlagen"},
        body: {de: "{AppName} konnte nicht installiert werden."}
    },
    "core.RWE-SHCA-ProductLoadingFailed": {
        title: {de: "Installation fehlgeschlagen"},
        body: {de: "{ProductType} konnte nicht geladen werden ({MessageHour} Uhr)"}
    }
};

const message = (type: string, namespace: string, extra: Partial<Message> = {}): Message => ({
    id: "m1",
    type,
    namespace,
    timestamp: "2026-12-16T14:05:00",
    read: false,
    ...extra
});

const device = (type: string): Device => ({
    id: "d1",
    type,
    serialNumber: "S-1",
    config: {name: "Flurlicht"},
    locationData: {config: {name: "Flur"}}
}) as unknown as Device;

describe("message templates", () => {
    it("fills the text of the product with the device, its room and the serial number", () => {
        const result = describeWithTemplates(templates, message("DeviceLowBattery", "Lamps.RWE"), {language: "de", device: device("PSS")});
        expect(result).toEqual({
            title: "Batterie schwach",
            description: "Bitte Batterie von Flurlicht in Raum Flur tauschen. Seriennummer: S-1"
        });
    });

    it("a text for the device type wins over the text of the product", () => {
        const result = describeWithTemplates(templates, message("DeviceLowBattery", "Lamps.RWE"), {language: "de", device: device("SIR")});
        expect(result?.title).toBe("Sirene: Batterie schwach");
    });

    it("the type of a message is its last path segment", () => {
        expect(findTemplate(templates, message("/desc/device/Lamps.RWE/1.0/message/DeviceLowBattery", "Lamps.RWE"))?.title.de).toBe("Batterie schwach");
    });

    it("messages of the controller itself are worded per controller type, with the message's properties filled in", () => {
        const result = describeWithTemplates(
            templates,
            message("ProductLoadingFailed", "core.RWE", {properties: {productType: "VRCC.RWE"}}),
            {language: "de", controllerType: "SHCA"}
        );
        expect(result).toEqual({title: "Installation fehlgeschlagen", description: "VRCC.RWE konnte nicht geladen werden (14:05 Uhr)"});
    });

    it("falls back to English and then German when a language is missing", () => {
        const result = describeWithTemplates(templates, message("DeviceLowBattery", "Lamps.RWE"), {language: "fr", device: device("PSS")});
        expect(result?.title).toBe("Battery low");
        const german = describeWithTemplates(templates, message("DeviceLowBattery", "Lamps.RWE"), {language: "fr", device: device("SIR")});
        expect(german?.title).toBe("Sirene: Batterie schwach");
    });

    it("a message no plugin words gives nothing, so the built-in text can step in", () => {
        expect(describeWithTemplates(templates, message("Unheard", "Lamps.RWE"), {language: "de"})).toBeUndefined();
        expect(describeWithTemplates(templates, message("DeviceLowBattery", "Other.RWE"), {language: "de"})).toBeUndefined();
        expect(describeWithTemplates(templates, {...message("DeviceLowBattery", "x"), namespace: undefined}, {language: "de"})).toBeUndefined();
    });

    it("leaves no placeholder in the text when nothing fills it", () => {
        const result = describeWithTemplates(templates, message("DeviceLowBattery", "Lamps.RWE"), {language: "de"});
        expect(result?.description).not.toContain("{");
    });

    it("names the plugin a message is about, in the language of the person", () => {
        const failed = message("/desc/device/SHCA.RWE/1.0/message/ProductLoadingFailed", "core.RWE", {properties: {productType: "BLEDevices.Medion"}});
        expect(describeWithTemplates(templates, failed, {language: "de"})?.description).toBe("MEDION Geräte konnte nicht installiert werden.");
        expect(describeWithTemplates(templates, failed, {language: "en"})?.description).toBe("MEDION devices konnte nicht installiert werden.");
    });

    it("shows the product type when the plugin has no name of its own", () => {
        const failed = message("ProductLoadingFailed", "core.RWE", {properties: {productType: "VRCC.RWE"}});
        expect(describeWithTemplates(templates, failed, {language: "de"})?.description).toBe("VRCC.RWE konnte nicht installiert werden.");
    });

    it("leaves the name out when the message does not say which plugin it is about", () => {
        const failed = message("ProductLoadingFailed", "core.RWE");
        expect(describeWithTemplates(templates, failed, {language: "de"})?.description).toBe("konnte nicht installiert werden.");
    });
});
