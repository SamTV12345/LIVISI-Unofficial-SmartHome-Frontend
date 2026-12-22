//! The devices as bridged Matter endpoints: clusters whose commands go to the home and whose
//! state follows what the home reports.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use livisi_exposure::domain::{Command, TARGET_MAX, TARGET_MIN};

use rs_matter::dm::clusters::app::level_control::{
    LevelControlHooks, OutOfBandMessage as LevelMessage,
};
use rs_matter::dm::clusters::app::on_off::{EffectVariantEnum, OnOffHooks, OutOfBandMessage};
use rs_matter::dm::clusters::app::thermostat::{
    OutOfBandMessage as ThermostatMessage, SystemModeEnum, ThermostatHooks,
};
use rs_matter::dm::clusters::decl::boolean_state;
use rs_matter::dm::clusters::decl::bridged_device_basic_information::{self, KeepActiveRequest};
use rs_matter::dm::clusters::decl::level_control as level_cluster;
use rs_matter::dm::clusters::decl::occupancy_sensing::{
    self, OccupancyBitmap, OccupancySensorTypeBitmap, OccupancySensorTypeEnum,
};
use rs_matter::dm::clusters::decl::on_off as on_off_cluster;
use rs_matter::dm::clusters::decl::smoke_co_alarm::{
    self, AlarmStateEnum, AllClear, EndOfServiceEnum, ExpressedStateEnum, LowBattery, SmokeAlarm,
};
use rs_matter::dm::clusters::decl::thermostat as thermostat_cluster;
use rs_matter::dm::{Cluster, Dataver, HandlerContext, InvokeContext, ReadContext};
use rs_matter::error::{Error, ErrorCode};
use rs_matter::tlv::{TLVBuilderParent, Utf8StrBuilder};
use rs_matter::utils::sync::MaybeSend;
use rs_matter::utils::timers::{Duration as MatterDuration, Timer};
use rs_matter::with;
use tokio::sync::mpsc::UnboundedSender;

/// What the home last told about one device, as far as Matter shows it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reported {
    /// Switched on (a plug, a light), open (a contact), smoke or motion detected. `None` until the home has said anything.
    pub on: Option<bool>,
    /// The brightness of a dimmable light, in percent.
    pub percent: Option<u8>,
    /// The room temperature a thermostat measures, in 0.01 °C.
    pub temperature: Option<i16>,
    /// The temperature a thermostat is set to, in 0.01 °C.
    pub target: Option<i16>,
    /// The battery of a smoke detector is running low.
    pub battery_low: bool,
}

/// Matter's temperatures are whole hundredths of a degree.
pub fn centi_degrees(celsius: f32) -> i16 {
    (celsius * 100.0)
        .round()
        .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
}

/// What the home last told about one device, shared between the feed and Matter's thread.
#[derive(Default)]
pub struct Shared {
    reported: Mutex<Reported>,
    reachable: AtomicBool,
    /// Matter calls the hooks once while the handlers are set up, with the state it persisted.
    /// That is not a request from a user and must not reach the device.
    armed: AtomicBool,
}

impl Shared {
    pub fn update(&self, reported: Reported, reachable: bool) {
        *self.reported.lock().unwrap_or_else(PoisonError::into_inner) = reported;
        self.reachable.store(reachable, Ordering::Release);
    }

