import {actionText, type RuleState, stateOf, triggerText} from "../gatewayRules";
import type {AxiosDeviceResponse} from "@/store/store";

const home = {devices: {d: {config: {name: "Markise"}}}, interactions: [{id: "s", name: "Abend"}]} as unknown as AxiosDeviceResponse;

describe("a rule of the gateway", () => {
    it("is told in words", () => {
        expect(triggerText({kind: "weather", value: "wind", above: true, limit: 40.5})).toBe("Windböen über 40,5 km/h");
        expect(triggerText({kind: "cheapest_hours", hours: 1})).toBe("Günstigste Stunde des Tages");
        expect(actionText({kind: "switch", device: "d", on: false}, home)).toBe("Markise ausschalten");
        expect(actionText({kind: "switch", device: "gone", on: true}, home)).toBe("Gelöschtes Gerät einschalten");
        expect(actionText({kind: "scenario", id: "s"}, home)).toBe("Szenario „Abend“ starten");
    });

    it("says whether it holds, if that means anything", () => {
        const state = (changes: object, holds: boolean | null) =>
            stateOf({holds, rule: {id: "r", name: "R", enabled: true, trigger: {kind: "price_below", cents: 5}, actions: [], afterwards: [], ...changes}} as RuleState)?.label;
        expect(state({}, true)).toBe("Trifft gerade zu");
        expect(state({}, null)).toBe("Noch nicht bekannt");
        expect(state({enabled: false}, true)).toBeUndefined();
        expect(state({trigger: {kind: "webhook", secret: ""}}, null)).toBeUndefined();
    });
});
