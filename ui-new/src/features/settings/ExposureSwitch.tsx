import {useState} from "react";
import {useTranslation} from "react-i18next";
import {Power} from "lucide-react";
import {ModernSection} from "@/components/ui/ModernSurface";
import {Switch} from "@/components/ui/Switch";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";

type ExposureSwitchProps = {
    /** As the gateway knows it, e.g. `matter`. */
    protocol: string,
    /** What a person calls it. */
    name: string,
    active: boolean,
    onSwitched: (active: boolean) => void
};

/** Switches a bridge to another ecosystem on or off. */
export const ExposureSwitch = ({protocol, name, active, onSwitched}: ExposureSwitchProps) => {
    const {t} = useTranslation();
    const [failed, setFailed] = useState(false);
    const path = {params: {path: {protocol}}};
    const change = apiQueryClient.useMutation("put", "/exposure/{protocol}", {
        onSuccess: async ({enabled}) => {
            setFailed(false);
            await queryClient.invalidateQueries({queryKey: apiQueryClient.queryOptions("get", "/exposure/{protocol}", path).queryKey});
            onSwitched(enabled);
        },
        onError: () => setFailed(true)
    });

    return <ModernSection title={t("ui_new.exposure_switch.title", {name})} icon={<Power size={16}/>}>
        <div className="flex items-center justify-between gap-4">
            <p className="text-sm text-gray-800 dark:text-slate-200">
                {t(active ? "ui_new.exposure_switch.hint_on" : "ui_new.exposure_switch.hint_off", {name})}
            </p>
            <Switch
                label={t("ui_new.exposure_switch.label", {name})}
                checked={active}
                disabled={change.isPending}
                onChange={(enabled) => change.mutate({...path, body: {enabled}})}
            />
        </div>
        {failed && <p role="alert" className="mt-3 text-sm text-red-600">{t("ui_new.exposure_switch.failed", {name})}</p>}
    </ModernSection>;
};
