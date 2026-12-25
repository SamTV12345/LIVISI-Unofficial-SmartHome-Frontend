import {type FormEvent, useEffect, useRef, useState} from "react";
import {useNavigate, useSearchParams} from "react-router-dom";
import {CheckCircle2, Loader2} from "lucide-react";
import {useTranslation} from "react-i18next";
import {Choice, ChoiceGroup, ChoiceList} from "@/components/ui/ChoiceList";
import {ModernSection} from "@/components/ui/ModernSurface";
import {Notice} from "@/components/ui/Notice";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {invalidateAllThings, useAllThings, useAllThingsSelect} from "@/app/allThings";
import {reasonOf} from "@/lib/api/failure";
import {ApiError, apiQueryClient} from "@/lib/api/openapiClient";
import type {DetectedDevice} from "@/features/devices/discovery/discoveryEvents";
import {LocationStep} from "@/features/devices/discovery/LocationStep";
import {useInclusionOutcome} from "@/features/devices/discovery/useInclusionOutcome";
import type {CatalogLanguage} from "@/features/devices/wizard/catalog";
import {iconOfUse} from "@/features/devices/deviceUseIcons";
import type {DevicePatch} from "@/features/devices/pluginPages/pluginForm";
import {categoriesOfUse, type InclusionData, inclusionEntryOf, labelOf, onlyUseOf, pageIn, pagesBefore} from "@/features/devices/wizard/inclusion";
import {CatalogPageView} from "@/features/devices/wizard/CatalogPageView";

type Use = {type: string, typeCategory: string};

type DeviceInclusionProps = {
    device: DetectedDevice,
    data: InclusionData,
    language: CatalogLanguage,
    deviceName: string,
    /** Back to the search from the start, after the device could not be included. */
    onFailed: () => void,
    onAddAnother: () => void
};

const isWrongKey = (error: unknown) => error instanceof ApiError && error.responseText.includes("InvalidDeviceKey");

/** The controller names two limits the original app has texts for. */
const failureText = (error: unknown) => {
    const answer = error instanceof ApiError ? error.responseText : "";
    if (answer.includes("ChannelLinkCountExceeded")) {
        return "ui_new.add_device.failed_thermostats";
    }
    return /errorcode\W+3005\b|TooManyRouters/.test(answer) ? "ui_new.add_device.failed_limit" : "ui_new.add_device.failed_hint";
};

const NameStep = ({initial, locationId, onSubmit}: {initial: string, locationId: string, onSubmit: (name: string) => void}) => {
    const {t} = useTranslation();
    const [name, setName] = useState(initial);
    const taken = useAllThingsSelect((allThings) => Object.values(allThings.devices ?? {})
        .some((device) => device.location === "/location/" + locationId && device.config?.name === name.trim()));

    const submit = (event: FormEvent) => {
        event.preventDefault();
        onSubmit(name.trim());
    };

    return <ModernSection title={t("ui_new.add_device.name")}>
        <form className="space-y-4" onSubmit={submit}>
            <label className="block text-sm font-medium text-ink">
                {t("ui_new.add_device.name_hint")}
                <Input className="mt-2" value={name} maxLength={64} onChange={(event) => setName(event.target.value)}/>
            </label>
            {taken && <Notice tone="warn">{t("ui_new.add_device.name_taken")}</Notice>}
            <PrimaryButton type="submit" filled disabled={!name.trim()}>{t("ui_new.add_device.ok")}</PrimaryButton>
        </form>
    </ModernSection>;
};

/**
 * Adding a found device in the order of the original app: the pages of its plugin, room, use and name, then
 * the controller includes it, then the plugin's pages about mounting and testing it, then "Successful".
 */
