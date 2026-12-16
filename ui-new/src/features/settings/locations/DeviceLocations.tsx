import {PageComponent} from "@/components/ui/PageComponent";
import {useAllThings} from "@/app/allThings";
import {PageBox} from "@/components/ui/PageBox";
import {LocationResponse} from "@/models/Location";
import {TYPES} from "@/lib/FieldConstants";
import {Plus} from "lucide-react";
import {Suspense, useState} from "react";
import {PortalDialog} from "@/components/ui/PortalDialog";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {useTranslation} from "react-i18next";
import {AddLocationForm} from "@/features/settings/locations/AddLocationForm";

const DeviceLocationsContent = () => {
    const allthings = useAllThings();
    const [deviceDialogOpen, setDeviceDialogOpen] = useState(false);
    const {t} = useTranslation();
    const {data: locationsResponse} = apiQueryClient.useSuspenseQuery("get", "/location");
    const locations = (locationsResponse as LocationResponse[] | undefined) ?? [];

    const formatTitle = (locationResponse: LocationResponse) => {
        let filteredDevices: string[] = []
        if (locationResponse.devices !== undefined){
            filteredDevices = locationResponse.devices?.filter(v=>{
                return TYPES.includes(allthings?.devices[v].type!)
            })
        }
        return `${locationResponse.config.name}  (${filteredDevices.length})`
    };


    const AddDialogComponent = () => {
        return <PortalDialog setDeviceDialogOpen={setDeviceDialogOpen} deviceDialogOpen={deviceDialogOpen} title={t("ui_new.locations.add_title")} description={t("ui_new.locations.add_description")}>
            <AddLocationForm onCreated={() => setDeviceDialogOpen(false)}/>
        </PortalDialog>
    };

    return <PageComponent title={t("ui_new.locations.page_title")} to="/settings" actionButton={<button onClick={()=>{
        setDeviceDialogOpen(true)
    }}>
        <Plus/>
    </button>}>
        <div className="space-y-4 p-4 md:p-6">
            {
                locations.map((v)=> {
                    return <PageBox key={v.id} title={formatTitle(v)} to={"/settings/deviceLocations/"+v.id}/>
                })
            }
            <AddDialogComponent/>
        </div>
    </PageComponent>
};

export const DeviceLocations = () => {
    return (
        <Suspense fallback={<PageSkeleton cards={5}/>}>
            <DeviceLocationsContent/>
        </Suspense>
    );
};
