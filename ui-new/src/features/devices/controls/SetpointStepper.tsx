import {useTranslation} from "react-i18next";
import {Stepper} from "@/features/devices/controls/Stepper";
import {useCapabilitySetting} from "@/features/devices/controls/useCapabilitySetting";
import {numberState} from "@/features/devices/deviceModel";
import {formatDegrees} from "@/lib/format";
import type {Device} from "@/models/Device";

const RANGE = {min: 6.5, max: 30, step: 0.5};

/** The temperature a room shall have. Several taps in a row are one command. */
export const SetpointStepper = ({device, className}: {device: Device, className?: string}) => {
    const {t, i18n} = useTranslation();
    const setpoint = numberState(device, "setpointTemperature");
    const {value, setValue, failed} = useCapabilitySetting({
        capabilityId: setpoint?.capabilityId,
        namespace: `core.${device.manufacturer}`,
        property: "setpointTemperature",
        serverValue: setpoint?.value
    });
    if (!setpoint) return null;

    const room = device.locationData?.config.name ?? device.config.name;
    return <div className={className}>
        <Stepper {...RANGE} value={value} onChange={setValue} labels={{less: t("ui_new.climate.colder", {room}), more: t("ui_new.climate.warmer", {room})}}>
            {t("ui_new.climate.target", {value: formatDegrees(value, i18n.language)})}
        </Stepper>
        {failed && <p role="alert" className="mt-2 text-sm text-alarm-text">{t("ui_new.climate.save_failed")}</p>}
    </div>;
};
