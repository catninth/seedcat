use std::sync::{Arc, Mutex};
use std::time::Duration;
use std::{env, fs, process};

use async_trait::async_trait;
use catninth_updater::installer::{ManifestArtifact, ReleaseManifest, verify_artifact};
use catninth_updater::manifest::GitHubManifestSource;
use catninth_updater::{Config, DownloadCallback, Error, Event, InstallBackend, InstallHooks, InstallPermit, Phase, PollingHandle, PreparedUpdate, Release, Repository, Updater};
use tokio::runtime::{Builder, Runtime};
use ui::{Sender, WindowCommand};

use crate::app::App;
use crate::closing::Closing;
use crate::errors::Answer;
use crate::program::{Program, lock};

const REPOSITORY: &str = "catninth/SeedCat";
const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEVCOEY2RjU2QUQzRjM0MzEKUldReE5EK3RWbStQNnpobFNIcE1uZGZyWmxNYXo4SHo3bzg5VkoyaDdpK0t1bEEveTBRQzBwVFkK";
const MANIFEST: &str = "latest.json";
const PLATFORM: &str = "windows-x86_64";
const SILENT_UPDATE: [&str; 3] = ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];
const CHECK_INTERVAL_MINUTES: u64 = 360;
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(20);
const LARGEST_INSTALLER: usize = 200 * 1024 * 1024;

const CHECK_FAILED: &str = "Nem sikerült frissítést keresni. Ellenőrizd az internetkapcsolatot.";
const INSTALL_FAILED: &str = "A frissítés telepítése nem sikerült. Próbáld újra később.";

#[derive(Clone, Debug, PartialEq)]
pub struct UpdateState {
    phase: Phase,
    pub current: String,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub progress: Option<u8>,
    error: Option<&'static str>,
}

impl UpdateState {
    pub fn is_busy(&self) -> bool {
        matches!(self.phase, Phase::Checking | Phase::Downloading | Phase::Installing)
    }

    pub fn failed(&self) -> bool {
        self.phase == Phase::Error
    }

    pub fn offers(&self) -> bool {
        self.version.is_some() && self.phase != Phase::Checking
    }

    pub fn text(&self) -> String {
        let version = self.version.as_deref().unwrap_or_default();
        match self.phase {
            Phase::Checking => "Frissítés keresése…".to_owned(),
            Phase::Downloading => match self.progress {
                Some(percent) => format!("A {version} verzió letöltése: {percent}%"),
                None => format!("A {version} verzió letöltése…"),
            },
            Phase::Installing => "Telepítés, a program újraindul…".to_owned(),
            Phase::Error => self.error.unwrap_or("A frissítés nem sikerült.").to_owned(),
            _ if self.version.is_some() => format!("Elérhető a {version} verzió."),
            Phase::Latest => "Ez a legfrissebb verzió.".to_owned(),
            _ => String::new(),
        }
    }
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

pub struct Updating {
    updater: Updater,
    _polling: PollingHandle,
    runtime: Runtime,
}

impl Updating {
    pub fn start(sender: Sender<App>, program: Arc<Program>, closing: Closing) -> Option<Self> {
        let runtime = Builder::new_multi_thread().worker_threads(1).enable_all().build().ok()?;
        let updater = updater(sender, program, closing).ok()?;
        let polling = {
            let _entered = runtime.enter();
            updater.start().ok()?
        };
        Some(Self { updater, _polling: polling, runtime })
    }

    pub fn state(&self) -> UpdateState {
        self.updater.state().into()
    }
}

impl App {
    pub fn check_for_update(&self) {
        let Some(updating) = &self.updating else { return };
        let (updater, sender) = (updating.updater.clone(), self.sender.clone());
        updating.runtime.spawn(async move { report(&sender, answer(updater.fetch_version().await)) });
    }

    pub fn install_update(&self) {
        let Some(updating) = &self.updating else { return };
        let (updater, sender) = (updating.updater.clone(), self.sender.clone());
        updating.runtime.spawn(async move { report(&sender, answer(updater.install().await)) });
    }
}

fn report(sender: &Sender<App>, answer: Answer<()>) {
    if let Err(error) = answer {
        sender.send(move |app, _| app.notify(error));
    }
}

fn answer<T>(result: catninth_updater::Result<T>) -> Answer<()> {
    match result {
        Err(Error::Busy) => Err("Már folyamatban van egy frissítés.".to_owned()),
        _ => Ok(()),
    }
}

fn updater(sender: Sender<App>, program: Arc<Program>, closing: Closing) -> catninth_updater::Result<Updater> {
    let repository = Repository::parse(REPOSITORY)?;
    let config = Config::new(repository.clone(), env!("CARGO_PKG_VERSION"), CHECK_INTERVAL_MINUTES)?.with_first_check_delay(FIRST_CHECK_DELAY)?;
    let source = GitHubManifestSource::new(repository.clone(), config.request_timeout())?;
    let client = reqwest::Client::builder().https_only(true).timeout(DOWNLOAD_TIMEOUT).build().map_err(failure)?;
    let installer = SetupInstaller { repository, client, sender: sender.clone(), program };
    let last_sent = Mutex::new(None);
    Updater::builder(config)
        .source(Arc::new(source))
        .installer(Arc::new(installer))
        .hooks(Arc::new(ExitHooks(closing)))
        .on_event(move |event| {
            let Event::StateChanged(state) = event else { return };
            let state = UpdateState::from(state.clone());
            let mut last_sent = lock(&last_sent);
            if last_sent.as_ref() != Some(&state) {
                *last_sent = Some(state.clone());
                sender.send(move |app, _| app.update = Some(state));
            }
        })
        .build()
}

fn failure(reason: impl std::fmt::Display) -> Error {
    Error::Installer(reason.to_string())
}

struct SetupInstaller {
    repository: Repository,
    client: reqwest::Client,
    sender: Sender<App>,
    program: Arc<Program>,
}

fn chosen_artifact(manifest: &str, release: &Release) -> catninth_updater::Result<ManifestArtifact> {
    let version = serde_json::from_str::<serde_json::Value>(manifest)?["version"].as_str().and_then(|version| version.trim_start_matches('v').parse().ok());
    if version.as_ref() != Some(&release.version) {
        return Err(failure("the manifest belongs to another version"));
    }
    let manifest = ReleaseManifest::from_json(manifest)?;
    let artifact = manifest.platforms().get(PLATFORM).ok_or(Error::NoUpdate)?;
    let url = &artifact.url;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return Err(failure("the installer needs a plain https address"));
    }
    Ok(artifact.clone())
}

