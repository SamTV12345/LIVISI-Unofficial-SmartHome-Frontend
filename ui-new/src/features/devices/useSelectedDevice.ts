import {useLocation, useNavigate, useSearchParams} from "react-router-dom";

const PARAM = "selected";

/** The address of the devices page with this device open. */
export const deviceLink = (deviceId: string): string => `/devices?${PARAM}=${deviceId}`;

/**
 * The open device is part of the address. So a link can open it, and on a phone the
 * back button closes the sheet instead of leaving the page.
 */
export const useSelectedDevice = (sheet: boolean) => {
    const [params, setParams] = useSearchParams();
    const navigate = useNavigate();
    const location = useLocation();
    const openedHere = (location.state as {openedHere?: boolean} | null)?.openedHere === true;

    const change = (id: string | undefined) => (current: URLSearchParams) => {
        const next = new URLSearchParams(current);
        if (id) next.set(PARAM, id);
        else next.delete(PARAM);
        return next;
    };

    return {
        selectedId: params.get(PARAM) ?? undefined,
        // Beside the list a selection is no step of its own; a sheet that opens is one.
        select: (id: string) => setParams(change(id), sheet ? {state: {openedHere: true}} : {replace: true}),
        close: () => {
            if (openedHere) void navigate(-1);
            else setParams(change(undefined), {replace: true});
        }
    };
};
