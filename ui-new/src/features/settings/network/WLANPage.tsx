import {PageComponent} from "@/components/ui/PageComponent";
import {PageBox} from "@/components/ui/PageBox";
import {isWifiProfilePresent, useNetworkStatus} from "@/features/settings/network/useNetworkStatus";
import {useTranslation} from "react-i18next";
import {useAllThingsSelect} from "@/app/allThings";
import {ConfirmButton} from "@/components/ui/ConfirmButton";
import {forgetWifiAction} from "@/features/settings/controller/controllerSettings";
import {findController} from "@/lib/api/controllerAction";
import {actionRequest, useAction} from "@/lib/api/openapiClient";

export const WLANPage = ()=>{
    const {network, activeConnection, loading, error, refresh} = useNetworkStatus();
    const wifiConfigured = isWifiProfilePresent(network);
    const {t} = useTranslation();
    const controller = useAllThingsSelect((allThings) => findController(allThings.devices ?? {}));
    const forget = useAction({failed: t("ui_new.wlan.forget_failed"), onSuccess: () => void refresh()});

    return <PageComponent title={t("ui_new.wlan.title")} to="/settings">
        <div className="space-y-4">
            <PageBox
                variant="gray"
                description={
                    activeConnection === "wlan"
                        ? t("ui_new.wlan.active_adapter")
                        : wifiConfigured
                            ? t("ui_new.wlan.configured_but_inactive")
                            : t("ui_new.wlan.no_active_profile")
                }
            />
            <PageBox>
                <div className="grid grid-cols-2">
                    <div>{t("ui_new.common.mac")}</div>
                    <div>{network?.wifiMacAddress || "-"}</div>
                    <div>{t("ui_new.common.ip")}</div>
                    <div>{network?.wifiIpAddress || "-"}</div>
                    <div>{t("ui_new.wlan.ssid")}</div>
                    <div>{network?.wifiActiveSsid || "-"}</div>
                    <div>{t("ui_new.wlan.signal")}</div>
                    <div>{network?.wifiSignalStrength ?? 0}</div>
                    <div>{t("ui_new.wlan.wps")}</div>
                    <div>{network?.wpsActive ? t("ui_new.common.active") : t("ui_new.common.inactive")}</div>
                    <div>{t("ui_new.common.status")}</div>
                    <div>{activeConnection === "wlan" ? t("ui_new.common.connected") : t("ui_new.common.not_connected")}</div>
                </div>
            </PageBox>
            <PageBox
                variant="gray"
                description={t("ui_new.wlan.wps_hint")}
            />
            {controller && !forget.isSuccess && <PageBox title={t("ui_new.wlan.forget")} description={t(activeConnection === "lan" ? "ui_new.wlan.forget_text" : "ui_new.wlan.forget_needs_lan")}>
                {/* Without a cable the controller could not be reached any more. */}
                {activeConnection === "lan" && <ConfirmButton warning={t("ui_new.wlan.forget_warning")} disabled={forget.isPending}
                                                               onConfirm={() => forget.mutate(actionRequest(forgetWifiAction(controller)))}>
                    {t("ui_new.wlan.forget")}
                </ConfirmButton>}
            </PageBox>}
            {forget.isSuccess && <p role="status" className="text-sm text-ink">{t("ui_new.wlan.forgotten")}</p>}
            {(loading || error) && <PageBox variant="gray" description={loading ? t("ui_new.wlan.loading_status") : error}/>}
            <div className="pt-1">
                <button
                    type="button"
                    onClick={() => {
                        void refresh();
                    }}
                    className="rounded-md border border-line bg-surface px-3 py-2 text-sm text-ink hover:bg-surface-soft"
                >
                    {t("ui_new.common.refresh")}
                </button>
            </div>
        </div>
    </PageComponent>
}
