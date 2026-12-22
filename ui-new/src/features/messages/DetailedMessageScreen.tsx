import {useNavigate, useParams} from "react-router-dom";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {forgetMessages} from "@/features/messages/messageActions";
import {patchAllThings} from "@/app/allThings";
import {Suspense, useEffect} from "react";
import {PageComponent} from "@/components/ui/PageComponent";
import type {MessageReturnType} from "@/features/messages/messageDetermining";
import {useMessageDescription} from "@/features/messages/useMessageDescription";
import {ModernSection} from "@/components/ui/ModernSurface";
import {formatTime} from "@/lib/timeUtils";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {Message} from "@/models/Messages";
import {queryClient} from "@/app/queryClient";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {useTranslation} from "react-i18next";

const DetailedMessageScreenContent = ({messageId}: {messageId: string}) => {
    const {t} = useTranslation();
    const {data: messageResponse} = apiQueryClient.useSuspenseQuery("get", "/message/{message_id}", {
        params: {
            path: {message_id: messageId}
        }
    });
    const selectedMessage = messageResponse as Message;
    const describe = useMessageDescription();
    const message: MessageReturnType = describe(selectedMessage);
    const messageTimestamp = selectedMessage.timestamp;

    const markRead = apiQueryClient.useMutation("put", "/message/{message_id}", {
        onSuccess: () => {
            queryClient.setQueryData(
                apiQueryClient.queryOptions("get", "/message/{message_id}", {params: {path: {message_id: messageId}}}).queryKey,
                {...selectedMessage, read: true}
            );
            patchAllThings((current) => ({
                ...current,
                messages: current.messages.map((item) => item.id === messageId ? {...item, read: true} : item)
            }));
        }
    });

    const navigate = useNavigate();
    const remove = apiQueryClient.useMutation("delete", "/message/{message_id}", {
        onSuccess: () => {
            forgetMessages([messageId]);
            navigate("/news");
        }
    });

    // Opening a message marks it as read.
    const {mutate: markAsRead} = markRead;
    const alreadyRead = selectedMessage.read;
    useEffect(() => {
        if (!alreadyRead) {
            markAsRead({params: {path: {message_id: messageId}}, body: {read: true}});
        }
    }, [alreadyRead, markAsRead, messageId]);

    return <PageComponent title={message.title} subtitle={messageTimestamp && formatTime(messageTimestamp)} to="/news">
        <div className="space-y-5">
            <ModernSection title={t("ui_new.news.content_title")}>
                <div className="whitespace-pre-wrap leading-7">
                    {message?.description}
                </div>
            </ModernSection>
            {remove.isError && <div className="rounded-lg border border-alarm bg-alarm p-3 text-sm text-alarm-text" role="alert">{t("ui_new.news.action_failed")}</div>}
            <PrimaryButton status="error" disabled={remove.isPending} onClick={() => remove.mutate({params: {path: {message_id: messageId}}})}>{t("ui_new.news.delete")}</PrimaryButton>
        </div>
    </PageComponent>
};

export const DetailedMessageScreen = () => {
    const {t} = useTranslation();
    const params = useParams<{ id: string }>();
    const messageId = params.id;

    if (!messageId) {
        return (
            <PageComponent title={t("ui_new.news.message_fallback_title")} to="/news">
                <div className="space-y-4">
                    <div className="rounded-lg border border-alarm bg-alarm p-4 text-sm text-alarm-text">{t("ui_new.news.message_id_missing")}</div>
                </div>
            </PageComponent>
        );
    }

    return (
        <Suspense fallback={<PageSkeleton cards={2}/>}>
            <DetailedMessageScreenContent messageId={messageId}/>
        </Suspense>
    );
};
