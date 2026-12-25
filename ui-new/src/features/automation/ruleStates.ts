import type {CapabilityOption} from "@/features/automation/ruleDraftTypes";

/** The words for the two values of a state: "is opened" and "is closed", "is switched on" and "is switched off" … */
export type StateWords = "open" | "power" | "smoke" | "tamper" | "motion" | "daylight";

export type BooleanStateInfo = {kind: "boolean", property: string, words: StateWords};
export type NumberStateInfo = {kind: "number", property: string, unit: string, min: number, max: number, step: number, start: number};
/** Something that happens and has no state to ask for, like a movement. */
export type EventStateInfo = {kind: "event", eventType: string, words: StateWords, /** A value that comes along and can be limited. */ limit: {property: string, start: number}};
export type StateInfo = BooleanStateInfo | NumberStateInfo | EventStateInfo;

const yesNo = (property: string, words: StateWords): BooleanStateInfo => ({kind: "boolean", property, words});
const measured = (property: string, unit: string, min: number, max: number, step: number, start: number): NumberStateInfo =>
    ({kind: "number", property, unit, min, max, step, start});

/** What the original app lets a rule react to, by type of capability. */
const STATES: Record<string, StateInfo> = {
    WindowDoorSensor: yesNo("isOpen", "open"),
    SwitchActuator: yesNo("onState", "power"),
    BooleanStateActuator: yesNo("value", "power"),
    AlarmActuator: yesNo("onState", "power"),
    BrightnessOnOff: yesNo("onOff", "power"),
    StateActuator: yesNo("isOn", "power"),
    SmokeDetectorSensor: yesNo("isSmokeAlarm", "smoke"),
    SabotageSensor: yesNo("isOn", "tamper"),
    MotionDetectionSensor: {kind: "event", eventType: "MotionDetected", words: "motion", limit: {property: "luminance", start: 50}},
    RoomTemperature: measured("temperature", "°C", 0, 55, 0.5, 20),
    TemperatureSensor: measured("temperature", "°C", -40, 65, 0.5, 20),
    RoomHumidity: measured("humidity", "%", 0, 100, 1, 60),
    HumiditySensor: measured("humidity", "%", 0, 100, 1, 60),
    RoomSetpoint: measured("setpointTemperature", "°C", 6, 30, 0.5, 20),
    ThermostatActuator: measured("pointTemperature", "°C", 6, 30, 0.5, 20),
    LuminanceSensor: measured("luminance", "%", 0, 100, 1, 20),
    DimmerActuator: measured("dimLevel", "%", 0, 100, 1, 50),
    Brightness: measured("brightness", "%", 0, 100, 1, 50),
    RollerShutterActuator: measured("shutterLevel", "%", 0, 100, 1, 50),
    PowerConsumptionSensor: measured("powerConsumptionWatt", "W", 0, 20000, 1, 100),
    CarbonDioxideSensor: measured("carbonDioxideLevel", "ppm", 0, 5000, 10, 1000),
    NoiseSensor: measured("noiseLevel", "dB", 0, 120, 1, 60),
    RainGauge: measured("rainfall", "mm", 0, 500, 0.1, 1),
    WindStrengthSensor: measured("windStrength", "km/h", 0, 250, 1, 40),
    GustStrengthSensor: measured("gustStrength", "km/h", 0, 250, 1, 50)
};

/** A Bluetooth motion detector reports a state; the others only send an event. */
const MOTION_STATE = yesNo("motionDetected", "motion");
const BLUETOOTH = "BLEDevices.";

export const stateInfoOf = (option: Pick<CapabilityOption, "type" | "namespace"> | undefined): StateInfo | undefined => {
    if (option?.type === "MotionDetectionSensor" && option.namespace?.startsWith(BLUETOOTH)) return MOTION_STATE;
    return option?.type === undefined ? undefined : STATES[option.type];
};

/** What can be asked while a rule runs. An event is over by then, but day and night can be asked for. */
export const askableStateOf = (option: Pick<CapabilityOption, "type" | "namespace"> | undefined): BooleanStateInfo | NumberStateInfo | undefined => {
    if (option?.type === "SunriseSunsetSensor") return yesNo("isDay", "daylight");
    const info = stateInfoOf(option);
    return info?.kind === "event" ? undefined : info;
};

export type StateTest =
    | {operator: "Changed"}
    | {operator: "Equal", value: boolean | number}
    | {operator: "Greater" | "Less", value: number}
    | {operator: "Between", min: number, max: number};

export const defaultTest = (info: StateInfo): StateTest => {
    if (info.kind === "boolean") return {operator: "Equal", value: true};
    if (info.kind === "number") return {operator: "Greater", value: info.start};
    return {operator: "Changed"};
};

/** `undefined` when the test makes sense. */
export const testProblem = (test: StateTest): "number" | "range" | undefined => {
    if (test.operator === "Changed" || typeof (test as {value?: unknown}).value === "boolean") return undefined;
    if (test.operator === "Between") {
        if (!Number.isFinite(test.min) || !Number.isFinite(test.max)) return "number";
        return test.min < test.max ? undefined : "range";
    }
    return Number.isFinite(test.value) ? undefined : "number";
};
