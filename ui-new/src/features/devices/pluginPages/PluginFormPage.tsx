import {DevicePinPage, EncryptionKeyPage, LockCodePage, LockPinPage} from "@/features/devices/pluginPages/CodeForms";
import {FeedInLimitPage, FeedInLimitQuestionPage, ScenarioOfferPage, ShutterCalibrationPage, SirenTestPage} from "@/features/devices/pluginPages/HardwarePages";
import {HeatingCircuitsPage} from "@/features/devices/pluginPages/HeatingCircuitsPage";
import {CameraPage, GatewayIpPage, HeatingPairingPage, MacAddressPage} from "@/features/devices/pluginPages/NetworkForms";
import {PageCard} from "@/features/devices/pluginPages/parts";
import type {PluginForm, PluginPageProps} from "@/features/devices/pluginPages/pluginForm";
import {TariffPage} from "@/features/devices/pluginPages/TariffPage";

/** Draws a page that a plugin of the original app programs itself. */
export const PluginFormPage = ({form, ...props}: PluginPageProps<PluginForm>) => {
    switch (form.custom) {
        case "tariff": return <TariffPage {...props} form={form}/>;
        case "encryptionKey": return <EncryptionKeyPage {...props} form={form}/>;
        case "gatewayIp": return <GatewayIpPage {...props} form={form}/>;
        case "devicePin": return <DevicePinPage {...props} form={form}/>;
        case "camera": return <CameraPage {...props} form={form}/>;
        case "heatingCircuits": return <HeatingCircuitsPage {...props} form={form}/>;
        case "shutterCalibration": return <ShutterCalibrationPage {...props} form={form}/>;
        case "sirenTest": return <SirenTestPage {...props} form={form}/>;
        case "macAddress": return <MacAddressPage {...props} form={form}/>;
        case "lockCode": return <LockCodePage {...props} form={form}/>;
        case "lockPin": return <LockPinPage {...props} form={form}/>;
        case "scenarioOffer": return <ScenarioOfferPage {...props} form={form}/>;
        case "feedInLimitQuestion": return <FeedInLimitQuestionPage {...props} form={form}/>;
        case "feedInLimit": return <FeedInLimitPage {...props} form={form}/>;
        case "heatingPairing": return <HeatingPairingPage {...props} form={form}/>;
        // No way on from here: the controller does not take another device of this product.
        case "deviceLimit": return <PageCard title={form.texts.NoWakeOnLanDetectedTitle}><p>{form.texts.NoWakeOnLanDetected}</p></PageCard>;
    }
};
