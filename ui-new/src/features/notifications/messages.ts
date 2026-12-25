import type {components} from "@/lib/api/schema";
import {newActionId} from "@/lib/api/controllerAction";
import {defaultTest, stateInfoOf, testProblem, type StateInfo, type StateTest} from "@/features/automation/ruleStates";
import type {CapabilityOption} from "@/features/automation/ruleDraftTypes";

export type Message = components["schemas"]["MessageDoc"];
type Trigger = Message["trigger"];

const DEFAULT_PAUSE = 300;

/** Which event of the controller and which of its values the test is about. */
export const triggerFor = (capability: string, info: StateInfo, test: StateTest): Trigger => info.kind === "event"
    ? {capability, event: info.eventType, property: info.limit.property, ...test}
    : {capability, property: info.property, ...test};

export const testOf = ({operator, value, min, max}: Trigger): StateTest => {
    if (operator === "Between") return {operator, min: Number(min), max: Number(max)};
    if (operator === "Equal") return {operator, value: value as boolean | number};
    if (operator === "Greater" || operator === "Less") return {operator, value: Number(value)};
    return {operator: "Changed"};
};

/** The states of the user's own come first: a scenario sets them, and so a scenario can send a message.
 *  What is left of a deleted device has no name and never reports anything. */
export const messageSources = (options: CapabilityOption[]): CapabilityOption[] => {
    const isOwn = (option: CapabilityOption) => option.type === "BooleanStateActuator";
    const alive = options.filter((option) => option.deviceName);
    return [...alive.filter(isOwn), ...alive.filter((option) => !isOwn(option))];
};

export const newMessage = (source: CapabilityOption, channels: Pick<Message, "push" | "sms">): Message | undefined => {
    const info = stateInfoOf(source);
    return info && {
        id: newActionId(), name: "", text: "", enabled: true, pause_seconds: DEFAULT_PAUSE, ...channels,
        trigger: triggerFor(source.id, info, defaultTest(info))
    };
};

export type MessageProblem = "no_name" | "no_text" | "no_channel" | "test";

export const messageProblem = (message: Message): MessageProblem | undefined => {
    if (!message.name.trim()) return "no_name";
    if (!message.text.trim()) return "no_text";
    if (!message.push && !message.sms) return "no_channel";
    return testProblem(testOf(message.trigger)) && "test";
};

/** Takes numbers as people write them. The country is not guessed: it could be a stranger's number there. */
export const phoneNumbers = (text: string): string[] =>
    text.split(/[,;\n]/).map((part) => part.replace(/[\s()/-]/g, "").replace(/^00/, "+")).filter(Boolean);
