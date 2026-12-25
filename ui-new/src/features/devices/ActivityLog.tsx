import {useState} from "react";
import {useTranslation} from "react-i18next";
import {Switch} from "@/components/ui/Switch";
import {invalidateAllThings} from "@/app/allThings";
import {apiQueryClient} from "@/lib/api/openapiClient";
import type {Device} from "@/models/Device";

/** Whether the controller keeps a record of what the device does. It is a setting of every single capability. */
export const ActivityLog = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const configure = apiQueryClient.useMutation("put", "/capability/{id}/config", {meta: {failed: t("ui_new.activity_log.failed")}});
    /** What was chosen, for as long as it is on its way to the controller. */
    const [wanted, setWanted] = useState<boolean>();
    const capabilities = device.capabilityData ?? [];
    if (capabilities.length === 0) return null;

    const change = async (active: boolean) => {
        setWanted(active);
        try {
            // One after the other: the controller takes only one change of its configuration at a time.
            for (const {id, config} of capabilities) {
                if (config.activityLogActive !== active) {
                    await configure.mutateAsync({params: {path: {id}}, body: {activityLogActive: active}});
                }
            }
        } catch {
            // Reported by the query client; the switch goes back to what the controller has.
        } finally {
            await invalidateAllThings();
            setWanted(undefined);
        }
    };

    return <div className="flex items-center justify-between gap-4">
        <div className="min-w-0">
            <p className="font-semibold">{t("ui_new.activity_log.title")}</p>
            <p className="text-sm text-ink-soft">{t("ui_new.activity_log.hint")}</p>
        </div>
        <Switch label={t("ui_new.activity_log.title")} checked={wanted ?? capabilities.some(({config}) => config.activityLogActive)}
                disabled={wanted !== undefined} onChange={(active) => void change(active)}/>
    </div>;
};
