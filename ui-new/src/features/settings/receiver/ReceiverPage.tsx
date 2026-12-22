import {Suspense} from "react";
import {Download} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import type {components} from "@/lib/api/schema";

type Receiver = components["schemas"]["ReceiverDoc"];
type Packet = components["schemas"]["ReceiverPacketDoc"];

const LOOK_AGAIN_MS = 2000;
const SHOWN_PACKETS = 100;

const downloadPackets = (packets: Packet[]) => {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([JSON.stringify(packets, undefined, 2)], {type: "application/json"}));
    link.download = "radio-packets.json";
    link.click();
    URL.revokeObjectURL(link.href);
};

const Fact = ({name, value}: {name: string, value: string}) => (
    <div className="flex justify-between gap-4 py-3">
        <dt className="text-ink-soft">{name}</dt>
        <dd className="shrink-0 text-right font-semibold tabular-nums">{value}</dd>
    </div>
);

const Connection = ({board, port}: Pick<Receiver, "board" | "port">) => {
    const {t, i18n} = useTranslation();
    if (!board) return <p>{t("ui_new.receiver.waiting", {port})}</p>;
    const since = new Date(board.connectedAt).toLocaleString(i18n.language, {dateStyle: "short", timeStyle: "short"});
    return <dl className="divide-y">
        <Fact name={t("ui_new.receiver.address")} value={board.address}/>
        <Fact name={t("ui_new.receiver.since")} value={since}/>
        <Fact name={t("ui_new.receiver.strongest")} value={typeof board.strongestDbm === "number" ? `${board.strongestDbm} dBm` : "–"}/>
        {board.lost > 0 && <Fact name={t("ui_new.receiver.lost")} value={String(board.lost)}/>}
    </dl>;
};

const Packets = ({packets}: {packets: Packet[]}) => {
    const {t, i18n} = useTranslation();
    if (packets.length === 0) return <p className="text-ink-soft">{t("ui_new.receiver.no_packets")}</p>;
    const time = (at: string) => new Date(at).toLocaleTimeString(i18n.language, {timeStyle: "medium"});
    return <ol className="divide-y">
        {packets.slice(0, SHOWN_PACKETS).map(({number, at, dbm, content, raw}) => <li key={number} className="py-3">
            <p className="flex flex-wrap gap-x-4 tabular-nums">
                <time dateTime={at} className="font-semibold">{time(at)}</time>
                {typeof dbm === "number" && <span className="text-ink-soft">{dbm} dBm</span>}
                <span className={content ? "font-semibold text-on-text" : "text-ink-soft"}>{t(content ? "ui_new.receiver.readable" : "ui_new.receiver.unreadable")}</span>
            </p>
            <p className="font-mono text-sm break-all text-ink-soft">{content ?? raw}</p>
        </li>)}
    </ol>;
};

const ReceiverContent = () => {
    const {t} = useTranslation();
    const {data: {receiver}} = apiQueryClient.useSuspenseQuery("get", "/receiver", undefined, {refetchInterval: LOOK_AGAIN_MS});

    return <PageComponent title={t("ui_new.receiver.title")} to="/settings" subtitle={t("ui_new.receiver.subtitle")}>
        {!receiver && <p className="rounded-2xl bg-surface p-6">{t("ui_new.receiver.closed")}</p>}
        {receiver && <div className="flex flex-col gap-5">
            <ModernSection title={t("ui_new.receiver.connection")}>
                <Connection board={receiver.board} port={receiver.port}/>
                <details className="mt-3">
                    <summary className="min-h-11 cursor-pointer content-center font-semibold text-brand-text">{t("ui_new.receiver.show_key")}</summary>
                    <p className="text-sm text-ink-soft">{t("ui_new.receiver.key_hint")}</p>
                    <code className="mt-2 block rounded-xl bg-surface-soft p-3 break-all select-all">{receiver.key}</code>
                </details>
            </ModernSection>
            <ModernSection title={t("ui_new.receiver.packets")} description={t("ui_new.receiver.packets_hint")}>
                <Packets packets={receiver.packets}/>
                {receiver.packets.length > 0 && <PrimaryButton className="mt-4 w-auto" onClick={() => downloadPackets(receiver.packets)}>
                    <Download size={18} aria-hidden/>{t("ui_new.receiver.download")}
                </PrimaryButton>}
            </ModernSection>
        </div>}
    </PageComponent>;
};

export const ReceiverPage = () => (
    <Suspense fallback={<PageSkeleton cards={2}/>}>
        <ReceiverContent/>
    </Suspense>
);
