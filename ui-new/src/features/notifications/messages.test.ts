import {describe, expect, it} from "vitest";
import {stateInfoOf, type StateTest} from "@/features/automation/ruleStates";
import type {CapabilityOption} from "@/features/automation/ruleDraftTypes";
import {messageProblem, messageSources, newMessage, phoneNumbers, testOf, triggerFor} from "@/features/notifications/messages";
import {deviceIdOf, deviceNameOf} from "@/features/notifications/pushSubscription";

const option = (id: string, type: string): CapabilityOption => ({id, type, label: id, deviceName: id, namespace: "CosipDevices.RWE"});
const PUSH = {push: true, sms: false};

describe("messages", () => {
    it("start with what the user most likely waits for", () => {
        expect(newMessage(option("w", "WindowDoorSensor"), PUSH)).toMatchObject({
            enabled: true, push: true, sms: false, pause_seconds: 300,
            trigger: {capability: "w", property: "isOpen", operator: "Equal", value: true}
        });
        expect(newMessage(option("m", "MotionDetectionSensor"), PUSH)?.trigger)
            .toEqual({capability: "m", event: "MotionDetected", property: "luminance", operator: "Changed"});
        expect(newMessage(option("x", "Calendar"), PUSH)).toBeUndefined();
    });

    it.each<StateTest>([{operator: "Changed"}, {operator: "Equal", value: false}, {operator: "Greater", value: 21.5}, {operator: "Between", min: 1, max: 2}])(
        "keep the test %o", (test) => {
            const info = stateInfoOf(option("t", "RoomTemperature"))!;
            expect(testOf(triggerFor("t", info, test))).toEqual(test);
        });

    it("say what is missing", () => {
        const message = {...newMessage(option("t", "RoomTemperature"), PUSH)!, name: "Warm", text: "Zu warm"};
        expect(messageProblem(message)).toBeUndefined();
        expect(messageProblem({...message, name: " "})).toBe("no_name");
        expect(messageProblem({...message, text: ""})).toBe("no_text");
        expect(messageProblem({...message, push: false})).toBe("no_channel");
        expect(messageProblem({...message, trigger: {...message.trigger, value: Number.NaN}})).toBe("test");
    });

    it("offer the states of the user's own first", () => {
        expect(messageSources([option("a", "WindowDoorSensor"), option("b", "BooleanStateActuator"), {...option("gone", "BooleanStateActuator"), deviceName: undefined}]).map(({id}) => id)).toEqual(["b", "a"]);
    });
});

it("takes phone numbers as people write them, but does not guess the country", () => {
    expect(phoneNumbers("+49 151 / 234-567, 0049151234567;\n0151 234567,")).toEqual(["+49151234567", "+49151234567", "0151234567"]);
});

describe("devices", () => {
    it("have the id that the gateway gives them", async () => {
        // The first 16 bytes of the SHA-256 of "abc".
        expect(await deviceIdOf("abc")).toBe("ba7816bf8f01cfea414140de5dae2223");
    });

    it.each([
        ["Mozilla/5.0 (Linux; Android 16) AppleWebKit/537.36 Chrome/143.0 Mobile Safari/537.36", "Chrome · Android"],
        ["Mozilla/5.0 (iPhone; CPU iPhone OS 26_0 like Mac OS X) AppleWebKit/605 Version/26.0 Mobile Safari/604.1", "Safari · iPhone"],
        ["Mozilla/5.0 (Windows NT 10.0; Win64) Chrome/143.0 Safari/537.36 Edg/143.0", "Edge · Windows"],
        ["something", "Browser"]
    ])("are named after browser and system", (agent, name) => expect(deviceNameOf(agent)).toBe(name));
});
