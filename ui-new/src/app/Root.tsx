import {useContext, useEffect} from "react";
import {useLocation, useNavigate} from "react-router-dom";
import {AuthContext} from "react-oidc-context";
import {oidcGate, rememberReturnTo} from "@/features/auth/returnTo";
import {useClientState} from "@/app/store";
import {useServerConfig} from "@/lib/api/serverConfig";
import {LoadingScreen} from "@/components/ui/LoadingScreen";
import App from "@/app/App";
import {clearAuthorizationHeader, getAuthorizationHeader, setAuthorizationHeader} from "@/lib/api/authHeaderStore";

export const Root = () => {
    const navigate = useNavigate()
    const location = useLocation()
    // Nur im OIDC-Modus gibt es den Provider; sonst ist der Kontext leer.
    const oidc = useContext(AuthContext)
    const loginData = useClientState(state=>state.loginData)
    const setLoginData = useClientState(state=>state.setLoginData)
    const loginConfig = useServerConfig()
    const currentPath = location.pathname + location.search
    const extractLoginData = (auth_local: string)=>{
        try {
            const test = atob(auth_local)
            const splitIndex = test.indexOf(":")
            const username = splitIndex >= 0 ? test.substring(0, splitIndex) : test
            const password = splitIndex >= 0 ? test.substring(splitIndex + 1) : ""
            setLoginData({password, username,rememberMe: false})
            setAuthorizationHeader('Basic ' + auth_local);
        } catch (_error) {
            clearAuthorizationHeader();
        }
    }

    useEffect(()=>{
        if (loginConfig.authMode === "none") {
            clearAuthorizationHeader();
            return;
        }

        if (loginConfig.authMode === "basic") {
            const auth_local = localStorage.getItem('auth')
            const auth_session = sessionStorage.getItem('auth')
            if (auth_local === null && auth_session === null && !loginData) {
                rememberReturnTo(currentPath)
                navigate("/logincom")
            }
            else if (auth_local && !loginData) {
                extractLoginData(auth_local)
            }
            else if (auth_session && !loginData) {
                extractLoginData(auth_session)
            }
            else if (loginData) {
                setAuthorizationHeader('Basic ' + btoa(loginData.username + ":" + loginData.password));
            }
            return;
        }

        if (loginConfig.authMode === "oidc" && oidc) {
            const gate = oidcGate({isLoading: oidc.isLoading, isAuthenticated: oidc.isAuthenticated, busy: Boolean(oidc.activeNavigator)})
            if (gate === "login") {
                rememberReturnTo(currentPath)
                navigate("/logincom")
            }
        }
    },[loginConfig, loginData, navigate, oidc?.isLoading, oidc?.isAuthenticated, oidc?.activeNavigator, currentPath])

    if (loginConfig.authMode === "none") {
        return <div className="h-full rounded-3xl"><App/></div>
    }

    const hasAuthorization = loginConfig.authMode === "oidc"
        ? Boolean(oidc?.user?.access_token)
        : Boolean(getAuthorizationHeader());
    if(!hasAuthorization){
        console.log("loading root")
        return <LoadingScreen/>
    }

    return <div className="h-full rounded-3xl"><App/></div>
}
