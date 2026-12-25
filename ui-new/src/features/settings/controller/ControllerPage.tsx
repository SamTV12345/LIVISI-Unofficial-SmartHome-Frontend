import {useState} from "react";
import {Clock, Download, RotateCcw} from "lucide-react";
import {useTranslation} from "react-i18next";
import {invalidateAllThings, useAllThingsSelect} from "@/app/allThings";
import {ConfirmButton} from "@/components/ui/ConfirmButton";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {FIELD} from "@/components/ui/TextInput";
import {restartAction, timeZoneAction, timeZoneOf, timeZones, updateAction, updateFor, versionOf} from "@/features/settings/controller/controllerSettings";
import {findController} from "@/lib/api/controllerAction";
import {actionRequest, apiQueryClient, useAction} from "@/lib/api/openapiClient";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";

const Software = ({controller}: {controller: Device}) => {
    const {t} = useTranslation();
    const {data: available} = apiQueryClient.useQuery("get", "/device/states", undefined, {
        select: (states) => states?.find((entry) => entry.id === controller.id)?.state?.updateAvailable?.value as unknown
    });
    const update = useAction({failed: t("ui_new.controller_settings.update_failed")});
    const next = updateFor(controller, available);
    return <ModernSection title={t("ui_new.controller_settings.software")} icon={<Download size={16} aria-hidden/>}>
        <p className="text-ink">{t("ui_new.controller_settings.version", {version: versionOf(controller) ?? "–"})}</p>
        {update.isSuccess
            ? <p role="status" className="mt-3 text-sm text-ink">{t("ui_new.controller_settings.update_started")}</p>
            : next === undefined
                ? <p className="mt-1 text-sm text-ink-soft">{t("ui_new.controller_settings.no_update")}</p>
                : <div className="mt-4">
                    <ConfirmButton warning={t("ui_new.controller_settings.update_warning")} disabled={update.isPending}
                                   onConfirm={() => update.mutate(actionRequest(updateAction(controller)))}>
                        {t("ui_new.controller_settings.update", {version: next})}
                    </ConfirmButton>
                </div>}
    </ModernSection>;
};

const TimeZoneSection = ({controller}: {controller: Device}) => {
    const {t} = useTranslation();
    const stored = timeZoneOf(controller);
    const [chosen, setChosen] = useState<string>();
    const zone = chosen ?? stored ?? "";
    const save = useAction({
        failed: t("ui_new.controller_settings.time_zone_failed"),
        onSuccess: () => void invalidateAllThings()
    });
    return <ModernSection title={t("ui_new.controller_settings.time_zone")} description={t("ui_new.controller_settings.time_zone_text")} icon={<Clock size={16} aria-hidden/>}>
        <div className="space-y-3">
            <select aria-label={t("ui_new.controller_settings.time_zone")} className={cn(FIELD, "text-base")} value={zone} onChange={(event) => {
                save.reset();
                setChosen(event.target.value);
            }}>
                {zone === "" && <option value="">{t("ui_new.controller_settings.time_zone_unknown")}</option>}
                {timeZones(stored).map(({id, label}) => <option key={id} value={id}>{label}</option>)}
            </select>
            {save.isSuccess && <p role="status" className="text-sm text-ok-ink">{t("ui_new.general.saved")}</p>}
            <PrimaryButton filled disabled={zone === "" || zone === stored || save.isPending || save.isSuccess}
                           onClick={() => save.mutate(actionRequest(timeZoneAction(controller, zone)))}>{t("ui_new.common.save")}</PrimaryButton>
        </div>
    </ModernSection>;
};

const Restart = ({controller}: {controller: Device}) => {
    const {t} = useTranslation();
    const restart = useAction({failed: t("ui_new.controller_settings.restart_failed")});
    return <ModernSection title={t("ui_new.controller_settings.restart")} description={t("ui_new.controller_settings.restart_text")} icon={<RotateCcw size={16} aria-hidden/>}>
        {restart.isSuccess
            ? <p role="status" className="text-sm text-ink">{t("ui_new.controller_settings.restarting")}</p>
            : <ConfirmButton warning={t("ui_new.controller_settings.restart_warning")} disabled={restart.isPending}
                             onConfirm={() => restart.mutate(actionRequest(restartAction(controller)))}>
                {t("ui_new.controller_settings.restart")}
            </ConfirmButton>}
    </ModernSection>;
};

export const ControllerPage = () => {
    const {t} = useTranslation();
    const controller = useAllThingsSelect((allThings) => findController(allThings.devices ?? {}));
    return <PageComponent title={t("ui_new.controller_settings.title")} to="/settings">
        {controller
            ? <><Software controller={controller}/><TimeZoneSection controller={controller}/><Restart controller={controller}/></>
            : <p className="text-ink-soft">{t("ui_new.controller_settings.missing")}</p>}
    </PageComponent>;
};
