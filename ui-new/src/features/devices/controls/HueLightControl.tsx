import {useTranslation} from "react-i18next";
import {LevelSlider} from "@/features/devices/controls/LevelSlider";
import {SwitchButton} from "@/features/devices/controls/SwitchButton";
import {useCapabilitySetting} from "@/features/devices/controls/useCapabilitySetting";
import {
    HUE_BRIGHTNESS_RANGE, HUE_COLOR_TEMPERATURE_RANGE, HUE_SATURATION_MAX, hueCapabilityId, hueParts, readHueLightState, type HuePart
} from "@/features/devices/controls/hueLightState";
import {useSwitch} from "@/features/devices/useSwitch";
import type {SwitchCommand} from "@/features/devices/deviceModel";
import {formatPercent} from "@/lib/format";
import type {Device} from "@/models/Device";

// Like the original app's direct commands (`postStateRequest`), the command goes out in the controller's namespace.
const COMMAND_NAMESPACE = "core.RWE";
const RAINBOW = "linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00)";
const FULL_CIRCLE = 360;

type NumberProperty = "brightness" | "colorTemperature" | "hue" | "saturation";

const useHueSetting = (device: Device, part: HuePart, property: NumberProperty) => {
    const capabilityId = hueCapabilityId(device, property, "number", part);
    const setting = useCapabilitySetting({
        capabilityId,
        namespace: COMMAND_NAMESPACE,
        property,
        serverValue: readHueLightState(device, part)[property],
        transform: Math.round
    });
    return {...setting, exists: capabilityId !== undefined};
};

const onOffCommand = (device: Device, part: HuePart): SwitchCommand | undefined => {
    const capabilityId = hueCapabilityId(device, "onOff", "boolean", part);
    if (!capabilityId) return undefined;
    return {capabilityId, namespace: COMMAND_NAMESPACE, property: "onOff", on: readHueLightState(device, part).on === true, valueFor: (on) => on};
};

/** One light, or one half of a Luminaire. */
const HuePartControl = ({device, part}: {device: Device, part: HuePart}) => {
    const {t} = useTranslation();
    const onOff = useSwitch(onOffCommand(device, part));
    const brightness = useHueSetting(device, part, "brightness");
    const colorTemperature = useHueSetting(device, part, "colorTemperature");
    const hue = useHueSetting(device, part, "hue");
    const saturation = useHueSetting(device, part, "saturation");
    const settings = [brightness, colorTemperature, hue, saturation];

    // A light without a switch of its own is off at brightness 0.
    const isOn = onOff.canSwitch ? onOff.on : brightness.value > 0;
    const turn = onOff.canSwitch
        ? onOff.turn
        : (on: boolean) => brightness.setValue(on ? HUE_BRIGHTNESS_RANGE.max : HUE_BRIGHTNESS_RANGE.min);

    return <div className="flex flex-col gap-4">
        {(onOff.canSwitch || brightness.exists) && <SwitchButton on={isOn} pending={onOff.pending} onTurn={turn}/>}
        {brightness.exists && <LevelSlider
            label={t("ui_new.hue_light.brightness")} shown={formatPercent(brightness.value)}
            {...HUE_BRIGHTNESS_RANGE} value={brightness.value} onChange={brightness.setValue}
        />}
        {colorTemperature.exists && <LevelSlider
            label={t("ui_new.hue_light.color_temperature")} shown={`${Math.round(colorTemperature.value)} K`}
            {...HUE_COLOR_TEMPERATURE_RANGE} step={50}
            value={Math.min(Math.max(colorTemperature.value, HUE_COLOR_TEMPERATURE_RANGE.min), HUE_COLOR_TEMPERATURE_RANGE.max)}
            onChange={colorTemperature.setValue}
        />}
        {hue.exists && <LevelSlider
            label={t("ui_new.hue_light.hue")} shown={`${Math.round(hue.value / HUE_SATURATION_MAX * FULL_CIRCLE)}°`}
            above={<div aria-hidden className="mt-2 h-2 rounded-full" style={{background: RAINBOW}}/>}
            min={0} max={HUE_SATURATION_MAX} value={hue.value} onChange={hue.setValue}
        />}
        {saturation.exists && <LevelSlider
            label={t("ui_new.hue_light.saturation")} shown={`${Math.floor(saturation.value / HUE_SATURATION_MAX * 100)} %`}
            min={0} max={HUE_SATURATION_MAX} value={saturation.value} onChange={saturation.setValue}
        />}
        {(onOff.failed || settings.some((setting) => setting.failed)) && <p role="alert" className="text-sm text-alarm-text">
            {t("ui_new.hue_light.save_failed")}
        </p>}
    </div>;
};

const PART_NAMES = {Top: "ui_new.hue_light.top", Bottom: "ui_new.hue_light.bottom"} as const;

/** Philips Hue behind the controller. A Luminaire shows its upper and its lower light on their own. */
export const HueLightControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    if ((device.capabilityState ?? []).length === 0) return <p className="text-ink-soft">{t("ui_new.hue_light.no_values")}</p>;
    return <div className="flex flex-col gap-6">
        {hueParts(device).map((part) => part === ""
            ? <HuePartControl key="whole" device={device} part={part}/>
            : <section key={part} aria-label={t(PART_NAMES[part])}>
                <h3 className="mb-2 font-semibold">{t(PART_NAMES[part])}</h3>
                <HuePartControl device={device} part={part}/>
            </section>)}
    </div>;
};
