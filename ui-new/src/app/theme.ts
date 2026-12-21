import { useSyncExternalStore } from 'react'

/** Follows the system's light/dark preference and keeps the `dark` class of <html> in sync. */
export const applySystemTheme = () => {
    if (typeof window === 'undefined') return

    const root = document.documentElement
    const media = window.matchMedia('(prefers-color-scheme: dark)')

    const sync = (isDark: boolean) => {
        root.classList.toggle('dark', isDark)
    }

    sync(media.matches)

    if (typeof media.addEventListener === 'function') {
        media.addEventListener('change', (event) => {
            sync(event.matches)
        })
    } else {
        media.addListener((event) => {
            sync(event.matches)
        })
    }
}

const subscribeToTheme = (changed: () => void) => {
    const observer = new MutationObserver(changed)
    observer.observe(document.documentElement, { attributeFilter: ['class'] })
    return () => observer.disconnect()
}

/** For what cannot be styled with `dark:` classes, like the charts. */
export const useIsDark = () =>
    useSyncExternalStore(subscribeToTheme, () => document.documentElement.classList.contains('dark'))
