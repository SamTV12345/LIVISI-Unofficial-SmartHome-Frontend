import {formatTime} from "@/lib/timeUtils";
import {PageComponent} from "@/components/ui/PageComponent";
import {useMessageDescription} from "@/features/messages/useMessageDescription";
import {ModernHero, ModernSection} from "@/components/ui/ModernSurface";
import {Bell, Circle, Mail} from "lucide-react";
import {Suspense, useMemo, useState} from "react";
import {useNavigate} from "react-router-dom";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {Message} from "@/models/Messages";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {forgetMessages, rememberRead, unreadIds} from "@/features/messages/messageActions";

const NewsScreenContent = () => {
    const {t} = useTranslation();
    const {data: messagesResponse} = apiQueryClient.useSuspenseQuery("get", "/message");
    const messages = (messagesResponse as Message[] | undefined) ?? [];
    const navigate = useNavigate();
    const describe = useMessageDescription();

    const sortedMessages = useMemo(() => {
        return [...messages].sort((a, b) => b.timestamp.localeCompare(a.timestamp));
    }, [messages]);
    const unreadCount = sortedMessages.filter((message) => !message.read).length;
    const markRead = apiQueryClient.useMutation("put", "/message/{message_id}");
    const remove = apiQueryClient.useMutation("delete", "/message/{message_id}");
    const [confirmingDelete, setConfirmingDelete] = useState(false);
    const [failed, setFailed] = useState(false);

    // One request per message; only what the controller confirmed is changed here.
    const forEach = async (ids: string[], run: (id: string) => Promise<unknown>, done: (ok: string[]) => void) => {
        const results = await Promise.allSettled(ids.map((id) => run(id).then(() => id)));
        const ok = results.flatMap((result) => result.status === "fulfilled" ? [result.value as string] : []);
        done(ok);
        setFailed(ok.length !== ids.length);
    };
    const markAllRead = () => forEach(unreadIds(sortedMessages),
        (id) => markRead.mutateAsync({params: {path: {message_id: id}}, body: {read: true}}), rememberRead);
    const deleteAll = () => {
        setConfirmingDelete(false);
        return forEach(sortedMessages.map((message) => message.id),
            (id) => remove.mutateAsync({params: {path: {message_id: id}}}), forgetMessages);
    };

    return <PageComponent title={t("ui_new.news.page_title")}>
        <div className="space-y-5 p-4 md:p-6">
            <ModernHero
                title={t("ui_new.news.hero_title")}
                subtitle={t("ui_new.news.hero_subtitle")}
                badges={[
                    {label: t("ui_new.news.messages_count", {count: sortedMessages.length}), icon: <Mail size={14}/>},
                    {label: t("ui_new.news.unread_count", {count: unreadCount}), icon: <Bell size={14}/>}
                ]}
                stats={[
                    {label: t("ui_new.news.stats_total"), value: sortedMessages.length},
                    {label: t("ui_new.news.stats_unread"), value: unreadCount},
                    {label: t("ui_new.news.stats_read"), value: sortedMessages.length - unreadCount},
                    {label: t("ui_new.news.stats_latest"), value: sortedMessages[0] ? formatTime(sortedMessages[0].timestamp) : "-"}
                ]}
            />

            <ModernSection title={t("ui_new.news.section_title")} description={t("ui_new.news.section_description")}>
                {sortedMessages.length === 0 && (
                    <div className="rounded-lg border border-dashed border-gray-300 bg-gray-50 p-4 text-sm text-gray-500">
                        {t("ui_new.news.none")}
                    </div>
                )}
                {sortedMessages.length > 0 && (
                    <div className="mb-3 flex flex-col gap-2 sm:flex-row sm:items-center">
                        <PrimaryButton status="success" disabled={unreadCount === 0} onClick={() => void markAllRead()}>{t("ui_new.news.mark_all_read")}</PrimaryButton>
                        {!confirmingDelete && <PrimaryButton status="error" onClick={() => setConfirmingDelete(true)}>{t("ui_new.news.delete_all")}</PrimaryButton>}
                        {confirmingDelete && <>
                            <span className="text-sm text-red-700">{t("ui_new.news.delete_all_confirm")}</span>
                            <PrimaryButton status="error" filled onClick={() => void deleteAll()}>{t("ui_new.news.delete_all_yes")}</PrimaryButton>
                            <PrimaryButton status="warning" onClick={() => setConfirmingDelete(false)}>{t("ui_new.news.cancel")}</PrimaryButton>
                        </>}
                    </div>
                )}
                {failed && <div className="mb-3 rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700" role="alert">{t("ui_new.news.action_failed")}</div>}
                {sortedMessages.length > 0 && (
                    <div className="space-y-3">
                        {sortedMessages.map((message) => {
                            const {title, description} = describe(message);
                            return (
                                <button
                                    key={message.id}
                                    type="button"
                                    onClick={() => navigate(`/news/${message.id}`)}
                                    className="w-full rounded-xl border border-gray-200 bg-white p-4 text-left transition hover:-translate-y-[1px] hover:border-cyan-200 hover:bg-cyan-50/30"
                                >
                                    <div className="flex items-start gap-3">
                                        <span className="mt-1">
                                            <Circle size={10} className={message.read ? "text-gray-300" : "fill-[#86b919] text-[#86b919]"}/>
                                        </span>
                                        <div className="min-w-0 flex-1">
                                            <div className={`text-base font-semibold ${message.read ? "text-slate-700" : "text-slate-900"}`}>{title}</div>
                                            <div className={`mt-1 text-sm ${message.read ? "text-slate-500" : "text-slate-600"}`}>{description}</div>
                                        </div>
                                        <span className="whitespace-nowrap text-xs text-slate-500">{formatTime(message.timestamp)}</span>
                                    </div>
                                </button>
                            );
                        })}
                    </div>
                )}
            </ModernSection>
        </div>
    </PageComponent>
};

export const NewsScreen = () => {
    return (
        <Suspense fallback={<PageSkeleton cards={4}/>}>
            <NewsScreenContent/>
        </Suspense>
    );
};
