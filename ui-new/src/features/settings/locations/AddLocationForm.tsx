import {useState} from "react";
import {useTranslation} from "react-i18next";
import {Input} from "@/components/ui/TextInput";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";
import {invalidateAllThings, patchAllThings} from "@/app/allThings";
import type {LocationResponse} from "@/models/Location";
import {
    buildNewLocation,
    DEFAULT_LOCATION_TYPE,
    isLocationNameValid
} from "@/features/settings/locations/locationTypes";
import {LocationTypeSelect} from "@/features/settings/locations/LocationTypeSelect";

/** Creates a room with a name and a type. */
export const AddLocationForm = ({onCreated}: {onCreated: () => void}) => {
    const {t} = useTranslation();
    const [name, setName] = useState("");
    const [type, setType] = useState<string>(DEFAULT_LOCATION_TYPE);
    const create = apiQueryClient.useMutation("post", "/location", {
        onSuccess: (created) => {
            const location = created as unknown as LocationResponse;
            patchAllThings((current) => ({...current, locations: [...current.locations, {...location, devices: location.devices ?? []}]}));
            void queryClient.invalidateQueries({queryKey: apiQueryClient.queryOptions("get", "/location").queryKey});
            void invalidateAllThings();
            setName("");
            onCreated();
        }
    });

    return <div className="mt-4 space-y-3">
        <label className="block text-xs font-medium text-slate-700">
            {t("ui_new.locations.add_name")}
            <Input value={name} onChange={(event) => setName(event.target.value)}/>
        </label>
        <label className="block text-xs font-medium text-slate-700">
            {t("ui_new.locations.add_type")}
            <LocationTypeSelect value={type} onChange={setType}/>
        </label>
        {create.isError && <p className="text-sm text-red-700" role="alert">{t("ui_new.locations.add_failed")}</p>}
        <PrimaryButton status="success" filled disabled={create.isPending || !isLocationNameValid(name)}
                       onClick={() => create.mutate({body: buildNewLocation(name, type)})}>
            {t("ui_new.locations.add_save")}
        </PrimaryButton>
    </div>;
};
