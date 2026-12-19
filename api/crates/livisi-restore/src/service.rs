use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use serde_json::Value;

use crate::domain::{
    Blueprint, Plan, Room, Status, Target, Unresolved, capability_renames, remap, scenario_key,
};

/// A device the controller found while searching, as it reported it: it is handed back unchanged when
/// the device is saved.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub id: String,
    pub serial: String,
    pub document: Value,
}

/// The saved configuration to restore from.
#[async_trait]
pub trait Blueprints: Send + Sync {
    /// The best saved configuration, or `None` if there is none.
    async fn best(&self) -> Result<Option<Blueprint>, String>;
}

/// The controller devices are brought back onto.
#[async_trait]
pub trait TargetHome: Send + Sync {
    async fn state(&self) -> Result<Target, String>;
    /// Makes a room and returns its id.
    async fn create_room(&self, name: &str, kind: &str) -> Result<String, String>;
    /// Saves a found device under its old name, in its room.
    async fn configure(
        &self,
        found: &Found,
        name: &str,
        room_id: Option<&str>,
    ) -> Result<(), String>;
    /// Gives a capability (by its link on this controller) a display name.
    async fn rename_capability(&self, link: &str, name: &str) -> Result<(), String>;
    /// Makes a scenario whose links already point at this controller.
    async fn create_scenario(&self, body: &Value) -> Result<(), String>;
}

/// The controller's search for new devices.
#[async_trait]
pub trait Discovery: Send + Sync {
    async fn start(&self) -> Result<(), String>;
    async fn stop(&self) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoreError {
    /// There is no saved configuration, or it has no devices.
    NothingSaved,
    /// Every device is already on the controller, or has to be added by hand.
    NothingToRestore,
    AlreadyRunning,
    Failed(String),
}

impl std::fmt::Display for RestoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NothingSaved => write!(f, "There is no saved configuration with devices."),
            Self::NothingToRestore => write!(f, "No device is left to restore."),
            Self::AlreadyRunning => write!(f, "A restore is already running."),
            Self::Failed(message) => write!(f, "{message}"),
        }
    }
}

/// How far a restore has come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// Tells one restore from the next; a timeout only ends the restore it was set for.
    pub id: u64,
    pub running: bool,
    pub plan: Plan,
}

struct Session {
    id: u64,
    running: bool,
    plan: Plan,
}

/// Brings devices back one reset at a time. It never resets or restarts the controller; it only
/// listens to what the controller finds and gives each device its old name and room.
pub struct RestoreService {
    blueprints: Arc<dyn Blueprints>,
    target: Arc<dyn TargetHome>,
    discovery: Arc<dyn Discovery>,
    session: Mutex<Option<Session>>,
    sessions: AtomicU64,
}

impl RestoreService {
    pub fn new(
        blueprints: Arc<dyn Blueprints>,
        target: Arc<dyn TargetHome>,
        discovery: Arc<dyn Discovery>,
    ) -> Self {
        Self {
            blueprints,
            target,
            discovery,
            session: Mutex::new(None),
            sessions: AtomicU64::new(0),
        }
    }

    fn session(&self) -> MutexGuard<'_, Option<Session>> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What a restore would do now. Changes nothing.
    pub async fn plan(&self) -> Result<Plan, RestoreError> {
        let blueprint = self
            .blueprints
            .best()
            .await
            .map_err(RestoreError::Failed)?
            .filter(|blueprint| !blueprint.devices.is_empty())
            .ok_or(RestoreError::NothingSaved)?;
        let target = self.target.state().await.map_err(RestoreError::Failed)?;
        Ok(Plan::build(&blueprint, &target))
    }

    /// The running restore, or the last one.
    pub fn progress(&self) -> Option<Progress> {
        self.session().as_ref().map(|session| Progress {
            id: session.id,
            running: session.running,
            plan: session.plan.clone(),
        })
    }

    pub async fn start(&self) -> Result<Progress, RestoreError> {
        if self
            .session()
            .as_ref()
            .is_some_and(|session| session.running)
        {
            return Err(RestoreError::AlreadyRunning);
        }
        let plan = self.plan().await?;
        if plan.open() == 0 && plan.scenarios_waiting() == 0 {
            return Err(RestoreError::NothingToRestore);
        }
        // With every device there, only scenarios are left and there is nothing to search for.
        let searching = plan.open() > 0;
        if searching {
            self.discovery.start().await.map_err(RestoreError::Failed)?;
        }
        let id = self.sessions.fetch_add(1, Ordering::Relaxed) + 1;
        *self.session() = Some(Session {
            id,
            running: searching,
            plan,
        });
        self.restore_scenarios().await;
        Ok(self.progress().unwrap_or(Progress {
            id,
            running: searching,
            plan: Plan::default(),
        }))
    }

