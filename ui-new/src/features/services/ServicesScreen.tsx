import {Suspense, useMemo} from "react";
import {PageComponent} from "@/components/ui/PageComponent";
import {useTranslation} from "react-i18next";
import {ModernSection} from "@/components/ui/ModernSurface";
import {CloudSun, Globe, ShieldCheck, Smartphone} from "lucide-react";
import {useNavigate} from "react-router-dom";
import {ReactNode} from "react";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {PageSkeleton} from "@/app/layout/PageSkeleton";

const formatDateTime = (isoDate?: string): string => {
    if (!isoDate) {
        return "-";
    }
    const date = new Date(isoDate);
    if (Number.isNaN(date.getTime())) {
        return "-";
    }
    return date.toLocaleString("de-DE", {
        weekday: "short",
        day: "2-digit",
        month: "2-digit",
        hour: "2-digit",
        minute: "2-digit"
    });
};

const ServicesScreenContent = () => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    // A plain query, not useSuspenseQuery: a home with no geo-location set yet
    // makes the gateway answer this with a 400 (see the backend's
    // "Invalid geoLocation in home setup"), which is an expected, normal
    // state here, not a failure of the page. useSuspenseQuery would throw
    // that into the nearest error boundary - the app's root one - taking
    // down the whole app instead of just this one card.
    const {data: sunTimes} = apiQueryClient.useQuery("get", "/service/sun-times");

    const sunDescription = useMemo<ReactNode>(() => {
        if (!sunTimes) {
            return t("ui_new.services.no_sun_times");
        }

        return <span className="space-y-1 block">
            <span className="block">{t("ui_new.services.next_sunrise", {value: formatDateTime(sunTimes.nextSunrise ?? undefined)})}</span>
            <span className="block">{t("ui_new.services.next_sunset", {value: formatDateTime(sunTimes.nextSunset ?? undefined)})}</span>
        </span>;
    }, [sunTimes, t]);

    const cards: {
        id: string,
        title: string,
        description: ReactNode,
        icon: ReactNode,
        to?: string
    }[] = [
        {
            id: "mobile",
            title: t("ui_new.mobile_access.title"),
            description: t("ui_new.services.mobile_valid_free"),
            icon: <Smartphone size={18}/>,
            to: "/services/mobile-access"
        },
        {
            id: "sun",
            title: t("ui_new.services.sun_times_title"),
            description: sunDescription,
            icon: <CloudSun size={18}/>
        },
        {
            id: "sms",
            title: "SMS",
            description: `0 ${t('SmartCode.ServiceDetails.SMSRemaining')}`,
            icon: <Globe size={18}/>
        }
    ];

    return <PageComponent title={t("ui_new.services.page_title")} to="/settings" subtitle={t("ui_new.services.hero_subtitle")}>
        <div className="space-y-5">
            <ModernSection title={t("ui_new.services.available_services_title")} description={t("ui_new.services.available_services_description")} icon={<ShieldCheck size={18}/>}>
                <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                    {cards.map((card) => (
                        <button
                            key={card.id}
                            type="button"
                            onClick={() => card.to && navigate(card.to)}
                            className="rounded-xl border border-line bg-surface p-4 text-left transition hover:-translate-y-[1px] hover:border-line-strong hover:bg-surface-soft disabled:cursor-default"
                            disabled={!card.to}
                        >
                            <div className="inline-flex items-center gap-2 text-sm text-brand-text">{card.icon}{card.title}</div>
                            <div className="mt-2 text-sm text-ink-soft">{card.description}</div>
                        </button>
                    ))}
                </div>
            </ModernSection>
        </div>
    </PageComponent>
};

export const ServicesScreen = () => {
    return (
        <Suspense fallback={<PageSkeleton cards={3}/>}>
            <ServicesScreenContent/>
        </Suspense>
    );
};
