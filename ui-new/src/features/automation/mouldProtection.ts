import type {AllThingsResponse} from "@/models/AllThings";
import type {Device} from "@/models/Device";
import type {Interaction, InteractionRule} from "@/models/Interaction";
import {newActionId} from "@/lib/api/controllerAction";
import {compare, constant, fn, stateValue} from "@/features/automation/ruleFunctions";
import {withCapabilityPrefix} from "@/features/automation/ruleDraftSupport";

/** Ids of devices: the climate of the room, the sensor outside and what is switched on when airing helps. */
export type MouldProtection = {inside: string, outside: string, target: string};
type Devices = Pick<AllThingsResponse, "devices"> | undefined;

const TEMPLATE = "MouldProtection";
const TAGS = {inside: "vrccInDoorId", outside: "vrccOutDoorId", fan: "switchActuatorId", state: "variableActuatorId"};
/** Grams of water per kilogram of air that the room has to have more than the air outside. */
const DIFFERENCE = 0.3;

const all = (things: Devices): Device[] => Object.values(things?.devices ?? {});
const capabilityOf = (device: Device | undefined, type: string): string | undefined => device?.capabilityData?.find((capability) => capability.type === type)?.id;

export const insideClimates = (things: Devices): Device[] =>
    all(things).filter((device) => capabilityOf(device, "RoomTemperature") && capabilityOf(device, "RoomHumidity") && device.config.underlyingDeviceIds?.length !== 0);
/** A thermostat measures the same, but not the air outside. */
export const outsideSensors = (things: Devices): Device[] =>
    all(things).filter((device) => capabilityOf(device, "TemperatureSensor") && capabilityOf(device, "HumiditySensor") && !capabilityOf(device, "ThermostatActuator"));
const targetOf = (device: Device | undefined): {id: string, property: string} | undefined => {
    const fan = capabilityOf(device, "SwitchActuator");
    if (fan) return {id: fan, property: "onState"};
    const state = capabilityOf(device, "BooleanStateActuator");
    return state ? {id: state, property: "value"} : undefined;
};
/** A fan that is switched, or a state of the user's own that other scenarios react to. The two of the controller mean something else. */
export const mouldTargets = (things: Devices): Device[] =>
    all(things).filter((device) => targetOf(device) !== undefined && !(device.tags as {internalStateId?: string} | undefined)?.internalStateId);

type Coefficients = [number, number, number, number];
const ABOVE_ZERO: Coefficients = [-0.000191275, 0.07258, -0.0002939, 0.000001];
const BELOW_ZERO: Coefficients = [-0.000490997, 0.08183, -0.0005553, -0.00002228];

const multiply = (...factors: unknown[]) => fn("Multiply", Object.fromEntries(factors.map((factor, index) => [`factor_${index + 1}`, factor])));
const divide = (dividend: unknown, divisor: unknown) => fn("Divide", {dividend, divisor});
const subtract = (minuend: unknown, subtrahend: unknown) => fn("Subtract", {minuend, subtrahend});
const power = (base: unknown, exponent: number) => fn("Pow", {base, exponent: constant(exponent)});
const sum = (...terms: unknown[]) => fn("Add", Object.fromEntries(terms.map((term, index) => [`term_${index + 1}`, term])));

/** Water in the air in g/kg, from the relative humidity and the pressure at which the air would be saturated. */
const waterInAir = (humidityId: string, exponent: unknown) => {
    const share = () => divide(stateValue(humidityId, "humidity"), constant(100));
    return multiply(constant(1000), divide(
        multiply(constant(0.6222), share()),
        subtract(divide(constant(100000), multiply(constant(611), fn("Exp", {exponent}))), share())
    ));
};

const water = (humidityId: string, temperatureId: string, [a, b, c, d]: Coefficients) => {
    const temperature = () => stateValue(temperatureId, "temperature");
    return waterInAir(humidityId, sum(
        constant(a),
        multiply(temperature(), constant(b)),
        multiply(constant(c), power(temperature(), 2)),
        multiply(constant(d), power(temperature(), 3)),
        multiply(constant(0), power(temperature(), 4))
    ));
};

/** The original app writes the case "cold inside, warm outside" with powers of ten; it is kept that way. */
const waterWithPowers = (humidityId: string, temperatureId: string) => {
    const temperature = () => stateValue(temperatureId, "temperature");
    const ten = (exponent: number) => power(constant(10), exponent);
    return waterInAir(humidityId, sum(
        multiply(constant(-1.91275), ten(-4)),
        multiply(constant(7.258), ten(-2), temperature()),
        multiply(constant(-2.939), ten(-4), power(temperature(), 2)),
        multiply(constant(9.841), ten(-7), power(temperature(), 3)),
        multiply(constant(-1.92), ten(-9), power(temperature(), 4))
    ));
};

