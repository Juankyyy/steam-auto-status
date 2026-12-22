//! Rust core: schedule, configuration, logs, local Steam client control and the
//! `sidecar-message` events the panel already listens to.
//!
//! This started as a direct port of the old Node sidecar (`sidecar/src/index.ts`): same
//! commands, event shapes and state fields. The schedule now holds several independent
//! windows. The name of the event channel is kept for compatibility with the UI; there is
//! no sidecar process anymore.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use chrono::{DateTime, Local, LocalResult, TimeZone, Timelike};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

use crate::config::{self, Config};
use crate::logging::Logger;
use crate::schedule;
use crate::steam::{self, Persona};

/// Set when the user quits; the timer threads stop and the app is allowed to exit.
static QUITTING: Mutex<bool> = Mutex::new(false);

pub fn request_quit() {
    *QUITTING.lock().unwrap() = true;
}

pub fn is_quitting() -> bool {
    *QUITTING.lock().unwrap()
}

pub fn exit_for_update<T>(install: impl FnOnce() -> T) -> T {
    let mut quitting = QUITTING.lock().unwrap();
    let previous = *quitting;
    *quitting = true;
    // On Windows, Tauri exits on successful handoff. If launching NSIS fails, restore
    // the flag before releasing the timer threads so the running app stays usable.
    let result = install();
    *quitting = previous;
    result
}

/// Event channel preserved from the sidecar era (the UI already listens to it).
const MESSAGE_EVENT: &str = "sidecar-message";

/// How often the core checks whether `steam.exe` started or stopped.
const PROCESS_POLL: Duration = Duration::from_secs(10);
/// How often the core re-evaluates the schedule (keeps `nowMs`/countdown fresh too).
const TICK: Duration = Duration::from_secs(30);

fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

fn local_dt(timestamp_ms: i64) -> DateTime<Local> {
    match Local.timestamp_millis_opt(timestamp_ms) {
        LocalResult::Single(datetime) => datetime,
        LocalResult::Ambiguous(first, _) => first,
        LocalResult::None => Local::now(),
    }
}

#[derive(Clone, Copy)]
struct Force {
    persona: Persona,
    until: i64,
}

#[derive(Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualControls {
    ready: bool,
    scheduled_persona: Option<Persona>,
    pub can_return: bool,
}

