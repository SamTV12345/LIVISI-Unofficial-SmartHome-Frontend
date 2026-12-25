import {useActionState, useState} from "react";
import {Pencil} from "lucide-react";
import {useTranslation} from "react-i18next";
import {invalidateAllThings, patchAllThings} from "@/app/allThings";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {SubmitButton} from "@/components/ui/SubmitButton";
import {Switch} from "@/components/ui/Switch";
import {Input} from "@/components/ui/TextInput";
import {userStateCommand} from "@/features/devices/deviceModel";
import {buildDeviceUpdate} from "@/features/devices/editDevice";
import {useSwitch} from "@/features/devices/useSwitch";
import {apiQueryClient} from "@/lib/api/openapiClient";
import type {Device} from "@/models/Device";

const EditUserState = ({device, onDone}: {device: Device, onDone: () => void}) => {
    const {t} = useTranslation();
    const [confirming, setConfirming] = useState(false);
    const save = apiQueryClient.useMutation("put", "/device/{id}", {meta: {failed: t("ui_new.user_states.rename_failed")}});
    const remove = apiQueryClient.useMutation("delete", "/device/{id}", {
        meta: {failed: t("ui_new.user_states.remove_failed")},
        onSuccess: () => {
            patchAllThings((current) => {
                const {[device.id]: _removed, ...devices} = current.devices;
                return {...current, devices};
            });
            void invalidateAllThings();
        }
    });
    // The state is what was typed when it failed, so that nobody has to type it again.
    const [failed, submit] = useActionState<string | undefined, FormData>(async (_previous, form) => {
        const name = String(form.get("name"));
        if (!name.trim()) return undefined;
        const body = buildDeviceUpdate(device, name, "");
        try {
            await save.mutateAsync({params: {path: {id: device.id}}, body});
        } catch {
            return name;
        }
        patchAllThings((current) => ({...current, devices: {...current.devices, [device.id]: body}}));
        void invalidateAllThings();
        onDone();
        return undefined;
    }, undefined);

    return <div className="space-y-3 pb-4">
        <form action={submit} className="flex flex-col gap-3 sm:flex-row sm:items-end">
            <label className="flex min-w-0 flex-1 flex-col gap-1 text-sm text-ink-soft">
                {t("ui_new.user_states.name")}
                <Input key={failed} name="name" defaultValue={failed ?? device.config.name} required maxLength={64} pattern=".*\S.*"/>
            </label>
            <SubmitButton className="sm:w-auto">{t("ui_new.edit_device.save")}</SubmitButton>
        </form>
        {confirming && <p className="text-sm text-alarm-text">{t("ui_new.user_states.remove_confirm")}</p>}
        <div className="flex flex-col gap-2 sm:flex-row">
            <PrimaryButton status="error" filled={confirming} disabled={remove.isPending}
                           onClick={() => confirming ? remove.mutate({params: {path: {id: device.id}}}) : setConfirming(true)}>
                {t(confirming ? "ui_new.remove_device.confirm_button" : "ui_new.user_states.remove")}
            </PrimaryButton>
            {confirming && <PrimaryButton status="warning" onClick={() => setConfirming(false)}>{t("ui_new.remove_device.cancel")}</PrimaryButton>}
        </div>
    </div>;
};

/** "At home" and "On holiday" belong to the controller; the original app does not let anybody remove them either. */
const isBuiltIn = (device: Device): boolean => Boolean((device.tags as {internalStateId?: string} | undefined)?.internalStateId);

/** A state of the user's own with its switch. */
export const UserStateRow = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const [editing, setEditing] = useState(false);
    const {canSwitch, on, turn, pending} = useSwitch(userStateCommand(device));
    return <li className="px-4">
        <div className="flex min-h-17 items-center gap-2 py-2">
            <span className="min-w-0 flex-1 text-lg font-medium wrap-break-word">{device.config.name}</span>
            {!isBuiltIn(device) && <button type="button" aria-expanded={editing} aria-label={t("ui_new.user_states.edit", {name: device.config.name})}
                                           className="grid size-11 shrink-0 place-items-center rounded-xl text-ink-soft hover:bg-surface-soft" onClick={() => setEditing(!editing)}>
                <Pencil size={18}/>
            </button>}
            <Switch label={t("ui_new.switching.label", {name: device.config.name})} checked={on} disabled={!canSwitch || pending} onChange={turn}/>
        </div>
        {editing && <EditUserState device={device} onDone={() => setEditing(false)}/>}
    </li>;
};
