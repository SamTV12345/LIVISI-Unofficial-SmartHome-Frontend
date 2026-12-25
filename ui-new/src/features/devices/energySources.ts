import type {operations} from "@/lib/api/schema";
import type {Device} from "@/models/Device";

type EnergyKind = "energy" | "power" | "storage";
type Flow = "supply" | "feedin" | "generation" | "selfconsumption" | "twoway" | "chargedischarge";

/** The controller keeps what meters and batteries record apart from the values of the other devices. */
export type EnergySource = {kind: EnergyKind, flow?: Flow};

export type EnergyHistoryQuery = operations["get_energy_history_doc"]["parameters"]["query"];

type Entry = EnergySource & {capability: string, label: string, unit: string};

const energy = (capability: string, flow: Flow, label: string): Entry => ({capability, kind: "energy", flow, label, unit: "kWh"});
const power = (capability: string, flow: Flow, label: string): Entry => ({capability, kind: "power", flow, label, unit: "W"});
const generated = (capability: string): Entry[] => [energy(capability, "generation", "generated_energy"), energy(capability, "selfconsumption", "self_consumption")];

const CHARGE = power("ChargeSensor", "chargedischarge", "battery_power");
const CAPACITY: Entry = {capability: "CapacitySensor", kind: "storage", label: "charged_energy", unit: "Wh"};

/** What the original app draws for each device, and where it asks for it. */
const SOURCES: Record<string, Entry[]> = {
    AnalogMeter: [energy("EnergyConsumptionSensor", "supply", "purchased_energy")],
    SmartMeter: [power("PowerConsumptionSensor", "supply", "purchased_power"), energy("EnergyConsumptionSensor", "supply", "purchased_energy")],
    GenerationMeter: [power("GenerationMeterPowerConsumptionSensor", "generation", "generated_power"), ...generated("GenerationMeterEnergySensor")],
    TwoWayMeter: [
        power("TwoWayMeterPowerConsumptionSensor", "twoway", "two_way_power"),
        energy("TwoWayMeterEnergyConsumptionSensor", "supply", "purchased_energy"), energy("TwoWayMeterEnergyFeedSensor", "feedin", "fed_in_energy")
    ],
    EnergyMeter: [
        power("PowerSensor", "twoway", "two_way_power"),
        energy("EnergyConsumptionSensor", "supply", "purchased_energy"), energy("EnergyFeedSensor", "feedin", "fed_in_energy")
    ],
    Inverter: [power("PowerGenerationSensor", "generation", "generated_power"), ...generated("EnergySensor")],
    Storage: [{capability: "Capacity", kind: "storage", label: "charge_level", unit: "%"}, power("Charge", "chargedischarge", "battery_power")],
    StorageClassic: [CAPACITY, CHARGE],
    StorageBasic: [CAPACITY, CHARGE],
    StorageExtended: [
        CAPACITY, CHARGE, power("TwoWayPowerSensor", "twoway", "two_way_power"), energy("SupplyEnergySensor", "supply", "purchased_energy"),
        energy("FeedInEnergySensor", "feedin", "fed_in_energy"), power("PowerGenerationSensor", "generation", "generated_power"), ...generated("EnergyGenerationSensor")
    ]
};

/** What this very device has of it: not every home has every sensor. */
export const energySourcesOf = (device: Device): Entry[] =>
    (SOURCES[device.type] ?? []).filter(({capability}) => device.capabilityData?.some(({type}) => type === capability));

/** A meter behind a gateway of its own is asked for by its id there. */
export const meterIdOf = (device: Device): string => (device.config as {meterId?: string}).meterId || device.serialNumber;
