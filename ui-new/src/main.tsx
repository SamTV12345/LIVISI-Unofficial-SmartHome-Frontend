import React from 'react'
import ReactDOM from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import './index.css'
import { AppProviders } from '@/app/AppProviders'
import { createAppRouter } from '@/app/router'
import { applySystemTheme } from '@/app/theme'

applySystemTheme()

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
    <React.StrictMode>
        <AppProviders>
            <RouterProvider router={createAppRouter()} />
        </AppProviders>
    </React.StrictMode>,
)
