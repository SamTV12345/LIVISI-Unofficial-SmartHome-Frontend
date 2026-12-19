import {useEffect, useState} from "react";
import {useTranslation} from "react-i18next";
import {type CatalogEntry, type CatalogLanguage, catalogLanguage, loadCatalog} from "@/features/devices/wizard/catalog";

/** The device list of the original app in the language of the page; `undefined` while it loads. */
export const useCatalog = (): {catalog: CatalogEntry[] | undefined, language: CatalogLanguage} => {
    const {i18n} = useTranslation();
    const [catalog, setCatalog] = useState<CatalogEntry[] | undefined>(undefined);
    useEffect(() => {
        let active = true;
        void loadCatalog().then((entries) => {
            if (active) {
                setCatalog(entries);
            }
        });
        return () => {
            active = false;
        };
    }, []);
    return {catalog, language: catalogLanguage(i18n.language)};
};

export const useCatalogEntry = (id: string | undefined) => {
    const {catalog, language} = useCatalog();
    return {entry: catalog?.find((candidate) => candidate.id === id), language, loading: catalog === undefined};
};
