import {useActionState} from "react";
import {useTranslation} from "react-i18next";
import {invalidateAllThings} from "@/app/allThings";
import {SubmitButton} from "@/components/ui/SubmitButton";
import {Input} from "@/components/ui/TextInput";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {newActionId} from "@/lib/api/controllerAction";

/** A state is a device that only exists in the controller; this is all the original app sends for it. */
export const buildUserState = (id: string, name: string) => ({
    id, serialNumber: id, manufacturer: "RWE", type: "VariableActuator", version: "2.0", product: "VariableActuator.RWE",
    config: {name: name.trim(), protocolId: "Virtual"}
});

export const NewUserState = () => {
    const {t} = useTranslation();
    const create = apiQueryClient.useMutation("post", "/device", {meta: {failed: t("ui_new.user_states.create_failed")}});
    // The state is what was typed when it failed, so that nobody has to type it again.
    const [failed, submit] = useActionState<string | undefined, FormData>(async (_previous, form) => {
        const name = String(form.get("name"));
        if (!name.trim()) return undefined;
        try {
            await create.mutateAsync({body: buildUserState(newActionId(), name)});
        } catch {
            return name;
        }
        await invalidateAllThings();
        return undefined;
    }, undefined);

    return <form action={submit} aria-label={t("ui_new.user_states.new")} className="flex flex-col gap-3 rounded-2xl bg-surface p-5 sm:flex-row sm:items-end">
        <label className="flex min-w-0 flex-1 flex-col gap-1 text-sm text-ink-soft">
            {t("ui_new.user_states.name")}
            <Input key={failed} name="name" defaultValue={failed} required maxLength={64} pattern=".*\S.*"/>
        </label>
        <SubmitButton className="sm:w-auto">{t("ui_new.user_states.create")}</SubmitButton>
    </form>;
};
