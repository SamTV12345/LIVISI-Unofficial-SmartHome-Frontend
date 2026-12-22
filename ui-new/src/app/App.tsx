import {Outlet} from "react-router-dom";
import {NavBar} from "@/app/layout/NavBar";
import {useRealtimeSync} from "@/app/realtime/useRealtimeSync";
import {useAllThings} from "@/app/allThings";

function App() {
    // Loads /api/all once; every screen reads the same cache entry, the socket patches it.
    useAllThings();
    useRealtimeSync();

    // The space at the bottom is for the tab bar of the phone.
    return <div className="mx-auto min-h-dvh max-w-7xl px-4 pb-32 md:px-10 md:pb-12">
        <NavBar/>
        <main><Outlet/></main>
    </div>;
}

export default App;
