import {beforeAll, describe, expect, it} from "vitest";
import {movesOf} from "@/features/devices/controls/MowerControl";
import {climateOf, isShown, kindOf, problemOf, sirenCommand, switchCommand} from "@/features/devices/deviceModel";
import {factsOf, statusText} from "@/features/devices/deviceTexts";
import {fits, measurementsOf} from "@/features/devices/measurements";
import {energyQuery, isAddedUp, isRecorded, rangesOf} from "@/features/devices/historyQuery";
import {areaOf} from "@/features/home/homeModel";
import {i18next} from "@/language/i18n";
import {FURTHER_COSIP_TYPES, PARTNER_TYPES} from "@/lib/FieldConstants";
import {aDevice, type States} from "@/test/devices";

const status = (type: string, states: States) => statusText(aDevice("d", type, {states}), i18next.t, "de");

beforeAll(async () => {
    await i18next.changeLanguage("de");
});

describe("devices of other manufacturers", () => {
    it("shows all of them, none by mistake as a plug", () => {
        for (const type of [...FURTHER_COSIP_TYPES, ...PARTNER_TYPES]) {
            const device = aDevice("d", type);
            expect(isShown(device), type).toBe(true);
            if (type !== "BT-PSS") expect(kindOf(device), type).not.toBe("plug");
            expect(i18next.exists(`ui_new.device_kind.${kindOf(device)}`), type).toBe(true);
        }
    });

    it.each([
        ["SIR", {activeChannel: "None", isOn: false}, "Stumm"],
        ["SIR", {activeChannel: "Alarm", isOn: false}, "Alarm"],
        ["SIR", {activeChannel: "None", isOn: true}, "Sabotage erkannt"],
        ["ENTR", {lockState: true}, "Abgeschlossen"],
        ["ENTR", {lockState: false}, "Aufgeschlossen"],
        ["GarageDoor", {doorState: "partiallyOpen"}, "Teilöffnung"],
        ["GarageDoor", {doorState: "neu"}, "neu"],
        ["MowerDevice", {mowerStatus: "IDLE_BASE_STATION"}, "In der Station"],
        ["iMOW", {mowerStatus: "IdleBaseStation"}, "In der Station"],
        ["Dishwasher", {state: "Active", remaining: 42}, "Läuft, noch 42 min"],
        ["Dishwasher", {state: "Done", remaining: 0}, "Fertig"],
        ["BaseModule", {temperature: 21.4, humidity: 48, carbonDioxideLevel: 900}, "21,4°, 48 %"],
        ["WindModule", {windStrength: 3, windDirection: 1}, "Schwache Brise (3), Nordost"],
        ["RainModule", {rainfall: 1.25}, "1,3 mm"],
        ["SmartMeter", {powerConsumptionWatt: 1234}, "1.234 W"],
        ["StorageBasic", {SOCperc: 80, charge: 900}, "80 %, Lädt"],
        ["StorageBasic", {SOCperc: 80, charge: -900}, "80 %, Entlädt"],
        ["Storage", {stateOfChargePercent: 80, charge: 20}, "80 %, Standby"],
        ["BT-WDSS", {shockDetected: true}, "Erschütterung erkannt"],
        ["BT-RST", {pointTemperature: -100}, "Aus"],
        ["BT-RST", {pointTemperature: 21}, "Soll 21,0°"],
        ["HTTPRequest", {HTTPResponseStatus: "Error"}, "Zuletzt fehlgeschlagen"],
        ["WakeOnLan", {}, "Bereit"]
    ])("%s with %o is told as %s", (type, states, text) => {
        expect(status(type, states)).toBe(text);
    });

    it("tells purchased energy from the one fed in and leaves out costs nobody set a tariff for", () => {
        const meter = aDevice("m", "TwoWayMeter", {
            states: {powerInWatt: -300, energyPerDayInKWh: 4.2, energyPerMonthInKWh: 60, energyPerDayInEuro: 0, energyPerMonthInEuro: 18.5},
            types: {energyPerDayInKWh: "TwoWayMeterEnergyConsumptionSensor", energyPerMonthInKWh: "TwoWayMeterEnergyFeedSensor", energyPerMonthInEuro: "TwoWayMeterEnergyFeedSensor"}
        });
        expect(factsOf(meter, i18next.t, "de").map(({label, value}) => `${label}: ${value}`)).toEqual([
            "Zweiwegeleistung: -300 W", "Bezogene Energie heute: 4,2 kWh", "Eingespeiste Energie im Monat: 60,0 kWh", "Eingespeiste Energie im Monat in Euro: 18,50 €"
        ]);
    });

    it("sees the alarm of a Bluetooth smoke detector, which has no siren to test", () => {
        const detector = aDevice("s", "BT-WSD", {states: {onState: true}});
        expect(problemOf(detector)).toBe("smoke");
        expect(sirenCommand(detector)).toBeUndefined();
        expect(problemOf(aDevice("s", "WSD2", {states: {onState: true, isSmokeAlarm: false}}))).toBeUndefined();
    });

    it("sends commands to Bluetooth devices in the namespace of the controller", () => {
        const plug = aDevice("p", "BT-PSS", {product: "BLEDevices.Medion", states: {onState: true}});
        expect(switchCommand(plug)?.namespace).toBe("core.RWE");
        expect(climateOf(aDevice("t", "BT-RST", {states: {pointTemperature: 100}})).setpoint).toBeUndefined();
    });

    it("sorts them into the parts of the home", () => {
        const area = (type: string) => areaOf(aDevice("d", type));
        expect(["SIR", "ENTR", "GarageDoor", "iMOW", "BaseModule", "RainModule", "SmartMeter"].map(area))
            .toEqual(["security", "doors", "doors", "outside", "climate", "outside", "energy"]);
    });
});

