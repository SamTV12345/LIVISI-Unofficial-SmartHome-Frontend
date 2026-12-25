import { useMutation } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { openapiFetchClient } from '@/lib/api/openapiClient'
import type { components } from '@/lib/api/schema'

export type UnrecognizedEvent = components['schemas']['UnrecognizedEventDoc']

export const exportName = (now: Date) => `unknown-events-${now.toISOString().slice(0, 10)}.json`

/** Saves the events as a file, as they are stored now and not as the page showed them last. */
export const useExportUnrecognizedEvents = () => {
    const { t } = useTranslation()
    return useMutation({
        meta: { failed: t('ui_new.unrecognized_events.export_failed') },
        mutationFn: async () => {
            const { data } = await openapiFetchClient.GET('/events/unrecognized')
            const file = new Blob([JSON.stringify(data ?? [], null, 2)], { type: 'application/json' })
            const link = document.createElement('a')
            link.href = URL.createObjectURL(file)
            link.download = exportName(new Date())
            link.click()
            URL.revokeObjectURL(link.href)
        },
    })
}
