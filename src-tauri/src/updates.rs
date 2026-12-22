//! Stable release discovery, independent of the presence core and WebView lifecycle.

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::{async_runtime, AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::UpdaterExt;

use crate::{core, shell_log, show_notification, Core};

const LATEST_RELEASE: &str =
    "https://api.github.com/repos/Juankyyy/steam-auto-status/releases/latest";
const RELEASE_DOWNLOAD: &str = "https://github.com/Juankyyy/steam-auto-status/releases/download";
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_RESPONSE_BYTES: usize = 512 * 1024;
const SUPPORTS_INSTALLATION: bool =
    cfg!(all(windows, target_arch = "x86_64", not(debug_assertions)));

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    version: Version,
    title: String,
    notes: String,
    #[serde(default)]
    can_install: bool,
}

fn installer_name(version: &Version) -> String {
    format!("steam-auto-status_{version}_x64-setup.exe")
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    state: String,
}

impl GitHubRelease {
    fn available(self, installed: &Version) -> Result<Option<Release>, String> {
        if self.draft || self.prerelease {
            return Ok(None);
        }
        let tag = self
            .tag_name
            .strip_prefix('v')
            .ok_or("Missing release tag prefix")?;
        let version =
            Version::parse(tag).map_err(|error| format!("Invalid release tag: {error}"))?;
        if !version.pre.is_empty() || !version.build.is_empty() || version <= *installed {
            return Ok(None);
        }
        let uploaded = |name: &str| {
            self.assets
                .iter()
                .any(|asset| asset.name == name && asset.state == "uploaded")
        };
        if !uploaded(&installer_name(&version)) {
            return Err(format!(
                "Release v{version} does not have a Windows installer yet"
            ));
        }
        Ok(Some(Release {
            version,
            title: self.name.unwrap_or_default(),
            notes: self.body.unwrap_or_default(),
            can_install: SUPPORTS_INSTALLATION && uploaded("latest.json"),
        }))
    }
}

