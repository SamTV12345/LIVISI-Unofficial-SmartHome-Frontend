import {describe, expect, it} from "vitest";
import raw from "@/features/devices/wizard/inclusion.json";
import {categoriesOfUse, type InclusionData, inclusionEntryOf, labelOf, onlyUseOf, pagesBefore} from "@/features/devices/wizard/inclusion";

const data = raw as unknown as InclusionData;
const entryOf = (type: string) => inclusionEntryOf(data, {product: "CosipDevices.RWE", type, version: "1.0"});
const kinds = (type: string, roomHasClimate = false) =>
    pagesBefore(entryOf(type), roomHasClimate).map((page) => ("framework" in page ? page.framework : "page"));

describe("inclusion steps of the original app", () => {
    it("a pluggable switch is asked for its room, its use and its name", () => {
        expect(kinds("PSS")).toEqual(["location", "use", "name"]);
        expect(entryOf("PSS")?.after).toEqual([]);
    });

    it("a radiator thermostat has one use only, and is told about the group when the room has a climate device", () => {
        expect(kinds("RST2")).toEqual(["location", "name"]);
        expect(kinds("RST2", true)).toEqual(["location", "grouped", "name"]);
        expect(onlyUseOf(entryOf("RST2"))).toEqual({type: "TRadiatorThermostateIdTag", typeCategory: "TCHeatingId"});
    });

    it("the dimmer shows its power limit first", () => {
        expect(kinds("PSD")).toEqual(["page", "location", "use", "name"]);
    });

    it("a window contact has to be opened and closed after it was saved", () => {
        const [page, ...others] = entryOf("WDS")?.after ?? [];
        expect(others).toEqual([]);
        expect(page).toMatchObject({html: {de: expect.stringContaining("Öffnen und schließen Sie das Fenster")}});
    });

    it("a device the app does not know is still asked for its room and name", () => {
        expect(pagesBefore(undefined, false)).toEqual([{framework: "location"}, {framework: "name"}]);
        expect(onlyUseOf(undefined)).toBeUndefined();
    });

    it("the use decides the categories the device is listed under", () => {
        const tags = {type: "TFrontDoorId", typeCategory: "TCDoorId"};
        expect(categoriesOfUse(data, entryOf("WDS"), tags, "de")).toEqual(["Türen & Fenster", "Sicherheit"]);
        expect(labelOf(data, entryOf("WDS"), "TFrontDoorId", "de")).not.toBe("TFrontDoorId");
    });

    it("no animation frame, picture or script of the plugins is kept", () => {
        expect(JSON.stringify(data)).not.toMatch(/<iframe|<script|<img/i);
    });
});
