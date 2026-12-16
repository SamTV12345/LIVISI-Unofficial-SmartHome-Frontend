import {useState} from "react";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {invalidateAllThings, patchAllThings, useAllThings} from "@/app/allThings";
import {buildDeviceUpdate, isDeviceEditValid, locationIdOf} from "@/features/devices/editDevice";

const selectClassName = "mt-1 w-full rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm text-slate-900 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100";

/** Renames a device and moves it to another room. */
export const EditDevice = ({deviceId}: {deviceId: string}) => {
    const {t} = useTranslation();
    const things = useAllThings();
    const device = things.devices?.[deviceId];
    const locations = things.locations ?? [];
    const [nameDraft, setName] = useState<string | undefined>(undefined);
    const [locationDraft, setLocation] = useState<string | undefined>(undefined);
    const [saved, setSaved] = useState(false);
    const save = apiQueryClient.useMutation("put", "/device/{id}");

    if (!device) {
        return null;
    }
    const name = nameDraft ?? device.config?.name ?? "";
    const locationId = locationDraft ?? locationIdOf(device);

    const submit = () => {
        const body = buildDeviceUpdate(device as never, name, locationId);
        save.mutate({params: {path: {id: deviceId}}, body}, {
            onSuccess: () => {
                patchAllThings((current) => ({
                    ...current,
                    devices: {...current.devices, [deviceId]: {...current.devices[deviceId], ...(body as object)} as never}
                }));
                void invalidateAllThings();
                setSaved(true);
            }
        });
    };

    return <div className="mt-4 space-y-3 rounded-xl border border-gray-200 bg-white p-4">
        <div className="text-sm font-semibold text-slate-900">{t("ui_new.edit_device.title")}</div>
        <label className="block text-xs font-medium text-slate-700">
            {t("ui_new.edit_device.name")}
            <Input value={name} onChange={(event) => {setSaved(false); setName(event.target.value);}}/>
        </label>
        <label className="block text-xs font-medium text-slate-700">
            {t("ui_new.edit_device.room")}
            <select className={selectClassName} value={locationId} onChange={(event) => {setSaved(false); setLocation(event.target.value);}}>
                {locations.map((entry) => <option key={entry.id} value={entry.id}>{entry.config.name}</option>)}
            </select>
        </label>
        {save.isError && <p className="text-sm text-red-700" role="alert">{t("ui_new.edit_device.failed")}</p>}
        {saved && <p className="text-sm text-emerald-700" role="status">{t("ui_new.edit_device.saved")}</p>}
        <PrimaryButton status="success" filled disabled={save.isPending || !isDeviceEditValid(name)} onClick={submit}>{t("ui_new.edit_device.save")}</PrimaryButton>
    </div>;
};
