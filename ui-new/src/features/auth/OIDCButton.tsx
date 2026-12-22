import {useAuth} from "react-oidc-context";
import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {setAuthorizationHeader} from "@/lib/api/authHeaderStore";
import {useEffect} from "react";
import {LOGIN_BUTTON} from "@/features/auth/loginStyles";
import {takeReturnTo} from "@/features/auth/returnTo";

export const OIDCLogin = () => {
    const auth = useAuth()
    const navigate = useNavigate()
    const {t} = useTranslation()

    useEffect(() => {
        if (auth.isAuthenticated && auth.user) {
            setAuthorizationHeader('Bearer ' + auth.user.access_token);
            navigate(takeReturnTo(), {replace: true})
        }
    }, [auth.isAuthenticated, auth.user, navigate])


    return <button type="button" className={LOGIN_BUTTON} onClick={() => void auth.signinRedirect()}>{t("ui_new.login.oidc")}</button>
}
