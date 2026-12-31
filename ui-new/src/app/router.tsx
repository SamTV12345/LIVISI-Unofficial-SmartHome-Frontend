import type { ComponentType } from 'react'
import { createBrowserRouter, type RouteObject } from 'react-router-dom'
import { Root } from '@/app/Root'
import { RouteErrorPage } from '@/app/RouteErrorPage'
import { AuthWrapper } from '@/features/auth/AuthWrapper'

/**
 * A route component in its own chunk. The router loads it before it
 * navigates, so pages need no Suspense of their own.
 */
const page =
    <Module,>(load: () => Promise<Module>, pick: (module: Module) => ComponentType) =>
    async () => ({ Component: pick(await load()) })

const homePage = page(
    () => import('@/features/home/HomePage'),
    (module) => module.HomePage,
)
const devicesPage = page(
    () => import('@/features/devices/DevicesPage'),
    (module) => module.DevicesPage,
)
const heatingReportPage = page(
    () => import('@/features/rooms/HeatingReportPage'),
    (module) => module.HeatingReportPage,
)
const roomPage = page(
    () => import('@/features/rooms/RoomPage'),
    (module) => module.RoomPage,
)
const selectDevicePage = page(
    () => import('@/features/devices/wizard/SelectDevicePage'),
    (module) => module.SelectDevicePage,
)
const deviceIntroPage = page(
    () => import('@/features/devices/wizard/DeviceIntroPage'),
    (module) => module.DeviceIntroPage,
)
const deviceStepPage = page(
    () => import('@/features/devices/wizard/DeviceStepPage'),
    (module) => module.DeviceStepPage,
)
const addDevicePage = page(
    () => import('@/features/devices/discovery/AddDevicePage'),
    (module) => module.AddDevicePage,
)
const deviceDetailPage = page(
    () => import('@/features/devices/DeviceDetailPage'),
    (module) => module.DeviceDetailPage,
)
const historyScreen = page(
    () => import('@/features/devices/HistoryScreen'),
    (module) => module.HistoryScreen,
)
const servicesScreen = page(
    () => import('@/features/services/ServicesScreen'),
    (module) => module.ServicesScreen,
)
const mobileAccessScreen = page(
    () => import('@/features/services/MobileAccessScreen'),
    (module) => module.MobileAccessScreen,
)
const automationsPage = page(
    () => import('@/features/automation/AutomationsPage'),
    (module) => module.AutomationsPage,
)
const gatewayRulesPage = page(
    () => import('@/features/automation/gatewayRules/GatewayRulesPage'),
    (module) => module.GatewayRulesPage,
)
const scenarioDetailScreen = page(
    () => import('@/features/automation/ScenarioDetailScreen'),
    (module) => module.ScenarioDetailScreen,
)
const userStatesPage = page(
    () => import('@/features/states/UserStatesPage'),
    (module) => module.UserStatesPage,
)
const statesScreen = page(
    () => import('@/features/states/StatesScreen'),
    (module) => module.StatesScreen,
)
const newsPage = page(
    () => import('@/features/messages/NewsPage'),
    (module) => module.NewsPage,
)
const detailedMessageScreen = page(
    () => import('@/features/messages/DetailedMessageScreen'),
    (module) => module.DetailedMessageScreen,
)
const settingsPage = page(
    () => import('@/features/settings/SettingsPage'),
    (module) => module.SettingsPage,
)
const deviceDriversPage = page(
    () => import('@/features/settings/drivers/DeviceDrivers'),
    (module) => module.DeviceDrivers,
)
const networkPage = page(
    () => import('@/features/settings/network/NetworkPage'),
    (module) => module.NetworkPage,
)
const lanPage = page(
    () => import('@/features/settings/network/LANPage'),
    (module) => module.LANPage,
)
const wlanPage = page(
    () => import('@/features/settings/network/WLANPage'),
    (module) => module.WLANPage,
)
const deviceLocationsPage = page(
    () => import('@/features/settings/locations/DeviceLocations'),
    (module) => module.DeviceLocations,
)
const locationUpdateScreen = page(
    () => import('@/features/settings/locations/LocationUpdateScreen'),
    (module) => module.LocationUpdateScreen,
)
const controllerPage = page(
    () => import('@/features/settings/controller/ControllerPage'),
    (module) => module.ControllerPage,
)
const generalPage = page(
    () => import('@/features/settings/general/GeneralPage'),
    (module) => module.GeneralPage,
)
const loggingPage = page(
    () => import('@/features/settings/logging/LoggingPage'),
    (module) => module.LoggingPage,
)
const emailPage = page(
    () => import('@/features/settings/email/EmailPage'),
    (module) => module.EmailPage,
)
const matterPage = page(
    () => import('@/features/settings/matter/MatterPage'),
    (module) => module.MatterPage,
)
const homekitPage = page(
    () => import('@/features/settings/homekit/HomeKitPage'),
    (module) => module.HomeKitPage,
)
const mqttPage = page(
    () => import('@/features/settings/mqtt/MqttPage'),
    (module) => module.MqttPage,
)
const watchdogPage = page(
    () => import('@/features/settings/watchdog/WatchdogPage'),
    (module) => module.WatchdogPage,
)
const receiverPage = page(
    () => import('@/features/settings/receiver/ReceiverPage'),
    (module) => module.ReceiverPage,
)
const deviceKeysPage = page(
    () => import('@/features/settings/keys/DeviceKeysPage'),
    (module) => module.DeviceKeysPage,
)
const localTokensPage = page(
    () => import('@/features/settings/localtokens/LocalTokensPage'),
    (module) => module.LocalTokensPage,
)
const factoryResetPage = page(
    () => import('@/features/settings/factoryReset/FactoryResetPage'),
    (module) => module.FactoryResetPage,
)
const restorePage = page(
    () => import('@/features/settings/restore/RestorePage'),
    (module) => module.RestorePage,
)
const notificationsPage = page(
    () => import('@/features/notifications/NotificationsPage'),
    (module) => module.NotificationsPage,
)
const sentryPage = page(
    () => import('@/features/sentry/SentryPage'),
    (module) => module.SentryPage,
)
const eventsPage = page(
    () => import('@/features/admin/EventsPage'),
    (module) => module.EventsPage,
)
const imprintPage = page(
    () => import('@/features/settings/Imprint'),
    (module) => module.Imprint,
)
const helpPage = page(
    () => import('@/features/help/HelpPage'),
    (module) => module.HelpPage,
)
const aboutPage = page(
    () => import('@/features/help/AboutPage'),
    (module) => module.AboutPage,
)
const deviceHelpPage = page(
    () => import('@/features/help/DeviceHelpPage'),
    (module) => module.DeviceHelpPage,
)
const errorPage = page(
    () => import('@/features/help/ErrorPage'),
    (module) => module.ErrorPage,
)
const errorAdvancedPage = page(
    () => import('@/features/help/ErrorAdvancedPage'),
    (module) => module.ErrorAdvancedPage,
)
const loginPage = page(
    () => import('@/features/auth/Login'),
    ({ LoginComponent }) =>
        () => (
            <AuthWrapper>
                <LoginComponent />
            </AuthWrapper>
        ),
)
const notFoundPage = page(
    () => import('@/app/NotFoundPage'),
    (module) => module.Page404,
)

