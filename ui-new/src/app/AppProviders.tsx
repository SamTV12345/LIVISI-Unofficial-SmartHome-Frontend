import { QueryClientProvider } from '@tanstack/react-query'
import { type ReactNode, Suspense } from 'react'
import { I18nextProvider } from 'react-i18next'
import { AppErrorBoundary } from '@/app/AppErrorBoundary'
import { PageSkeleton } from '@/app/layout/PageSkeleton'
import { queryClient } from '@/app/queryClient'
import { Toaster } from '@/components/ui/Toaster'
import { i18next } from '@/language/i18n'

export const AppProviders = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>
        <I18nextProvider i18n={i18next}>
            <Suspense fallback={<PageSkeleton />}>
                <AppErrorBoundary>{children}</AppErrorBoundary>
            </Suspense>
            <Toaster />
        </I18nextProvider>
    </QueryClientProvider>
)