    fn reported(&self) -> Reported {
        *self.reported.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn arm(&self) {
        self.armed.store(true, Ordering::Release);
    }

    fn is_armed(&self) -> bool {
        self.armed.load(Ordering::Acquire)
    }
}

/// Matter's brightness runs from 1 to 254; the home's from 0 to 100 percent.
const LEVEL_MAX: u32 = 254;

/// The Matter level for a brightness. A light that is on is never at level 0, which Matter does not have.
pub fn level_of_percent(percent: u8) -> u8 {
    let percent = u32::from(percent.min(100));
    ((percent * LEVEL_MAX + 50) / 100).clamp(1, LEVEL_MAX) as u8
}

/// The brightness for a Matter level.
pub fn percent_of_level(level: u8) -> u8 {
    ((u32::from(level) * 100 + LEVEL_MAX / 2) / LEVEL_MAX).min(100) as u8
}

const POLL: MatterDuration = MatterDuration::from_millis(500);

/// The On/Off hooks of one device. With `LIGHTING` it is an On/Off cluster for lights (the device
/// types of lights need that feature), without it a plain one for plugs.
pub struct OnOffDevice<const LIGHTING: bool> {
    shared: Arc<Shared>,
    commands: UnboundedSender<Command>,
    /// The command that switches this device: a plug is switched, a light is lit.
    command: fn(bool) -> Command,
}

pub type SwitchHooks = OnOffDevice<false>;
pub type LightHooks = OnOffDevice<true>;

impl<const LIGHTING: bool> OnOffDevice<LIGHTING> {
    pub fn new(
        shared: Arc<Shared>,
        commands: UnboundedSender<Command>,
        command: fn(bool) -> Command,
    ) -> Self {
        Self {
            shared,
            commands,
            command,
        }
    }
}

const PLAIN_ON_OFF: Cluster<'static> = on_off_cluster::FULL_CLUSTER
    .with_revision(6)
    .with_features(0)
    .with_attrs(with!(required))
    .with_cmds(with!(
        on_off_cluster::CommandId::Off
            | on_off_cluster::CommandId::On
            | on_off_cluster::CommandId::Toggle
    ));

// Same configuration as the lighting device of `rs-matter` itself.
const LIGHT_ON_OFF: Cluster<'static> = on_off_cluster::FULL_CLUSTER
    .with_revision(6)
    .with_features(on_off_cluster::Feature::LIGHTING.bits())
    .with_attrs(with!(
        required;
        on_off_cluster::AttributeId::OnOff
            | on_off_cluster::AttributeId::GlobalSceneControl
            | on_off_cluster::AttributeId::OnTime
            | on_off_cluster::AttributeId::OffWaitTime
            | on_off_cluster::AttributeId::StartUpOnOff
    ))
    .with_cmds(with!(
        on_off_cluster::CommandId::Off
            | on_off_cluster::CommandId::On
            | on_off_cluster::CommandId::Toggle
            | on_off_cluster::CommandId::OffWithEffect
            | on_off_cluster::CommandId::OnWithRecallGlobalScene
            | on_off_cluster::CommandId::OnWithTimedOff
    ));

impl<const LIGHTING: bool> OnOffHooks for OnOffDevice<LIGHTING> {
    const CLUSTER: Cluster<'static> = if LIGHTING { LIGHT_ON_OFF } else { PLAIN_ON_OFF };

    fn set_on_off(&self, on: bool) {
        if self.shared.is_armed() {
            let _ = self.commands.send((self.command)(on));
        }
    }

    async fn handle_off_with_effect(&self, _effect: EffectVariantEnum) {}

    async fn run<F: Fn(OutOfBandMessage) + MaybeSend>(&self, notify: F) {
        self.shared.arm();
        let mut told = None;
        loop {
            let reported = self.shared.reported().on;
            if let Some(on) = reported
                && told != Some(on)
            {
                told = Some(on);
                notify(OutOfBandMessage::Update(on));
            }
            Timer::after(POLL).await;
        }
    }
}

/// The Level Control hooks of a dimmable light.
pub struct LevelHooks {
    shared: Arc<Shared>,
    commands: UnboundedSender<Command>,
}

impl LevelHooks {
    pub fn new(shared: Arc<Shared>, commands: UnboundedSender<Command>) -> Self {
        Self { shared, commands }
    }
}

impl LevelControlHooks for LevelHooks {
    const MIN_LEVEL: u8 = 1;
    const MAX_LEVEL: u8 = 254;
    const FASTEST_RATE: u8 = 50;
    // Same configuration as the level control of `rs-matter` itself, coupled with On/Off.
    const CLUSTER: Cluster<'static> = level_cluster::FULL_CLUSTER
        .with_revision(6)
        .with_features(level_cluster::Feature::ON_OFF.bits())
        .with_attrs(with!(
            required;
            level_cluster::AttributeId::CurrentLevel
                | level_cluster::AttributeId::MinLevel
                | level_cluster::AttributeId::MaxLevel
                | level_cluster::AttributeId::OnLevel
                | level_cluster::AttributeId::Options
        ))
        .with_cmds(with!(
            level_cluster::CommandId::MoveToLevel
                | level_cluster::CommandId::Move
                | level_cluster::CommandId::Step
                | level_cluster::CommandId::Stop
                | level_cluster::CommandId::MoveToLevelWithOnOff
                | level_cluster::CommandId::MoveWithOnOff
                | level_cluster::CommandId::StepWithOnOff
                | level_cluster::CommandId::StopWithOnOff
        ));
    const CURRENT_LEVEL: Option<u8> = Some(Self::MAX_LEVEL);

