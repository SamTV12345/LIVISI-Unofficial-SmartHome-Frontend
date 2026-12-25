import {Suspense, useState} from "react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {PageBox} from "@/components/ui/PageBox";
import {Input} from "@/components/ui/TextInput";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";
import {HomeLocation} from "@/features/settings/general/HomeLocation";
import {
    type HomeSetupConfig,
    isHomeSetupChanged,
    isHomeSetupValid,
    parseCount
} from "@/features/settings/general/homeSetup";

const GeneralPageContent = () => {
    const {t} = useTranslation();
    const {data} = apiQueryClient.useSuspenseQuery("get", "/home/setup");
    const stored: {id?: string | null, config: HomeSetupConfig} = data;
    const [draft, setDraft] = useState<HomeSetupConfig | undefined>(undefined);
    const [saved, setSaved] = useState(false);
    const config = draft ?? stored.config;
    const edit = (change: Partial<HomeSetupConfig>) => {
        setSaved(false);
        setDraft({...config, ...change});
    };
    const save = apiQueryClient.useMutation("put", "/home/setup", {
        meta: {failed: t("ui_new.general.failed")},
        onSuccess: () => {
            queryClient.setQueryData(apiQueryClient.queryOptions("get", "/home/setup").queryKey, {...stored, config});
            setDraft(undefined);
            setSaved(true);
        }
    });
    const field = (label: string, value: string | number, onChange: (text: string) => void) =>
        <label className="block text-xs font-medium text-ink">{label}
            <Input value={value} onChange={(event) => onChange(event.target.value)}/>
        </label>;

    return <PageComponent title={t("ui_new.general.page_title")} to="/settings">
        <div className="space-y-4">
            <PageBox title={t("ui_new.general.home_title")} description={t("ui_new.general.home_description")} variant="gray"/>
            <PageBox>
                <div className="space-y-3 p-2">
                    {field(t("ui_new.general.name"), config.name, (text) => edit({name: text}))}
                    {field(t("ui_new.general.country"), config.country, (text) => edit({country: text}))}
                    {field(t("ui_new.general.post_code"), config.postCode, (text) => edit({postCode: text}))}
                    {field(t("ui_new.general.household_type"), config.householdType, (text) => edit({householdType: text}))}
                    {field(t("ui_new.general.living_area"), config.livingArea, (text) => edit({livingArea: parseCount(text)}))}
                    {field(t("ui_new.general.floors"), config.numberOfFloors, (text) => edit({numberOfFloors: parseCount(text)}))}
                    {field(t("ui_new.general.persons"), config.numberOfPersons, (text) => edit({numberOfPersons: parseCount(text)}))}
                    <HomeLocation value={config.geoLocation} onChange={(geoLocation) => edit({geoLocation})}/>
                    {saved && <p className="text-sm text-ok-ink" role="status">{t("ui_new.general.saved")}</p>}
                    <PrimaryButton status="success" filled
                                   disabled={save.isPending || !isHomeSetupValid(stored.config, config) || !isHomeSetupChanged(stored.config, config)}
                                   onClick={() => save.mutate({body: {...stored, config}})}>
                        {t("ui_new.general.save")}
                    </PrimaryButton>
                </div>
            </PageBox>
        </div>
    </PageComponent>;
};

export const GeneralPage = () => <Suspense fallback={<PageSkeleton cards={2}/>}><GeneralPageContent/></Suspense>;
