import {useDeferredValue, useState} from "react";
import {Link} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {Plus, Search} from "lucide-react";
import {useAllThings} from "@/app/allThings";
import {PageComponent} from "@/components/ui/PageComponent";
import {PageTabs} from "@/components/ui/PageTabs";
import {Segmented} from "@/components/ui/Segmented";
import {Input} from "@/components/ui/TextInput";
import {CategoryBoard} from "@/features/devices/CategoryBoard";
import {DeviceBoard} from "@/features/devices/DeviceBoard";
import {devicesWithProblem, groupByKind, groupByRoom, isShown, kindOf, matchesSearch, problemOf} from "@/features/devices/deviceModel";

type Filter = "all" | "problems";
type Order = "room" | "kind" | "category";

export const DevicesPage = () => {
    const {t} = useTranslation();
    const things = useAllThings();
    const [filter, setFilter] = useState<Filter>("all");
    const [order, setOrder] = useState<Order>("room");
    const [search, setSearch] = useState("");
    // Typing stays quick, however many tiles there are to draw.
    const deferredSearch = useDeferredValue(search);

    const devices = Object.values(things.devices ?? {}).filter(isShown);
    const problems = devicesWithProblem(devices).length;
    const found = devices
        .filter((device) => filter === "all" || problemOf(device))
        .filter((device) => matchesSearch(
            [device.config.name, device.locationData?.config.name, t(`ui_new.device_kind.${kindOf(device)}`)].join(" "),
            deferredSearch
        ));

    return <PageComponent
        title={t("ui_new.devices.title")}
        subtitle={[t("ui_new.devices.count", {count: devices.length}), problems > 0 && t("ui_new.devices.problems", {count: problems})].filter(Boolean).join(" ")}
        actionButton={<Link to="/devices/add" className="inline-flex min-h-12 items-center gap-2 rounded-xl bg-brand px-5 font-semibold text-brand-ink">
            <Plus size={18} aria-hidden/>{t("ui_new.add_device.open")}
        </Link>}
    >
        <PageTabs<Order>
            label={t("ui_new.devices.order")}
            value={order}
            onChange={setOrder}
            options={[
                {value: "room", label: t("ui_new.devices.by_room")},
                {value: "kind", label: t("ui_new.devices.by_kind")},
                {value: "category", label: t("ui_new.devices.by_category")}
            ]}
        />
        <div className="flex flex-wrap items-center gap-3">
            <label className="relative min-w-0 flex-1 basis-64">
                <Search size={20} aria-hidden className="pointer-events-none absolute top-1/2 left-4 -translate-y-1/2 text-ink-soft"/>
                <Input type="search" aria-label={t("ui_new.devices.search")} placeholder={t("ui_new.devices.search_hint")} value={search} onChange={(event) => setSearch(event.target.value)} className="pl-12"/>
            </label>
            {problems > 0 && <Segmented<Filter>
                label={t("ui_new.devices.filter")}
                value={filter}
                onChange={setFilter}
                options={[
                    {value: "all", label: t("ui_new.devices.filter_all")},
                    {value: "problems", label: t("ui_new.devices.filter_problems", {count: problems})}
                ]}
            />}
        </div>
        {found.length > 0
            ? order === "room"
                ? <DeviceBoard groups={groupByRoom(found)} heading={({id, name}) => name
                    ? <Link to={`/rooms/${id}`} className="hover:underline">{name}</Link>
                    : t("ui_new.devices.no_room")}/>
                : order === "category"
                    ? <CategoryBoard devices={found}/>
                    : <DeviceBoard showRoom groups={groupByKind(found, (kind) => t(`ui_new.device_kind.${kind}`))} heading={({name}) => name}/>
            : <p className="rounded-2xl bg-surface p-8 text-center text-ink-soft">
                {t(devices.length === 0 ? "ui_new.devices.none_yet" : "ui_new.devices.none_found")}
            </p>}
    </PageComponent>;
};
