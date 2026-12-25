import {
    AirVent, AppWindow, Archive, Baby, BatteryCharging, Blinds, BoomBox, Bot, Cat, Cctv, CloudRain, CookingPot, DoorClosed, Droplets,
    Fan, Fish, Flame, Gamepad2, Gauge, Heater, House, LampCeiling, LampDesk, LampFloor, LampWallDown, Lamp, Lightbulb, type LucideIcon, Mailbox, Microwave,
    Monitor, MonitorSpeaker, Projector, Radio, Refrigerator, Router, Sandwich, Server, Shirt, Siren, Snowflake, Speaker, Spotlight, Sprout,
    Sun, SunMedium, Thermometer, TreePine, Tv, Utensils, Warehouse, WashingMachine, Wind
} from "lucide-react";

/** What a device is used for, as chosen when it was added (`tags.type`), as a picture. */
const TYPE_ICONS: Record<string, LucideIcon> = {
    TCeilingLightId: LampCeiling, TPendularLightId: LampCeiling, TWallLightId: LampWallDown, TFloorLightId: LampFloor, TTableLightId: LampDesk,
    TSpotLightId: Spotlight, TInwallSpotId: Spotlight, TFloodLightId: Spotlight, TDecorationalLightId: Lamp, TBallLightId: Lightbulb, TLavalampId: Lamp,
    TLedStripesId: Lightbulb, TOutsideLightId: SunMedium, TOutdoorLightId: SunMedium, TFishTankId: Fish, TTerrariumId: Sprout,
    TChristmasTreeId: TreePine, TFairyLightsId: TreePine,
    TInfraredHeatingId: Heater, TFanHeaterId: Heater, TElectricHeatingId: Heater, TAirConditionerId: AirVent, TFanId: Fan,
    TTVId: Tv, THomeEntertainmentSystemId: BoomBox, THifiId: Speaker, TRadioId: Radio, TGameConsoleId: Gamepad2, TPCId: Monitor, TNASId: Server,
    TKitchenDeviceId: CookingPot, TChargerId: BatteryCharging, TFlatironId: Shirt, TFridgeId: Refrigerator, TCompactOvenId: Microwave,
    TToasterId: Sandwich, TDishWasherId: Utensils, TDryerId: WashingMachine, TWashingMachineId: WashingMachine,
    TSirenId: Siren, TSoundEmitterIdTag: Siren, TWaterAlarmId: Droplets,
    TWindowId: AppWindow, "TSafety-CriticalWindowId": AppWindow, TRoofWindowId: AppWindow, TGarageGateId: Warehouse, TGarageIdDoorTag: Warehouse,
    TMailboxId: Mailbox, TKittyDoor: Cat, TBabyGateId: Baby, TDrawerId: Archive, TCabinetId: Archive,
    TOutdoorMarquiseId: Sun, TProjectorCanvasId: Projector,
    TIndoorCameraId: Cctv, TOutdoorCameraId: Cctv, TRouterId: Router, TALKOMowerTag: Bot, TMowerIdTag: Bot,
    TOutdoorRainGaugeId: CloudRain, TOutdoorWindGaugeId: Wind, TElectricitySupplyMeterId: Gauge, TEMeterTag: Gauge
};

const CATEGORY_ICONS: Record<string, LucideIcon> = {
    TCLightId: Lightbulb, TCHeatingId: Flame, TCCoolingId: Snowflake, TCEntertainmentId: MonitorSpeaker, TCHouseholdDeviceId: House,
    TCSecurityId: Siren, TCDoorId: DoorClosed, TCWindowId: AppWindow, TCGateId: Warehouse, TCRollershutterId: Blinds, TCMarquiseId: Sun,
    TCBlindsId: Blinds, TCClimateId: Thermometer
};

type Use = {type?: string, typeCategory?: string};

/** The picture for a use; a use without one of its own, such as "Other", has that of its category. */
export const iconOfUse = ({type = "", typeCategory = ""}: Use): LucideIcon | undefined => TYPE_ICONS[type] ?? CATEGORY_ICONS[typeCategory];
