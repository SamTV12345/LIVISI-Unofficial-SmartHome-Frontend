import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { PageBox } from '@/components/ui/PageBox'
import { PageComponent } from '@/components/ui/PageComponent'
import { apiQueryClient } from '@/lib/api/openapiClient'
import { cn } from '@/lib/utils'
import { DeliveryRow } from './DeliveryRow'
import { needsAttention, STATUSES, useRetryDelivery } from './deliveries'
import { UnrecognizedEvents } from './UnrecognizedEvents'

const REFRESH_MS = 10_000

/** Event deliveries to the handlers (alerts, snapshots): counts per status, the list, and retries. */
export const EventsPage = () => {
    const { t } = useTranslation()
    const [status, setStatus] = useState<string>('dead')
    const stats = apiQueryClient.useQuery('get', '/events/stats', {}, { refetchInterval: REFRESH_MS })
    const deliveries = apiQueryClient.useQuery(
        'get',
        '/events/deliveries',
        { params: { query: { status, limit: 200 } } },
        { refetchInterval: REFRESH_MS },
    )
    const retry = useRetryDelivery()
    const rows = deliveries.data ?? []

    return (
        <PageComponent title={t('ui_new.events.title')} to="/settings">
            <div className="space-y-4 p-4 md:p-6">
                <PageBox variant="gray" description={t('ui_new.events.description')} />

                <div className="flex flex-wrap gap-3" data-testid="event-stats">
                    {STATUSES.map((s) => (
                        <button
                            key={s}
                            type="button"
                            aria-pressed={status === s}
                            onClick={() => setStatus(s)}
                            className={cn(
                                'flex items-center gap-2 rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm dark:border-slate-700 dark:bg-slate-900',
                                status === s && 'border-cyan-600 dark:border-cyan-400',
                                needsAttention(s) && (stats.data?.[s] ?? 0) > 0 && 'text-red-700',
                            )}
                        >
                            <span>{t(`ui_new.events.status_${s}`)}</span>
                            <span className="font-medium tabular-nums">{stats.isPending ? '–' : (stats.data?.[s] ?? 0)}</span>
                        </button>
                    ))}
                </div>

                <PageBox>
                    {deliveries.isPending ? (
                        <div className="text-sm text-slate-500">{t('ui_new.common.loading', { defaultValue: '…' })}</div>
                    ) : rows.length === 0 ? (
                        <div className="text-sm text-slate-500">{t('ui_new.events.none')}</div>
                    ) : (
                        <div className="overflow-x-auto">
                            <table className="w-full text-left text-sm" data-testid="event-deliveries">
                                <thead>
                                    <tr className="border-b border-gray-200 dark:border-slate-700">
                                        <th className="px-2 py-3">{t('ui_new.events.occurred')}</th>
                                        <th className="px-2 py-3">{t('ui_new.events.type')}</th>
                                        <th className="px-2 py-3">{t('ui_new.events.handler')}</th>
                                        <th className="px-2 py-3">{t('ui_new.events.status')}</th>
                                        <th className="px-2 py-3">{t('ui_new.events.attempts')}</th>
                                        <th className="px-2 py-3" />
                                    </tr>
                                </thead>
                                <tbody>
                                    {rows.map((delivery) => (
                                        <DeliveryRow
                                            key={`${delivery.eventSeq}-${delivery.handler}`}
                                            delivery={delivery}
                                            retrying={retry.isPending}
                                            onRetry={() => retry.mutate({ params: { path: { event_seq: delivery.eventSeq, handler: delivery.handler } } })}
                                        />
                                    ))}
                                </tbody>
                            </table>
                        </div>
                    )}
                </PageBox>

                <UnrecognizedEvents />
            </div>
        </PageComponent>
    )
}
