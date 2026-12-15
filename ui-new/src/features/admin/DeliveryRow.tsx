import { useTranslation } from 'react-i18next'
import { cn } from '@/lib/utils'
import { canRetry, type Delivery, formatEventDate, needsAttention } from './deliveries'

type DeliveryRowProps = {
    delivery: Delivery
    retrying: boolean
    onRetry: () => void
}

export const DeliveryRow = ({ delivery, retrying, onRetry }: DeliveryRowProps) => {
    const { t, i18n } = useTranslation()
    const { status } = delivery

    return (
        <tr className="border-b border-gray-200 align-top dark:border-slate-700">
            <td className="whitespace-nowrap px-2 py-3">{formatEventDate(delivery.occurredAt, i18n.language)}</td>
            <td className="px-2 py-3">
                <details>
                    <summary className="cursor-pointer">
                        {delivery.eventType} <span className="text-slate-500">v{delivery.eventVersion}</span>
                    </summary>
                    <pre className="mt-2 max-w-md overflow-x-auto rounded-md bg-gray-100 p-2 text-xs dark:bg-slate-800">
                        {JSON.stringify(delivery.payload, null, 2)}
                    </pre>
                </details>
            </td>
            <td className="px-2 py-3">{delivery.handler}</td>
            <td className="px-2 py-3">
                <span
                    className={cn(
                        'rounded-full px-2 py-0.5 text-xs',
                        needsAttention(status)
                            ? 'bg-red-100 text-red-700 dark:bg-red-950 dark:text-red-300'
                            : 'bg-gray-100 text-slate-700 dark:bg-slate-800 dark:text-slate-200',
                    )}
                >
                    {t(`ui_new.events.status_${status}`, { defaultValue: status })}
                </span>
                {delivery.lastError && (
                    <div className="mt-1 max-w-xs break-words text-xs text-slate-500">{delivery.lastError}</div>
                )}
                {status === 'failed' && (
                    <div className="mt-1 text-xs text-slate-500">
                        {t('ui_new.events.next_attempt', {
                            time: formatEventDate(delivery.nextAttemptAt, i18n.language),
                        })}
                    </div>
                )}
            </td>
            <td className="px-2 py-3 tabular-nums">{delivery.attempts}</td>
            <td className="px-2 py-3">
                {canRetry(status) && (
                    <button
                        type="button"
                        className="text-cyan-700 hover:underline disabled:opacity-50"
                        onClick={onRetry}
                        disabled={retrying}
                    >
                        {t('ui_new.events.retry')}
                    </button>
                )}
            </td>
        </tr>
    )
}
