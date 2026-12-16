import {useTranslation} from "react-i18next";
import {LOCATION_TYPES} from "@/features/settings/locations/locationTypes";

const selectClassName = "mt-1 w-full rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm text-slate-900";

/** Drop-down with the room types the controller knows. */
export const LocationTypeSelect = ({value, onChange}: {value: string, onChange: (type: string) => void}) => {
    const {t} = useTranslation();
    return <select className={selectClassName} value={value} onChange={(event) => onChange(event.target.value)}>
        {LOCATION_TYPES.map((entry) => <option key={entry} value={entry}>{t(`ui_new.location_types.${entry}`)}</option>)}
    </select>;
};
