import {PageComponent} from "@/components/ui/PageComponent";
import {LocationTypeSelect} from "@/features/settings/locations/LocationTypeSelect";
import {DEFAULT_LOCATION_TYPE} from "@/features/settings/locations/locationTypes";
import {PageBox} from "@/components/ui/PageBox";
import {Link, useNavigate, useParams} from "react-router-dom";
import {Suspense, useState} from "react";
import {LocationResponse} from "@/models/Location";
import {patchAllThings, useAllThings} from "@/app/allThings";
import { Input } from "@/components/ui/TextInput";
import {deviceLink} from "@/features/devices/useSelectedDevice";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {useTranslation} from "react-i18next";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {devicesOfLocation} from "@/features/devices/devicesOfLocation";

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

    const devices = devicesOfLocation(allThings.devices, location.devices);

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
        <div className="space-y-4">
            <PageBox variant="gray" title={t("ui_new.location_update.rename_title")}/>
                <PageBox title="">
                    <Input value={name} onChange={(event) => setName(event.target.value)}/>
                    <label className="mt-3 block text-xs font-medium text-ink">
                        {t("ui_new.locations.type_label")}
                        <LocationTypeSelect value={type} onChange={setType}/>
                    </label>
                </PageBox>
            <PageBox title={t("ui_new.location_update.devices_in_area")}>
                <ul className="divide-y">
                    {devices.map((device) => <li key={device.id}>
                        <Link to={deviceLink(device.id)} className="flex min-h-12 items-center font-semibold hover:underline">{device.config.name}</Link>
                    </li>)}
                </ul>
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
            <div className="space-y-4">
                <div className="rounded-lg border border-alarm bg-alarm p-4 text-sm text-alarm-text">{t("ui_new.location_update.location_id_missing")}</div>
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
