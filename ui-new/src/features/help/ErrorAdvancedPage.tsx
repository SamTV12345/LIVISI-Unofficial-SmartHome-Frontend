import {PageComponent} from "@/components/ui/PageComponent";
import {PageBox} from "@/components/ui/PageBox";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {useAllThings} from "@/app/allThings";
import {useMemo, useState} from "react";
import {useNavigate} from "react-router-dom";
import {actionRequest} from "@/lib/api/openapiClient";
import {useLoggingAction} from "@/features/help/loggingConfig";
import {useTranslation} from "react-i18next";

const LOGGING_TIME = [
    {
        key: "ui_new.errors.logging_time_2h",
        value: 120
    },
    {
        key: "ui_new.errors.logging_time_4h",
        value: 240
    },
    {
        key: "ui_new.errors.logging_time_8h",
        value: 480
    },
    {
        key: "ui_new.errors.logging_time_24h",
        value: 1440
    },
    {
        key: "ui_new.errors.logging_time_7d",
        value: 5040
    }
]


export const ErrorAdvancedPage = ()=>{
    const {t} = useTranslation();
    const allThings = useAllThings()
    const [loggingTime, setLoggingTime] = useState<number>(0)
    const navigate = useNavigate()
    const action = useLoggingAction()

    const shc = useMemo(()=> {
        return allThings?.devices['00000000000000000000000000000000']
    },    [allThings])

    return <PageComponent title={t("ui_new.errors.advanced_title")} to="/help/errors">
        <div className="space-y-4">
            <PageBox description={t("ui_new.errors.advanced_duration_description")} variant="gray">
            </PageBox>
            {
                LOGGING_TIME.map((time)=>{
                    return <PageBox key={time.key} title={t(time.key)} selected={loggingTime === time.value} onClick={()=>{
                        setLoggingTime(time.value)
                    }}><div></div></PageBox>
                })
            }
            <PrimaryButton filled onClick={()=>{
                loggingTime &&
                action.mutate(actionRequest({
                    id: shc!.id,
                    type: "SetLoggingConfig",
                    target: "/device/" + shc!.id,
                    namespace: "core.RWE",
                    params: {
                        expiresAfterMinutes: {
                            type: 'Constant',
                            value: loggingTime
                        },
                        reason: {
                            type: 'Constant',
                            value: 'Test'
                        }

                    }
                }))
                navigate("/help/errors")
            }}>{t("ui_new.common.ok")}</PrimaryButton>
        </div>
    </PageComponent>
}