    fn set_device_level(&self, level: u8) -> Result<Option<u8>, ()> {
        if self.shared.is_armed() {
            let command = Command::SetBrightness(percent_of_level(level));
            self.commands.send(command).map_err(|_| ())?;
        }
        Ok(Some(level))
    }

    async fn run<F: Fn(LevelMessage) + MaybeSend>(&self, notify: F) {
        let mut told = None;
        loop {
            // A light that is off is at 0 percent; Matter keeps its last level for the next time.
            if let Some(percent) = self
                .shared
                .reported()
                .percent
                .filter(|percent| *percent > 0)
                && told != Some(percent)
            {
                told = Some(percent);
                notify(LevelMessage::Update(level_of_percent(percent)));
            }
            Timer::after(POLL).await;
        }
    }
}

/// The Thermostat cluster of a room climate control: it heats, and the home knows one temperature to
/// aim for. There is no "off": Matter's `Off` is the lowest temperature the home offers.
pub struct ThermostatDevice {
    shared: Arc<Shared>,
    commands: UnboundedSender<Command>,
}

impl ThermostatDevice {
    pub fn new(shared: Arc<Shared>, commands: UnboundedSender<Command>) -> Self {
        Self { shared, commands }
    }
}

impl ThermostatHooks for ThermostatDevice {
    // A heating-only thermostat in the configuration `rs-matter` itself tests, without the
    // provisional events.
    const CLUSTER: Cluster<'static> = thermostat_cluster::FULL_CLUSTER
        .with_revision(11)
        .with_features(thermostat_cluster::Feature::HEATING.bits())
        .with_attrs(with!(
            required;
            thermostat_cluster::AttributeId::AbsMinHeatSetpointLimit
                | thermostat_cluster::AttributeId::AbsMaxHeatSetpointLimit
                | thermostat_cluster::AttributeId::OccupiedHeatingSetpoint
                | thermostat_cluster::AttributeId::MinHeatSetpointLimit
                | thermostat_cluster::AttributeId::MaxHeatSetpointLimit
                | thermostat_cluster::AttributeId::ThermostatRunningState
                | thermostat_cluster::AttributeId::SetpointChangeSource
                | thermostat_cluster::AttributeId::SetpointChangeAmount
                | thermostat_cluster::AttributeId::SetpointChangeSourceTimestamp
        ))
        .with_cmds(with!(thermostat_cluster::CommandId::SetpointRaiseLower))
        .with_events(with!());

    const ABS_MIN_HEAT_SETPOINT: i16 = (TARGET_MIN * 100.0) as i16;
    const ABS_MAX_HEAT_SETPOINT: i16 = (TARGET_MAX * 100.0) as i16;
    const MIN_HEAT_SETPOINT_LIMIT: i16 = Self::ABS_MIN_HEAT_SETPOINT;
    const MAX_HEAT_SETPOINT_LIMIT: i16 = Self::ABS_MAX_HEAT_SETPOINT;
    // Until the home has said what it is set to; `run` then takes that over.
    const OCCUPIED_HEATING_SETPOINT: i16 = 2000;
    const SYSTEM_MODE: SystemModeEnum = SystemModeEnum::Heat;

    fn local_temperature(&self) -> Option<i16> {
        self.shared.reported().temperature
    }

    fn apply(&self, system_mode: SystemModeEnum, heating_setpoint: i16, _cooling_setpoint: i16) {
        if !self.shared.is_armed() {
            return;
        }
        let celsius = match system_mode {
            SystemModeEnum::Off => TARGET_MIN,
            _ => f32::from(heating_setpoint) / 100.0,
        };
        if let Ok(command) = Command::set_target(celsius) {
            let _ = self.commands.send(command);
        }
    }

