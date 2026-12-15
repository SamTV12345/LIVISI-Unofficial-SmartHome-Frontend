import '@/App.css'
import {Outlet} from "react-router-dom";
import {NavBar} from "@/app/layout/NavBar";
import {useRealtimeSync} from "@/app/realtime/useRealtimeSync";
import {useAllThings} from "@/app/allThings";

function App() {
    // Loads /api/all once; every screen reads the same cache entry, the socket patches it.
    useAllThings();
    useRealtimeSync();

    return <div className="shadow-2xl" id='content'>
            <NavBar/>

        <Outlet/>
    </div>
}

export default App
