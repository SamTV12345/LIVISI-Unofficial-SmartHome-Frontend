import {useActionState} from "react";
import {useTranslation} from "react-i18next";
import {Notice} from "@/components/ui/Notice";
import {SubmitButton} from "@/components/ui/SubmitButton";
import {FIELD, Input} from "@/components/ui/TextInput";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {invalidateAllThings, patchAllThings, useAllThings} from "@/app/allThings";
import {buildDeviceUpdate, isDeviceEditValid, locationIdOf, readUse, useValueOf} from "@/features/devices/editDevice";
import {UseSelect} from "@/features/devices/UseSelect";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";

type SaveResult = {status: "saved"} | {status: "failed", name: string, room: string, use: string} | undefined;

/** Renames a device, moves it to another room and changes what it is used for. */
export const EditDevice = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {locations = []} = useAllThings();
    const save = apiQueryClient.useMutation("put", "/device/{id}");

    const [result, submit] = useActionState<SaveResult, FormData>(async (_previous, form) => {
        const name = String(form.get("name"));
        if (!isDeviceEditValid(name)) return undefined;
        const room = String(form.get("room") ?? "");
        const use = String(form.get("use") ?? "");
        const body = buildDeviceUpdate(device, name, room, readUse(use));
        try {
            await save.mutateAsync({params: {path: {id: device.id}}, body});
        } catch {
            return {status: "failed", name, room, use};
        }
        patchAllThings((current) => ({...current, devices: {...current.devices, [device.id]: body}}));
        void invalidateAllThings();
        return {status: "saved"};
    }, undefined);

    // React empties a form after its action. These are the values it goes back to: the saved ones,
    // or after a failure what was typed. The key makes new fields of them.
    const {name, room, use} = result?.status === "failed" ? result : {name: device.config.name, room: locationIdOf(device), use: useValueOf(device.tags)};
    return <form key={`${name}|${room}|${use}`} action={submit} aria-label={t("ui_new.edit_device.title")} className="flex flex-col gap-3">
        <label className="flex flex-col gap-1 text-sm text-ink-soft">
            {t("ui_new.edit_device.name")}
            <Input name="name" defaultValue={name} required pattern=".*\S.*"/>
        </label>
        <label className="flex flex-col gap-1 text-sm text-ink-soft">
            {t("ui_new.edit_device.room")}
            <select name="room" defaultValue={room} className={cn(FIELD, "text-base")}>
                {locations.map((entry) => <option key={entry.id} value={entry.id}>{entry.config.name}</option>)}
            </select>
        </label>
        <UseSelect device={device} initial={use}/>
        <SubmitButton>{t("ui_new.edit_device.save")}</SubmitButton>
        {result?.status === "failed" && <Notice tone="alarm">{t("ui_new.edit_device.failed")}</Notice>}
        {result?.status === "saved" && <Notice tone="ok">{t("ui_new.edit_device.saved")}</Notice>}
    </form>;
};