    async fn run<F: Fn(ThermostatMessage) + MaybeSend>(&self, notify: F) {
        // Matter calls `apply` with what it persisted when it starts. That must not overwrite the
        // room, so requests only count once the home's own setpoint has been taken over.
        let (mut temperature, mut target) = (None, None);
        loop {
            let reported = self.shared.reported();
            if reported.temperature != temperature {
                temperature = reported.temperature;
                notify(ThermostatMessage::LocalTemperature);
            }
            if let Some(setpoint) = reported.target
                && target != Some(setpoint)
            {
                target = Some(setpoint);
                notify(ThermostatMessage::OccupiedHeatingSetpoint(setpoint));
                self.shared.arm();
            }
            Timer::after(POLL).await;
        }
    }
}

/// A window or door contact as the Boolean State cluster of a contact sensor.
#[derive(Clone)]
pub struct ContactHandler {
    dataver: Dataver,
    endpoint: u16,
    shared: Arc<Shared>,
}

impl ContactHandler {
    pub fn new(dataver: Dataver, endpoint: u16, shared: Arc<Shared>) -> Self {
        Self {
            dataver,
            endpoint,
            shared,
        }
    }

    pub const fn adapt(self) -> boolean_state::HandlerAdaptor<Self> {
        boolean_state::HandlerAdaptor(self)
    }

    /// Matter's state value is "contact": true while the window is closed.
    fn closed(&self) -> bool {
        self.shared.reported().on != Some(true)
    }
}

impl boolean_state::ClusterHandler for ContactHandler {
    const CLUSTER: Cluster<'static> = boolean_state::FULL_CLUSTER
        .with_attrs(with!(required))
        .with_events(with!());

    fn dataver(&self) -> u32 {
        self.dataver.get()
    }

    fn dataver_changed(&self) {
        self.dataver.changed();
    }

    fn state_value(&self, _ctx: impl ReadContext) -> Result<bool, Error> {
        Ok(self.closed())
    }

    async fn run(&self, ctx: impl HandlerContext) -> Result<(), Error> {
        let mut told = self.closed();
        loop {
            Timer::after(POLL).await;
            let closed = self.closed();
            if closed != told {
                told = closed;
                self.dataver_changed();
                ctx.notify_attr_changed(
                    self.endpoint,
                    Self::CLUSTER.id,
                    boolean_state::AttributeId::StateValue as _,
                );
            }
        }
    }
}

/// What a controller shows of a smoke detector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SmokeState {
    alarm: bool,
    battery_low: bool,
}

/// What a smoke detector has to say besides its new state. Controllers build their warnings on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SmokeNews {
    Alarm,
    LowBattery,
    AllClear,
}

impl SmokeState {
    /// The one thing to show first.
    fn expressed(self) -> ExpressedStateEnum {
        match self {
            Self { alarm: true, .. } => ExpressedStateEnum::SmokeAlarm,
            Self {
                battery_low: true, ..
            } => ExpressedStateEnum::BatteryAlert,
            _ => ExpressedStateEnum::Normal,
        }
    }

    // LIVISI knows only "smoke" and "no smoke", so smoke is always the highest level.
    fn smoke(self) -> AlarmStateEnum {
        if self.alarm {
            AlarmStateEnum::Critical
        } else {
            AlarmStateEnum::Normal
        }
    }

    fn battery(self) -> AlarmStateEnum {
        if self.battery_low {
            AlarmStateEnum::Warning
        } else {
            AlarmStateEnum::Normal
        }
    }

    fn news_since(self, before: Self) -> Vec<SmokeNews> {
        let mut news = Vec::new();
        if self.alarm && !before.alarm {
            news.push(SmokeNews::Alarm);
        }
        if self.battery_low && !before.battery_low {
            news.push(SmokeNews::LowBattery);
        }
        if self != before && self.expressed() == ExpressedStateEnum::Normal {
            news.push(SmokeNews::AllClear);
        }
        news
    }
}

/// A smoke detector as the Smoke CO Alarm cluster, without its carbon monoxide part.
#[derive(Clone)]
pub struct SmokeHandler {
    dataver: Dataver,
    endpoint: u16,
    shared: Arc<Shared>,
}

impl SmokeHandler {
    pub fn new(dataver: Dataver, endpoint: u16, shared: Arc<Shared>) -> Self {
        Self {
            dataver,
            endpoint,
            shared,
        }
    }

    pub const fn adapt(self) -> smoke_co_alarm::HandlerAdaptor<Self> {
        smoke_co_alarm::HandlerAdaptor(self)
    }

    fn state(&self) -> SmokeState {
        let reported = self.shared.reported();
        SmokeState {
            alarm: reported.on == Some(true),
            battery_low: reported.battery_low,
        }
    }

