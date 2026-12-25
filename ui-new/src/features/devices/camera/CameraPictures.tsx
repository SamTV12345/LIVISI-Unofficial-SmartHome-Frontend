import {useEffect, useState} from "react";
import {useQueries, useQueryClient} from "@tanstack/react-query";
import {Camera} from "lucide-react";
import {useTranslation} from "react-i18next";
import {ConfirmButton} from "@/components/ui/ConfirmButton";
import {Notice} from "@/components/ui/Notice";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {useDeviceCommand} from "@/features/devices/controls/useDeviceCommand";
import {succeeded} from "@/features/devices/pluginPages/pluginAction";
import {apiQueryClient} from "@/lib/api/openapiClient";
import type {components} from "@/lib/api/schema";
import type {Device} from "@/models/Device";

type Picture = components["schemas"]["CameraImageDoc"];

/** Of pictures the day alone does not say enough. */
const takenAt = (time: string, language: string): string =>
    Date.parse(time) > 0 ? new Intl.DateTimeFormat(language, {dateStyle: "medium", timeStyle: "short"}).format(new Date(time)) : "–";

/** As many as the gateway puts on a page. */
const PAGE_SIZE = 12;
/** The camera sends the picture on its own time. */
const LOOK_AGAIN_MS = 2_000;
const GIVE_UP_MS = 40_000;

const cameraCapabilityOf = (device: Device): string | undefined =>
    device.capabilityData?.find((capability) => capability.type === "CameraActuator")?.id ?? device.capabilities?.[0]?.replace("/capability/", "");

const pageQuery = (camera: string, page: number) => apiQueryClient.queryOptions("get", "/image", {params: {query: {camera, page}}}, {meta: {failed: false}});

const LargePicture = ({picture, onDeleted}: {picture: Picture, onDeleted: () => void}) => {
    const {t, i18n} = useTranslation();
    // The small one is there at once, the large one takes its place.
    const {data} = apiQueryClient.useQuery("get", "/image/{id}", {params: {path: {id: picture.id}}}, {meta: {failed: false}});
    const remove = apiQueryClient.useMutation("delete", "/image/{id}", {meta: {failed: t("ui_new.camera.delete_failed")}, onSuccess: onDeleted});
    const time = takenAt(picture.timestamp, i18n.language);
    return <figure className="flex flex-col gap-3">
        <img src={data?.data ?? picture.data ?? undefined} alt={t("ui_new.camera.picture_of", {time})} className="w-full rounded-xl bg-surface-soft"/>
        <figcaption className="text-ink-soft">{[time, picture.description].filter(Boolean).join(", ")}</figcaption>
        <ConfirmButton disabled={remove.isPending} warning={t("ui_new.camera.delete_warning")} onConfirm={() => remove.mutate({params: {path: {id: picture.id}}})}>
            {t("ui_new.camera.delete")}
        </ConfirmButton>
    </figure>;
};

/** What a camera saw, and a button for a new picture. */
export const CameraPictures = ({device}: {device: Device}) => {
    const {t, i18n} = useTranslation();
    const client = useQueryClient();
    const {run, pending} = useDeviceCommand();
    const camera = cameraCapabilityOf(device) ?? "";
    const [pages, setPages] = useState(1);
    const [openId, setOpenId] = useState<string>();
    /** The newest picture when a new one was asked for; as long as it stays the newest, the new one is on its way. */
    const [waitingSince, setWaitingSince] = useState<{newest: string | undefined}>();
    const [late, setLate] = useState(false);

    const answers = useQueries({queries: Array.from({length: pages}, (_, index) => ({
        ...pageQuery(camera, index + 1),
        enabled: camera !== "",
        refetchInterval: (query: {state: {data?: Picture[]}}) =>
            index === 0 && waitingSince && query.state.data?.at(0)?.id === waitingSince.newest ? LOOK_AGAIN_MS : false as const
    }))});
    const pictures = answers.flatMap((answer) => answer.data ?? []);
    const newest = pictures.at(0)?.id;
    const waiting = waitingSince !== undefined && waitingSince.newest === newest;
    const open = pictures.find((picture) => picture.id === openId) ?? pictures.at(0);

    useEffect(() => {
        if (!waiting) return;
        const timer = setTimeout(() => {
            setWaitingSince(undefined);
            setLate(true);
        }, GIVE_UP_MS);
        return () => clearTimeout(timer);
    }, [waiting]);

    if (!camera) return null;
    const reload = () => client.invalidateQueries({queryKey: ["get", "/image"]});
    const take = async () => {
        setLate(false);
        setOpenId(undefined);
        const answer = await run({capabilityId: camera, namespace: device.product, type: "TakeSnapshot"});
        if (!answer || !succeeded(answer)) return;
        setWaitingSince({newest});
        await reload();
    };

    return <div className="flex flex-col gap-4">
        {open && <LargePicture key={open.id} picture={open} onDeleted={() => {
            setOpenId(undefined);
            setWaitingSince(undefined);
            void reload();
        }}/>}
        <PrimaryButton filled disabled={pending || waiting || answers[0].isPending} onClick={() => void take()}>
            <Camera size={18} aria-hidden/>{t(waiting ? "ui_new.camera.waiting" : "ui_new.camera.take")}
        </PrimaryButton>
        {late && <Notice tone="warn">{t("ui_new.camera.late")}</Notice>}
        {answers[0].isError && <Notice tone="alarm">{t("ui_new.camera.load_failed")}</Notice>}
        {answers[0].isSuccess && pictures.length === 0 && <p className="text-ink-soft">{t("ui_new.camera.none")}</p>}
        {pictures.length > 1 && <ul aria-label={t("ui_new.camera.pictures")} className="grid grid-cols-3 gap-2">
            {pictures.map((picture) => <li key={picture.id}>
                <button type="button" aria-pressed={picture.id === open?.id} onClick={() => setOpenId(picture.id)} className="block w-full overflow-hidden rounded-lg border-2 border-transparent aria-pressed:border-brand">
                    <img src={picture.data ?? undefined} alt={t("ui_new.camera.picture_of", {time: takenAt(picture.timestamp, i18n.language)})} className="aspect-4/3 w-full bg-surface-soft object-cover"/>
                </button>
            </li>)}
        </ul>}
        {answers.at(-1)?.data?.length === PAGE_SIZE && <PrimaryButton onClick={() => setPages(pages + 1)}>{t("ui_new.camera.more")}</PrimaryButton>}
    </div>;
};
