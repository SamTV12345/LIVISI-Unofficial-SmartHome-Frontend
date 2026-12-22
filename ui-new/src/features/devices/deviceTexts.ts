import type {TFunction} from "i18next";
import {booleanState, climateOf, isOn, kindOf, lastChangeOf, numberState, problemOf} from "@/features/devices/deviceModel";
import {formatDecimal, formatDegrees, formatPercent} from "@/lib/format";
import {formatTime} from "@/lib/timeUtils";
import type {Device} from "@/models/Device";

export type Fact = {label: string, value: string};

/** The state of a device in a few words, for its tile. A problem is more important than any value. */
export const statusText = (device: Device, t: TFunction, language: string): string => {
    const problem = problemOf(device);
    if (problem === "smoke" || problem === "unreachable") return t(`ui_new.problem.${problem}`);
    const status = plainStatus(device, t, language);
    return problem === "batteryLow" ? [status, t("ui_new.problem.batteryLow")].filter(Boolean).join(", ") : status;
};

const plainStatus = (device: Device, t: TFunction, language: string): string => {
    const kind = kindOf(device);
    switch (kind) {
        case "climate":
        case "radiator": {
            const {temperature, setpoint} = climateOf(device);
            return [
                temperature !== undefined && formatDegrees(temperature, language),
                setpoint !== undefined && t("ui_new.climate.target", {value: formatDegrees(setpoint, language)})
            ].filter(Boolean).join(", ");
        }
        case "plug":
        case "lightSwitch":
        case "dimmer":
        case "hue":
            return t(isOn(device) ? "ui_new.common.on" : "ui_new.common.off");
        case "shutter": {
            const level = numberState(device, "shutterLevel")?.value;
            return level === undefined ? "" : t("ui_new.shutter.open_to", {value: formatPercent(level)});
        }
        case "contact":
            return t(booleanState(device, "isOpen")?.value ? "ui_new.window_contact.open" : "ui_new.window_contact.closed");
        case "motion": {
            const moved = lastMotionOf(device);
            return moved ? t("ui_new.motion.last_at", {time: moved}) : t("ui_new.motion.none_yet");
        }
        case "smoke":
            return t("ui_new.smoke_detector.no_smoke");
        case "remote":
            return t("ui_new.wand_sender.ready");
    }
};

const lastMotionOf = (device: Device): string | undefined => {
    const changed = numberState(device, "motionDetectedCount")?.lastChanged;
    return changed && Date.parse(changed) > 0 ? formatTime(changed) : undefined;
};

/** What else is worth knowing about a device, for its details. Only what the device reports is in here. */
export const factsOf = (device: Device, t: TFunction, language: string): Fact[] => {
    const kind = kindOf(device);
    const {temperature, setpoint, humidity} = climateOf(device);
    const valve = numberState(device, "valvePosition")?.value;
    const luminance = numberState(device, "luminance")?.value;
    // ponytail: exact LIVISI state key names unverified on real PSS/PSSO hardware — trying known variants, prune once confirmed
    const power = (numberState(device, "powerInWatt") ?? numberState(device, "powerConsumptionWatt"))?.value;
    const energy = (numberState(device, "energyConsumptionMonthKwh") ?? numberState(device, "energyPerMonthInKWh"))?.value;
    const batteryLow = device.state?.isBatteryLow?.value;
    const lastChange = lastChangeOf(device);

    const facts: Array<Fact | false> = [
        kind === "radiator" && temperature !== undefined && {label: t("ui_new.radiator.temperature"), value: formatDegrees(temperature, language)},
        kind === "radiator" && setpoint !== undefined && {label: t("ui_new.radiator.setpoint"), value: formatDegrees(setpoint, language)},
        valve !== undefined && {label: t("ui_new.radiator.valve_position"), value: formatPercent(valve)},
        humidity !== undefined && {label: t("ui_new.climate.humidity"), value: formatPercent(humidity)},
        kind === "contact" && {label: t("ui_new.common.status"), value: plainStatus(device, t, language)},
        luminance !== undefined && {label: t("ui_new.motion.brightness"), value: formatPercent(luminance)},
        kind === "motion" && {label: t("ui_new.motion.last_motion"), value: lastMotionOf(device) ?? "–"},
        power !== undefined && {label: t("ui_new.on_off.power"), value: `${formatDecimal(power, language)} W`},
        energy !== undefined && {label: t("ui_new.on_off.energy_month"), value: `${formatDecimal(energy, language)} kWh`},
        typeof batteryLow === "boolean" && {label: t("ui_new.device_panel.battery"), value: t(batteryLow ? "ui_new.device_panel.battery_low" : "ui_new.device_panel.battery_good")},
        lastChange !== undefined && {label: t("ui_new.device_panel.last_change"), value: formatTime(lastChange)}
    ];
    return facts.filter((fact): fact is Fact => fact !== false);
};
