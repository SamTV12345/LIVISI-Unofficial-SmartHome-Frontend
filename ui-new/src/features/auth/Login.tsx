import {useActionState, useEffect, useState} from "react";
import {useTranslation} from "react-i18next";
import {useNavigate} from "react-router-dom";
import {Checkbox} from "@/components/ui/CheckBox";
import {LOGIN_BUTTON} from "@/features/auth/loginStyles";
import {OIDCLogin} from "@/features/auth/OIDCButton";
import {takeReturnTo} from "@/features/auth/returnTo";
import {setAuthorizationHeader} from "@/lib/api/authHeaderStore";
import {ApiError, apiQueryClient} from "@/lib/api/openapiClient";
import {useServerConfig} from "@/lib/api/serverConfig";

const FIELD = "min-h-12 w-full rounded-xl border border-line-strong bg-surface-soft px-4 text-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand-text";
const TOO_MANY = 429;

const PasswordLogin = () => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const login = apiQueryClient.useMutation("post", "/login", {meta: {failed: false}});
    // Kept here, because a form is emptied after its action, and a typo should not cost the name.
    const [username, setUsername] = useState("");
    const [rememberMe, setRememberMe] = useState(false);

    const [error, submit, pending] = useActionState(async (_: string | undefined, form: FormData) => {
        const password = String(form.get("password"));
        try {
            await login.mutateAsync({body: {username, password}, parseAs: "text", signal: AbortSignal.timeout(15_000)});
        } catch (failure) {
            const tooMany = failure instanceof ApiError && failure.status === TOO_MANY;
            return tooMany
                ? t("ui_new.login.toast_too_many")
                : `${t("ui_new.login.toast_failed_title")}. ${t("ui_new.login.toast_failed_description")}`;
        }
        const credentials = btoa(`${username}:${password}`);
        (rememberMe ? localStorage : sessionStorage).setItem("auth", credentials);
        setAuthorizationHeader(`Basic ${credentials}`);
        void navigate(takeReturnTo(), {replace: true});
        return undefined;
    }, undefined);

    return <form action={submit} className="flex flex-col gap-5">
        <label className="flex flex-col gap-1.5 font-medium">
            {t("ui_new.login.username_label")}
            <input name="username" autoComplete="username" autoCapitalize="none" required value={username} onChange={(event) => setUsername(event.target.value)} className={FIELD}/>
        </label>
        <label className="flex flex-col gap-1.5 font-medium">
            {t("ui_new.login.password_label")}
            <input name="password" type="password" autoComplete="current-password" required className={FIELD}/>
        </label>
        <label className="flex min-h-11 cursor-pointer items-center gap-3">
            <Checkbox checked={rememberMe} onCheckedChange={(checked) => setRememberMe(checked === true)}/>
            {t("ui_new.login.remember_me")}
        </label>
        {error && <p role="alert" className="rounded-xl bg-alarm px-4 py-3 font-medium text-alarm-ink">{error}</p>}
        <button type="submit" disabled={pending} className={LOGIN_BUTTON}>{t("ui_new.login.submit")}</button>
    </form>;
};

export const LoginComponent = () => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const {authMode, oidcConfig} = useServerConfig();

    useEffect(() => {
        if (authMode === "none") void navigate("/");
    }, [authMode, navigate]);

    return <main className="mx-auto flex min-h-dvh max-w-md flex-col justify-center px-4 py-8">
        <title>{`${t("ui_new.login.submit")} – SmartHome`}</title>
        <div className="overflow-hidden rounded-2xl bg-surface">
            <header className="flex items-center gap-4 bg-linear-to-r from-band-from to-band-to px-6 py-7 text-white md:px-8">
                <img src={`${import.meta.env.BASE_URL}icons/icon-192.png`} alt="" width="48" height="48" className="h-12 w-12 shrink-0 rounded-xl shadow-sm"/>
                <h1 className="text-2xl font-semibold tracking-tight">Unofficial LIVISI Gateway</h1>
            </header>
            <div className="p-6 md:p-8">
                {authMode === "basic" && <PasswordLogin/>}
                {authMode === "oidc" && oidcConfig && <OIDCLogin/>}
            </div>
        </div>
    </main>;
};