    fn tell(&self, ctx: impl HandlerContext, news: SmokeNews, state: SmokeState) {
        let told = match news {
            SmokeNews::Alarm => SmokeAlarm::emit_for(&ctx, self.endpoint, |event| {
                event.alarm_severity_level(state.smoke())?.end()
            }),
            SmokeNews::LowBattery => LowBattery::emit_for(&ctx, self.endpoint, |event| {
                event.alarm_severity_level(state.battery())?.end()
            }),
            SmokeNews::AllClear => AllClear::emit_for(&ctx, self.endpoint, |event| event.end()),
        };
        // The new state is there to read all the same.
        if let Err(error) = told {
            log::warn!("Matter could not be told {news:?} of a smoke detector: {error:?}");
        }
    }
}

impl smoke_co_alarm::ClusterHandler for SmokeHandler {
    const CLUSTER: Cluster<'static> = smoke_co_alarm::FULL_CLUSTER
        .with_features(smoke_co_alarm::Feature::SMOKE_ALARM.bits())
        .with_attrs(with!(required; smoke_co_alarm::AttributeId::SmokeState))
        .with_cmds(with!())
        .with_events(with!(
            smoke_co_alarm::EventId::SmokeAlarm
                | smoke_co_alarm::EventId::LowBattery
                | smoke_co_alarm::EventId::AllClear
        ));

    fn dataver(&self) -> u32 {
        self.dataver.get()
    }

    fn dataver_changed(&self) {
        self.dataver.changed();
    }

    fn expressed_state(&self, _ctx: impl ReadContext) -> Result<ExpressedStateEnum, Error> {
        Ok(self.state().expressed())
    }

    fn smoke_state(&self, _ctx: impl ReadContext) -> Result<AlarmStateEnum, Error> {
        Ok(self.state().smoke())
    }

    fn battery_alert(&self, _ctx: impl ReadContext) -> Result<AlarmStateEnum, Error> {
        Ok(self.state().battery())
    }

    // The home does not tell the following three, and Matter insists on an answer.
    fn test_in_progress(&self, _ctx: impl ReadContext) -> Result<bool, Error> {
        Ok(false)
    }

    fn hardware_fault_alert(&self, _ctx: impl ReadContext) -> Result<bool, Error> {
        Ok(false)
    }

    fn end_of_service_alert(&self, _ctx: impl ReadContext) -> Result<EndOfServiceEnum, Error> {
        Ok(EndOfServiceEnum::Normal)
    }

    fn handle_self_test_request(&self, _ctx: impl InvokeContext) -> Result<(), Error> {
        Err(ErrorCode::CommandNotFound.into())
    }

    async fn run(&self, ctx: impl HandlerContext) -> Result<(), Error> {
        let mut told = self.state();
        loop {
            Timer::after(POLL).await;
            let state = self.state();
            if state == told {
                continue;
            }
            self.dataver_changed();
            for attribute in [
                smoke_co_alarm::AttributeId::ExpressedState,
                smoke_co_alarm::AttributeId::SmokeState,
                smoke_co_alarm::AttributeId::BatteryAlert,
            ] {
                ctx.notify_attr_changed(self.endpoint, Self::CLUSTER.id, attribute as _);
            }
            for news in state.news_since(told) {
                self.tell(&ctx, news, state);
            }
            told = state;
        }
    }
}

/// A motion detector as the Occupancy Sensing cluster of an occupancy sensor.
#[derive(Clone)]
pub struct MotionHandler {
    dataver: Dataver,
    endpoint: u16,
    shared: Arc<Shared>,
}

impl MotionHandler {
    pub fn new(dataver: Dataver, endpoint: u16, shared: Arc<Shared>) -> Self {
        Self {
            dataver,
            endpoint,
            shared,
        }
    }

    pub const fn adapt(self) -> occupancy_sensing::HandlerAdaptor<Self> {
        occupancy_sensing::HandlerAdaptor(self)
    }

    fn occupied(&self) -> OccupancyBitmap {
        if self.shared.reported().on == Some(true) {
            OccupancyBitmap::OCCUPIED
        } else {
            OccupancyBitmap::empty()
        }
    }
}

impl occupancy_sensing::ClusterHandler for MotionHandler {
    const CLUSTER: Cluster<'static> = occupancy_sensing::FULL_CLUSTER
        .with_features(occupancy_sensing::Feature::PASSIVE_INFRARED.bits())
        .with_attrs(with!(required))
        .with_events(with!());

    fn dataver(&self) -> u32 {
        self.dataver.get()
    }

