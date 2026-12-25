import {useState} from "react";
import {useTranslation} from "react-i18next";
import {FIELD} from "@/components/ui/TextInput";
import {iconOfUse} from "@/features/devices/deviceUseIcons";
import {readUse, useValueOf} from "@/features/devices/editDevice";
import {catalogLanguage} from "@/features/devices/wizard/catalog";
import {inclusionEntryOf, labelOf} from "@/features/devices/wizard/inclusion";
import {useInclusionData} from "@/features/devices/wizard/useInclusionData";
import {cn} from "@/lib/utils";
import type {Device} from "@/models/Device";

/** What the device is used for, with the picture it gets. Only there when, as in the original app, there is a choice. */
export const UseSelect = ({device, initial}: {device: Device, initial: string}) => {
    const {t, i18n} = useTranslation();
    const data = useInclusionData();
    const [value, setValue] = useState(initial);
    const entry = data && inclusionEntryOf(data, device);
    const uses = entry?.uses ?? [];
    const values = uses.flatMap((use) => use.types.map((type) => useValueOf({type: type.id, typeCategory: use.id})));
    if (!data || values.length < 2) {
        return null;
    }
    const language = catalogLanguage(i18n.language);
    const Icon = iconOfUse(readUse(value) ?? {});
    return <label className="flex flex-col gap-1 text-sm text-ink-soft">
        {t("ui_new.edit_device.use")}
        <span className="flex items-center gap-3">
            <select name="use" value={value} onChange={(event) => setValue(event.target.value)} className={cn(FIELD, "min-w-0 flex-1 text-base")}>
                {!values.includes(initial) && <option value={initial}>{t("ui_new.edit_device.use_unset")}</option>}
                {uses.map((use) => <optgroup key={use.id} label={labelOf(data, entry, use.id, language)}>
                    {use.types.map((type) => <option key={type.id} value={useValueOf({type: type.id, typeCategory: use.id})}>
                        {labelOf(data, entry, type.id, language)}
                    </option>)}
                </optgroup>)}
            </select>
            {Icon && <Icon size={22} strokeWidth={1.8} aria-hidden className="shrink-0"/>}
        </span>
    </label>;
};
