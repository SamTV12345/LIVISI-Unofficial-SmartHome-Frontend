import {useAllThings} from "@/app/allThings";
import {useEffect, useMemo, useState} from "react";
import {useNavigate} from "react-router-dom";
import {PageComponent} from "@/components/ui/PageComponent";
import {PageBox} from "@/components/ui/PageBox";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {actionRequest, useAction} from "@/lib/api/openapiClient";
import {useLoggingAction, useLoggingConfig} from "@/features/help/loggingConfig";
import {useTranslation} from "react-i18next";

const formatTime = (seconds: number): string=> {
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const remainingSeconds = seconds % 60;

    const pad = (num: number) => String(num).padStart(2, '0');

    return `${pad(hours)}:${pad(minutes)}:${pad(remainingSeconds)}`;
}

export const ErrorPage = () => {
    const {t} = useTranslation();
    const navigate = useNavigate()
    const allThings = useAllThings()
    const shc = useMemo(()=> {
       return allThings?.devices['00000000000000000000000000000000']
    },    [allThings])
    const {data: loggingConf, dataUpdatedAt} = useLoggingConfig(shc?.id)
    const loggingAction = useLoggingAction()
    const restart = useAction()

    // The remaining logging time counts down from the moment the controller reported it.
    const [now, setNow] = useState(() => Date.now())
    const expiresAfterMinutes = loggingConf?.properties.expiresAfterMinutes ?? 0
    useEffect(() => {
        if (expiresAfterMinutes === 0) return
        const interval = setInterval(() => setNow(Date.now()), 1000)
        return () => clearInterval(interval)
    }, [expiresAfterMinutes]);
    const countDown = Math.max(0, expiresAfterMinutes * 60 - Math.floor((now - dataUpdatedAt) / 1000))


    return <PageComponent title={t("ui_new.errors.page_title")} to="/help">
        <div className="space-y-4 p-4 md:p-6">
            <PageBox title={t("ui_new.errors.restart_title")} description={t("ui_new.errors.restart_description")}>
                <PrimaryButton onClick={() => {
                    restart.mutate(actionRequest({
                            id: shc!.id,
                            type: "Restart",
                            target: "/device/" + shc!.id,
                            namespace: "core.RWE",
                            params: {
                                reason: {
                                    type: "Constant",
                                    value: "User requested to restart smarthome controller."
                                }
                            }
                        }
                    ))
                }}>{t("ui_new.errors.restart_button")}</PrimaryButton>
            </PageBox>

            <PageBox title={t("ui_new.errors.advanced_title")} description={t("ui_new.errors.advanced_description")}>
                {
                    loggingConf && loggingConf.properties.expiresAfterMinutes !=0 && <div className="pt-2 pb-2">
                        {t("ui_new.errors.active_duration")}: {formatTime(countDown)} {t("ui_new.common.hours")}

                    </div>
                }

                    <PrimaryButton onClick={()=>{
                        loggingConf&& (loggingConf.properties.expiresAfterMinutes === 0&&navigate('/help/errors/advanced'))

                        if (loggingConf && loggingConf.properties.expiresAfterMinutes !== 0) {
                            loggingAction.mutate(actionRequest({
                                id: shc!.id,
                                type: "SetLoggingConfig",
                                target: "/device/" + shc!.id,
                                namespace: "core.RWE",
                                params: {
                                    expiresAfterMinutes: {
                                        type: 'Constant',
                                        value: 1
                                    },
                                    reason: {
                                        type: 'Constant',
                                        value: 'Test'
                                    }

                                },
                            }))

                    }}}>{loggingConf&& (loggingConf.properties.expiresAfterMinutes === 0? t("ui_new.errors.enable_advanced"): t("ui_new.errors.disable_advanced"))}</PrimaryButton>
            </PageBox>
            <PageBox title={t("ui_new.errors.internet_title")} description={<><p>{t("ui_new.errors.internet_description_p1")}</p><p>{t("ui_new.errors.internet_description_p2")}</p></>}>
                <PrimaryButton className="w-full h-14 mt-10" onClick={()=>{
                    window.open("https://www.speedtest.net/")
                }}>
                    {t("ui_new.errors.internet_test_button")}
                </PrimaryButton>
            </PageBox>
        </div>

    </PageComponent>
}

////{"id":"c929864898e2453cbd375ef3ae4e7881","type":"Restart","target":"/device/00000000000000000000000000000000","namespace":"core.RWE","params":{"reason":{"type":"Constant","value":"User requested to restart smarthome controller."}}}
