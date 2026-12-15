import {lazy} from "react";

export const HomeViewLazyLoad = lazy(()=>import('@/features/home/HomeScreen').then(module=> {
    return{default:module["HomeScreen"]}
}))

export const AppViewLazyLoad = lazy(()=>import('@/app/App').then(module=> {
    return{default:module["default"]}
}))