    fn dataver_changed(&self) {
        self.dataver.changed();
    }

    fn occupancy(&self, _ctx: impl ReadContext) -> Result<OccupancyBitmap, Error> {
        Ok(self.occupied())
    }

    fn occupancy_sensor_type(
        &self,
        _ctx: impl ReadContext,
    ) -> Result<OccupancySensorTypeEnum, Error> {
        Ok(OccupancySensorTypeEnum::PIR)
    }

    fn occupancy_sensor_type_bitmap(
        &self,
        _ctx: impl ReadContext,
    ) -> Result<OccupancySensorTypeBitmap, Error> {
        Ok(OccupancySensorTypeBitmap::PIR)
    }

    async fn run(&self, ctx: impl HandlerContext) -> Result<(), Error> {
        let mut told = self.occupied();
        loop {
            Timer::after(POLL).await;
            let occupied = self.occupied();
            if occupied != told {
                told = occupied;
                self.dataver_changed();
                ctx.notify_attr_changed(
                    self.endpoint,
                    Self::CLUSTER.id,
                    occupancy_sensing::AttributeId::Occupancy as _,
                );
            }
        }
    }
}

/// Matter allows 32 characters for a label.
fn label(name: &str) -> String {
    name.chars().take(32).collect()
}

/// The "Bridged Device Basic Information" cluster every bridged endpoint needs: who the device
/// is and whether it answers.
#[derive(Clone)]
pub struct BridgedHandler {
    dataver: Dataver,
    unique_id: String,
    name: String,
    shared: Arc<Shared>,
}

impl BridgedHandler {
    pub fn new(dataver: Dataver, unique_id: String, name: String, shared: Arc<Shared>) -> Self {
        Self {
            dataver,
            unique_id,
            name,
            shared,
        }
    }

    pub const fn adapt(self) -> bridged_device_basic_information::HandlerAdaptor<Self> {
        bridged_device_basic_information::HandlerAdaptor(self)
    }
}

impl bridged_device_basic_information::ClusterHandler for BridgedHandler {
    const CLUSTER: Cluster<'static> = bridged_device_basic_information::FULL_CLUSTER
        .with_features(0)
        .with_attrs(with!(
            required;
            bridged_device_basic_information::AttributeId::UniqueID
                | bridged_device_basic_information::AttributeId::NodeLabel
        ))
        .with_cmds(with!());

    fn dataver(&self) -> u32 {
        self.dataver.get()
    }

    fn dataver_changed(&self) {
        self.dataver.changed();
    }

    fn reachable(&self, _ctx: impl ReadContext) -> Result<bool, Error> {
        Ok(self.shared.reachable.load(Ordering::Acquire))
    }

    fn unique_id<P: TLVBuilderParent>(
        &self,
        _ctx: impl ReadContext,
        builder: Utf8StrBuilder<P>,
    ) -> Result<P, Error> {
        Ok(builder.set(&self.unique_id)?)
    }

    fn node_label<P: TLVBuilderParent>(
        &self,
        _ctx: impl ReadContext,
        builder: Utf8StrBuilder<P>,
    ) -> Result<P, Error> {
        Ok(builder.set(&label(&self.name))?)
    }

    fn handle_keep_active(
        &self,
        _ctx: impl InvokeContext,
        _request: KeepActiveRequest<'_>,
    ) -> Result<(), Error> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_is_cut_at_32_characters_not_bytes() {
        assert_eq!(label(&"ä".repeat(40)).chars().count(), 32);
        assert_eq!(label("Lampe"), "Lampe");
    }

    #[test]
    fn what_the_home_reports_is_what_matter_reads() {
        let shared = Shared::default();
        assert_eq!(shared.reported(), Reported::default());
        let reported = Reported {
            on: Some(true),
            percent: Some(40),
            ..Default::default()
        };
        shared.update(reported, false);
        assert_eq!(shared.reported(), reported);
        assert!(!shared.reachable.load(Ordering::Acquire));
    }

    #[test]
    fn a_brightness_survives_the_trip_through_matter_levels() {
        for percent in 1..=100u8 {
            let level = level_of_percent(percent);
            assert!((1..=254).contains(&level), "{percent} -> {level}");
            assert_eq!(percent_of_level(level), percent, "{percent} -> {level}");
        }
    }

