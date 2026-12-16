import {describe, expect, it} from "vitest";
import type {AllThingsResponse} from "@/models/AllThings";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {buildNewInteraction} from "@/features/automation/newScenario";
import {buildTemplateDrafts, isTemplateAvailable} from "@/features/automation/scenarioTemplates";
import {createRuleDraftsFromInteraction} from "@/features/automation/ruleDraftParsing";

const thingsWith = (capabilities: object[]) => ({
    devices: {
        plug: {id: "plug", config: {name: "Steckdose"}, product: "core.RWE", capabilities: ["/capability/sw"],
            capabilityData: [{id: "sw", type: "SwitchActuator", device: "plug", config: {name: "Schalter"}}]}
    },
    locations: [], messages: [], interactions: [], capabilities
}) as unknown as AllThingsResponse;

const clock = {id: "clock", type: "Calendar", config: {name: "Uhr"}};
const sun = {id: "sun-1", type: "SunriseSunsetSensor", config: {name: "Sonne"}};

describe("scenario templates", () => {
    it("offers a template only when its building blocks exist", () => {
        const none = buildCapabilityCatalog(thingsWith([]));
        const clockOnly = buildCapabilityCatalog(thingsWith([clock]));
        const both = buildCapabilityCatalog(thingsWith([clock, sun]));
        expect(isTemplateAvailable("blank", none)).toBe(true);
        expect(isTemplateAvailable("timedLight", clockOnly)).toBe(true);
        expect(isTemplateAvailable("sunsetLight", clockOnly)).toBe(false);
        expect(isTemplateAvailable("sunsetLight", both)).toBe(true);
    });

    it("builds a timed light as two weekly rules that switch the same lamp on and off", () => {
        const drafts = buildTemplateDrafts("timedLight", buildCapabilityCatalog(thingsWith([clock])));
        expect(drafts.map((d) => d.trigger)).toMatchObject([{kind: "weekly", startTime: "07:00", source: "clock"}, {kind: "weekly", startTime: "22:00"}]);
        expect(drafts.map((d) => d.action)).toMatchObject([{kind: "onState", target: "sw", value: true}, {kind: "onState", target: "sw", value: false}]);
    });

    it("builds a sunset light from a sun trigger and a weekly switch-off", () => {
        const drafts = buildTemplateDrafts("sunsetLight", buildCapabilityCatalog(thingsWith([clock, sun])));
        expect(drafts[0].trigger).toMatchObject({kind: "sun", event: "Sunset", offsetMinutes: 30, source: "sun-1"});
        expect(drafts[1].trigger).toMatchObject({kind: "weekly", startTime: "23:00"});
        expect(drafts.map((d) => d.action)).toMatchObject([{value: true}, {value: false}]);
    });

    it("falls back to the blank rule when the blocks are missing", () => {
        const drafts = buildTemplateDrafts("sunsetLight", buildCapabilityCatalog(thingsWith([clock])));
        expect(drafts).toHaveLength(1);
        expect(drafts[0].trigger.kind).toBe("button");
    });

    it("writes a new scenario that is switched off and reads back as the same drafts", () => {
        const catalog = buildCapabilityCatalog(thingsWith([clock, sun]));
        const interaction = buildNewInteraction("Abend", catalog, new Date("2026-12-16T20:00:00Z"), "sunsetLight");
        expect(interaction.validFrom?.startsWith("2000-")).toBe(true);
        expect(interaction.rules).toHaveLength(2);
        const read = createRuleDraftsFromInteraction(interaction as never);
        expect(read.map((d) => d.trigger.kind)).toEqual(["sun", "weekly"]);
        expect(read.every((d) => d.editable)).toBe(true);
    });

    describe("save energy", () => {
        const withHeating = (capabilities: object[], devices: object = {}) => ({
            devices: {
                wall: {id: "wall", config: {name: "Wandsender"}, product: "core.RWE", capabilities: ["/capability/btn"],
                    capabilityData: [{id: "btn", type: "PushButtonSensor", device: "wall", config: {name: "Taste"}}]},
                plug: {id: "plug", config: {name: "Steckdose"}, product: "core.RWE", capabilities: ["/capability/sw"],
                    capabilityData: [{id: "sw", type: "SwitchActuator", device: "plug", config: {name: "Schalter"}}]},
                ...devices
            },
            locations: [], messages: [], interactions: [], capabilities
        }) as unknown as AllThingsResponse;
        const room = {id: "therm", type: "RoomSetpoint", config: {name: "Soll"}};

        it("needs a button and a heating setpoint, not just any capability", () => {
            expect(isTemplateAvailable("saveEnergy", buildCapabilityCatalog(withHeating([])))).toBe(false);
            expect(isTemplateAvailable("saveEnergy", buildCapabilityCatalog(withHeating([room])))).toBe(true);
            expect(isTemplateAvailable("saveEnergy", buildCapabilityCatalog(thingsWith([clock])))).toBe(false);
        });

        it("lowers the setpoint to 16 degrees and switches the light off on one button", () => {
            const drafts = buildTemplateDrafts("saveEnergy", buildCapabilityCatalog(withHeating([room])));
            expect(drafts).toHaveLength(2);
            expect(drafts[0].trigger).toEqual(drafts[1].trigger);
            expect(drafts[0].trigger).toMatchObject({kind: "button", source: "btn", buttonIndex: 1});
            expect(drafts[0].action).toMatchObject({kind: "setpoint", target: "therm", temperature: 16});
            expect(drafts[1].action).toMatchObject({kind: "onState", value: false});
        });
    });
});