describe("mower", () => {
    const moves = (type: string, states: States) => movesOf(aDevice("m", type, {states}));

    it("offers what the make can do in its state", () => {
        expect(moves("MowerDevice", {mowerStatus: "WORKING", subStatus: "ready"})).toEqual(["Stop", "StartHoming"]);
        expect(moves("MowerDevice", {mowerStatus: "IDLE", subStatus: "PIN_LOCKED"})).toEqual([]);
        expect(moves("MowerDevice", {mowerStatus: "ERROR"})).toEqual([]);
        expect(moves("iMOW", {mowerStatus: "Charging", batteryLevel: 60})).toEqual(["StartMowing", "StartBorderMowing"]);
        expect(moves("iMOW", {mowerStatus: "Standby", batteryLevel: 10})).toEqual(["StartHoming"]);
        expect(moves("iMOW", {mowerStatus: "Manual"})).toEqual([]);
    });
});

describe("measurements", () => {
    const station = aDevice("w", "BaseModule", {
        states: {temperature: 21, humidity: 50, carbonDioxideLevel: 900, isOk: true},
        types: {temperature: "TemperatureSensor", humidity: "HumiditySensor", carbonDioxideLevel: "CarbonDioxideSensor", isOk: "Check"}
    });

    it("are what is a number, with its unit", () => {
        expect(measurementsOf(station, i18next.t).map(({key, unit}) => [key, unit]))
            .toEqual([["TemperatureSensor", "°C"], ["HumiditySensor", "%"], ["CarbonDioxideSensor", "ppm"]]);
    });

    it("are told apart when one capability has several", () => {
        const meter = {...aDevice("m", "PSS"), capabilityState: [{id: "e", state: {energyConsumptionDayKWh: {value: 1}, energyConsumptionMonthKWh: {value: 2}}}],
            capabilityData: [{id: "e", type: "EnergyConsumptionSensor", device: "m", config: {activityLogActive: false, name: "Energie"}}]};
        expect(measurementsOf(meter, i18next.t).map(({key, name}) => [key, name])).toEqual([
            ["EnergyConsumptionSensor.energyConsumptionDayKWh", "Bezogene Energie heute"], ["EnergyConsumptionSensor.energyConsumptionMonthKWh", "Bezogene Energie im Monat"]
        ]);
    });

    it("fit into one chart as long as it needs no third axis and no line twice", () => {
        const [temperature, humidity, co2] = measurementsOf(station, i18next.t);
        expect(fits([temperature], humidity)).toBe(true);
        expect(fits([temperature, humidity], co2)).toBe(false);
        expect(fits([temperature], temperature)).toBe(false);
    });
});

