import {Suspense, type ReactNode} from "react";
import {createRoot} from "react-dom/client";
import {MemoryRouter, Route, Routes, useLocation, useNavigate} from "react-router-dom";
import {allThingsQueryKey} from "@/app/allThings";
import {queryClient} from "@/app/queryClient";
import {TestProviders} from "@/test/renderWithProviders";
import type {AllThingsResponse} from "@/models/AllThings";

const Address = () => {
    const {pathname, search} = useLocation();
    const navigate = useNavigate();
    return <>
        <output data-testid="address">{pathname + search}</output>
        <button type="button" onClick={() => void navigate(-1)}>browser back</button>
    </>;
};

/** Renders a page at an address, with the home already loaded. Returns what takes it down again. */
export const renderPage = (home: AllThingsResponse, address: string, path: string, page: ReactNode): (() => void) => {
    queryClient.setQueryData(allThingsQueryKey(), home);
    const container = document.createElement("div");
    document.body.appendChild(container);
    const root = createRoot(container);
    root.render(
        <TestProviders>
            <MemoryRouter initialEntries={["/before", address]} initialIndex={1}>
                <Address/>
                <Suspense fallback="…">
                    <Routes>
                        <Route path={path} element={page}/>
                        <Route path="*" element={null}/>
                    </Routes>
                </Suspense>
            </MemoryRouter>
        </TestProviders>
    );
    return () => root.unmount();
};