export const DeviceInclusion = ({device, data, language, deviceName, onFailed, onAddAnother}: DeviceInclusionProps) => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const [searchParams, setSearchParams] = useSearchParams();
    const entry = inclusionEntryOf(data, device);
    const known = useAllThingsSelect((allThings) => device.id in (allThings.devices ?? {}));
    const devices = useAllThings().devices ?? {};
    const update = apiQueryClient.useMutation("put", "/device/{id}", {meta: {failed: false}});
    const create = apiQueryClient.useMutation("post", "/device", {meta: {failed: false}});

    const [locationId, setLocationId] = useState((device.location as string | undefined)?.replace("/location/", "") ?? "");
    const [use, setUse] = useState<Use | undefined>(onlyUseOf(entry));
    const [openUse, setOpenUse] = useState<string | undefined>(entry?.uses.length === 1 ? entry.uses[0].id : undefined);
    const [name, setName] = useState<string | undefined>(undefined);
    /** How often the device was saved; what the controller refuses may be corrected and sent again. */
    const [attempt, setAttempt] = useState(0);
    const saving = attempt > 0;
    const [afterIndex, setAfterIndex] = useState(0);
    // What the plugin's pages add; a ref, because the last of them saves in the same moment.
    const patch = useRef<DevicePatch>({config: entry?.config, tags: entry?.tags});
    const outcome = useInclusionOutcome(device, attempt);
    const error = create.error ?? update.error;
    const included = saving && outcome === "included";
    const failed = saving && !included && (error !== null || outcome !== undefined);

    useEffect(() => {
        if (included) {
            void invalidateAllThings();
        }
    }, [included]);

    const roomHasClimate = Object.values(devices).some((other) => other.type === "VRCC" && other.location === "/location/" + locationId);
    const pages = pagesBefore(entry, roomHasClimate);
    // The step is part of the address, so the browser's way back leads to the previous step.
    const index = Math.min(Number(searchParams.get("step") ?? "0") || 0, pages.length - 1);
    const page = pages[index];

    const save = (finalName: string) => {
        setAttempt(attempt + 1);
        const {config, volatile, tags} = patch.current;
        const allTags = {...device.tags, ...tags, ...use};
        const body = {
            ...device,
            ...(locationId ? {location: "/location/" + locationId} : {}),
            ...(Object.keys(allTags).length > 0 ? {tags: allTags} : {}),
            ...(volatile ? {volatile: {...device.volatile as object | undefined, ...volatile}} : {}),
            config: {...device.config, ...config, name: finalName}
        };
        // Like the original app: a device the controller does not know yet is added, a known one is updated.
        if (known) {
            update.mutate({params: {path: {id: device.id}}, body});
        } else {
            create.mutate({body});
        }
    };
    const addToDevice = ({config, volatile, tags}: DevicePatch) => {
        const current = patch.current;
        patch.current = {
            config: {...current.config, ...config},
            ...(volatile || current.volatile ? {volatile: {...current.volatile, ...volatile}} : {}),
            tags: {...current.tags, ...tags}
        };
    };
    const next = (finalName = name ?? "") => {
        if (index >= pages.length - 1) {
            save(finalName);
        } else {
            setSearchParams({step: String(index + 1)});
        }
    };

    // A wrong PIN or key leads back to the page it was entered on, as long as that was the last one.
    const refused = failed && "custom" in page && (
        (page.custom === "devicePin" && outcome === "failed") || (page.custom === "encryptionKey" && isWrongKey(error)));

    if (failed && !refused) {
        return <PageComponent title={t("ui_new.add_device.failed_title")}>
            <section className="space-y-4 rounded-2xl bg-surface p-5 md:p-6">
                <Notice tone="alarm">
                    <p>{t(failureText(error))}</p>
                    {error !== null && <p className="mt-2 text-sm whitespace-pre-line">{reasonOf(error)}</p>}
                </Notice>
                <PrimaryButton filled onClick={onFailed}>{t("ui_new.add_device.ok")}</PrimaryButton>
            </section>
        </PageComponent>;
    }

    if (included) {
        const after = entry?.after[afterIndex];
        if (after && !("framework" in after)) {
            return <PageComponent title={deviceName}>
                <CatalogPageView
                    key={afterIndex}
                    page={pageIn(after, language)}
                    deviceId={device.id}
                    refused={false}
                    onChange={addToDevice}
                    onNext={(pages = 1) => setAfterIndex(afterIndex + pages)}
                    onFinish={() => setAfterIndex(entry?.after.length ?? 0)}
                />
            </PageComponent>;
        }
        const UseIcon = iconOfUse(use ?? {});
        const categories = categoriesOfUse(data, entry, use ?? {}, language);
        return <PageComponent title={t("ui_new.add_device.finished_title")}>
            <section className="space-y-5 rounded-2xl bg-surface p-5 md:p-6" role="status">
                <div className="flex flex-col items-center gap-3 text-center">
                    <CheckCircle2 className="size-16 text-brand-text" strokeWidth={1.6} aria-hidden/>
                    {UseIcon && use && <p className="flex items-center gap-2 font-semibold">
                        <UseIcon size={22} strokeWidth={1.8} aria-hidden/>{labelOf(data, entry, use.type, language)}
                    </p>}
                    <p>{t(`ui_new.add_device.finished_${Math.min(categories.length, 2)}`)}</p>
                    {categories.length > 0 && <ul className="font-semibold">{categories.map((category) => <li key={category}>{category}</li>)}</ul>}
                </div>
                <div className="flex flex-col gap-2 sm:flex-row">
                    <PrimaryButton filled onClick={() => navigate("/devices")}>{t("ui_new.add_device.done")}</PrimaryButton>
                    <PrimaryButton onClick={onAddAnother}>{t("ui_new.add_device.add_another")}</PrimaryButton>
                </div>
            </section>
        </PageComponent>;
    }

    if (saving && !refused) {
        return <PageComponent title={deviceName}>
            <section className="flex items-center gap-3 rounded-2xl bg-surface p-5 md:p-6" role="status">
                <Loader2 className="animate-spin" size={20} aria-hidden/>{t("ui_new.add_device.including")}
            </section>
        </PageComponent>;
    }

    return <PageComponent title={deviceName} subtitle={device.serialNumber} onBack={() => navigate(-1)}>
        {!("framework" in page) && <CatalogPageView
            key={index}
            page={pageIn(page, language)}
            deviceId={device.id}
            refused={refused}
            onChange={addToDevice}
            onNext={() => next()}
            onFinish={() => next()}
        />}
        {"framework" in page && page.framework === "location" && <LocationStep onSelect={(id) => {
            setLocationId(id);
            next();
        }}/>}
        {"framework" in page && page.framework === "grouped" && <ModernSection title={t("ui_new.add_device.grouped_title")}>
            <div className="space-y-4">
                <p>{t("ui_new.add_device.grouped_text")}</p>
                <PrimaryButton filled onClick={() => next()}>{t("ui_new.device_wizard.next")}</PrimaryButton>
            </div>
        </ModernSection>}
        {"framework" in page && page.framework === "use" && <ModernSection title={t("ui_new.add_device.use_title")} description={t("ui_new.add_device.use_question")}>
            <ChoiceList>
                {entry?.uses.map((category) => <ChoiceGroup
                    key={category.id}
                    label={labelOf(data, entry, category.id, language)}
                    open={openUse === category.id}
                    onToggle={() => setOpenUse(openUse === category.id ? undefined : category.id)}
                >
                    {category.types.map((type) => <Choice key={type.id} label={labelOf(data, entry, type.id, language)} icon={iconOfUse({type: type.id, typeCategory: category.id})} onSelect={() => {
                        setUse({type: type.id, typeCategory: category.id});
                        next();
                    }}/>)}
                </ChoiceGroup>)}
            </ChoiceList>
        </ModernSection>}
        {"framework" in page && page.framework === "name" && <NameStep
            initial={name ?? (use ? labelOf(data, entry, use.type, language) : device.config?.name ?? "")}
            locationId={locationId}
            onSubmit={(value) => {
                setName(value);
                next(value);
            }}
        />}
    </PageComponent>;
};
