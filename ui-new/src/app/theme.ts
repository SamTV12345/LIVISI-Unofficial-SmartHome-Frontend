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
