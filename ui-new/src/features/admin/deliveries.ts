import { useQueryClient } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { apiQueryClient } from '@/lib/api/openapiClient'
import type { components } from '@/lib/api/schema'
import { toast } from '@/lib/useToast'

export type Delivery = components['schemas']['EventDeliveryDoc']
export type DeliveryStatus = 'pending' | 'processing' | 'done' | 'failed' | 'dead'

export const STATUSES: DeliveryStatus[] = ['dead', 'failed', 'pending', 'processing', 'done']

/** Statuses that need attention stand out. */
export const needsAttention = (status: string) => status === 'dead' || status === 'failed'

export const canRetry = needsAttention

export const formatEventDate = (iso: string, locale: string) =>
    new Date(iso).toLocaleString(locale, { dateStyle: 'short', timeStyle: 'medium' })

const isEventsQuery = (queryKey: readonly unknown[]) =>
    typeof queryKey[1] === 'string' && queryKey[1].startsWith('/events/')

export const useRetryDelivery = () => {
    const { t } = useTranslation()
    const queryClient = useQueryClient()

    return apiQueryClient.useMutation('post', '/events/deliveries/{event_seq}/{handler}/retry', {
        onSuccess: async () => {
            toast({ title: t('ui_new.events.retry_queued') })
            await queryClient.invalidateQueries({ predicate: (query) => isEventsQuery(query.queryKey) })
        },
        onError: () => {
            toast({ title: t('ui_new.events.retry_failed') })
        },
    })
}