    /// Ends the search. Stopping a restore that is not running is fine.
    pub async fn stop(&self) -> Result<Option<Progress>, RestoreError> {
        let was_running = self
            .session()
            .as_ref()
            .is_some_and(|session| session.running);
        if was_running {
            // The restore ends even if the controller did not take the message: it stops looking on
            // its own after a while.
            let stopped = self.discovery.stop().await;
            if let Some(session) = self.session().as_mut() {
                session.running = false;
            }
            stopped.map_err(RestoreError::Failed)?;
        }
        Ok(self.progress())
    }

    /// Ends the restore with this id if it is still running (what a timeout does).
    pub async fn stop_if_running(&self, id: u64) -> Result<(), RestoreError> {
        if self
            .session()
            .as_ref()
            .is_some_and(|s| s.id == id && s.running)
        {
            self.stop().await?;
        }
        Ok(())
    }

    /// A device was found. Devices that are not in the saved configuration are ignored, and so is
    /// everything while no restore is running.
    pub async fn on_found(&self, found: &Found) {
        let Some((name, room_name)) = self.claim(&found.serial) else {
            return;
        };
        let result = match self.include(found, &name, room_name.as_deref()).await {
            Ok(()) => self.restore_capability_names(&found.serial).await,
            Err(message) => Err(message),
        };
        let status = match result {
            Ok(()) => Status::Configured,
            Err(message) => Status::Failed(message),
        };
        if let Some(session) = self.session().as_mut() {
            session.plan.set_status(&found.serial, status);
        }
        self.restore_scenarios().await;
    }

    /// The device's functions had names of their own; the controller names them by default.
    async fn restore_capability_names(&self, serial: &str) -> Result<(), String> {
        let Some(blueprint) = self.blueprints.best().await? else {
            return Ok(());
        };
        let target = self.target.state().await?;
        for (link, name) in capability_renames(serial, &blueprint, &target) {
            self.target.rename_capability(&link, &name).await?;
        }
        Ok(())
    }

    /// Makes every waiting scenario whose devices are all on the controller by now. A scenario that
    /// still misses a device stays waiting and is tried again after the next find.
    async fn restore_scenarios(&self) {
        let Ok(Some(blueprint)) = self.blueprints.best().await else {
            return;
        };
        let Ok(target) = self.target.state().await else {
            return;
        };
        for scenario in &blueprint.scenarios {
            let body = match remap(&scenario.body, &blueprint, &target) {
                Ok(body) => body,
                Err(Unresolved::NotBack(_)) => continue,
                Err(Unresolved::Unknown(link)) => {
                    if self.claim_scenario(&scenario.name) {
                        self.set_scenario(
                            &scenario.name,
                            Status::Failed(format!(
                                "it uses {link}, which the saved configuration does not have"
                            )),
                        );
                    }
                    continue;
                }
            };
            if !self.claim_scenario(&scenario.name) {
                continue;
            }
            let status = match self.target.create_scenario(&body).await {
                Ok(()) => Status::Configured,
                Err(message) => Status::Failed(message),
            };
            self.set_scenario(&scenario.name, status);
        }
    }

    fn set_scenario(&self, name: &str, status: Status) {
        if let Some(session) = self.session().as_mut() {
            session.plan.set_scenario_status(name, status);
        }
    }

    /// Takes a waiting scenario so that two finds at once make it only once.
    fn claim_scenario(&self, name: &str) -> bool {
        let mut guard = self.session();
        let Some(session) = guard.as_mut() else {
            return false;
        };
        let key = scenario_key(name);
        let waiting = session
            .plan
            .scenarios
            .iter()
            .any(|entry| scenario_key(&entry.name) == key && entry.status == Status::Waiting);
        if waiting {
            session.plan.set_scenario_status(name, Status::Including);
        }
        waiting
    }

