import {useTranslation} from "react-i18next";
import {DeviceBoard} from "@/features/devices/DeviceBoard";
import {groupByCategory} from "@/features/devices/deviceModel";
import {catalogLanguage} from "@/features/devices/wizard/catalog";
import {categoryIdsOf} from "@/features/devices/wizard/inclusion";
import {useInclusionData} from "@/features/devices/wizard/useInclusionData";
import type {Device} from "@/models/Device";

/** The devices under the categories of the original app, which follow from what each device is used for. */
export const CategoryBoard = ({devices}: {devices: Device[]}) => {
    const {t, i18n} = useTranslation();
    const data = useInclusionData();
    if (!data) {
        return null;
    }
    const language = catalogLanguage(i18n.language);
    const groups = groupByCategory(devices, (device) => categoryIdsOf(data, device), (id) => data.categories[id]?.[language] ?? id);
    return <DeviceBoard showRoom groups={groups} heading={({name}) => name ?? t("ui_new.devices.no_category")}/>;
};
