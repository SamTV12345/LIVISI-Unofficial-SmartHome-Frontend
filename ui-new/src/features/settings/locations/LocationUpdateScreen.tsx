import {PageComponent} from "@/components/ui/PageComponent";
import {locationTypeSelectClassName} from "@/features/settings/locations/AddLocationForm";
import {DEFAULT_LOCATION_TYPE, LOCATION_TYPES} from "@/features/settings/locations/locationTypes";
import {PageBox} from "@/components/ui/PageBox";
import {useParams} from "react-router-dom";
import {Suspense, useState} from "react";
import {LocationResponse} from "@/models/Location";
import {Device} from "@/models/Device";
import {patchAllThings, useAllThings} from "@/app/allThings";
import { Input } from "@/components/ui/TextInput";
import {TYPES} from "@/lib/FieldConstants";
import {DeviceDecider} from "@/features/devices/DeviceDecider";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {useTranslation} from "react-i18next";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {useNavigate} from "react-router-dom";

const locationQueryKey = (id: string) =>
    apiQueryClient.queryOptions("get", "/location/{id}", {params: {path: {id}}}).queryKey;

const LocationForm = ({location}: {location: LocationResponse}) => {
    const navigate = useNavigate();
    const allThings = useAllThings();
    const {t} = useTranslation();
    // The name the user typed; empty until the first edit.
    const [nameDraft, setName] = useState<string | undefined>(undefined);
    const name = nameDraft ?? location.config.name;
    const [typeDraft, setType] = useState<string | undefined>(undefined);
    const type = typeDraft ?? (location.config as {type?: string}).type ?? DEFAULT_LOCATION_TYPE;

    const devices = (location.devices ?? [])
        .map((deviceId) => allThings.devices[deviceId])
        .filter((device): device is Device => device !== undefined && TYPES.includes(device.type));

    const save = apiQueryClient.useMutation("put", "/location/{id}");
    const remove = apiQueryClient.useMutation("delete", "/location/{id}", {
        onSuccess: () => {
            patchAllThings((current) => ({
                ...current,
                locations: current.locations.filter((entry) => entry.id !== location.id)
            }));
            navigate("/settings/deviceLocations");
        }
    });

    const saveLocation = () => {
        const updated = {...location, config: {...location.config, name, type}};
        save.mutate({params: {path: {id: location.id}}, body: updated}, {
            onSuccess: () => {
                queryClient.setQueryData(locationQueryKey(location.id), updated);
                patchAllThings((current) => ({
                    ...current,
                    locations: current.locations.map((entry) => entry.id === location.id ? updated : entry)
                }));
                setName(undefined);
                setType(undefined);
            }
        });
    };

    return <PageComponent title={location.config.name || t("ui_new.location_update.edit_title")} to="/settings/deviceLocations">
        <div className="space-y-4 p-4 md:p-6">
            <PageBox variant="gray" title={t("ui_new.location_update.rename_title")}/>
                <PageBox title="">
                    <Input value={name} onChange={(event) => setName(event.target.value)}/>
                    <label className="mt-3 block text-xs font-medium text-slate-700">
                        {t("ui_new.locations.type_label")}
                        <select className={locationTypeSelectClassName} value={type} onChange={(event) => setType(event.target.value)}>
                            {LOCATION_TYPES.map((entry) => <option key={entry} value={entry}>{t(`ui_new.location_types.${entry}`)}</option>)}
                        </select>
                    </label>
                </PageBox>
            <PageBox title={t("ui_new.location_update.devices_in_area")}>
                <div className="sm:grid-cols-1 grid grid-cols-2 gap-3">{
                    devices.map(v=>{
                        return <DeviceDecider device={v} key={v.id}/>
                    })
                }</div>
            </PageBox>
            <div className="flex flex-col gap-5 pt-2">
                <PrimaryButton onClick={saveLocation}>{t('SaveChangesButtonCaption')}</PrimaryButton>
                <PrimaryButton status="error" onClick={() => remove.mutate({params: {path: {id: location.id}}})}>{t('DeleteLocationButtonTag')}</PrimaryButton>
            </div>
        </div>
    </PageComponent>
};

const LocationUpdateScreenContent = () => {
    const params = useParams<{ id: string }>();
    const {t} = useTranslation();
    const locationId = params.id;

    if (!locationId) {
        return <PageComponent title={t("ui_new.location_update.edit_title")} to="/settings/deviceLocations">
            <div className="space-y-4 p-4 md:p-6">
                <div className="rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-700">{t("ui_new.location_update.location_id_missing")}</div>
            </div>
        </PageComponent>;
    }

    return <LoadedLocation locationId={locationId}/>;
};

const LoadedLocation = ({locationId}: {locationId: string}) => {
    const {data: location} = apiQueryClient.useSuspenseQuery("get", "/location/{id}", {
        params: {path: {id: locationId}}
    });
    return <LocationForm location={location as LocationResponse}/>;
};

export const LocationUpdateScreen = () => {
    return (
        <Suspense fallback={<PageSkeleton cards={4}/>}>
            <LocationUpdateScreenContent/>
        </Suspense>
    );
};