#[async_trait]
impl InstallBackend for SetupInstaller {
    async fn prepare(&self, release: &Release) -> catninth_updater::Result<Box<dyn PreparedUpdate>> {
        let manifest = self.repository.asset_url(&release.tag, MANIFEST);
        let response = self.client.get(manifest).send().await.and_then(reqwest::Response::error_for_status).map_err(failure)?;
        let artifact = chosen_artifact(&response.text().await.map_err(failure)?, release)?;
        Ok(Box::new(Setup { artifact, version: release.version.to_string(), client: self.client.clone(), sender: self.sender.clone(), program: self.program.clone() }))
    }
}

struct Setup {
    artifact: ManifestArtifact,
    version: String,
    client: reqwest::Client,
    sender: Sender<App>,
    program: Arc<Program>,
}

#[async_trait]
impl PreparedUpdate for Setup {
    async fn download(&self, progress: DownloadCallback) -> catninth_updater::Result<Vec<u8>> {
        let request = self.client.get(self.artifact.url.clone()).send().await;
        let mut response = request.and_then(reqwest::Response::error_for_status).map_err(failure)?;
        let total = response.content_length();
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(failure)? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > LARGEST_INSTALLER {
                return Err(failure("the installer is too large"));
            }
            progress(bytes.len() as u64, total);
        }
        verify_artifact(&bytes, &self.artifact.signature, PUBLIC_KEY)?;
        Ok(bytes)
    }

    async fn install(&self, bytes: Vec<u8>) -> catninth_updater::Result<()> {
        let path = env::temp_dir().join(format!("SeedCat_{}_{}-setup.exe", self.version, process::id()));
        let (sender, program) = (self.sender.clone(), self.program.clone());
        let install = move || {
            fs::write(&path, bytes)?;
            process::Command::new(&path).args(SILENT_UPDATE).spawn()?;
            sender.send(|_, context| context.window(WindowCommand::Hide));
            program.shutdown(SHUTDOWN_TIMEOUT);
            sender.send(|_, context| context.window(WindowCommand::Close));
            Ok(())
        };
        tokio::task::spawn_blocking(install).await.map_err(|error| Error::Task(error.to_string()))?
    }
}

struct ExitHooks(Closing);

#[async_trait]
impl InstallHooks for ExitHooks {
    async fn before_install(&self, _release: &Release) -> catninth_updater::Result<Box<dyn InstallPermit>> {
        if self.0.begin() { Ok(Box::new(ExitReservation(self.0.clone()))) } else { Err(Error::Blocked("closing".to_owned())) }
    }
}

struct ExitReservation(Closing);

impl Drop for ExitReservation {
    fn drop(&mut self) {
        self.0.cancel();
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
    fn the_running_phase_is_described() {
        let shown = |phase, progress| UpdateState::from(catninth_updater::UpdateState { phase, progress, ..state("1.1.0") });
        assert_eq!(shown(Phase::Downloading, Some(DownloadProgress::new(12, Some(40)))).text(), "A 1.1.0 verzió letöltése: 30%");
        assert!(shown(Phase::Installed, None).is_busy());
        assert!(!shown(Phase::Checking, None).offers());
        assert_eq!(shown(Phase::Available, None).text(), "Elérhető a 1.1.0 verzió.");
    }

    #[test]
    fn only_the_selected_version_is_installed_from_the_manifest() {
        let release = state("1.1.0").latest.unwrap();
        let manifest = |version: &str| format!(r#"{{"version":"{version}","notes":"","platforms":{{}}}}"#);
        assert!(chosen_artifact(&manifest("1.2.0"), &release).is_err());
        assert!(chosen_artifact(&manifest("1.1.0"), &release).is_err());
        assert!(chosen_artifact("{}", &release).is_err());
    }

    #[test]
    fn changed_bytes_are_refused() {
        assert!(verify_artifact(b"minta", "bWludGE=", PUBLIC_KEY).is_err());
    }

    #[test]
    fn another_exit_blocks_the_installation() {
        let closing = Closing::default();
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
