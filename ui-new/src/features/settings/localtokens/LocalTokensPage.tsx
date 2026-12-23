import {Suspense} from "react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import type {components} from "@/lib/api/schema";

type LocalToken = components["schemas"]["LocalTokenDoc"];

const TokenRow = ({token}: {token: LocalToken}) => (
    <li className="py-2">
        <div className="font-medium text-ink">{token.clientId || token.id}</div>
        <div className="flex flex-wrap gap-x-3 font-mono text-xs text-ink-soft">
            <span className="break-all">{token.permissions}</span>
            <span className="break-all">{token.status}</span>
            <span className="break-all">{token.id}</span>
        </div>
    </li>
);

const LocalTokensContent = () => {
    const {t} = useTranslation();
    const {data, error} = apiQueryClient.useQuery("get", "/localtoken", undefined, {retry: false});
    const tokens = data ?? [];

    return <PageComponent title={t("ui_new.local_tokens.page_title")} to="/settings" subtitle={t("ui_new.local_tokens.hero_subtitle")}>
        <div className="space-y-5">
            {!data && !error && <PageSkeleton cards={1}/>}
            {error && <p role="alert" className="text-sm text-alarm-text">{t("ui_new.local_tokens.load_failed")}</p>}
            {data && <ModernSection title={t("ui_new.local_tokens.list_title")} description={t("ui_new.local_tokens.list_description")}>
                {tokens.length === 0
                    ? <p className="text-sm text-ink-soft">{t("ui_new.local_tokens.empty")}</p>
                    : <ul className="divide-y divide-line text-sm">
                        {tokens.map((token) => <TokenRow key={token.id} token={token}/>)}
                    </ul>}
            </ModernSection>}
        </div>
    </PageComponent>;
};

export const LocalTokensPage = () => (
    <Suspense fallback={<PageSkeleton cards={1}/>}>
        <LocalTokensContent/>
    </Suspense>
);
