use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use catninth_updater::manifest::GitHubManifestSource;
use catninth_updater::tauri::TauriInstaller;
use catninth_updater::{Config, Error, Event, InstallHooks, InstallPermit, Phase, PollingHandle, Release, Repository, Updater};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::errors::Answer;
use crate::program::{Program, lock};
use crate::window;

const REPOSITORY: &str = "catninth/SeedCat";
const UPDATE_STATE: &str = "update-state";
const CHECK_INTERVAL_MINUTES: u64 = 360;
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(20);

const CHECK_FAILED: &str = "Nem sikerült frissítést keresni. Ellenőrizd az internetkapcsolatot.";
const INSTALL_FAILED: &str = "A frissítés telepítése nem sikerült. Próbáld újra később.";

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    phase: Phase,
    current: String,
    version: Option<String>,
    notes: Option<String>,
    progress: Option<u8>,
    error: Option<&'static str>,
}

impl From<catninth_updater::UpdateState> for UpdateState {
    fn from(state: catninth_updater::UpdateState) -> Self {
        let baseline = state.applied_version.as_ref().unwrap_or(&state.current);
        let available = state.latest.filter(|release| release.version.cmp_precedence(baseline).is_gt());
        Self {
            phase: if state.phase == Phase::Installed { Phase::Installing } else { state.phase },
            current: state.current.to_string(),
            error: state.error.map(|_| if available.is_some() { INSTALL_FAILED } else { CHECK_FAILED }),
            version: available.as_ref().map(|release| release.version.to_string()),
            notes: available.and_then(|release| release.notes),
            progress: state.progress.and_then(|progress| progress.percent),
        }
    }
}

#[derive(Default)]
pub struct Updating(Option<Running>);

struct Running {
    updater: Updater,
    _polling: PollingHandle,
}

impl Updating {
    pub fn start(app: &AppHandle) -> Self {
        Self(public_key(app).and_then(|key| Running::start(app, key).ok()))
    }

    pub fn state(&self) -> Option<UpdateState> {
        self.0.as_ref().map(|running| running.updater.state().into())
    }

    pub fn updater(&self) -> Option<Updater> {
        self.0.as_ref().map(|running| running.updater.clone())
    }
}

impl Running {
    fn start(app: &AppHandle, public_key: String) -> catninth_updater::Result<Self> {
        let repository = Repository::parse(REPOSITORY)?;
        let config = Config::new(repository.clone(), &app.package_info().version.to_string(), CHECK_INTERVAL_MINUTES)?.with_first_check_delay(FIRST_CHECK_DELAY)?;
        let source = GitHubManifestSource::new(repository.clone(), config.request_timeout())?;
        let exiting = app.clone();
        let installer = TauriInstaller::new(app.clone(), repository, public_key)?.with_timeout(DOWNLOAD_TIMEOUT)?.on_before_exit(move || prepare_exit(&exiting));
        let listener = app.clone();
        let last_sent = Mutex::new(None);
        let updater = Updater::builder(config)
            .source(Arc::new(source))
            .installer(Arc::new(installer))
            .hooks(Arc::new(ExitHooks(app.clone())))
            .on_event(move |event| {
                let Event::StateChanged(state) = event else { return };
                let state = UpdateState::from(state.clone());
                let mut last_sent = lock(&last_sent);
                if last_sent.as_ref() != Some(&state) {
                    let _ = listener.emit(UPDATE_STATE, &state);
                    *last_sent = Some(state);
                }
            })
            .build()?;
        let polling = tauri::async_runtime::block_on(async { updater.start() })?;
        Ok(Self { updater, _polling: polling })
    }
}

pub fn answer<T>(result: catninth_updater::Result<T>) -> Answer<()> {
    match result {
        Err(Error::Busy) => Err("Már folyamatban van egy frissítés.".to_owned()),
        _ => Ok(()),
    }
}

fn public_key(app: &AppHandle) -> Option<String> {
    let key = app.config().plugins.0.get("updater")?.get("pubkey")?.as_str()?;
    (!key.is_empty()).then(|| key.to_owned())
}

fn prepare_exit(app: &AppHandle) {
    window::hide(app);
    app.state::<Arc<Program>>().shutdown(SHUTDOWN_TIMEOUT);
    tauri_plugin_single_instance::destroy(app);
}

struct ExitHooks(AppHandle);

#[async_trait]
impl InstallHooks for ExitHooks {
    async fn before_install(&self, _release: &Release) -> catninth_updater::Result<Box<dyn InstallPermit>> {
        if self.0.state::<window::Closing>().begin() {
            Ok(Box::new(ExitReservation(self.0.clone())))
        } else {
            Err(Error::Blocked("closing".to_owned()))
        }
    }
}

struct ExitReservation(AppHandle);

impl Drop for ExitReservation {
    fn drop(&mut self) {
        self.0.state::<window::Closing>().cancel();
    }
}

#[cfg(test)]
mod tests {
    use catninth_updater::DownloadProgress;

    use super::*;

    fn state(latest: &str) -> catninth_updater::UpdateState {
        catninth_updater::UpdateState {
            phase: Phase::Available,
            current: "1.0.0".parse().unwrap(),
            latest: Some(Release { version: latest.parse().unwrap(), tag: format!("v{latest}"), notes: Some("Újdonságok".into()), published_at: None }),
            progress: None,
            error: None,
            applied_version: None,
        }
    }

    #[test]
    fn only_a_newer_release_is_offered() {
        for latest in ["0.9.0", "1.0.0", "1.0.0+build.2"] {
            assert_eq!(UpdateState::from(state(latest)).version, None);
        }
        assert_eq!(UpdateState::from(state("1.0.1")).version.as_deref(), Some("1.0.1"));
    }

    #[test]
    fn failures_hide_foreign_details_and_keep_the_offer() {
        let failed = |latest| UpdateState::from(catninth_updater::UpdateState { phase: Phase::Error, error: Some("https://example.invalid".into()), ..state(latest) });
        assert_eq!(failed("1.0.0").error, Some(CHECK_FAILED));
        assert_eq!(failed("1.1.0").error, Some(INSTALL_FAILED));
        assert_eq!(failed("1.1.0").version.as_deref(), Some("1.1.0"));
    }

    #[test]
    fn the_screen_receives_the_names_it_expects() {
        let sent = |phase, progress| serde_json::to_value(UpdateState::from(catninth_updater::UpdateState { phase, progress, ..state("1.1.0") })).unwrap();
        let downloading = sent(Phase::Downloading, Some(DownloadProgress::new(12, Some(40))));
        assert_eq!((&downloading["phase"], &downloading["progress"]), (&"downloading".into(), &30.into()));
        assert_eq!(sent(Phase::Installed, None)["phase"], "installing");
    }

    #[test]
    fn another_exit_blocks_the_installation() {
        let closing = window::Closing::default();
        assert!(closing.begin());
        assert!(!closing.begin());
        closing.cancel();
        assert!(closing.begin());
    }

    #[test]
    fn a_running_update_is_reported() {
        assert!(answer::<()>(Err(Error::Busy)).is_err());
        assert!(answer::<()>(Err(Error::NoUpdate)).is_ok());
    }
}