const scenarioRoutes: RouteObject[] = [
    { index: true, lazy: automationsPage },
    { path: 'rules', lazy: gatewayRulesPage },
    { path: ':id', lazy: scenarioDetailScreen },
]

export const routes: RouteObject[] = [
    {
        path: '/',
        errorElement: <RouteErrorPage />,
        children: [
            {
                path: '',
                element: (
                    <AuthWrapper>
                        <Root />
                    </AuthWrapper>
                ),
                children: [
                    { index: true, lazy: homePage },
                    { path: 'home', lazy: homePage },
                    {
                        path: 'devices',
                        children: [
                            { index: true, lazy: devicesPage },
                            { path: 'add', lazy: addDevicePage },
                            { path: 'add/select', lazy: selectDevicePage },
                            { path: 'add/:deviceId', lazy: deviceIntroPage },
                            { path: 'add/:deviceId/step/:step', lazy: deviceStepPage },
                            { path: 'add/:deviceId/search', lazy: addDevicePage },
                            { path: ':id', lazy: deviceDetailPage },
                        ],
                    },
                    { path: 'rooms/:id', lazy: roomPage },
                    { path: 'heating-report', lazy: heatingReportPage },
                    { path: 'history/:deviceId', lazy: historyScreen },
                    {
                        path: 'services',
                        children: [
                            { index: true, lazy: servicesScreen },
                            { path: 'mobile-access', lazy: mobileAccessScreen },
                        ],
                    },
                    { path: 'automation', children: scenarioRoutes },
                    { path: 'scenarios', children: scenarioRoutes },
                    {
                        path: 'states',
                        children: [
                            { index: true, lazy: userStatesPage },
                            { path: 'all', lazy: statesScreen },
                        ],
                    },
                    {
                        path: 'news',
                        children: [
                            { index: true, lazy: newsPage },
                            { path: ':id', lazy: detailedMessageScreen },
                        ],
                    },
                    {
                        path: 'settings',
                        children: [
                            { index: true, lazy: settingsPage },
                            { path: 'deviceDrivers', lazy: deviceDriversPage },
                            { path: 'network', lazy: networkPage },
                            { path: 'lan', lazy: lanPage },
                            { path: 'wlan', lazy: wlanPage },
                            { path: 'deviceLocations', lazy: deviceLocationsPage },
                            { path: 'deviceLocations/:id', lazy: locationUpdateScreen },
                            { path: 'general', lazy: generalPage },
                            { path: 'controller', lazy: controllerPage },
                            { path: 'logging', lazy: loggingPage },
                            { path: 'email', lazy: emailPage },
                            { path: 'matter', lazy: matterPage },
                            { path: 'homekit', lazy: homekitPage },
                            { path: 'watchdog', lazy: watchdogPage },
                            { path: 'mqtt', lazy: mqttPage },
                            { path: 'restore', lazy: restorePage },
                            { path: 'keys', lazy: deviceKeysPage },
                            { path: 'local-tokens', lazy: localTokensPage },
                            { path: 'receiver', lazy: receiverPage },
                            { path: 'factory-reset', lazy: factoryResetPage },
                            { path: 'sentry', lazy: sentryPage },
                            { path: 'notifications', lazy: notificationsPage },
                            { path: 'events', lazy: eventsPage },
                            { path: 'imprint', lazy: imprintPage },
                        ],
                    },
                    {
                        path: 'help',
                        children: [
                            { index: true, lazy: helpPage },
                            { path: 'about', lazy: aboutPage },
                            { path: 'devices', lazy: deviceHelpPage },
                            {
                                path: 'errors',
                                children: [
                                    { index: true, lazy: errorPage },
                                    { path: 'advanced', lazy: errorAdvancedPage },
                                ],
                            },
                        ],
                    },
                ],
            },
            { path: 'logincom', lazy: loginPage },
            { path: '*', lazy: notFoundPage },
        ],
    },
]

export const createAppRouter = () => createBrowserRouter(routes, { basename: import.meta.env.BASE_URL })
