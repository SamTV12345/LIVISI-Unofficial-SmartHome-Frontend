import {createPortal} from "react-dom";

export const LoadingScreen = ()=>{
    return createPortal(<div>
        <div className="fixed top-0 left-0 w-screen h-screen bg-black bg-opacity-50 z-50 flex flex-col gap-3 justify-center items-center">
            <div className="animate-spin rounded-full h-32 w-32 border-t-2 border-b-2 border-line-strong"></div>
        </div>
    </div>,document.getElementById('loading')!)
}
