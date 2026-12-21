import { page, userEvent } from 'vitest/browser'
import { http, HttpResponse } from 'msw'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createRoot, type Root } from 'react-dom/client'
import { MemoryRouter } from 'react-router-dom'
import { queryClient } from '@/app/queryClient'
import { UnrecognizedEvents } from '@/features/admin/UnrecognizedEvents'
import { i18next } from '@/language/i18n'
import { worker } from '@/test/msw/browser'
import { TestProviders } from '@/test/renderWithProviders'

let root: Root | null = null

const motion = {
    id: 2,
    receivedAt: '2026-12-21T20:00:00Z',
    reason: 'unknown_properties',
    eventType: 'StateChanged',
    source: '/capability/abc',
    payload: { type: 'StateChanged', properties: { motionDetectedCount: 7 } },
}
const nonsense = {
    id: 1,
    receivedAt: '2026-12-21T19:00:00Z',
    reason: 'malformed',
    eventType: null,
    source: null,
    payload: 'not json',
}

const renderEvents = (events: unknown[]) => {
    worker.use(http.get('/events/unrecognized', () => HttpResponse.json(events)))
    const container = document.createElement('div')
    document.body.appendChild(container)
    root = createRoot(container)
    root.render(
        <TestProviders>
            <MemoryRouter>
                <UnrecognizedEvents />
            </MemoryRouter>
        </TestProviders>,
    )
}

describe('UnrecognizedEvents', () => {
    beforeEach(async () => {
        await i18next.changeLanguage('en')
        queryClient.clear()
    })

    afterEach(() => {
        root?.unmount()
        root = null
        document.body.innerHTML = ''
        vi.restoreAllMocks()
    })

    it('shows why an event is unknown and what it contained', async () => {
        renderEvents([motion, nonsense])

        await expect.element(page.getByText('Unknown properties')).toBeInTheDocument()
        await expect.element(page.getByText('Not a valid event')).toBeInTheDocument()
        await userEvent.click(page.getByText('StateChanged', { exact: true }))
        await expect.element(page.getByText(/motionDetectedCount.*7/)).toBeVisible()
        await userEvent.click(page.getByText('Without a type'))
        await expect.element(page.getByText('not json')).toBeVisible()
    })

    it('exports the events with their content as a file', async () => {
        let file: Blob | undefined
        let name = ''
        vi.spyOn(URL, 'createObjectURL').mockImplementation((blob) => {
            file = blob as Blob
            return 'blob:test'
        })
        vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
            name = this.download
        })
        renderEvents([motion, nonsense])

        await userEvent.click(page.getByRole('button', { name: 'Export' }))

        await expect.poll(() => name).toMatch(/^unknown-events-\d{4}-\d{2}-\d{2}\.json$/)
        expect(JSON.parse(await file!.text())).toEqual([motion, nonsense])
    })

    it('has nothing to export while there is no unknown event', async () => {
        renderEvents([])

        await expect.element(page.getByText('No unknown event has arrived so far.')).toBeInTheDocument()
        await expect.element(page.getByRole('button', { name: 'Export' })).toBeDisabled()
    })
})