impl ManualControls {
    pub fn can_set(&self, persona: Persona) -> bool {
        self.ready && self.scheduled_persona != Some(persona)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PresenceTarget {
    Temporary(Persona),
    Manual(Persona),
    Scheduled(Persona),
}

impl PresenceTarget {
    fn persona(self) -> Persona {
        match self {
            Self::Temporary(persona) | Self::Manual(persona) | Self::Scheduled(persona) => persona,
        }
    }
}

struct PresenceFailure {
    message: String,
    // A retry is silent only while the same source still requests the same persona.
    silent_target: Option<PresenceTarget>,
}

struct Inner {
    config: Config,
    steam_running: bool,
    steam_starting: bool,
    applied_persona: Option<Persona>,
    last_applied_at: Option<i64>,
    last_apply_failure: Option<PresenceFailure>,
    presence_dispatch: steam::PresenceDispatch,
    force: Option<Force>,
    /// Last desired state we warned about while Steam was closed (avoids log/notify spam).
    last_missing_persona: Option<Persona>,
    steam_start_attempt: u32,
    /// Bumped to cancel a scheduled Steam-start retry (equivalent of `clearTimeout`).
    steam_start_generation: u64,
}

impl Inner {
    fn new(config: Config) -> Self {
        Self {
            config,
            steam_running: false,
            steam_starting: false,
            applied_persona: None,
            last_applied_at: None,
            last_apply_failure: None,
            presence_dispatch: steam::PresenceDispatch::default(),
            force: None,
            last_missing_persona: None,
            steam_start_attempt: 0,
            steam_start_generation: 0,
        }
    }

    fn active_force(&self, now_ms: i64) -> Option<Force> {
        self.force.filter(|force| now_ms < force.until)
    }

    fn manual_controls(&self, now_ms: i64, in_window: bool) -> ManualControls {
        let scheduled_persona = (!self.config.paused && self.active_force(now_ms).is_none())
            .then_some(if in_window {
                Persona::Online
            } else {
                Persona::Invisible
            });
        ManualControls {
            ready: self.steam_running && !self.steam_starting,
            scheduled_persona,
            can_return: active_manual_persona(&self.config, now_ms).is_some(),
        }
    }

    fn should_notify_for(&self, target: PresenceTarget) -> bool {
        self.last_apply_failure
            .as_ref()
            .and_then(|failure| failure.silent_target)
            != Some(target)
    }

    fn target_for_apply(
        &mut self,
        now: DateTime<Local>,
        ignore_pause: bool,
    ) -> Option<PresenceTarget> {
        let target = presence_target(self, now, ignore_pause);
        if let Some(failure) = &mut self.last_apply_failure {
            // Once superseded or paused, the old request is no longer being retried.
            if failure.silent_target != target {
                failure.silent_target = None;
            }
        }
        target
    }

    fn record_apply_failure(&mut self, message: String, target: PresenceTarget, notify: bool) {
        self.last_apply_failure = Some(PresenceFailure {
            message,
            silent_target: (!notify).then_some(target),
        });
    }
}

pub struct Core {
    app: AppHandle,
    data_dir: PathBuf,
    logger: Logger,
    inner: Mutex<Inner>,
}

impl Core {
    pub fn new(app: AppHandle, data_dir: PathBuf) -> Arc<Self> {
        let logger = Logger::new(&data_dir);
        let (config, warnings) = config::load(&data_dir);
        let core = Arc::new(Self {
            app,
            data_dir: data_dir.clone(),
            logger,
            inner: Mutex::new(Inner::new(config)),
        });
        for warning in warnings {
            core.log(&warning);
        }
        core
    }

    /// Starts the initial detection/apply and the background timers.
    pub fn start(self: &Arc<Self>) {
        self.log(&format!(
            "Core started (data in {})",
            self.data_dir.display()
        ));

        let running = steam::is_running();
        {
            let mut inner = self.lock();
            inner.steam_running = running;
        }
        self.log(if running {
            "Steam client is running"
        } else {
            "Steam client is not running"
        });
        // apply_persona also warns once (and notifies, if enabled) when Steam is closed.
        self.apply_persona(true, false, true);
        {
            let inner = self.lock();
            self.push_state(&inner);
        }

        let process_core = Arc::clone(self);
        thread::spawn(move || {
            while !is_quitting() {
                thread::sleep(PROCESS_POLL);
                if is_quitting() {
                    break;
                }
                process_core.refresh_steam_state();
            }
        });

        let tick_core = Arc::clone(self);
        thread::spawn(move || {
            while !is_quitting() {
                thread::sleep(TICK);
                if is_quitting() {
                    break;
                }
                tick_core.tick();
            }
        });
    }

    // ---------------------------------------------------------------- events

    fn emit(&self, value: Value) {
        let _ = self.app.emit(MESSAGE_EVENT, value);
    }

    fn emit_event(&self, event: &str, data: Value) {
        self.emit(json!({ "type": "event", "event": event, "data": data }));
    }

    fn respond(&self, result: Result<Value, String>) {
        match result {
            Ok(result) => self.emit(json!({ "type": "res", "result": result })),
            Err(error) => self.emit(json!({ "type": "res", "error": error })),
        }
    }

    /// Writes a diagnostic line (English) to the log file and mirrors it to the panel.
    pub fn log(&self, message: &str) {
        let line = self.logger.line(message);
        self.emit_event("log", json!({ "line": line }));
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    // ---------------------------------------------------------------- state

    /// Current state for `get_cached_state` (the panel also receives it through events).
    pub fn snapshot(&self) -> Value {
        let inner = self.lock();
        self.build_state(&inner)
    }

    fn push_state(&self, inner: &Inner) {
        let state = self.build_state(inner);
        self.emit_event("state", state);
    }

    fn build_state(&self, inner: &Inner) -> Value {
        let now = Local::now();
        let now_ms = now.timestamp_millis();
        let in_window = schedule::in_window_at(now, &inner.config);
        let manual_controls = inner.manual_controls(now_ms, in_window);
        let manual = manual_controls.can_return;
        let next = if manual {
            None
        } else {
            schedule::next_transition(now, &inner.config)
        };
        let desired = presence_target(inner, now, true)
            .map(PresenceTarget::persona)
            .unwrap_or(Persona::Invisible);
        let persona = inner.applied_persona;
        let language = inner.config.language.as_str();

        // The tray tooltip is composed here; the panel builds its own labels from the
        // machine-readable fields, so the state carries no pre-rendered text the UI
        // could drift from.
        let mut tooltip = String::from("Steam Auto Status");
        if !inner.steam_running {
            tooltip.push_str(" — ");
            tooltip.push_str(ui(language, "steamNotRunning"));
        } else if inner.steam_starting {
            tooltip.push_str(" — ");
            tooltip.push_str(ui(language, "steamStarting"));
        } else {
            let shown = persona.unwrap_or(desired);
            let next_label = match next {
                Some((at, to)) => next_label(language, to, at),
                None if manual => ui(language, "manual").to_string(),
                // No upcoming change while still inside a window means the schedule
                // covers every day (for example, all-day every day).
                None if in_window => ui(language, "noNextChange").to_string(),
                None => ui(language, "noSchedule").to_string(),
            };
            tooltip.push_str(&format!(
                " — {} ({})",
                ui(language, persona_key(shown)),
                next_label
            ));
        }
        if inner.config.paused && !manual {
            tooltip.push_str(" — ");
            tooltip.push_str(ui(language, "paused"));
        }

        let forced = inner
            .active_force(now_ms)
            .map(|force| json!({ "persona": force.persona, "until": force.until }));

        json!({
            "steamRunning": inner.steam_running,
            "steamStarting": inner.steam_starting,
            "persona": persona,
            "desired": desired,
            "inWindow": in_window,
            "paused": inner.config.paused,
            "forced": forced,
            "manualControls": manual_controls,
            "lastAppliedAt": inner.last_applied_at,
            "lastApplyError": inner.last_apply_failure.as_ref().map(|failure| &failure.message),
            "presenceDispatchStalled": inner.last_apply_failure.is_some() && inner.presence_dispatch.is_stalled(),
            "legacyDataPresent": self.legacy_present(),
            "nextTransition": next.map(|(at, to)| json!({ "at": at, "to": to })),
            "config": &inner.config,
            "tooltip": tooltip,
            "nowMs": now_ms,
            "dataDir": self.data_dir.to_string_lossy(),
        })
    }

    fn legacy_present(&self) -> bool {
        self.data_dir.join("auth.json").exists()
            || self.data_dir.join("profile.json").exists()
            || self.data_dir.join("steam-data").exists()
    }

    // ---------------------------------------------------------------- applying presence

    /// Sends the desired presence to the official client.
    ///
    /// `force_apply` repeats the command even when it matches the last one sent (startup,
    /// resume, manual reapply); `ignore_pause` lets an explicit user action run while the
    /// automatic schedule is paused; `notify` gates the toast on a presence change (the
    /// manual-control commands pass `false`: the user is looking at the change already).
    fn apply_persona_locked(
        &self,
        inner: &mut Inner,
        force_apply: bool,
        ignore_pause: bool,
        notify: bool,
    ) {
        let Some(target) = inner.target_for_apply(Local::now(), ignore_pause) else {
            return;
        };
        let wanted = target.persona();
        if !force_apply
            && inner.applied_persona == Some(wanted)
            && inner.last_apply_failure.is_none()
        {
            return;
        }

        // Re-check right before sending: ShellExecuteW would launch Steam if the client
        // closed between the periodic poll and this call.
        if !steam::is_running() {
            if inner.steam_running {
                self.log("Steam client closed");
            }
            inner.steam_running = false;
            inner.steam_starting = false;
            inner.applied_persona = None;
            inner.last_applied_at = None;
            let notify = notify && inner.should_notify_for(target);
            inner.last_apply_failure = None;
            if inner.last_missing_persona != Some(wanted) {
                // A silent (manual) apply must neither toast nor consume the dedup slot:
                // the next automatic evaluation still warns once about the missing client.
                if notify {
                    inner.last_missing_persona = Some(wanted);
                }
                self.log(&format!(
                    "Steam client is not running; cannot apply {}",
                    wanted.label().to_lowercase()
                ));
                if notify && inner.config.notifications {
                    self.emit_event(
                        "notify",
                        json!({
                            "title": "Steam Auto Status",
                            "body": ui(&inner.config.language, "steamMissingBody"),
                        }),
                    );
                }
            }
            self.push_state(inner);
            return;
        }

        // The clock can cross a schedule boundary or temporary override expiry during
        // the process check. Re-evaluate before sending while still holding the lock.
        let Some(latest_target) = inner.target_for_apply(Local::now(), ignore_pause) else {
            self.push_state(inner);
            return;
        };
        if latest_target != target {
            self.apply_persona_locked(inner, force_apply, ignore_pause, notify);
            return;
        }

        let notify = notify && inner.should_notify_for(target);
        if !inner.steam_running {
            inner.steam_running = true;
            self.log("Steam client is running");
        }
        let previous = inner.applied_persona;
        match inner.presence_dispatch.send(wanted) {
            Ok(()) => {
                inner.applied_persona = Some(wanted);
                inner.last_applied_at = Some(now_ms());
                inner.last_apply_failure = None;
                inner.last_missing_persona = None;
                self.log(&format!(
                    "Presence → {} (local Steam client)",
                    wanted.label()
                ));
                if notify
                    && inner.config.notifications
                    && previous.is_some()
                    && previous != Some(wanted)
                {
                    let key = if wanted == Persona::Online {
                        "nowOnline"
                    } else {
                        "nowInvisible"
                    };
                    self.emit_event(
                        "notify",
                        json!({
                            "title": "Steam Auto Status",
                            "body": ui(&inner.config.language, key),
                        }),
                    );
                }
                self.push_state(inner);
            }
            Err(error) => {
                // An earlier timed-out command may still reach Steam. Retry even if the
                // latest target matches the last presence we successfully sent. Update
                // the retry policy even when the error message has not changed.
                let changed = inner
                    .last_apply_failure
                    .as_ref()
                    .is_none_or(|failure| failure.message != error);
                if changed {
                    self.log(&format!("Could not send the presence command: {error}"));
                }
                inner.record_apply_failure(error, target, notify);
                if changed {
                    self.push_state(inner);
                }
            }
        }
    }

    fn apply_persona(&self, force_apply: bool, ignore_pause: bool, notify: bool) {
        let mut inner = self.lock();
        self.apply_persona_locked(&mut inner, force_apply, ignore_pause, notify);
    }

    // ---------------------------------------------------------------- timers

    /// Detects `steam.exe` starting/stopping and reacts to the transition.
    fn refresh_steam_state(self: &Arc<Self>) {
        let running = steam::is_running();
        let mut inner = self.lock();
        if running == inner.steam_running {
            return;
        }
        inner.steam_running = running;

        if running {
            inner.steam_starting = true;
            inner.steam_start_attempt = 0;
            inner.last_missing_persona = None;
            inner.last_apply_failure = None;
            self.log("Steam client started");
            self.push_state(&inner);
            drop(inner);
            self.schedule_steam_start_attempt(Duration::from_secs(10));
        } else {
            inner.steam_starting = false;
            inner.steam_start_attempt = 0;
            // Cancel any pending Steam-start retry.
            inner.steam_start_generation += 1;
            inner.applied_persona = None;
            inner.last_applied_at = None;
            inner.last_apply_failure = None;
            inner.last_missing_persona = None;
            self.log("Steam client closed");
            self.push_state(&inner);
        }
    }

    fn schedule_steam_start_attempt(self: &Arc<Self>, delay: Duration) {
        let generation = {
            let mut inner = self.lock();
            inner.steam_start_generation += 1;
            inner.steam_start_generation
        };
        let core = Arc::clone(self);
        thread::spawn(move || {
            thread::sleep(delay);
            if is_quitting() || core.lock().steam_start_generation != generation {
                return;
            }
            core.attempt_steam_start();
        });
    }

    /// Steam may still be logging in when its process appears. Try a few times, spaced
    /// out, so an auto-login that takes a few seconds does not leave the status unsent.
    fn attempt_steam_start(self: &Arc<Self>) {
        let mut inner = self.lock();
        if !inner.steam_running {
            inner.steam_starting = false;
            self.push_state(&inner);
            return;
        }

        inner.steam_start_attempt += 1;
        self.apply_persona_locked(&mut inner, true, false, true);
        // The first attempt is enough for the UI: the retries below stay in the background
        // so the panel does not say "starting" for a minute and a half after Steam is usable.
        if inner.steam_starting {
            inner.steam_starting = false;
            self.push_state(&inner);
        }

        let attempt = inner.steam_start_attempt;
        let running = inner.steam_running;
        drop(inner);
        if running && attempt < 3 {
            let delay = if attempt == 1 {
                Duration::from_secs(30)
            } else {
                Duration::from_secs(50)
            };
            self.schedule_steam_start_attempt(delay);
        }
    }

    fn tick(&self) {
        let mut inner = self.lock();
        if let Some(force) = inner.force {
            if now_ms() >= force.until {
                self.log("Temporary override finished");
                inner.force = None;
            }
        }
        // A manual hold expires on its own at the contrary schedule transition; clearing
        // and persisting it here hands control back to the schedule on this same tick.
        if inner.config.manual_persona.is_some() {
            if let Some(expires_at) = inner.config.manual_expires_at {
                if now_ms() >= expires_at {
                    inner.config.manual_persona = None;
                    inner.config.manual_expires_at = None;
                    if let Err(error) = config::save(&self.data_dir, &inner.config) {
                        self.log(&format!("Could not save config.json: {error}"));
                    }
                    self.log("Manual presence expired");
                }
            }
        }
        if inner.steam_running {
            self.apply_persona_locked(&mut inner, false, false, true);
        }
        self.push_state(&inner);
    }

    // ---------------------------------------------------------------- commands

    /// Handles one UI command; replies with a `res` event exactly like the sidecar did.
    pub fn handle_command(&self, method: &str, params: Value) -> Result<(), String> {
        match method {
            "getState" => self.respond(Ok(self.snapshot())),
            "getConfig" => {
                let config = self.lock().config.clone();
                self.respond(Ok(to_value(&config)));
            }
            "setConfig" => self.cmd_set_config(params),
            "setManualPresence" => {
                let result = self.cmd_set_manual_presence(params);
                if result.is_err() {
                    // A schedule transition may have invalidated the action since
                    // the UI last received state. Refresh the available controls.
                    self.push_state(&self.lock());
                }
                self.respond(result.clone());
                return result.map(|_| ());
            }
            "forceState" => self.cmd_force_state(params),
            "clearForce" => self.cmd_clear_force(),
            "pause" => self.cmd_pause(),
            "resume" => self.cmd_resume(),
            "reapply" => self.cmd_reapply(),
            "deleteLegacyData" => self.cmd_delete_legacy_data(),
            "getLogTail" => self.cmd_get_log_tail(params),
            "clearLog" => self.cmd_clear_log(),
            other => self.respond(Err(format!("Unknown method: {other}"))),
        }
        Ok(())
    }

    fn cmd_set_manual_presence(&self, params: Value) -> Result<Value, String> {
        let state = params.get("state").ok_or("Missing manual presence state")?;
        let persona = serde_json::from_value::<Option<Persona>>(state.clone())
            .map_err(|_| "Invalid manual presence state".to_string())?;
        let mut inner = self.lock();
        let now = Local::now();
        let controls = inner.manual_controls(
            now.timestamp_millis(),
            schedule::in_window_at(now, &inner.config),
        );
        match persona {
            Some(_) if !controls.ready => return Err("Steam is not ready".into()),
            Some(state) if !controls.can_set(state) => {
                return Err("The schedule already requests this presence".into());
            }
            None if !controls.can_return => return Err("No manual presence is active".into()),
            _ => {}
        }

        let mut next = inner.config.clone();
        next.manual_persona = persona;
        next.manual_expires_at = persona.and_then(|state| manual_expiry(now, &next, state));
        if persona.is_none() {
            next.paused = false;
        }
        if let Err(error) = config::save(&self.data_dir, &next) {
            self.log(&format!("Could not save config.json: {error}"));
            return Err("Could not save manual presence".into());
        }

        inner.config = next;
        inner.force = None;
        if let Some(persona) = persona {
            self.log(&format!("Manual presence: {}", persona.label()));
        } else {
            self.log("Manual presence ended; following the schedule");
        }
        // Manual control (including "return to schedule"): apply silently, no toast.
        self.apply_persona_locked(&mut inner, true, false, false);
        self.emit_event("configChanged", to_value(&inner.config));
        self.push_state(&inner);
        Ok(self.build_state(&inner))
    }

    pub fn set_start_with_windows<R>(
        &self,
        enable: bool,
        update_registration: impl FnOnce() -> Result<R, String>,
    ) -> Result<(), String>
    where
        R: FnOnce() -> Result<(), String>,
    {
        let mut inner = self.lock();
        let rollback = update_registration()?;
        let mut next = inner.config.clone();
        next.start_with_windows = enable;
        if let Err(error) = config::save(&self.data_dir, &next) {
            if let Err(rollback_error) = rollback() {
                self.log(&format!(
                    "Could not restore the Windows autostart entry: {rollback_error}"
                ));
            }
            return Err(error);
        }
        inner.config = next;
        self.emit_event("configChanged", to_value(&inner.config));
        self.push_state(&inner);
        Ok(())
    }

    fn cmd_set_config(&self, params: Value) {
        let mut inner = self.lock();
        let was_paused = inner.config.paused;
        let next = config::merge(&inner.config, &params);
        let windows_changed = next.windows != inner.config.windows;
        let schedule_changed = windows_changed || next.paused != was_paused;
        let pausing = next.paused && !was_paused;
        let resuming = !next.paused && was_paused;
        let now = Local::now();
        inner.config = next;
        // A manual hold is defined by the schedule, so editing it re-anchors the expiry.
        // A hold that already expired (but whose tick has not run yet) must stay cleared:
        // recomputing from the raw persona would resurrect it with a fresh expiry.
        if inner.config.manual_persona.is_some() {
            match active_manual_persona(&inner.config, now.timestamp_millis()) {
                Some(manual) if windows_changed => {
                    inner.config.manual_expires_at = manual_expiry(now, &inner.config, manual);
                }
                Some(_) => {}
                None => {
                    inner.config.manual_persona = None;
                    inner.config.manual_expires_at = None;
                }
            }
        }
        if pausing {
            inner.force = None;
        }
        if let Err(error) = config::save(&self.data_dir, &inner.config) {
            self.log(&format!("Could not save config.json: {error}"));
        }
        let config = inner.config.clone();
        if schedule_changed {
            self.apply_persona_locked(&mut inner, resuming, false, true);
        }
        self.emit_event("configChanged", to_value(&config));
        self.push_state(&inner);
        self.respond(Ok(to_value(&config)));
    }

    fn cmd_force_state(&self, params: Value) {
        let mut inner = self.lock();
        let persona = if params.get("state").and_then(Value::as_str) == Some("online") {
            Persona::Online
        } else {
            Persona::Invisible
        };
        let minutes = params
            .get("minutes")
            .and_then(Value::as_i64)
            .filter(|minutes| *minutes != 0)
            .unwrap_or(30)
            .clamp(1, 720);
        inner.force = Some(Force {
            persona,
            until: now_ms() + minutes * 60_000,
        });
        self.log(&format!(
            "Temporary override: {} for {minutes} min",
            persona.label()
        ));
        self.apply_persona_locked(&mut inner, true, false, true);
        self.push_state(&inner);
        let state = self.build_state(&inner);
        self.respond(Ok(state));
    }

    fn cmd_clear_force(&self) {
        let mut inner = self.lock();
        inner.force = None;
        self.log("Temporary override cancelled");
        self.apply_persona_locked(&mut inner, false, false, true);
        self.push_state(&inner);
        let state = self.build_state(&inner);
        self.respond(Ok(state));
    }

    fn cmd_pause(&self) {
        let mut inner = self.lock();
        inner.config.paused = true;
        inner.force = None;
        if let Err(error) = config::save(&self.data_dir, &inner.config) {
            self.log(&format!("Could not save config.json: {error}"));
        }
        self.log("Automation paused");
        self.apply_persona_locked(&mut inner, false, false, true);
        self.emit_event("configChanged", to_value(&inner.config));
        self.push_state(&inner);
        self.respond(Ok(to_value(&inner.config)));
    }

    fn cmd_resume(&self) {
        let mut inner = self.lock();
        inner.config.paused = false;
        if let Err(error) = config::save(&self.data_dir, &inner.config) {
            self.log(&format!("Could not save config.json: {error}"));
        }
        self.log("Automation resumed");
        self.apply_persona_locked(&mut inner, true, false, true);
        self.emit_event("configChanged", to_value(&inner.config));
        self.push_state(&inner);
        self.respond(Ok(to_value(&inner.config)));
    }

    fn cmd_reapply(&self) {
        let mut inner = self.lock();
        self.log("Manual reapply requested");
        // Explicit user action: runs even while the automatic schedule is paused.
        self.apply_persona_locked(&mut inner, true, true, true);
        self.push_state(&inner);
        self.respond(Ok(json!({ "started": true })));
    }

    /// Removes only files from the old ghost-session version; config and logs stay.
    fn cmd_delete_legacy_data(&self) {
        let mut removed: Vec<String> = Vec::new();
        for name in ["auth.json", "profile.json"] {
            let path = self.data_dir.join(name);
            if path.exists() {
                match std::fs::remove_file(&path) {
                    Ok(()) => removed.push(name.to_string()),
                    Err(error) => self.log(&format!("Could not remove {name}: {error}")),
                }
            }
        }
        let steam_data = self.data_dir.join("steam-data");
        if steam_data.exists() {
            let result = if steam_data.is_dir() {
                std::fs::remove_dir_all(&steam_data)
            } else {
                std::fs::remove_file(&steam_data)
            };
            match result {
                Ok(()) => removed.push("steam-data".into()),
                Err(error) => self.log(&format!("Could not remove steam-data: {error}")),
            }
        }
        if !removed.is_empty() {
            self.log(&format!(
                "Removed legacy session files: {}",
                removed.join(", ")
            ));
        }
        let inner = self.lock();
        self.push_state(&inner);
        self.respond(Ok(json!({ "removed": removed })));
    }

    fn cmd_get_log_tail(&self, params: Value) {
        let lines = params
            .get("lines")
            .and_then(Value::as_i64)
            .unwrap_or(200)
            .clamp(1, 1000) as usize;
        self.respond(Ok(json!({ "lines": self.logger.tail(lines) })));
    }

    fn cmd_clear_log(&self) {
        self.logger.clear();
        self.emit_event("logsCleared", json!({}));
        self.log("Log cleared by the user");
        self.respond(Ok(json!({})));
    }
}

// ---------------------------------------------------------------- helpers

fn to_value<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// The manual choice still in force at `now_ms` (an expired hold no longer counts,
/// even in the window before the next tick clears it from the config).
fn active_manual_persona(config: &Config, now_ms: i64) -> Option<Persona> {
    config.manual_persona.filter(|_| {
        config
            .manual_expires_at
            .map_or(true, |expires| now_ms < expires)
    })
}

/// When a manual hold expires: the first future schedule transition whose target is the
/// opposite of the manual state. A transition that merely agrees with the hold (the
/// schedule catching up to it) does not end it. `None` when the schedule never flips to
/// the opposite state (no windows, or coverage of every day).
fn manual_expiry(now: DateTime<Local>, config: &Config, manual: Persona) -> Option<i64> {
    let (first_at, first_to) = schedule::next_transition(now, config)?;
    if first_to != manual {
        return Some(first_at);
    }
    // Candidates in `next_transition` are strictly after `now`, so asking again from the
    // first transition finds the following flip, which alternates back to the opposite.
    let after_first = local_dt(first_at);
    schedule::next_transition(after_first, config).map(|(at, _)| at)
}

fn presence_target(
    inner: &Inner,
    now: DateTime<Local>,
    ignore_pause: bool,
) -> Option<PresenceTarget> {
    let now_ms = now.timestamp_millis();
    inner
        .active_force(now_ms)
        .map(|force| PresenceTarget::Temporary(force.persona))
        .or_else(|| active_manual_persona(&inner.config, now_ms).map(PresenceTarget::Manual))
        .or_else(|| {
            (ignore_pause || !inner.config.paused).then(|| {
                let persona = if schedule::in_window_at(now, &inner.config) {
                    Persona::Online
                } else {
                    Persona::Invisible
                };
                PresenceTarget::Scheduled(persona)
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ScheduleWindow;

    fn local_at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        match Local.with_ymd_and_hms(year, month, day, hour, minute, 0) {
            LocalResult::Single(datetime) => datetime,
            LocalResult::Ambiguous(first, _) => first,
            LocalResult::None => panic!("nonexistent local time in test"),
        }
    }

    fn ms(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
        local_at(year, month, day, hour, minute).timestamp_millis()
    }

    fn window(days: &[&str], from: &str, until: &str) -> ScheduleWindow {
        ScheduleWindow {
            days: days.iter().map(|day| day.to_string()).collect(),
            all_day: false,
            from: from.into(),
            until: until.into(),
        }
    }

    fn weekday_config() -> Config {
        Config {
            windows: vec![window(
                &["mon", "tue", "wed", "thu", "fri"],
                "17:30",
                "01:25",
            )],
            ..Config::default()
        }
    }

    #[test]
    fn temporary_override_falls_back_to_manual_presence_even_while_paused() {
        let mut inner = Inner::new(Config {
            paused: true,
            manual_persona: Some(Persona::Online),
            ..Config::default()
        });
        let now = Local::now();
        inner.force = Some(Force {
            persona: Persona::Invisible,
            until: now.timestamp_millis() + 1,
        });
        assert_eq!(
            presence_target(&inner, now, false),
            Some(PresenceTarget::Temporary(Persona::Invisible))
        );
        let later = now + chrono::Duration::milliseconds(1);
        assert_eq!(
            presence_target(&inner, later, false),
            Some(PresenceTarget::Manual(Persona::Online))
        );
        inner.config.manual_persona = None;
        assert_eq!(presence_target(&inner, later, false), None);
    }

    #[test]
    fn silent_retry_does_not_suppress_notifications_for_a_new_target() {
        let mut inner = Inner::new(Config::default());
        let manual = PresenceTarget::Manual(Persona::Online);
        let scheduled = PresenceTarget::Scheduled(Persona::Online);
        let next_transition = PresenceTarget::Scheduled(Persona::Invisible);
        let error = "Failed to send the presence command";

        inner.record_apply_failure(error.into(), manual, false);
        assert!(!inner.should_notify_for(manual));
        assert!(inner.should_notify_for(scheduled));

        // An explicit return to the schedule is silent too, even if the error repeats.
        inner.record_apply_failure(error.into(), scheduled, false);
        assert!(!inner.should_notify_for(scheduled));
        assert!(inner.should_notify_for(next_transition));
        inner.record_apply_failure(error.into(), next_transition, true);
        assert!(inner.should_notify_for(next_transition));
    }

    #[test]
    fn pausing_ends_a_silent_schedule_retry_without_clearing_the_error() {
        let now = local_at(2026, 12, 7, 12, 0);
        let mut inner = Inner::new(weekday_config());
        let scheduled = inner.target_for_apply(now, false).unwrap();
        inner.record_apply_failure(
            "Failed to send the presence command".into(),
            scheduled,
            false,
        );
        assert!(!inner.should_notify_for(scheduled));

        inner.config.paused = true;
        assert_eq!(inner.target_for_apply(now, false), None);
        assert!(inner.last_apply_failure.is_some());

        inner.config.paused = false;
        assert_eq!(inner.target_for_apply(now, false), Some(scheduled));
        assert!(inner.should_notify_for(scheduled));
    }

    #[test]
    fn manual_controls_follow_the_schedule_when_steam_is_ready() {
        let mut inner = Inner::new(Config::default());
        let now_ms = 100;

        let controls = inner.manual_controls(now_ms, true);
        assert!(!controls.can_set(Persona::Online));
        assert!(!controls.can_set(Persona::Invisible));
        assert!(!controls.can_return);

        inner.steam_running = true;
        inner.steam_starting = true;
        assert!(!inner
            .manual_controls(now_ms, true)
            .can_set(Persona::Invisible));

        inner.steam_starting = false;
        let controls = inner.manual_controls(now_ms, true);
        assert!(!controls.can_set(Persona::Online));
        assert!(controls.can_set(Persona::Invisible));
        let controls = inner.manual_controls(now_ms, false);
        assert!(controls.can_set(Persona::Online));
        assert!(!controls.can_set(Persona::Invisible));

        inner.config.paused = true;
        assert!(inner.manual_controls(now_ms, true).can_set(Persona::Online));
        inner.config.paused = false;
        inner.force = Some(Force {
            persona: Persona::Invisible,
            until: now_ms + 1,
        });
        assert!(inner.manual_controls(now_ms, true).can_set(Persona::Online));
        assert!(!inner
            .manual_controls(now_ms + 1, true)
            .can_set(Persona::Online));
    }

    #[test]
    fn an_active_manual_choice_can_be_cleared_with_steam_closed() {
        let mut inner = Inner::new(Config::default());
        inner.config.manual_persona = Some(Persona::Invisible);
        inner.config.manual_expires_at = Some(100);
        assert!(inner.manual_controls(99, true).can_return);
        assert!(!inner.manual_controls(100, true).can_return);

        inner.steam_running = true;
        let controls = inner.manual_controls(99, true);
        assert!(!controls.can_set(Persona::Online));
        assert!(controls.can_set(Persona::Invisible));
    }

    #[test]
    fn manual_expiry_waits_for_the_contrary_transition() {
        let config = weekday_config();
        // Monday noon, manual Online: the schedule first flips to Online at 17:30
        // (agreement, not expiry); the hold ends at the contrary flip, Tuesday 01:25.
        assert_eq!(
            manual_expiry(local_at(2026, 12, 7, 12, 0), &config, Persona::Online),
            Some(ms(2026, 12, 8, 1, 25))
        );
        // Inside the window, manual Online: the very next flip is already contrary.
        assert_eq!(
            manual_expiry(local_at(2026, 12, 7, 18, 0), &config, Persona::Online),
            Some(ms(2026, 12, 8, 1, 25))
        );
        // Inside the window, manual Invisible: the schedule agrees at Tuesday 01:25,
        // so the hold runs to the contrary flip on Tuesday evening.
        assert_eq!(
            manual_expiry(local_at(2026, 12, 7, 18, 0), &config, Persona::Invisible),
            Some(ms(2026, 12, 8, 17, 30))
        );
    }

    #[test]
    fn manual_expiry_is_none_without_a_contrary_transition() {
        let empty = Config {
            windows: vec![],
            ..Config::default()
        };
        assert_eq!(
            manual_expiry(local_at(2026, 12, 7, 12, 0), &empty, Persona::Online),
            None
        );

        let always_online = Config {
            windows: vec![ScheduleWindow {
                days: ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
                    .iter()
                    .map(|day| day.to_string())
                    .collect(),
                all_day: true,
                from: "17:30".into(),
                until: "01:25".into(),
            }],
            ..Config::default()
        };
        assert_eq!(
            manual_expiry(
                local_at(2026, 12, 7, 12, 0),
                &always_online,
                Persona::Invisible
            ),
            None
        );
    }

    #[test]
    fn expired_manual_presence_no_longer_overrides_the_schedule() {
        let now = local_at(2026, 12, 7, 12, 0);
        let mut inner = Inner::new(Config {
            windows: weekday_config().windows,
            manual_persona: Some(Persona::Online),
            manual_expires_at: Some(now.timestamp_millis()),
            ..Config::default()
        });
        // The boundary itself is already expired; one millisecond earlier it still held.
        // (This is the check that stops a schedule edit at the expiry instant from
        // resurrecting the hold with a freshly recomputed expiry.)
        assert_eq!(
            active_manual_persona(&inner.config, now.timestamp_millis()),
            None
        );
        assert_eq!(
            active_manual_persona(&inner.config, now.timestamp_millis() - 1),
            Some(Persona::Online)
        );
        // Monday noon is outside the window: the expired hold falls back to the schedule.
        assert_eq!(
            presence_target(&inner, now, false),
            Some(PresenceTarget::Scheduled(Persona::Invisible))
        );
        inner.config.paused = true;
        assert_eq!(presence_target(&inner, now, false), None);
        inner.config.manual_expires_at = Some(now.timestamp_millis() + 1);
        assert_eq!(
            presence_target(&inner, now, false),
            Some(PresenceTarget::Manual(Persona::Online))
        );
    }
}

fn persona_key(persona: Persona) -> &'static str {
    match persona {
        Persona::Online => "online",
        Persona::Invisible => "invisible",
    }
}

/// User-facing string in the configured language (tray tooltip and notifications).
fn ui(language: &str, key: &str) -> &'static str {
    if language == "en" {
        match key {
            "online" => "Online",
            "invisible" => "Invisible",
            "noSchedule" => "No schedule",
            "noNextChange" => "No upcoming change",
            "nowOnline" => "You now appear as Online on Steam",
            "nowInvisible" => "You now appear as Invisible on Steam",
            "steamNotRunning" => "Steam is not running",
            "steamStarting" => "Steam is starting",
            "paused" => "Automation paused",
            "manual" => "Manual mode",
            "steamMissingBody" => "Could not change the status because Steam is not running.",
            _ => "",
        }
    } else {
        match key {
            "online" => "Conectado",
            "invisible" => "Invisible",
            "noSchedule" => "Sin programación",
            "noNextChange" => "Sin próximo cambio",
            "nowOnline" => "Ahora apareces como Conectado en Steam",
            "nowInvisible" => "Ahora apareces como Invisible en Steam",
            "steamNotRunning" => "Steam no está abierto",
            "steamStarting" => "Steam está iniciando",
            "paused" => "Automatización en pausa",
            "manual" => "Modo manual",
            "steamMissingBody" => "No se pudo cambiar el estado porque Steam no está abierto.",
            _ => "",
        }
    }
}

/// "Conectado a las 17:30" / "Online at 5:30 PM".
fn next_label(language: &str, persona: Persona, timestamp_ms: i64) -> String {
    let time = hm_local(timestamp_ms, language);
    if language == "en" {
        match persona {
            Persona::Online => format!("Online at {time}"),
            Persona::Invisible => format!("Invisible at {time}"),
        }
    } else {
        match persona {
            Persona::Online => format!("Conectado a las {time}"),
            Persona::Invisible => format!("Invisible a las {time}"),
        }
    }
}

/// Clock time for the tooltip: 24h in Spanish, 12h in English.
fn hm_local(timestamp_ms: i64, language: &str) -> String {
    let datetime = local_dt(timestamp_ms);
    if language == "es" {
        format!("{}:{:02}", datetime.hour(), datetime.minute())
    } else {
        let hour = datetime.hour() % 12;
        let hour = if hour == 0 { 12 } else { hour };
        let period = if datetime.hour() < 12 { "AM" } else { "PM" };
        format!("{hour}:{:02} {period}", datetime.minute())
    }
}
