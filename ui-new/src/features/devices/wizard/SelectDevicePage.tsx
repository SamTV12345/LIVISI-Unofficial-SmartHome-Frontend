import {useState} from "react";
import {Link} from "react-router-dom";
import {ChevronDown, ChevronRight} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernSection} from "@/components/ui/ModernSurface";
import {categoriesOf} from "@/features/devices/wizard/catalog";
import {useCatalog} from "@/features/devices/wizard/useCatalog";

/** First step of "Add device", like `/selectDeviceCategory` in the original app: pick a category, then the device. */
export const SelectDevicePage = () => {
    const {t} = useTranslation();
    const {catalog, language} = useCatalog();
    const [open, setOpen] = useState<string | undefined>(undefined);
    const categories = catalog ? categoriesOf(catalog, language) : [];

    return <PageComponent title={t("ui_new.device_wizard.page_title")} to="/devices">
        <div className="space-y-5">
            <ModernSection
                title={open ? t("ui_new.device_wizard.select_device") : t("ui_new.device_wizard.select_category")}
                description={open ? t("ui_new.device_wizard.what_type") : t("ui_new.device_wizard.select_category_hint")}
            >
                <ul className="divide-y divide-line rounded-xl border border-line bg-surface">
                    {categories.map((category) => {
                        const expanded = open === category.name;
                        return <li key={category.name}>
                            <button
                                type="button"
                                aria-expanded={expanded}
                                className="flex w-full items-center justify-between px-4 py-3 text-left text-sm font-semibold uppercase text-ink"
                                onClick={() => setOpen(expanded ? undefined : category.name)}
                            >
                                {category.name}
                                {expanded ? <ChevronDown size={16}/> : <ChevronRight size={16}/>}
                            </button>
                            {expanded && <ul className="bg-surface-soft">
                                {category.devices.map((device) => <li key={device.id}>
                                    <Link
                                        to={`/devices/add/${device.id}`}
                                        className="block px-6 py-3 hover:bg-surface-soft"
                                    >
                                        <div className="text-sm font-medium text-ink">{device[language].name}</div>
                                        <div className="text-xs text-ink-soft">{device[language].manufacturer}</div>
                                    </Link>
                                </li>)}
                            </ul>}
                        </li>;
                    })}
                </ul>
                <div className="mt-4 text-sm">
                    <Link to="/devices/add/search" className="font-medium text-brand-text underline">{t("ui_new.device_wizard.search_without_selection")}</Link>
                </div>
            </ModernSection>
        </div>
    </PageComponent>;
};
