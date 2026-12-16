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
    hueCapabilityId,
    readHueLightState
} from "@/features/devices/cards/hueLightState";

type HueLightDeviceProps = {
    device: Device,
    showRoom: boolean
}

// Like the original app's direct commands (`postStateRequest`), the command goes out in the controller's namespace.
const COMMAND_NAMESPACE = "core.RWE";

// Philips Hue light behind the controller: on/off, brightness and colour temperature can be set; hue and saturation are shown only.
export const HueLightDevice: FC<HueLightDeviceProps> = ({device, showRoom}) => {
    const navigate = useNavigate();
    const {t} = useTranslation();
    const state = useMemo(() => readHueLightState(device), [device]);
    const onOffId = hueCapabilityId(device, "onOff", "boolean");
    const brightnessId = hueCapabilityId(device, "brightness");
    const colorTemperatureId = hueCapabilityId(device, "colorTemperature");

    const switchAction = useAction();
    const brightness = useCapabilitySetting({
        capabilityId: brightnessId,
        namespace: COMMAND_NAMESPACE,
        property: "brightness",
        serverValue: state.brightness,
        transform: Math.round
    });
    const colorTemperature = useCapabilitySetting({
        capabilityId: colorTemperatureId,
        namespace: COMMAND_NAMESPACE,
        property: "colorTemperature",
        serverValue: state.colorTemperature,
        transform: Math.round
    });

    const requested = switchAction.isPending
        ? (switchAction.variables.body as {params: {onOff: {value: boolean}}}).params.onOff.value
        : undefined;
    const isOn = requested ?? (brightnessId ? brightness.value > 0 : state.on === true);
    const canSwitch = onOffId !== undefined || brightnessId !== undefined;
    const failed = switchAction.isError || brightness.failed || colorTemperature.failed;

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

    const readOnly = [
        {key: "hue", label: t("ui_new.hue_light.hue"), value: state.hue},
        {
            key: "saturation",
            label: t("ui_new.hue_light.saturation"),
            value: state.saturation === undefined ? undefined : `${Math.floor(state.saturation / HUE_SATURATION_MAX * 100)} %`
        }
    ].filter((entry) => entry.value !== undefined);
    const hasNothing = !canSwitch && !colorTemperatureId && readOnly.length === 0;
    const stop = {onClick: (event: {stopPropagation: () => void}) => event.stopPropagation(), onPointerDown: (event: {stopPropagation: () => void}) => event.stopPropagation()};

    return <Card key={device.id} className="cursor-pointer" onClick={() => navigate('/devices/' + device.id)}>
        <CardHeader className="flex flex-row items-start gap-3">
            <div className="space-y-1">
                <CardTitle className="text-xl">{device.config.name}</CardTitle>
                {showRoom && <CardDescription>{device.locationData?.config.name}</CardDescription>}
            </div>
            <span className="flex-1"></span>
            {canSwitch
                ? <button
                    type="button"
                    data-testid="hue-light-icon"
                    disabled={switchAction.isPending}
                    aria-label={isOn ? t("ui_new.hue_light.switch_off") : t("ui_new.hue_light.switch_on")}
                    onClick={(event) => {
                        event.stopPropagation();
                        toggle();
                    }}
                    className={"inline-flex h-12 w-12 items-center justify-center rounded-full border " + (isOn
                        ? "border-amber-300 bg-amber-100 text-amber-600"
                        : "border-slate-200 bg-slate-100 text-slate-500")}
                >
                    <Power size={18}/>
                </button>
                : <div
                    data-testid="hue-light-icon"
                    className="inline-flex h-12 w-12 items-center justify-center rounded-full border border-slate-200 bg-slate-100 text-slate-500"
                >
                    <Lightbulb size={20}/>
                </div>}
        </CardHeader>
        <CardContent className="space-y-3">
            {state.on !== undefined && <div className="text-sm font-semibold text-slate-900">
                {isOn ? t("ui_new.hue_light.on") : t("ui_new.hue_light.off")}
            </div>}
            {brightnessId && <div className="rounded-lg border border-gray-200 bg-gray-50 p-3">
                <div className="flex items-center gap-2 text-sm text-slate-600">
                    <span>{t("ui_new.hue_light.brightness")}</span>
                    <span className="ml-auto text-lg font-semibold text-slate-900">{Math.round(brightness.value)} %</span>
                </div>
                <div className="mt-3" {...stop}>
                    <SliderCDN
                        max={HUE_BRIGHTNESS_RANGE.max}
                        min={HUE_BRIGHTNESS_RANGE.min}
                        step={1}
                        value={[brightness.value]}
                        onValueChange={(value) => brightness.setValue(value[0])}
                    />
                </div>
            </div>}
            {colorTemperatureId && <div className="rounded-lg border border-gray-200 bg-gray-50 p-3">
                <div className="flex items-center gap-2 text-sm text-slate-600">
                    <span>{t("ui_new.hue_light.color_temperature")}</span>
                    <span className="ml-auto text-lg font-semibold text-slate-900">{Math.round(colorTemperature.value)} K</span>
                </div>
                <div className="mt-3" {...stop}>
                    <SliderCDN
                        max={HUE_COLOR_TEMPERATURE_RANGE.max}
                        min={HUE_COLOR_TEMPERATURE_RANGE.min}
                        step={50}
                        value={[Math.min(Math.max(colorTemperature.value, HUE_COLOR_TEMPERATURE_RANGE.min), HUE_COLOR_TEMPERATURE_RANGE.max)]}
                        onValueChange={(value) => colorTemperature.setValue(value[0])}
                    />
                </div>
            </div>}
            {readOnly.length > 0 && <div className="grid grid-cols-2 gap-2 text-sm">
                {readOnly.map((entry) => <div key={entry.key} className="rounded-md border border-gray-200 p-2">
                    <div className="text-xs text-slate-500">{entry.label}</div>
                    <div className="font-semibold text-slate-900">{entry.value}</div>
                </div>)}
            </div>}
            {hasNothing && <div className="text-sm text-slate-500">{t("ui_new.hue_light.no_values")}</div>}
            {failed && <div className="text-xs text-red-600">{t("ui_new.hue_light.save_failed")}</div>}
        </CardContent>
    </Card>
}
