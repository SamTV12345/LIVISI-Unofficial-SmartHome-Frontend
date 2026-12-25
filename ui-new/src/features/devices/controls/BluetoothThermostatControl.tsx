import {useTranslation} from "react-i18next";
import {Stepper} from "@/features/devices/controls/Stepper";
import {useCapabilitySetting} from "@/features/devices/controls/useCapabilitySetting";
import {CORE_NAMESPACE, numberState, THERMOSTAT_FULL, THERMOSTAT_OFF} from "@/features/devices/deviceModel";
import {formatDegrees} from "@/lib/format";
import type {Device} from "@/models/Device";

/** One step below the coldest temperature is off, one above the warmest is on. */
const RANGE = {min: 7.5, max: 28.5, step: 0.5};

const toStep = (reported: number) => reported === THERMOSTAT_OFF ? RANGE.min : reported === THERMOSTAT_FULL ? RANGE.max : reported;
const fromStep = (step: number) => step <= RANGE.min ? THERMOSTAT_OFF : step >= RANGE.max ? THERMOSTAT_FULL : step;

/** A Bluetooth thermostat has no room climate over it, so it is set by itself. */
export const BluetoothThermostatControl = ({device}: {device: Device}) => {
    const {t, i18n} = useTranslation();
    const wished = numberState(device, "pointTemperature");
    const {value, setValue} = useCapabilitySetting({
        failedText: t("ui_new.climate.save_failed"),
        capabilityId: wished?.capabilityId,
        namespace: CORE_NAMESPACE,
        property: "pointTemperature",
        serverValue: wished && toStep(wished.value),
        transform: fromStep
    });
    if (!wished) return null;
    const room = device.locationData?.config.name ?? device.config.name;
    const shown = value <= RANGE.min ? t("ui_new.common.off") : value >= RANGE.max ? t("ui_new.common.on") : formatDegrees(value, i18n.language);
    return <Stepper {...RANGE} value={value} onChange={setValue} labels={{less: t("ui_new.climate.colder", {room}), more: t("ui_new.climate.warmer", {room})}}>
        {t("ui_new.climate.target", {value: shown})}
    </Stepper>;
};
