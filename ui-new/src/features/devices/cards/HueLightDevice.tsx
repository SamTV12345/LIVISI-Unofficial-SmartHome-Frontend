import {Device} from "@/models/Device";
import {FC, useMemo} from "react";
import {Card, CardContent, CardDescription, CardHeader, CardTitle} from "@/components/ui/Card";
import {Lightbulb} from "lucide-react";
import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {readHueLightState} from "@/features/devices/cards/hueLightState";

type HueLightDeviceProps = {
    device: Device,
    showRoom: boolean
}

// Philips Hue light behind the controller. Read-only until the value ranges of its states are confirmed.
export const HueLightDevice: FC<HueLightDeviceProps> = ({device, showRoom}) => {
    const navigate = useNavigate();
    const {t} = useTranslation();
    const state = useMemo(() => readHueLightState(device), [device]);

    const values = [
        {key: "brightness", label: t("ui_new.hue_light.brightness"), value: state.brightness},
        {key: "color_temperature", label: t("ui_new.hue_light.color_temperature"), value: state.colorTemperature},
        {key: "hue", label: t("ui_new.hue_light.hue"), value: state.hue},
        {key: "saturation", label: t("ui_new.hue_light.saturation"), value: state.saturation}
    ].filter((entry) => entry.value !== undefined);

    return <Card key={device.id} className="cursor-pointer" onClick={() => navigate('/devices/' + device.id)}>
        <CardHeader className="flex flex-row items-start gap-3">
            <div className="space-y-1">
                <CardTitle className="text-xl">{device.config.name}</CardTitle>
                {showRoom && <CardDescription>{device.locationData?.config.name}</CardDescription>}
            </div>
            <span className="flex-1"></span>
            <div
                data-testid="hue-light-icon"
                className={"inline-flex h-12 w-12 items-center justify-center rounded-full border " + (state.on === true
                    ? "border-amber-300 bg-amber-100 text-amber-600"
                    : "border-slate-200 bg-slate-100 text-slate-500")}
            >
                <Lightbulb size={20}/>
            </div>
        </CardHeader>
        <CardContent>
            {state.on !== undefined && <div className="mb-2 text-sm font-semibold text-slate-900">
                {state.on ? t("ui_new.hue_light.on") : t("ui_new.hue_light.off")}
            </div>}
            {values.length > 0
                ? <div className="grid grid-cols-2 gap-2 text-sm">
                    {values.map((entry) => <div key={entry.key} className="rounded-md border border-gray-200 p-2">
                        <div className="text-xs text-slate-500">{entry.label}</div>
                        <div className="font-semibold text-slate-900">{entry.value}</div>
                    </div>)}
                </div>
                : <div className="text-sm text-slate-500">{t("ui_new.hue_light.no_values")}</div>}
        </CardContent>
    </Card>
}