type Sensors = {temperature: string, humidity: string};

/** On as long as the air inside holds noticeably more water than the air outside, so that airing dries the room. */
export const mouldRule = (inside: Sensors, outside: Sensors, target: {id: string, property: string}, ids: {rule: string, action: string}): InteractionRule => {
    const both = (operand_1: unknown, operand_2: unknown, operand_3: unknown) => fn("And", {operand_1, operand_2, operand_3});
    const warm = (id: string) => compare("Greater", stateValue(id, "temperature"), constant(0));
    const cold = (id: string) => compare("SmallerOrEqual", stateValue(id, "temperature"), constant(0));
    const wetter = (within: unknown, without: unknown) => compare("GreaterOrEqual", subtract(within, without), constant(DIFFERENCE));
    const [t, h, to, ho] = [inside.temperature, inside.humidity, outside.temperature, outside.humidity];
    return {
        id: ids.rule,
        triggers: [t, h, to, ho].map((id) => ({type: "Event", eventType: "StateChanged", source: withCapabilityPrefix(id), conditions: []})),
        constraints: [],
        conditionsEvaluationDelay: 0,
        actions: [{
            id: ids.action, type: "SetState", target: withCapabilityPrefix(target.id), namespace: "core.RWE",
            params: {[target.property]: fn("Or", {
                operand_1: both(warm(t), warm(to), wetter(water(h, t, ABOVE_ZERO), water(ho, to, ABOVE_ZERO))),
                operand_2: both(cold(t), cold(to), wetter(water(h, t, BELOW_ZERO), water(ho, to, BELOW_ZERO))),
                operand_3: both(cold(t), warm(to), wetter(water(h, t, BELOW_ZERO), waterWithPowers(ho, to))),
                operand_4: both(warm(t), cold(to), wetter(water(h, t, ABOVE_ZERO), water(ho, to, BELOW_ZERO)))
            })}
        }]
    };
};

export const newMouldProtection = (things: Devices): MouldProtection | undefined => {
    const [inside, outside, target] = [insideClimates(things)[0], outsideSensors(things)[0], mouldTargets(things)[0]];
    return inside && outside && target ? {inside: inside.id, outside: outside.id, target: target.id} : undefined;
};

/** `undefined` when a device is gone. */
export const mouldProtectionFor = (choice: MouldProtection, things: Devices, stored?: Interaction): Pick<Interaction, "rules" | "tags"> | undefined => {
    const find = (id: string) => all(things).find((device) => device.id === id);
    const [inside, outside, targetDevice] = [find(choice.inside), find(choice.outside), find(choice.target)];
    const sensors = (temperature?: string, humidity?: string): Sensors | undefined => temperature && humidity ? {temperature, humidity} : undefined;
    const within = sensors(capabilityOf(inside, "RoomTemperature"), capabilityOf(inside, "RoomHumidity"));
    const without = sensors(capabilityOf(outside, "TemperatureSensor"), capabilityOf(outside, "HumiditySensor"));
    const target = targetOf(targetDevice);
    if (!within || !without || !target) return undefined;

    const sameTarget = stored !== undefined && readMouldProtection(stored)?.target === choice.target;
    const {[TAGS.fan]: _fan, [TAGS.state]: _state, notificationId, ...tags} = stored?.tags ?? {};
    return {
        // The original app adds a rule that sends a message when its state is set; it belongs to that state.
        rules: [mouldRule(within, without, target, {rule: stored?.rules[0]?.id ?? newActionId(), action: newActionId()}), ...(sameTarget ? stored.rules.slice(1) : [])],
        tags: {
            category: "ClimateId", ...tags, scenarioTemplateId: TEMPLATE,
            [TAGS.inside]: choice.inside, [TAGS.outside]: choice.outside,
            [target.property === "onState" ? TAGS.fan : TAGS.state]: choice.target,
            ...(sameTarget && notificationId ? {notificationId} : {})
        }
    };
};

export const readMouldProtection = ({tags}: Interaction): MouldProtection | undefined => {
    if (tags?.scenarioTemplateId !== TEMPLATE) return undefined;
    const {[TAGS.inside]: inside, [TAGS.outside]: outside} = tags;
    const target = tags[TAGS.fan] ?? tags[TAGS.state];
    return inside && outside && target ? {inside, outside, target} : undefined;
};
