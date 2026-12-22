import {useRouteError} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {classifyRouteError} from "@/app/routeError";

export const RouteErrorPage = () => {
    const error = useRouteError()
    const {t} = useTranslation()
    const kind = classifyRouteError(error)

    return (
        <div className="flex flex-col items-center justify-center h-screen p-4">
            <div role="alert" className="flex flex-col items-center gap-3 bg-surface px-6 py-5 rounded-xl max-w-md text-center">
                <h1 className="text-2xl font-bold">{t(`ui_new.route_error.${kind}.title`)}</h1>
                <p className="text-ink-soft">{t(`ui_new.route_error.${kind}.description`)}</p>
                <button
                    type="button"
                    onClick={() => window.location.reload()}
                    className="rounded-lg bg-brand px-4 py-2 text-brand-ink">
                    {t("ui_new.route_error.retry")}
                </button>
            </div>
        </div>
    )
}
