import {Device} from "@/models/Device";
import {FC} from "react";
import {Card, CardContent, CardDescription, CardHeader, CardTitle} from "@/components/ui/Card";
import {Siren} from "lucide-react";
import {useNavigate} from "react-router-dom";
import {SirenOff} from "@/features/sentry/SirenOff";
import {CapabilityState} from "@/models/CapabilityState";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {patchCapabilityState} from "@/app/allThings";
import {useTranslation} from "react-i18next";

type WindowDeviceProps = {
    device: Device,
    showRoom: boolean
}


export const SmokeDetector: FC<WindowDeviceProps> = ({device, showRoom}) => {
    const {t} = useTranslation();
    const capabilities = device.capabilityState ?? []
    const alarmCap: CapabilityState | undefined = capabilities.find((capability) => capability.state?.onState)
    const isSmokeDetected = capabilities.some((capability) => capability.state?.isSmokeAlarm?.value)
    const alarmFromController = capabilities.some((capability) => capability.state?.onState?.value)

    const action = useAction()
    // While a switch is on its way the requested state is shown; afterwards the controller's one.
    const requested = action.isPending ? (action.variables.body as {params: {onState: {value: boolean}}}).params.onState.value : undefined
    const isAlarming = requested ?? alarmFromController

    const setAlarming = (alarm: boolean) => {
        if (!alarmCap) return
        action.mutate(actionRequest({
            id: alarmCap.id,
            target: "/capability/" + alarmCap.id,
            namespace: device.product,
            type: "SetState",
            params: {
                onState: {
                    type: "Constant",
                    value: alarm
                }
            }
        }), {
            onSuccess: () => patchCapabilityState(alarmCap.id, {onState: alarm})
        })
    }

    const navigate = useNavigate()

    return <Card className="relative" key={device.id} onClick={() => {
        navigate('/devices/' + device.id)
    }}>
        <CardHeader className="flex flex-col">
            <CardTitle className="text-xl mt-3">{device.config.name}</CardTitle>
            {showRoom && <CardDescription>{device.locationData?.config.name}</CardDescription>}
            <span className="absolute right-5 top-1/3">
            {
                isAlarming
                    ? <button title={t("ui_new.smoke_detector.alarm_off_title")} onClick={(e)=>{
                        e.stopPropagation()
                        setAlarming(!isAlarming)
                    }}><Siren className="rounded-full cursor-pointer border-gray-500 border-2 h-14 w-14 p-2 bg-red-500"/></button>
                    : <button title={t("ui_new.smoke_detector.alarm_on_title")}  onClick={(e)=>{
                        e.stopPropagation()
                        setAlarming(!isAlarming)
                    }}><SirenOff
                        className="rounded-full cursor-pointer border-gray-500 border-2 h-14 w-14 p-2 bg-green-500"/></button>
            }
</span>
        </CardHeader>
        <CardContent>
            {
                isSmokeDetected
                    ? <CardDescription className="text-red-500 text-xl">{t("ui_new.smoke_detector.smoke_detected")}</CardDescription>
                    : <CardDescription className="text-green-500 text-xl">{t("ui_new.smoke_detector.no_smoke")}</CardDescription>
            }
        </CardContent>
    </Card>
}
