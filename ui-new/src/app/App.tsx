import '@/App.css'
import {Outlet} from "react-router-dom";
import {NavBar} from "@/app/layout/NavBar";
import {useRealtimeSync} from "@/app/realtime/useRealtimeSync";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {AllThingsResponse, useContentModel} from "@/app/store";
import {useEffect} from "react";
import {queryClient} from "@/app/queryClient";

function App() {
    const setAllThings = useContentModel((state) => state.setAllThings);
    const allThings = useContentModel((state) => state.allThings);
    const {data: allApiData} = apiQueryClient.useSuspenseQuery("get", "/api/all");

    useEffect(() => {
        if (allApiData) {
            setAllThings(allApiData as AllThingsResponse);
        }
    }, [allApiData, setAllThings]);

    useEffect(() => {
        if (!allThings) return;

        queryClient.setQueryData(apiQueryClient.queryOptions("get", "/message").queryKey, allThings.messages);
        queryClient.setQueryData(apiQueryClient.queryOptions("get", "/location").queryKey, allThings.locations);
        queryClient.setQueryData(apiQueryClient.queryOptions("get", "/interaction").queryKey, allThings.interactions ?? []);
    }, [allThings?.interactions, allThings?.locations, allThings?.messages, allThings]);

    useRealtimeSync({skipInitialFetch: true});


    return <div className="shadow-2xl" id='content'>
            <NavBar/>

        <Outlet/>
    </div>
}

export default App
