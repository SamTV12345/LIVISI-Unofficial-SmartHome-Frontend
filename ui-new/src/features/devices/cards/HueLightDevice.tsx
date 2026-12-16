import {Device} from "@/models/Device";
import {FC, useMemo} from "react";
import {Card, CardContent, CardDescription, CardHeader, CardTitle} from "@/components/ui/Card";
import {SliderCDN} from "@/components/ui/Slider";
import {Lightbulb, Power} from "lucide-react";
import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {patchCapabilityState} from "@/app/allThings";
import {CAPABILITY_PREFIX} from "@/lib/FieldConstants";
import {useCapabilitySetting} from "@/features/devices/cards/useCapabilitySetting";
import {
    HUE_BRIGHTNESS_RANGE,
    HUE_COLOR_TEMPERATURE_RANGE,
    HUE_SATURATION_MAX,
    type HuePart,
    hueCapabilityId,
    hueParts,
    readHueLightState
} from "@/features/devices/cards/hueLightState";

type HueLightDeviceProps = {
    device: Device,
    showRoom: boolean
}

// Like the original app's direct commands (`postStateRequest`), the command goes out in the controller's namespace.
const COMMAND_NAMESPACE = "core.RWE";

/** The hue and saturation of the controller run from 0 to 255; the hue is shown as a colour angle. */
const hueDegrees = (value: number) => Math.round(value / HUE_SATURATION_MAX * 360);

const stop = {onClick: (event: {stopPropagation: () => void}) => event.stopPropagation(), onPointerDown: (event: {stopPropagation: () => void}) => event.stopPropagation()};

const useHueSetting = (capabilityId: string | undefined, property: string, serverValue: number | undefined) =>
    useCapabilitySetting({capabilityId, namespace: COMMAND_NAMESPACE, property, serverValue, transform: Math.round});

/** Everything one light (or one half of a Luminaire) can be set to, with the commands that go with it. */
const useHuePart = (device: Device, part: HuePart) => {
    const state = useMemo(() => readHueLightState(device, part), [device, part]);
    const onOffId = hueCapabilityId(device, "onOff", "boolean", part);
    const brightnessId = hueCapabilityId(device, "brightness", "number", part);
    const colorTemperatureId = hueCapabilityId(device, "colorTemperature", "number", part);
    const hueId = hueCapabilityId(device, "hue", "number", part);
    const saturationId = hueCapabilityId(device, "saturation", "number", part);

    const switchAction = useAction();
    const brightness = useHueSetting(brightnessId, "brightness", state.brightness);
    const colorTemperature = useHueSetting(colorTemperatureId, "colorTemperature", state.colorTemperature);
    const hue = useHueSetting(hueId, "hue", state.hue);
    const saturation = useHueSetting(saturationId, "saturation", state.saturation);

    const requested = switchAction.isPending
        ? (switchAction.variables.body as {params: {onOff: {value: boolean}}}).params.onOff.value
        : undefined;
    const isOn = requested ?? (brightnessId ? brightness.value > 0 : state.on === true);

    const toggle = () => {
        if (onOffId) {
            switchAction.mutate(actionRequest({
                id: onOffId,
                target: CAPABILITY_PREFIX + onOffId,
                type: "SetState",
                namespace: COMMAND_NAMESPACE,
                params: {onOff: {type: "Constant", value: !isOn}}
            }), {onSuccess: () => patchCapabilityState(onOffId, {onOff: !isOn})});
        } else {
            brightness.setValue(isOn ? HUE_BRIGHTNESS_RANGE.min : HUE_BRIGHTNESS_RANGE.max);
        }
    };

    return {
        state, isOn, toggle,
        canSwitch: onOffId !== undefined || brightnessId !== undefined,
        pending: switchAction.isPending,
        failed: switchAction.isError || brightness.failed || colorTemperature.failed || hue.failed || saturation.failed,
        has: {brightness: brightnessId !== undefined, colorTemperature: colorTemperatureId !== undefined, hue: hueId !== undefined, saturation: saturationId !== undefined},
        brightness, colorTemperature, hue, saturation
    };
};

type HuePartControls = ReturnType<typeof useHuePart>;

const PowerButton: FC<{light: HuePartControls, testId: string, className?: string}> = ({light, testId, className}) => {
    const {t} = useTranslation();
    return <button
        type="button"
        data-testid={testId}
        disabled={light.pending}
        aria-label={light.isOn ? t("ui_new.hue_light.switch_off") : t("ui_new.hue_light.switch_on")}
        onClick={(event) => {
            event.stopPropagation();
            light.toggle();
        }}
        className={"inline-flex h-12 w-12 items-center justify-center rounded-full border " + (light.isOn
            ? "border-amber-300 bg-amber-100 text-amber-600"
            : "border-slate-200 bg-slate-100 text-slate-500") + (className ? " " + className : "")}
    >
        <Power size={18}/>
    </button>;
};

const SliderRow: FC<{label: string, shown: string, children: React.ReactNode, above?: React.ReactNode}> = ({label, shown, children, above}) =>
    <div className="rounded-lg border border-gray-200 bg-gray-50 p-3">
        <div className="flex items-center gap-2 text-sm text-slate-600">
            <span>{label}</span>
            <span className="ml-auto text-lg font-semibold text-slate-900">{shown}</span>
        </div>
        {above}
        <div className="mt-3" {...stop}>{children}</div>
    </div>;

