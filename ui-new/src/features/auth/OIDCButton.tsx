import {useAuth} from "react-oidc-context";
import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {setAuthorizationHeader} from "@/lib/api/authHeaderStore";
import {useEffect} from "react";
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



    return  <button  className="bg-brand rounded pt-2 pb-2 w-full hover:bg-brand active:scale-95" onClick={()=>{
        auth.signinRedirect()
            .then(()=>{
            })
    }}>{t('oidc-login')}</button>
}
