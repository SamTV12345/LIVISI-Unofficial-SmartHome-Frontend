use axum::Router;
use axum::middleware;
use axum::routing::{delete, get, post, put};

use crate::application::AppState;
use crate::web::admin::{
    get_event_deliveries, get_event_stats, get_unrecognized_events, retry_event_delivery,
};
use crate::web::auth::{auth_middleware, get_api_config, login};
use crate::web::device_keys::{export_device_keys, get_device_keys, put_device_keys};
use crate::web::energy::get_energy_history;
use crate::web::handlers::*;
use crate::web::health::{liveness_probe, readiness_probe};
use crate::web::heating::{get_heating_report, put_preheat};
use crate::web::history::get_history;
use crate::web::images::{delete_image, get_image, get_images_of_camera};
use crate::web::mqtt::{get_mqtt, put_mqtt};
use crate::web::notifications::{
    create_signal, delete_message, forget_push, get_notifications, put_message, put_sms,
    register_push, send_test,
};
use crate::web::plugin_texts::get_message_templates;
use crate::web::receiver::{get_receiver, pair_device};
use crate::web::restore::{get_restore, start_restore, stop_restore};
use crate::web::rules::{
    call_webhook, delete_rule, get_rules, put_rule, put_rule_sources, run_rule,
};
use crate::web::ui::{get_images, get_resources, get_ui_file, index, root_redirect, ui_redirect};
use crate::web::watchdog::{get_watchdog, put_watchdog};
use crate::web::ws::start_connection;

pub fn build(state: AppState) -> Router {
    let secured_router = Router::new()
        .route("/websocket", get(start_connection))
        .route(
            "/email/settings",
            get(get_email_settings).put(update_email_settings),
        )
        .route("/email/test", get(test_email))
        .route(
            "/sentry/settings",
            get(get_sentry_settings).put(update_sentry_settings),
        )
        .route("/sentry/test", post(test_sentry_notification))
        .route("/notifications", get(get_notifications))
        .route(
            "/notifications/messages/{id}",
            put(put_message).delete(delete_message),
        )
        .route("/notifications/signals", post(create_signal))
        .route("/notifications/sms", put(put_sms))
        .route("/notifications/push", post(register_push))
        .route("/notifications/push/{device}", delete(forget_push))
        .route("/notifications/test", post(send_test))
        .route("/device-keys", get(get_device_keys).put(put_device_keys))
        .route("/rules", get(get_rules))
        .route("/rules/sources", put(put_rule_sources))
        .route("/rules/{id}", put(put_rule).delete(delete_rule))
        .route("/rules/{id}/run", post(run_rule))
        .route("/device-keys/export", get(export_device_keys))
        .route("/watchdog", get(get_watchdog).put(put_watchdog))
        .route("/mqtt/settings", get(get_mqtt).put(put_mqtt))
        .route("/receiver", get(get_receiver))
        .route("/receiver/pair", post(pair_device))
        .route("/restore", get(get_restore))
        .route("/restore/start", post(start_restore))
        .route("/restore/stop", post(stop_restore))
        .route(
            "/exposure/{protocol}",
            get(get_exposure).put(put_exposure_switch),
        )
        .route(
            "/exposure/matter/pairing-window",
            post(post_reopen_matter_pairing_window),
        )
        .route("/exposure/{protocol}/{device}", put(put_exposure))
        .route("/data/capability", get(get_capabilities_temperature))
        .route("/status", get(get_status))
        .route("/users", get(get_users))
        .route("/device", get(get_devices).post(create_device))
        .route(
            "/device/{id}",
            put(update_device_by_id).delete(delete_device_by_id),
        )
        .route("/device/states", get(get_device_states))
        .route("/product", get(get_products))
        .route("/product/{product_type}/install", post(install_product))
        .route("/product/hash", get(get_hash))
        .route("/message", get(get_messages))
        .route(
            "/message/{message_id}",
            get(get_message_by_id)
                .put(update_message_by_id)
                .delete(delete_message_by_id),
        )
        .route("/location", get(get_locations).post(create_location))
        .route(
            "/location/{id}",
            get(get_location_by_id)
                .put(update_location)
                .delete(delete_location),
        )
        .route("/history", get(get_history))
        .route("/heating-report", get(get_heating_report))
        .route("/heating-report/{location}/preheat", put(put_preheat))
        .route("/energy-history", get(get_energy_history))
        .route("/image", get(get_images_of_camera))
        .route("/image/{id}", get(get_image).delete(delete_image))
        .route("/capability", get(get_capabilities))
        .route("/capability/states", get(get_capability_states))
        .route("/capability/{id}", get(get_capability_by_id))
        .route("/capability/{id}/config", put(update_capability_config))
        .route("/userstorage", get(get_user_storage))
        .route("/home/setup", get(get_home_setup).put(update_home_setup))
        .route("/service/sun-times", get(get_sun_times))
        .route("/action", post(post_action))
        .route("/shc/logging", post(set_shc_logging))
        .route("/relationship", get(get_relationship))
        .route("/localtoken", get(get_local_tokens))
        .route(
            "/interaction",
            get(get_interactions).post(create_interaction),
        )
        .route(
            "/interaction/{id}",
            get(get_interaction_by_id)
                .put(update_interaction_by_id)
                .delete(delete_interaction_by_id),
        )
        .route("/interaction/{id}/trigger", post(trigger_interaction))
        .route("/api/all", get(get_all_api))
        .route("/message-templates", get(get_message_templates))
        .route("/unmount", get(unmount_usb_storage))
        .route("/usb_storage", get(get_usb_status))
        .route("/api-docs/openapi.json", get(get_openapi_json))
        .route("/events/stats", get(get_event_stats))
        .route("/events/deliveries", get(get_event_deliveries))
        .route("/events/unrecognized", get(get_unrecognized_events))
        .route(
            "/events/deliveries/{event_seq}/{handler}/retry",
            post(retry_event_delivery),
        )
        .route_layer(middleware::from_fn_with_state(
            state.auth_runtime.clone(),
            auth_middleware,
        ));

    Router::new()
        .route("/", get(root_redirect))
        .route("/api/server", get(get_api_config))
        .route("/health/live", get(liveness_probe))
        .route("/health/ready", get(readiness_probe))
        .route("/login", post(login))
        .route("/hooks/{secret}", post(call_webhook))
        .route("/images/{*tail}", get(get_images))
        .route("/resources/{*tail}", get(get_resources))
        .route("/ui", get(ui_redirect))
        .route("/ui/", get(index))
        .route("/ui/{*path}", get(get_ui_file))
        .merge(secured_router)
        .with_state(state)
}
