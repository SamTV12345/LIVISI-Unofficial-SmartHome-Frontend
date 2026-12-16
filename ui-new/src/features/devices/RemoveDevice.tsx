import {useState} from "react";
import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {invalidateAllThings, patchAllThings} from "@/app/allThings";

/** Removes a device from the controller; asks once more before it does, because it cannot be undone. */
export const RemoveDevice = ({deviceId}: {deviceId: string}) => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const [confirming, setConfirming] = useState(false);
    const remove = apiQueryClient.useMutation("delete", "/device/{id}", {
        onSuccess: () => {
            patchAllThings((current) => {
                const {[deviceId]: _removed, ...devices} = current.devices;
                return {
                    ...current,
                    devices,
                    locations: current.locations.map((location) => ({
                        ...location,
                        devices: (location.devices ?? []).filter((id) => id !== deviceId)
                    }))
                };
            });
            void invalidateAllThings();
            navigate("/devices");
        }
    });

    return <div className="mt-4 space-y-3 rounded-xl border border-red-200 bg-red-50/50 p-4">
        <div className="text-sm font-semibold text-red-800">{t("ui_new.remove_device.title")}</div>
        {!confirming && <PrimaryButton status="error" onClick={() => setConfirming(true)}>{t("ui_new.remove_device.remove")}</PrimaryButton>}
        {confirming && <>
            <p className="text-sm text-red-700">{t("ui_new.remove_device.confirm")}</p>
            {remove.isError && <p className="text-sm text-red-700" role="alert">{t("ui_new.remove_device.failed")}</p>}
            <div className="flex flex-col gap-2 sm:flex-row">
                <PrimaryButton status="error" filled disabled={remove.isPending} onClick={() => remove.mutate({params: {path: {id: deviceId}}})}>{t("ui_new.remove_device.confirm_button")}</PrimaryButton>
                <PrimaryButton status="warning" onClick={() => setConfirming(false)}>{t("ui_new.remove_device.cancel")}</PrimaryButton>
            </div>
        </>}
    </div>;
};
