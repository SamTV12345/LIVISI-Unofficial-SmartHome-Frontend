import {type FormEvent, useState} from "react";
import {useTranslation} from "react-i18next";
import {Choice, ChoiceGroup, ChoiceList} from "@/components/ui/ChoiceList";
import {ModernSection} from "@/components/ui/ModernSurface";
import {Notice} from "@/components/ui/Notice";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {invalidateAllThings, useAllThings} from "@/app/allThings";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {newActionId} from "@/lib/api/controllerAction";
import {buildNewLocation, DEFAULT_LOCATION_TYPE, LOCATION_TYPES} from "@/features/settings/locations/locationTypes";

type NewLocationProps = {type: string, onCancel: () => void, onCreated: (id: string) => void};

const NewLocation = ({type, onCancel, onCreated}: NewLocationProps) => {
    const {t} = useTranslation();
    const locations = useAllThings().locations ?? [];
    const create = apiQueryClient.useMutation("post", "/location");
    const [name, setName] = useState(t(`ui_new.location_types.${type}`));
    const [duplicate, setDuplicate] = useState(false);

    const submit = (event: FormEvent) => {
        event.preventDefault();
        const wanted = name.trim();
        if (locations.some((location) => location.config.name === wanted)) {
            setDuplicate(true);
            return;
        }
        const id = newActionId();
        create.mutate({body: {...buildNewLocation(wanted, type), id}}, {
            onSuccess: () => {
                void invalidateAllThings();
                onCreated(id);
            }
        });
    };

    return <ModernSection title={t("ui_new.add_device.location_add")}>
        <form className="space-y-4" onSubmit={submit}>
            <label className="block text-sm font-medium text-ink">
                {t("ui_new.add_device.location_name")}
                <Input className="mt-2" value={name} maxLength={64} onChange={(event) => {
                    setName(event.target.value);
                    setDuplicate(false);
                }}/>
            </label>
            {duplicate && <Notice tone="alarm">{t("ui_new.add_device.location_duplicate")}</Notice>}
            {create.isError && <Notice tone="alarm">{t("ui_new.add_device.location_failed")}</Notice>}
            <div className="flex flex-col gap-2 sm:flex-row">
                <PrimaryButton type="submit" filled disabled={!name.trim() || create.isPending}>{t("ui_new.add_device.ok")}</PrimaryButton>
                <PrimaryButton onClick={onCancel}>{t("ui_new.add_device.cancel")}</PrimaryButton>
            </div>
        </form>
    </ModernSection>;
};

/** "Where is your device?": one of the rooms, or a new one that is created on the way. */
export const LocationStep = ({onSelect}: {onSelect: (locationId: string) => void}) => {
    const {t, i18n} = useTranslation();
    const locations = useAllThings().locations ?? [];
    const [adding, setAdding] = useState(false);
    const [newType, setNewType] = useState<string | undefined>(undefined);
    const byLabel = (a: {label: string}, b: {label: string}) => a.label.localeCompare(b.label, i18n.language, {sensitivity: "base"});
    const typeChoice = (id: string) => ({id, label: t(`ui_new.location_types.${id}`)});

    if (newType) {
        return <NewLocation type={newType} onCancel={() => setNewType(undefined)} onCreated={onSelect}/>;
    }

    return <ModernSection title={t("ui_new.add_device.location_question")}>
        <div className="space-y-4">
            {locations.length === 0
                ? <p className="text-sm text-ink-soft">{t("ui_new.add_device.location_none")}</p>
                : <ChoiceList>
                    {locations.map((location) => ({id: location.id, label: location.config.name})).sort(byLabel)
                        .map(({id, label}) => <Choice key={id} label={label} onSelect={() => onSelect(id)}/>)}
                </ChoiceList>}
            <ChoiceList>
                <ChoiceGroup label={t("ui_new.add_device.location_add")} open={adding} onToggle={() => setAdding(!adding)}>
                    {[...LOCATION_TYPES.filter((id) => id !== DEFAULT_LOCATION_TYPE).map(typeChoice).sort(byLabel), typeChoice(DEFAULT_LOCATION_TYPE)]
                        .map(({id, label}) => <Choice key={id} label={label} onSelect={() => setNewType(id)}/>)}
                </ChoiceGroup>
            </ChoiceList>
        </div>
    </ModernSection>;
};
