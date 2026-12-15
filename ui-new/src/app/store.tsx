import {create} from "zustand";

/**
 * Client-only state. Everything the gateway delivers lives in the react-query
 * cache (see `app/allThings.ts`), never in here.
 */
export type LoginData = {
    username: string,
    password: string,
    rememberMe: boolean
};

interface ClientState {
    loginData: LoginData | undefined,
    setLoginData(data: LoginData): void,
    socketConnected: boolean,
    setSocketConnected(connected: boolean): void
}

export const useClientState = create<ClientState>((set) => ({
    loginData: undefined,
    setLoginData(data: LoginData) {
        set(() => ({loginData: data}))
    },
    socketConnected: false,
    setSocketConnected(connected: boolean) {
        set(() => ({socketConnected: connected}))
    },
}))