    #[test]
    fn the_ends_of_the_scale_stay_inside_what_matter_allows() {
        // Matter has no level 0: a light that is off keeps level 1 until it is lit again.
        assert_eq!(level_of_percent(0), 1);
        assert_eq!(level_of_percent(100), 254);
        assert_eq!(level_of_percent(255), 254);
        assert_eq!(percent_of_level(0), 0);
        assert_eq!(percent_of_level(254), 100);
        assert_eq!(percent_of_level(255), 100);
    }

    #[test]
    fn the_hooks_do_not_reach_the_device_before_matter_has_started() {
        let shared = Arc::new(Shared::default());
        let (commands, mut inbox) = tokio::sync::mpsc::unbounded_channel();
        let plug = SwitchHooks::new(shared.clone(), commands.clone(), Command::SetSwitch);
        let levels = LevelHooks::new(shared.clone(), commands);
        // What Matter calls while it restores its persisted state.
        plug.set_on_off(true);
        assert_eq!(levels.set_device_level(100), Ok(Some(100)));
        assert!(inbox.try_recv().is_err());

        shared.arm();
        plug.set_on_off(true);
        levels.set_device_level(127).unwrap();
        assert_eq!(inbox.try_recv(), Ok(Command::SetSwitch(true)));
        assert_eq!(inbox.try_recv(), Ok(Command::SetBrightness(50)));
        assert!(inbox.try_recv().is_err());
    }

    #[test]
    fn a_lamp_is_lit_and_a_plug_is_switched() {
        let shared = Arc::new(Shared::default());
        shared.arm();
        let (commands, mut inbox) = tokio::sync::mpsc::unbounded_channel();
        LightHooks::new(shared, commands, Command::SetLight).set_on_off(false);
        assert_eq!(inbox.try_recv(), Ok(Command::SetLight(false)));
    }

    #[test]
    fn a_contact_is_closed_until_the_home_says_it_is_open() {
        let shared = Arc::new(Shared::default());
        let contact = ContactHandler::new(Dataver::new(1), 2, shared.clone());
        assert!(contact.closed());
        shared.update(
            Reported {
                on: Some(true),
                percent: None,
                ..Default::default()
            },
            true,
        );
        assert!(!contact.closed());
        shared.update(
            Reported {
                on: Some(false),
                percent: None,
                ..Default::default()
            },
            true,
        );
        assert!(contact.closed());
    }

    fn smoke(alarm: bool, battery_low: bool) -> SmokeState {
        SmokeState { alarm, battery_low }
    }

    #[test]
    fn a_smoke_detector_shows_smoke_before_a_low_battery() {
        let shared = Arc::new(Shared::default());
        let detector = SmokeHandler::new(Dataver::new(1), 2, shared.clone());
        assert_eq!(detector.state(), smoke(false, false));
        shared.update(
            Reported {
                on: Some(true),
                battery_low: true,
                ..Default::default()
            },
            true,
        );
        assert_eq!(detector.state().expressed(), ExpressedStateEnum::SmokeAlarm);
        assert_eq!(detector.state().smoke(), AlarmStateEnum::Critical);
        assert_eq!(detector.state().battery(), AlarmStateEnum::Warning);
        assert_eq!(
            smoke(false, true).expressed(),
            ExpressedStateEnum::BatteryAlert
        );
        assert_eq!(smoke(false, false).expressed(), ExpressedStateEnum::Normal);
    }

    #[test]
    fn a_smoke_detector_tells_what_is_new_and_the_all_clear_only_once_everything_is_fine() {
        use SmokeNews::{Alarm, AllClear, LowBattery};
        for (before, now, news) in [
            (smoke(false, false), smoke(true, false), vec![Alarm]),
            (smoke(true, false), smoke(true, true), vec![LowBattery]),
            (smoke(true, true), smoke(false, true), vec![]),
            (smoke(false, true), smoke(false, false), vec![AllClear]),
            (smoke(true, false), smoke(false, false), vec![AllClear]),
            (smoke(false, false), smoke(false, false), vec![]),
        ] {
            assert_eq!(now.news_since(before), news, "{before:?} -> {now:?}");
        }
    }

    #[test]
    fn a_motion_detector_is_occupied_while_the_home_reports_motion() {
        let shared = Arc::new(Shared::default());
        let detector = MotionHandler::new(Dataver::new(1), 2, shared.clone());
        assert_eq!(detector.occupied(), OccupancyBitmap::empty());
        let reported = Reported {
            on: Some(true),
            ..Default::default()
        };
        shared.update(reported, true);
        assert_eq!(detector.occupied(), OccupancyBitmap::OCCUPIED);
    }