async fn fetch_release(installed: &Version) -> Result<Option<Release>, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("steam-auto-status/{installed}"))
        .redirect(reqwest::redirect::Policy::none())
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|error| error.to_string())?;
    let mut response = client
        .get(LATEST_RELEASE)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("GitHub returned HTTP {}", response.status()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        if chunk.len() > MAX_RESPONSE_BYTES - body.len() {
            return Err("GitHub release response is too large".into());
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice::<GitHubRelease>(&body)
        .map_err(|error| format!("Invalid GitHub release response: {error}"))?
        .available(installed)
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Cache {
    available: Option<Release>,
    notified: BTreeSet<Version>,
    dismissed: BTreeSet<Version>,
}

impl Cache {
    fn read(path: &Path, installed: &Version) -> Result<Self, String> {
        let mut cache: Self = match fs::read(path) {
            Ok(json) => serde_json::from_slice(&json).map_err(|error| error.to_string())?,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error.to_string()),
        };
        if cache.available.as_ref().is_some_and(|release| {
            release.version <= *installed
                || !release.version.pre.is_empty()
                || !release.version.build.is_empty()
        }) {
            cache.available = None;
        }
        if let Some(release) = &mut cache.available {
            release.can_install &= SUPPORTS_INSTALLATION;
        }
        Ok(cache)
    }

    fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        let temporary = path.with_extension("json.tmp");
        let result = fs::create_dir_all(path.parent().expect("update cache parent"))
            .and_then(|()| fs::write(&temporary, json))
            .and_then(|()| fs::rename(&temporary, path));
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result.map_err(|error| error.to_string())
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSnapshot {
    available: Option<Release>,
    prompt: bool,
    revision: u64,
    installation: Option<Installation>,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Installation {
    version: Version,
    phase: InstallPhase,
    percent: Option<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum InstallPhase {
    Checking,
    Downloading,
    Installing,
    Failed,
}

#[derive(Default)]
struct UpdateState {
    cache: Cache,
    window_visible: bool,
    prompt: bool,
    revision: u64,
    dirty: bool,
    installation: Option<Installation>,
}

impl UpdateState {
    fn snapshot(&self) -> UpdateSnapshot {
        UpdateSnapshot {
            available: self.cache.available.clone(),
            prompt: self.prompt,
            revision: self.revision,
            installation: self.installation.clone(),
        }
    }

    fn set_available(&mut self, available: Option<Release>, startup: bool) -> bool {
        if self.cache.available == available {
            return false;
        }
        let previous = self
            .cache
            .available
            .as_ref()
            .map(|release| &release.version);
        let next = available.as_ref().map(|release| &release.version);
        if previous != next {
            // Startup can show an update on the first open even if GitHub responds late.
            // Later discoveries wait for the next open or restore.
            self.prompt = startup && next.is_some_and(|version| self.can_prompt(version));
        }
        self.cache.available = available;
        self.revision += 1;
        self.dirty = true;
        true
    }

    fn can_prompt(&self, version: &Version) -> bool {
        self.window_visible && !self.cache.dismissed.contains(version)
    }

    fn set_window_visible(&mut self, visible: bool) -> bool {
        self.window_visible = visible;
        if self.prompt
            || !self
                .cache
                .available
                .as_ref()
                .is_some_and(|release| self.can_prompt(&release.version))
        {
            return false;
        }
        self.prompt = true;
        self.revision += 1;
        true
    }

    fn dismiss(&mut self, version: &Version) -> bool {
        if !self
            .cache
            .available
            .as_ref()
            .is_some_and(|release| &release.version == version)
        {
            return false;
        }
        let recorded = self.cache.dismissed.insert(version.clone());
        let failed = self.installation.as_ref().is_some_and(|installation| {
            installation.phase == InstallPhase::Failed && &installation.version == version
        });
        if failed {
            self.installation = None;
        }
        let changed = self.prompt || failed;
        self.prompt = false;
        if changed {
            self.revision += 1;
        }
        self.dirty |= recorded;
        changed
    }

    fn mark_notified(&mut self, version: &Version) -> bool {
        let recorded = self.cache.notified.insert(version.clone());
        self.dirty |= recorded;
        recorded
    }
}

type CompletedCheck = (Instant, Result<(), String>);

pub struct UpdateService {
    installed: Version,
    cache_path: Option<PathBuf>,
    state: Mutex<UpdateState>,
    check: async_runtime::Mutex<Option<CompletedCheck>>,
    install: async_runtime::Mutex<()>,
}

impl UpdateService {
    pub fn new(app: &AppHandle) -> Self {
        let installed = app.package_info().version.clone();
        let cache_path = app
            .path()
            .app_local_data_dir()
            .map(|dir| dir.join("updates.json"))
            .map_err(|error| {
                shell_log(app, format!("Could not resolve update cache path: {error}"))
            })
            .ok();
        let cache = cache_path
            .as_ref()
            .map(|path| {
                Cache::read(path, &installed).unwrap_or_else(|error| {
                    shell_log(app, format!("Could not read the update cache: {error}"));
                    Cache::default()
                })
            })
            .unwrap_or_default();
        Self {
            installed,
            cache_path,
            state: Mutex::new(UpdateState {
                cache,
                ..UpdateState::default()
            }),
            check: async_runtime::Mutex::new(None),
            install: async_runtime::Mutex::new(()),
        }
    }

    pub fn start(app: AppHandle) {
        async_runtime::spawn(async move {
            loop {
                let _ = app.state::<Self>().check(&app).await;
                tokio::time::sleep(CHECK_INTERVAL).await;
            }
        });
    }

    fn persist(&self, state: &mut UpdateState) -> Result<(), String> {
        if state.dirty {
            if let Some(path) = &self.cache_path {
                state.cache.save(path)?;
            }
            state.dirty = false;
        }
        Ok(())
    }

    fn publish(app: &AppHandle, snapshot: &UpdateSnapshot) {
        let _ = app.emit("update-state", snapshot);
    }

    pub fn set_window_visible(&self, app: &AppHandle, visible: bool) {
        let snapshot = {
            let mut state = self.state.lock().unwrap();
            state.set_window_visible(visible).then(|| state.snapshot())
        };
        if let Some(snapshot) = snapshot {
            Self::publish(app, &snapshot);
        }
    }

    fn accept(&self, app: &AppHandle, available: Option<Release>, startup: bool) {
        let version = available.as_ref().map(|release| release.version.clone());
        let (snapshot, notify, saved) = {
            let mut state = self.state.lock().unwrap();
            let changed = state.set_available(available, startup);
            let notify = version.filter(|version| state.mark_notified(version));
            let saved = self.persist(&mut state);
            (changed.then(|| state.snapshot()), notify, saved)
        };
        if let Err(error) = saved {
            shell_log(app, format!("Could not save the update cache: {error}"));
        }
        if let Some(snapshot) = snapshot {
            Self::publish(app, &snapshot);
        }
        if let Some(version) = notify {
            let english = app.state::<Arc<Core>>().snapshot()["config"]["language"] == "en";
            let (title, body) = if english {
                (
                    "Update available",
                    format!("Steam Auto Status v{version} is ready to download."),
                )
            } else {
                (
                    "Actualización disponible",
                    format!("Steam Auto Status v{version} está disponible para descargar."),
                )
            };
            show_notification(app, title, &body);
        }
    }

    async fn check(&self, app: &AppHandle) -> Result<UpdateSnapshot, String> {
        let requested_at = Instant::now();
        let mut completed = self.check.lock().await;
        // A manual check shares a request that was already in flight when it was started.
        // Otherwise it checks immediately, even if the regular interval has not elapsed.
        if let Some((_, result)) = completed.as_ref().filter(|(at, _)| *at >= requested_at) {
            result.clone()?;
        } else {
            // The first request is the startup check, even if a manual check gets the lock first.
            let startup = completed.is_none();
            let result = match fetch_release(&self.installed).await {
                Ok(available) => {
                    self.accept(app, available, startup);
                    Ok(())
                }
                Err(error) => {
                    shell_log(app, format!("Update check failed: {error}"));
                    Err(error)
                }
            };
            *completed = Some((Instant::now(), result.clone()));
            result?;
        }
        Ok(self.state.lock().unwrap().snapshot())
    }

    fn set_installation(
        &self,
        app: &AppHandle,
        installation: Option<Installation>,
    ) -> UpdateSnapshot {
        let (snapshot, changed) = {
            let mut state = self.state.lock().unwrap();
            let changed = state.installation != installation;
            if changed {
                state.installation = installation;
                state.revision += 1;
            }
            (state.snapshot(), changed)
        };
        if changed {
            Self::publish(app, &snapshot);
        }
        snapshot
    }

    async fn install_confirmed(
        &self,
        app: &AppHandle,
        version: &Version,
        set_phase: impl Fn(InstallPhase, Option<u8>),
    ) -> Result<(), String> {
        let confirmed = |snapshot: &UpdateSnapshot| {
            snapshot
                .available
                .as_ref()
                .is_some_and(|release| &release.version == version && release.can_install)
        };
        if !confirmed(&self.check(app).await?) {
            return Ok(());
        }

        let updater = app
            .updater_builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|error| error.to_string())?;
        let update = tokio::time::timeout(REQUEST_TIMEOUT, updater.check())
            .await
            .map_err(|_| "Update manifest request timed out")?
            .map_err(|error| error.to_string())?;
        let expected_url = format!("{RELEASE_DOWNLOAD}/v{version}/{}", installer_name(version));
        let Some(mut update) = update.filter(|update| {
            update.version == version.to_string() && update.download_url.as_str() == expected_url
        }) else {
            return if confirmed(&self.check(app).await?) {
                Err("Update manifest does not match the confirmed release".into())
            } else {
                Ok(())
            };
        };

        update.timeout = Some(DOWNLOAD_TIMEOUT);
        set_phase(InstallPhase::Downloading, None);
        let mut received = 0_u64;
        let bytes = update
            .download(
                |chunk, total| {
                    received = received.saturating_add(chunk as u64);
                    let percent = total
                        .filter(|total| *total != 0)
                        .map(|total| (received.saturating_mul(100) / total).min(100) as u8);
                    set_phase(InstallPhase::Downloading, percent);
                },
                || {},
            )
            .await
            .map_err(|error| error.to_string())?;

        if !confirmed(&self.check(app).await?) {
            return Ok(());
        }
        set_phase(InstallPhase::Installing, None);
        core::exit_for_update(|| update.install(bytes)).map_err(|error| error.to_string())
    }
}

#[tauri::command]
pub fn get_update_state(updates: State<'_, UpdateService>) -> UpdateSnapshot {
    updates.state.lock().unwrap().snapshot()
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> Result<UpdateSnapshot, String> {
    app.state::<UpdateService>().check(&app).await
}

#[tauri::command]
pub async fn install_update(app: AppHandle, version: Version) -> Result<UpdateSnapshot, String> {
    let updates = app.state::<UpdateService>();
    let _install = updates
        .install
        .try_lock()
        .map_err(|_| "An update installation is already running")?;
    let set_phase = |phase, percent| {
        updates.set_installation(
            &app,
            Some(Installation {
                version: version.clone(),
                phase,
                percent,
            }),
        );
    };
    set_phase(InstallPhase::Checking, None);
    if let Err(error) = updates.install_confirmed(&app, &version, set_phase).await {
        shell_log(
            &app,
            format!("Could not install update v{version}: {error}"),
        );
        set_phase(InstallPhase::Failed, None);
        return Ok(updates.state.lock().unwrap().snapshot());
    }
    Ok(updates.set_installation(&app, None))
}

#[tauri::command]
pub fn dismiss_update(
    app: AppHandle,
    updates: State<'_, UpdateService>,
    version: Version,
) -> UpdateSnapshot {
    let (snapshot, changed, saved) = {
        let mut state = updates.state.lock().unwrap();
        let changed = state.dismiss(&version);
        let saved = updates.persist(&mut state);
        (state.snapshot(), changed, saved)
    };
    if let Err(error) = saved {
        shell_log(&app, format!("Could not save the update cache: {error}"));
    }
    if changed {
        UpdateService::publish(&app, &snapshot);
    }
    snapshot
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> GitHubRelease {
        GitHubRelease {
            tag_name: tag.into(),
            name: Some("The Test Update".into()),
            body: Some("## What's new\n\n- A change.".into()),
            draft: false,
            prerelease: false,
            assets: vec![GitHubAsset {
                name: format!("steam-auto-status_{}_x64-setup.exe", &tag[1..]),
                state: "uploaded".into(),
            }],
        }
    }

    #[test]
    fn compares_numeric_versions_and_ignores_installed_and_older_releases() {
        let installed = Version::new(0, 9, 9);
        let latest = release("v0.10.0").available(&installed).unwrap().unwrap();
        assert_eq!(latest.version, Version::new(0, 10, 0));
        assert!(release("v0.9.9").available(&installed).unwrap().is_none());
        assert!(release("v0.9.1").available(&installed).unwrap().is_none());
    }

    #[test]
    fn filters_invalid_tags_and_requires_a_stable_release_with_an_uploaded_installer() {
        let installed = Version::new(0, 6, 2);
        assert!(release("vnext").available(&installed).is_err());
        assert!(release("v0.7.0-rc.1")
            .available(&installed)
            .unwrap()
            .is_none());

        let mut candidate = release("v0.7.0");
        candidate.draft = true;
        assert!(candidate.available(&installed).unwrap().is_none());
        let mut candidate = release("v0.7.0");
        candidate.prerelease = true;
        assert!(candidate.available(&installed).unwrap().is_none());

        let mut candidate = release("v0.7.0");
        candidate.assets[0].state = "starter".into();
        assert!(candidate.available(&installed).is_err());
        let mut candidate = release("v0.7.0");
        candidate.assets.clear();
        assert!(candidate.available(&installed).is_err());
    }

    #[test]
    fn unsigned_and_incomplete_releases_remain_available_for_manual_download() {
        let installed = Version::new(0, 6, 2);
        let mut candidate = release("v0.7.0");
        assert!(
            !release("v0.7.0")
                .available(&installed)
                .unwrap()
                .unwrap()
                .can_install
        );
        candidate.assets.push(GitHubAsset {
            name: "latest.json".into(),
            state: "starter".into(),
        });
        assert!(
            !candidate
                .available(&installed)
                .unwrap()
                .unwrap()
                .can_install
        );
        let mut candidate = release("v0.7.0");
        candidate.assets.push(GitHubAsset {
            name: "latest.json".into(),
            state: "uploaded".into(),
        });
        assert_eq!(
            candidate
                .available(&installed)
                .unwrap()
                .unwrap()
                .can_install,
            SUPPORTS_INSTALLATION
        );
    }

    #[test]
    fn later_checks_prompt_on_the_next_open_and_preserve_dismissal_for_that_version() {
        let installed = Version::new(0, 6, 2);
        let latest = release("v0.7.0").available(&installed).unwrap();
        let mut state = UpdateState::default();
        assert!(!state.set_window_visible(true));
        assert!(state.set_available(latest.clone(), false));
        assert!(!state.snapshot().prompt);
        assert!(!state.set_window_visible(false));
        assert!(state.set_window_visible(true));
        let shown = state.snapshot();
        assert!(shown.prompt);
        assert!(!state.set_available(latest, false));
        assert!(state.snapshot().prompt);
        assert!(state.dismiss(&Version::new(0, 7, 0)));
        assert!(!state.set_window_visible(false));
        assert!(!state.set_window_visible(true));
        assert!(!state.snapshot().prompt);
        assert!(state.snapshot().available.is_some());
        assert!(state.snapshot().revision > shown.revision);

        assert!(state.set_available(release("v0.8.0").available(&installed).unwrap(), false));
        assert!(!state.dismiss(&Version::new(0, 7, 0)));
        assert!(!state.snapshot().prompt);
        assert!(!state.set_window_visible(false));
        assert!(state.set_window_visible(true));
        assert!(state.snapshot().prompt);
    }

    #[test]
    fn startup_prompts_as_soon_as_the_first_visible_window_has_an_update() {
        let latest = release("v0.7.0").available(&Version::new(0, 6, 2)).unwrap();
        let mut state = UpdateState::default();
        assert!(!state.set_window_visible(true));
        assert!(state.set_available(latest, true));
        assert!(state.snapshot().prompt);
    }

    #[test]
    fn dismissing_an_installation_failure_updates_the_snapshot_even_without_an_auto_prompt() {
        let version = Version::new(0, 7, 0);
        let mut state = UpdateState::default();
        state.set_available(
            release("v0.7.0").available(&Version::new(0, 6, 2)).unwrap(),
            false,
        );
        assert!(!state.dismiss(&version));
        state.installation = Some(Installation {
            version: version.clone(),
            phase: InstallPhase::Failed,
            percent: None,
        });
        let revision = state.snapshot().revision;

        assert!(state.dismiss(&version));
        assert!(state.snapshot().installation.is_none());
        assert!(state.snapshot().revision > revision);
    }

    #[test]
    fn startup_waits_if_the_window_is_hidden_when_the_check_finishes() {
        let latest = release("v0.7.0").available(&Version::new(0, 6, 2)).unwrap();
        let mut state = UpdateState::default();
        assert!(!state.set_window_visible(true));
        assert!(!state.set_window_visible(false));
        assert!(state.set_available(latest, true));
        assert!(!state.snapshot().prompt);
        assert!(state.set_window_visible(true));
        assert!(state.snapshot().prompt);
    }

    #[test]
    fn cache_keeps_discovery_dismissal_and_notification_history_across_restarts() {
        let dir = std::env::temp_dir().join(format!(
            "steam-auto-status-update-test-{}",
            std::process::id()
        ));
        let path = dir.join("updates.json");
        let installed = Version::new(0, 6, 2);
        let newer = Version::new(0, 7, 0);
        let mut state = UpdateState::default();
        state.set_available(release("v0.7.0").available(&installed).unwrap(), true);
        assert!(state.mark_notified(&newer));
        assert!(!state.mark_notified(&newer));
        state.cache.save(&path).unwrap();
        state = UpdateState {
            cache: Cache::read(&path, &installed).unwrap(),
            ..UpdateState::default()
        };
        assert!(state.set_window_visible(true));
        assert!(state.dismiss(&newer));
        state.cache.save(&path).unwrap();
        state = UpdateState {
            cache: Cache::read(&path, &installed).unwrap(),
            ..UpdateState::default()
        };
        assert!(!state.set_window_visible(true));
        assert!(!state.set_available(release("v0.7.0").available(&installed).unwrap(), true));
        assert!(!state.snapshot().prompt);
        assert!(!state.mark_notified(&newer));
        assert!(state.snapshot().available.is_some());
        assert!(Cache::read(&path, &newer).unwrap().available.is_none());
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&dir).unwrap();
    }
}