const HUE_GRADIENT = "linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00)";

const HueControls: FC<{light: HuePartControls}> = ({light}) => {
    const {t} = useTranslation();
    const {has, brightness, colorTemperature, hue, saturation} = light;
    return <>
        {has.brightness && <SliderRow label={t("ui_new.hue_light.brightness")} shown={`${Math.round(brightness.value)} %`}>
            <SliderCDN max={HUE_BRIGHTNESS_RANGE.max} min={HUE_BRIGHTNESS_RANGE.min} step={1} value={[brightness.value]}
                       onValueChange={(value) => brightness.setValue(value[0])}/>
        </SliderRow>}
        {has.colorTemperature && <SliderRow label={t("ui_new.hue_light.color_temperature")} shown={`${Math.round(colorTemperature.value)} K`}>
            <SliderCDN max={HUE_COLOR_TEMPERATURE_RANGE.max} min={HUE_COLOR_TEMPERATURE_RANGE.min} step={50}
                       value={[Math.min(Math.max(colorTemperature.value, HUE_COLOR_TEMPERATURE_RANGE.min), HUE_COLOR_TEMPERATURE_RANGE.max)]}
                       onValueChange={(value) => colorTemperature.setValue(value[0])}/>
        </SliderRow>}
        {has.hue && <SliderRow label={t("ui_new.hue_light.hue")} shown={`${hueDegrees(hue.value)}°`}
                               above={<div aria-hidden="true" className="mt-2 h-2 rounded-full" style={{background: HUE_GRADIENT}}/>}>
            <SliderCDN max={HUE_SATURATION_MAX} min={0} step={1} value={[hue.value]} onValueChange={(value) => hue.setValue(value[0])}/>
        </SliderRow>}
        {has.saturation && <SliderRow label={t("ui_new.hue_light.saturation")} shown={`${Math.floor(saturation.value / HUE_SATURATION_MAX * 100)} %`}>
            <SliderCDN max={HUE_SATURATION_MAX} min={0} step={1} value={[saturation.value]} onValueChange={(value) => saturation.setValue(value[0])}/>
        </SliderRow>}
    </>;
};

/** One half of a Luminaire: its own switch and values under a name. */
const LuminairePart: FC<{device: Device, part: Exclude<HuePart, "">}> = ({device, part}) => {
    const {t} = useTranslation();
    const light = useHuePart(device, part);
    return <section data-testid={`hue-part-${part}`} className="space-y-3 rounded-xl border border-slate-200 p-3">
        <div className="flex items-center gap-3">
            <h3 className="text-sm font-semibold text-slate-900">{t(part === "Top" ? "ui_new.hue_light.top" : "ui_new.hue_light.bottom")}</h3>
            <span className="flex-1"></span>
            {light.canSwitch && <PowerButton light={light} testId={`hue-light-icon-${part}`}/>}
        </div>
        <HueControls light={light}/>
        {light.failed && <div className="text-xs text-red-600">{t("ui_new.hue_light.save_failed")}</div>}
    </section>;
};

// Philips Hue light behind the controller: on/off, brightness, colour temperature, hue and saturation can be set.
// A Luminaire shows its upper and lower light on their own.
export const HueLightDevice: FC<HueLightDeviceProps> = ({device, showRoom}) => {
    const navigate = useNavigate();
    const {t} = useTranslation();
    const light = useHuePart(device, "");
    const subParts = hueParts(device).filter((part): part is Exclude<HuePart, ""> => part !== "");
    const hasOwnValues = light.canSwitch || Object.values(light.has).some(Boolean) || light.state.on !== undefined;

    return <Card key={device.id} className="cursor-pointer" onClick={() => navigate('/devices/' + device.id)}>
        <CardHeader className="flex flex-row items-start gap-3">
            <div className="space-y-1">
                <CardTitle className="text-xl">{device.config.name}</CardTitle>
                {showRoom && <CardDescription>{device.locationData?.config.name}</CardDescription>}
            </div>
            <span className="flex-1"></span>
            {light.canSwitch
                ? <PowerButton light={light} testId="hue-light-icon"/>
                : <div
                    data-testid="hue-light-icon"
                    className="inline-flex h-12 w-12 items-center justify-center rounded-full border border-slate-200 bg-slate-100 text-slate-500"
                >
                    <Lightbulb size={20}/>
                </div>}
        </CardHeader>
        <CardContent className="space-y-3">
            {light.state.on !== undefined && <div className="text-sm font-semibold text-slate-900">
                {light.isOn ? t("ui_new.hue_light.on") : t("ui_new.hue_light.off")}
            </div>}
            <HueControls light={light}/>
            {subParts.map((part) => <LuminairePart key={part} device={device} part={part}/>)}
            {!hasOwnValues && subParts.length === 0 && <div className="text-sm text-slate-500">{t("ui_new.hue_light.no_values")}</div>}
            {light.failed && <div className="text-xs text-red-600">{t("ui_new.hue_light.save_failed")}</div>}
        </CardContent>
    </Card>
}