    #[test]
    fn the_detectors_offer_every_attribute_matter_wants_and_nothing_they_cannot_answer() {
        fn attributes(cluster: &Cluster<'_>) -> Vec<u32> {
            let ids = cluster.attributes().map(|attribute| attribute.id);
            // From here on the global ones, which every cluster has.
            ids.filter(|id| *id < 0xF000).collect()
        }
        // Expressed state, smoke, battery, test, hardware fault, end of service.
        let smoke = <SmokeHandler as smoke_co_alarm::ClusterHandler>::CLUSTER;
        assert_eq!(attributes(&smoke), [0, 1, 3, 5, 6, 7]);
        assert_eq!(smoke.commands().count(), 0);
        let motion = <MotionHandler as occupancy_sensing::ClusterHandler>::CLUSTER;
        assert_eq!(attributes(&motion), [0, 1, 2]);
    }

    #[test]
    fn the_cluster_configurations_pass_the_checks_of_the_handlers() {
        use rs_matter::dm::clusters::app::level_control::LevelControlHandler;
        use rs_matter::dm::clusters::app::on_off::{NoLevelControl, OnOffHandler};

        let shared = Arc::new(Shared::default());
        let (commands, _inbox) = tokio::sync::mpsc::unbounded_channel();
        let plug = SwitchHooks::new(shared.clone(), commands.clone(), Command::SetSwitch);
        OnOffHandler::<_, NoLevelControl>::new_standalone(Dataver::new(1), 2, 0x1010, &plug);

        // A dimmable light: the two handlers are coupled and both check their cluster on `init`.
        let lamp = LightHooks::new(shared.clone(), commands.clone(), Command::SetLight);
        let levels = LevelHooks::new(shared, commands);
        let level = LevelControlHandler::new(Dataver::new(2), 3, 0x1020, &levels);
        let on_off = OnOffHandler::new(Dataver::new(3), 3, 0x1021, &lamp);
        on_off.init(Some(&level));
        level.init(Some(&on_off));

        // A light that cannot be dimmed has the lighting feature too, without a level control.
        let (commands, _inbox) = tokio::sync::mpsc::unbounded_channel();
        let plain = LightHooks::new(Arc::default(), commands, Command::SetLight);
        OnOffHandler::<_, NoLevelControl>::new_standalone(Dataver::new(4), 4, 0x1030, &plain);
    }

    #[test]
    fn the_thermostat_reads_the_temperature_the_home_reported() {
        let shared = Arc::new(Shared::default());
        let (commands, _inbox) = tokio::sync::mpsc::unbounded_channel();
        let hooks = ThermostatDevice::new(shared.clone(), commands);
        assert_eq!(hooks.local_temperature(), None);
        shared.update(
            Reported {
                temperature: Some(2075),
                target: Some(2100),
                ..Default::default()
            },
            true,
        );
        assert_eq!(hooks.local_temperature(), Some(2075));
    }

    #[test]
    fn a_thermostat_request_reaches_the_home_only_once_the_home_setpoint_is_taken_over() {
        let shared = Arc::new(Shared::default());
        let (commands, mut inbox) = tokio::sync::mpsc::unbounded_channel();
        let hooks = ThermostatDevice::new(shared.clone(), commands);

        // What Matter persisted is replayed at startup: not a request.
        hooks.apply(SystemModeEnum::Heat, 1800, 3200);
        assert!(inbox.try_recv().is_err());

        shared.arm();
        hooks.apply(SystemModeEnum::Heat, 2150, 3200);
        assert_eq!(inbox.try_recv().unwrap(), Command::SetTarget(21.5));
        // "Off" is the lowest temperature the home offers.
        hooks.apply(SystemModeEnum::Off, 2150, 3200);
        assert_eq!(inbox.try_recv().unwrap(), Command::SetTarget(TARGET_MIN));
        // Anything outside the range the home accepts is dropped, not clamped.
        hooks.apply(SystemModeEnum::Heat, 3500, 3200);
        assert!(inbox.try_recv().is_err());
    }

    #[test]
    fn centi_degrees_round_to_the_hundredth() {
        assert_eq!(centi_degrees(21.5), 2150);
        assert_eq!(centi_degrees(20.254), 2025);
        assert_eq!(centi_degrees(-3.0), -300);
    }
}
