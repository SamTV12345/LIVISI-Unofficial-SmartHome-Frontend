import {describe, expect, it} from "vitest";
import de from "@/language/json/de.json";
import en from "@/language/json/en.json";
import fr from "@/language/json/fr.json";
import {HEATING, PARTNER_TYPES, TYPES} from "@/lib/FieldConstants";
import {DEVICE_HELP, DEVICE_HELP_SOURCES, filterDeviceHelp, RESET_METHOD_STEPS, ResetMethodId} from "@/features/help/deviceHelp";

const german = (de as unknown as { ui_new: { device_help: Record<string, any> } }).ui_new.device_help;
const nameOf = (entry: { id: string }) => german.devices[entry.id] as string;
const ids = (query: string) => filterDeviceHelp(DEVICE_HELP, query, nameOf).map((entry) => entry.id);

describe("filterDeviceHelp", () => {
    it("returns every entry for an empty query", () => {
        expect(ids("")).toHaveLength(DEVICE_HELP.length);
        expect(ids("   ")).toHaveLength(DEVICE_HELP.length);
    });

    it("finds a device by its German name, ignoring case", () => {
        expect(ids("zwischenstecker")).toEqual(["plug", "plug_outdoor"]);
        expect(ids("RAUCHMELDER")).toEqual(["smoke_detector"]);
    });

    it("finds a device by its type code", () => {
        expect(ids("WDS")).toEqual(["window_contact"]);
        expect(ids("iss2")).toEqual(["light_switch"]);
    });

    it("needs every word of the query, in any order", () => {
        expect(ids("stecker outdoor")).toEqual(["plug_outdoor"]);
        expect(ids("outdoor stecker")).toEqual(["plug_outdoor"]);
        expect(ids("stecker rauchmelder")).toEqual([]);
    });

    it("ignores umlauts and their spelling", () => {
        expect(ids("fussbodenheizung")).toEqual(["floor_heating"]);
        expect(ids("fußbodenheizung")).toEqual(["floor_heating"]);
        expect(ids("heizkorper")).toContain("radiator_thermostat");
    });

    it("finds nothing for an unknown device", () => {
        expect(ids("kaffeemaschine")).toEqual([]);
    });
});

describe("device help data", () => {
    it("has unique ids", () => {
        expect(new Set(DEVICE_HELP.map((entry) => entry.id)).size).toBe(DEVICE_HELP.length);
    });

    it("only claims type codes the app knows", () => {
        const known = new Set<string>(TYPES);
        const unknown = DEVICE_HELP.flatMap((entry) => entry.types).filter((type) => !known.has(type));
        expect(unknown).toEqual([]);
    });

    /** VRCC is only the virtual room controller; for the plugs nobody wrote down how they are reset. */
    const WITHOUT_HELP = [HEATING, "PSD", "PSR", ...PARTNER_TYPES];

    it("covers every type of the controller's own radio", () => {
        const covered = new Set(DEVICE_HELP.flatMap((entry) => entry.types));
        expect(TYPES.filter((type) => !WITHOUT_HELP.includes(type) && !covered.has(type))).toEqual([]);
    });

    it.each([["German", de], ["English", en], ["French", fr]])("%s has a text for every name, note, source and step", (_language, translations) => {
        const texts = (translations as unknown as { ui_new: { device_help: Record<string, any> } }).ui_new.device_help;
        for (const entry of DEVICE_HELP) {
            expect(texts.devices[entry.id], `name of ${entry.id}`).toBeTruthy();
            if (entry.note) expect(texts.notes[entry.note], `note of ${entry.id}`).toBeTruthy();
            for (const method of entry.methods) {
                expect(texts.methods[method].title, `title of ${method}`).toBeTruthy();
                for (let step = 1; step <= RESET_METHOD_STEPS[method]; step++) {
                    expect(texts.methods[method][`step_${step}`], `${method} step ${step}`).toBeTruthy();
                }
            }
        }
        for (const source of DEVICE_HELP_SOURCES) {
            expect(texts.sources[source.id], `source ${source.id}`).toBeTruthy();
            expect(source.url.startsWith("https://")).toBe(true);
        }
    });

    it("has no step text that the data does not use", () => {
        const stepsInTexts = (method: ResetMethodId) => Object.keys(german.methods[method]).filter((key) => key.startsWith("step_")).length;
        for (const method of Object.keys(RESET_METHOD_STEPS) as ResetMethodId[]) {
            expect(stepsInTexts(method), method).toBe(RESET_METHOD_STEPS[method]);
        }
    });

    it("uses every method at least once", () => {
        const used = new Set(DEVICE_HELP.flatMap((entry) => entry.methods));
        expect(Object.keys(RESET_METHOD_STEPS).filter((method) => !used.has(method as ResetMethodId))).toEqual([]);
    });
});