describe("energy history", () => {
    const meter = aDevice("m", "SmartMeter", {
        states: {powerConsumptionWatt: 200, energyConsumptionDayKWh: 3}, types: {powerConsumptionWatt: "PowerConsumptionSensor", energyConsumptionDayKWh: "EnergyConsumptionSensor"}
    });
    const [power, energy] = measurementsOf(meter, i18next.t);
    const plug = aDevice("p", "BaseModule", {states: {temperature: 20}, types: {temperature: "TemperatureSensor"}});
    const [temperature] = measurementsOf(plug, i18next.t);
    const now = new Date(2026, 11, 25, 21, 23);

    it("replaces the bare values of the sensors", () => {
        expect(measurementsOf(meter, i18next.t).map(({name, unit}) => [name, unit])).toEqual([["Bezogene Leistung", "W"], ["Bezogene Energie", "kWh"]]);
    });

    it("offers a sensor only where the device has it", () => {
        expect(measurementsOf(aDevice("m", "SmartMeter"), i18next.t)).toEqual([]);
    });

    it("offers the periods that the controller or the gateway keeps", () => {
        expect(rangesOf([energy])).toEqual(["24h", "7d", "30d", "1y", "10y"]);
        expect(rangesOf([power])).toEqual(["1h", "4h", "24h", "7d", "30d", "1y", "10y"]);
        expect(rangesOf([{...power, capabilityId: undefined}])).toEqual(["1h", "4h"]);
        expect(rangesOf([temperature])).toEqual(["24h", "7d", "30d", "1y", "10y"]);
        expect(rangesOf([temperature, power])).toEqual(["1h", "4h", "24h", "7d", "30d", "1y", "10y"]);
        expect(fits([power], energy)).toBe(true);
        expect(fits([{...power, capabilityId: undefined}], energy)).toBe(false);
        expect(fits([temperature], energy)).toBe(true);
    });

    it("asks the controller for the last hours of power and the gateway for longer", () => {
        expect(power).toMatchObject({capabilityId: "m-powerConsumptionWatt", property: "powerConsumptionWatt"});
        expect([isRecorded(power, "4h"), isRecorded(power, "7d"), isRecorded(energy, "7d"), isRecorded(temperature, "1h")]).toEqual([false, true, false, true]);
    });

    it("asks for whole days, months and years", () => {
        const asked = (range: Parameters<typeof energyQuery>[1]) => energyQuery(energy, range, now).params.query;
        expect(asked("7d")).toEqual({kind: "energy", flow: "supply", step: "day", meter: "sn-m", start: new Date(2026, 11, 19).toISOString(), end: new Date(2026, 11, 26).toISOString()});
        expect(asked("1y")).toMatchObject({step: "month", start: new Date(2026, 0, 1).toISOString(), end: new Date(2027, 0, 1).toISOString()});
        expect(asked("10y")).toMatchObject({step: "year", start: new Date(2017, 0, 1).toISOString()});
        expect(asked("24h").step).toBe("fifteenminutes");
        expect(isAddedUp(energy, "24h")).toBe(false);
        expect(isAddedUp(energy, "7d")).toBe(true);
    });

    it("asks for power without a step and by the id of the meter, if it has one", () => {
        const {query} = energyQuery({...power, device: {...meter, config: {...meter.config, meterId: "42"}} as typeof meter}, "1h", now).params;
        expect(query).toMatchObject({kind: "power", flow: "supply", meter: "42"});
        expect(query).not.toHaveProperty("step");
    });
});