    /// Takes the device off the waiting list so that a second message about it changes nothing.
    fn claim(&self, serial: &str) -> Option<(String, Option<String>)> {
        let mut guard = self.session();
        let session = guard.as_mut().filter(|session| session.running)?;
        let entry = session.plan.entry(serial)?;
        if !matches!(entry.status, Status::Waiting | Status::Failed(_)) {
            return None;
        }
        let claimed = (entry.name.clone(), entry.room_name.clone());
        session.plan.set_status(serial, Status::Including);
        Some(claimed)
    }

    async fn include(
        &self,
        found: &Found,
        name: &str,
        room_name: Option<&str>,
    ) -> Result<(), String> {
        let room_id = match room_name {
            Some(room_name) => Some(self.room_for(room_name).await?),
            None => None,
        };
        self.target.configure(found, name, room_id.as_deref()).await
    }

    async fn room_for(&self, name: &str) -> Result<String, String> {
        let state = self.target.state().await?;
        let wanted = name.trim().to_lowercase();
        if let Some(room) = state
            .rooms
            .iter()
            .find(|room| room.name.trim().to_lowercase() == wanted)
        {
            return Ok(room.id.clone());
        }
        let kind = self.room_kind(name).await;
        self.target.create_room(name, &kind).await
    }

    /// The type the room had in the saved configuration; the controller needs one to make a room.
    async fn room_kind(&self, name: &str) -> String {
        let blueprint = self.blueprints.best().await.ok().flatten();
        blueprint
            .and_then(|blueprint| {
                blueprint
                    .rooms
                    .into_iter()
                    .find(|room: &Room| room.name == name)
            })
            .map_or_else(|| "Other".to_string(), |room| room.kind)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tokio::sync::Mutex as AsyncMutex;

    use super::*;
    use crate::domain::{Anchor, BlueprintDevice, Scenario};

    #[derive(Default)]
    struct Calls {
        configured: Vec<(String, String, Option<String>)>,
        scenarios: Vec<Value>,
        renamed: Vec<(String, String)>,
        rooms_created: Vec<(String, String)>,
        searching: Vec<bool>,
    }

    struct Fakes {
        blueprint: Option<Blueprint>,
        target: AsyncMutex<Target>,
        calls: AsyncMutex<Calls>,
        configure_fails: bool,
    }

    #[async_trait]
    impl Blueprints for Fakes {
        async fn best(&self) -> Result<Option<Blueprint>, String> {
            Ok(self.blueprint.clone())
        }
    }

    #[async_trait]
    impl TargetHome for Fakes {
        async fn state(&self) -> Result<Target, String> {
            Ok(self.target.lock().await.clone())
        }
        async fn create_room(&self, name: &str, kind: &str) -> Result<String, String> {
            let id = format!("room-{name}");
            self.calls
                .lock()
                .await
                .rooms_created
                .push((name.into(), kind.into()));
            self.target.lock().await.rooms.push(Room {
                id: id.clone(),
                name: name.into(),
                kind: kind.into(),
            });
            Ok(id)
        }
        async fn configure(
            &self,
            found: &Found,
            name: &str,
            room_id: Option<&str>,
        ) -> Result<(), String> {
            if self.configure_fails {
                return Err("the controller said no".into());
            }
            self.calls.lock().await.configured.push((
                found.serial.clone(),
                name.into(),
                room_id.map(Into::into),
            ));
            Ok(())
        }
        async fn rename_capability(&self, link: &str, name: &str) -> Result<(), String> {
            self.calls
                .lock()
                .await
                .renamed
                .push((link.into(), name.into()));
            Ok(())
        }
        async fn create_scenario(&self, body: &Value) -> Result<(), String> {
            self.calls.lock().await.scenarios.push(body.clone());
            Ok(())
        }
    }

    #[async_trait]
    impl Discovery for Fakes {
        async fn start(&self) -> Result<(), String> {
            self.calls.lock().await.searching.push(true);
            Ok(())
        }
        async fn stop(&self) -> Result<(), String> {
            self.calls.lock().await.searching.push(false);
            Ok(())
        }
    }

    fn blueprint() -> Blueprint {
        Blueprint {
            rooms: vec![Room {
                id: "r1".into(),
                name: "Kueche".into(),
                kind: "Kitchen".into(),
            }],
            devices: vec![
                BlueprintDevice {
                    serial: "S1".into(),
                    manufacturer: "RWE".into(),
                    kind: "PSS".into(),
                    name: "Kaffeemaschine".into(),
                    room_id: Some("r1".into()),
                },
                BlueprintDevice {
                    serial: "S2".into(),
                    manufacturer: "RWE".into(),
                    kind: "WDS".into(),
                    name: "Fenster".into(),
                    room_id: None,
                },
            ],
            ..Default::default()
        }
    }

    fn service(fakes: Fakes) -> (Arc<Fakes>, RestoreService) {
        let fakes = Arc::new(fakes);
        let service = RestoreService::new(fakes.clone(), fakes.clone(), fakes.clone());
        (fakes, service)
    }

    fn fakes(blueprint: Option<Blueprint>) -> Fakes {
        Fakes {
            blueprint,
            target: AsyncMutex::new(Target::default()),
            calls: AsyncMutex::new(Calls::default()),
            configure_fails: false,
        }
    }

    fn found(serial: &str) -> Found {
        Found {
            id: format!("id-{serial}"),
            serial: serial.into(),
            document: json!({"serialNumber": serial}),
        }
    }

    #[tokio::test]
    async fn a_found_device_gets_its_old_name_in_a_room_that_is_made_when_missing() {
        let (fakes, service) = service(fakes(Some(blueprint())));
        service.start().await.unwrap();
        service.on_found(&found("S1")).await;

        let calls = fakes.calls.lock().await;
        assert_eq!(
            calls.rooms_created,
            [("Kueche".to_string(), "Kitchen".to_string())]
        );
        assert_eq!(
            calls.configured,
            [(
                "S1".to_string(),
                "Kaffeemaschine".to_string(),
                Some("room-Kueche".to_string())
            )]
        );
        let progress = service.progress().unwrap();
        assert_eq!(
            progress.plan.entry("S1").unwrap().status,
            Status::Configured
        );
        assert_eq!(progress.plan.entry("S2").unwrap().status, Status::Waiting);
    }

    #[tokio::test]
    async fn an_existing_room_is_used_and_not_made_again() {
        let mut fakes = fakes(Some(blueprint()));
        fakes.target = AsyncMutex::new(Target {
            rooms: vec![Room {
                id: "x".into(),
                name: " kueche ".into(),
                kind: "Other".into(),
            }],
            ..Default::default()
        });
        let (fakes, service) = service(fakes);
        service.start().await.unwrap();
        service.on_found(&found("S1")).await;
        let calls = fakes.calls.lock().await;
        assert!(calls.rooms_created.is_empty());
        assert_eq!(calls.configured[0].2.as_deref(), Some("x"));
    }

    #[tokio::test]
    async fn a_device_found_twice_is_saved_once() {
        let (fakes, service) = service(fakes(Some(blueprint())));
        service.start().await.unwrap();
        service.on_found(&found("S1")).await;
        service.on_found(&found("S1")).await;
        assert_eq!(fakes.calls.lock().await.configured.len(), 1);
    }

    #[tokio::test]
    async fn strangers_and_finds_while_not_running_are_ignored() {
        let (fakes, service) = service(fakes(Some(blueprint())));
        service.on_found(&found("S1")).await;
        service.start().await.unwrap();
        service.on_found(&found("OTHER")).await;
        assert!(fakes.calls.lock().await.configured.is_empty());
        service.stop().await.unwrap();
        service.on_found(&found("S1")).await;
        assert!(fakes.calls.lock().await.configured.is_empty());
    }

    #[tokio::test]
    async fn a_failure_is_kept_and_the_device_can_be_tried_again() {
        let mut broken = fakes(Some(blueprint()));
        broken.configure_fails = true;
        let (_, service) = service(broken);
        service.start().await.unwrap();
        service.on_found(&found("S2")).await;
        let status = service
            .progress()
            .unwrap()
            .plan
            .entry("S2")
            .unwrap()
            .status
            .clone();
        assert_eq!(status, Status::Failed("the controller said no".into()));
        assert_eq!(service.progress().unwrap().plan.open(), 2);
    }

    #[tokio::test]
    async fn without_saved_devices_nothing_starts_and_the_search_stays_off() {
        let (fakes, service) = service(fakes(Some(Blueprint::default())));
        assert_eq!(
            service.start().await.unwrap_err(),
            RestoreError::NothingSaved
        );
        let (_, none) = self::service(self::fakes(None));
        assert_eq!(none.start().await.unwrap_err(), RestoreError::NothingSaved);
        assert!(fakes.calls.lock().await.searching.is_empty());
    }

    #[tokio::test]
    async fn nothing_starts_when_every_device_is_there() {
        let mut full = fakes(Some(blueprint()));
        full.target = AsyncMutex::new(Target {
            rooms: vec![],
            serials: ["S1".to_string(), "S2".to_string()].into(),
            ..Default::default()
        });
        let (fakes, service) = service(full);
        assert_eq!(
            service.start().await.unwrap_err(),
            RestoreError::NothingToRestore
        );
        assert!(fakes.calls.lock().await.searching.is_empty());
    }

    #[tokio::test]
    async fn a_timeout_ends_only_the_restore_it_was_set_for() {
        let (fakes, service) = service(fakes(Some(blueprint())));
        let first = service.start().await.unwrap().id;
        service.stop().await.unwrap();
        let second = service.start().await.unwrap().id;
        assert_ne!(first, second);

        service.stop_if_running(first).await.unwrap();
        assert!(service.progress().unwrap().running);
        service.stop_if_running(second).await.unwrap();
        assert!(!service.progress().unwrap().running);
        assert_eq!(
            fakes.calls.lock().await.searching,
            [true, false, true, false]
        );
    }

    #[tokio::test]
    async fn a_second_start_is_refused_and_stop_ends_the_search() {
        let (fakes, service) = service(fakes(Some(blueprint())));
        service.start().await.unwrap();
        assert_eq!(
            service.start().await.unwrap_err(),
            RestoreError::AlreadyRunning
        );
        assert!(!service.stop().await.unwrap().unwrap().running);
        service.stop().await.unwrap();
        assert_eq!(fakes.calls.lock().await.searching, [true, false]);
    }

    fn with_scenario() -> Blueprint {
        let mut blueprint = blueprint();
        blueprint.anchors = [(
            "/device/old1".to_string(),
            Anchor {
                serial: "S1".into(),
                capability: None,
            },
        )]
        .into();
        blueprint.scenarios = vec![Scenario {
            name: "Abends".into(),
            body: json!({"target": "/device/old1"}),
        }];
        blueprint
    }

    #[tokio::test]
    async fn a_scenario_is_made_once_its_device_is_back_and_with_the_new_link() {
        let mut home = fakes(Some(with_scenario()));
        home.target = AsyncMutex::new(Target::default());
        let (fakes, service) = service(home);
        service.start().await.unwrap();
        assert!(fakes.calls.lock().await.scenarios.is_empty());

        // The controller now knows the device under a new link.
        fakes.target.lock().await.anchors.insert(
            Anchor {
                serial: "S1".into(),
                capability: None,
            },
            "/device/new1".into(),
        );
        service.on_found(&found("S1")).await;
        service.on_found(&found("S1")).await;

        let calls = fakes.calls.lock().await;
        assert_eq!(calls.scenarios, [json!({"target": "/device/new1"})]);
        let plan = service.progress().unwrap().plan;
        assert_eq!(plan.scenarios[0].status, Status::Configured);
    }

    #[tokio::test]
    async fn only_scenarios_left_are_made_without_a_search() {
        let mut home = fakes(Some(with_scenario()));
        let anchor = Anchor {
            serial: "S1".into(),
            capability: None,
        };
        home.target = AsyncMutex::new(Target {
            serials: ["S1".to_string(), "S2".to_string()].into(),
            anchors: [(anchor, "/device/new1".to_string())].into(),
            ..Default::default()
        });
        let (fakes, service) = service(home);
        let progress = service.start().await.unwrap();
        assert!(!progress.running);
        let calls = fakes.calls.lock().await;
        assert_eq!(calls.scenarios.len(), 1);
        assert!(calls.searching.is_empty());
    }

    #[tokio::test]
    async fn the_functions_of_a_found_device_get_their_old_names_too() {
        let switch = Anchor {
            serial: "S1".into(),
            capability: Some("Switch".into()),
        };
        let mut saved = blueprint();
        saved
            .capability_names
            .insert(switch.clone(), "Kaffee".to_string());
        let mut home = fakes(Some(saved));
        home.target = AsyncMutex::new(Target {
            anchors: [(switch, "/capability/new".to_string())].into(),
            ..Default::default()
        });
        let (fakes, service) = service(home);
        service.start().await.unwrap();
        service.on_found(&found("S1")).await;
        assert_eq!(
            fakes.calls.lock().await.renamed,
            [("/capability/new".to_string(), "Kaffee".to_string())]
        );
        assert_eq!(
            service.progress().unwrap().plan.entry("S1").unwrap().status,
            Status::Configured
        );
    }
}
