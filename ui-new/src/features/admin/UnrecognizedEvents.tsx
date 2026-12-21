import { Download } from 'lucide-react'
import { useTranslation } from 'react-i18next'
import { PageBox } from '@/components/ui/PageBox'
import { PrimaryButton } from '@/components/ui/PrimaryButton'
import { apiQueryClient } from '@/lib/api/openapiClient'
import { formatEventDate } from './deliveries'
import { useExportUnrecognizedEvents } from './exportEvents'

const REFRESH_MS = 10_000

/** What the controller sent that the gateway has no type for, to look at and to pass on. */
export const UnrecognizedEvents = () => {
    const { t, i18n } = useTranslation()
    const events = apiQueryClient.useQuery('get', '/events/unrecognized', {}, { refetchInterval: REFRESH_MS })
    const exportEvents = useExportUnrecognizedEvents()
    const rows = events.data ?? []

    return (
        <PageBox title={t('ui_new.unrecognized_events.title')} description={t('ui_new.unrecognized_events.description')}>
            <PrimaryButton
                className="sm:w-auto"
                disabled={rows.length === 0 || exportEvents.isPending}
                onClick={() => exportEvents.mutate()}
            >
                <Download size={14} className="mr-2" aria-hidden />
                {t('ui_new.unrecognized_events.export')}
            </PrimaryButton>
            {exportEvents.isError && (
                <p role="alert" className="mt-3 text-sm text-red-600">
                    {t('ui_new.unrecognized_events.export_failed')}
                </p>
            )}

            {events.isError && (
                <p role="alert" className="mt-3 text-sm text-red-600">
                    {t('ui_new.unrecognized_events.load_failed')}
                </p>
            )}
            {events.isSuccess && rows.length === 0 && (
                <p className="mt-3 text-sm text-slate-500">{t('ui_new.unrecognized_events.none')}</p>
            )}
            {rows.length > 0 && (
                <div className="mt-3 overflow-x-auto">
                    <table className="w-full text-left text-sm" data-testid="unrecognized-events">
                        <thead>
                            <tr className="border-b border-gray-200 dark:border-slate-700">
                                <th className="px-2 py-3">{t('ui_new.events.occurred')}</th>
                                <th className="px-2 py-3">{t('ui_new.events.type')}</th>
                                <th className="px-2 py-3">{t('ui_new.unrecognized_events.reason')}</th>
                                <th className="px-2 py-3">{t('ui_new.unrecognized_events.source')}</th>
                            </tr>
                        </thead>
                        <tbody>
                            {rows.map((event) => (
                                <tr key={event.id} className="border-b border-gray-200 align-top dark:border-slate-700">
                                    <td className="whitespace-nowrap px-2 py-3">
                                        {formatEventDate(event.receivedAt, i18n.language)}
                                    </td>
                                    <td className="px-2 py-3">
                                        <details>
                                            <summary className="cursor-pointer">
                                                {event.eventType ?? t('ui_new.unrecognized_events.no_type')}
                                            </summary>
                                            <pre className="mt-2 max-h-96 max-w-md overflow-auto rounded-md bg-gray-100 p-2 text-xs dark:bg-slate-800">
                                                {typeof event.payload === 'string'
                                                    ? event.payload
                                                    : JSON.stringify(event.payload, null, 2)}
                                            </pre>
                                        </details>
                                    </td>
                                    <td className="px-2 py-3">
                                        {t(`ui_new.unrecognized_events.reason_${event.reason}`, { defaultValue: event.reason })}
                                    </td>
                                    <td className="break-all px-2 py-3 font-mono text-xs">{event.source ?? '–'}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}
        </PageBox>
    )
}
