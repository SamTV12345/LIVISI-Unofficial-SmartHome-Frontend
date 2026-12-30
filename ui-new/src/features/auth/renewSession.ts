import {ErrorResponse, type UserManager} from "oidc-client-ts";
import {clearAuthorizationHeader, setAuthorizationHeader} from "@/lib/api/authHeaderStore";

/**
 * Gets a new access token. If Keycloak says that the session is over ("Token is not active"), the
 * user is forgotten, which brings the login page back. A Keycloak that cannot be reached is no
 * reason for that: the session may well be alive, and the next request tries again.
 *
 * Takes the `UserManager` itself: the `signinSilent` of `useAuth()` never rejects, it answers a
 * failure with `null`, so a `catch` behind it would never run.
 */
export const renewSession = async (manager: UserManager): Promise<void> => {
    try {
        const user = await manager.signinSilent();
        // At once: the request that waits for this goes on before React has rendered the new user.
        if (user) setAuthorizationHeader(`Bearer ${user.access_token}`, user.expires_at);
    } catch (error) {
        const user = await manager.getUser();
        if (error instanceof ErrorResponse || !user?.refresh_token) {
            clearAuthorizationHeader();
            await manager.removeUser();
        }
    }
};
