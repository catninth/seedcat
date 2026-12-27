use std::path::PathBuf;
use std::sync::Arc;

use model::{
    AddRequest, ExportRequest, ExportResult, FilePriority, ImportPreview, ImportRequest, ImportResult, ImportSource, PathReplacement, QueueMove, SessionStats, Settings,
    TorrentDetails, TorrentId, TorrentLimits, TorrentPreview, TorrentPriority, TorrentSource, TorrentSummary,
};
use rfd::FileDialog;
use serde::Deserialize;
use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Invoke;
use tauri::{AppHandle, State, WebviewWindow};

use crate::errors::{Answer, UNEXPECTED, engine_error};
use crate::importing::BACKUP_EXTENSION;
use crate::program::{Program, lock};
use crate::updating::{self, UpdateState, Updating};
use crate::{paths, window};

type Shared<'a> = State<'a, Arc<Program>>;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum PathKind {
    Folder,
    Torrent,
    OpenBackup,
    SaveBackup,
}

pub fn handler() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        list_torrents,
        session_stats,
        unreadable_torrents,
        torrent_details,
        preview_torrent,
        cancel_preview,
        add_torrent,
        start_torrents,
        pause_torrents,
        remove_torrents,
        set_torrent_priority,
        set_file_priorities,
        set_torrent_limits,
        set_torrent_labels,
        move_in_queue,
        move_torrent_data,
        recheck_torrents,
        download_missing_files,
        reannounce_torrents,
        open_torrent_folder,
        pick_path,
        free_space,
        get_settings,
        save_settings,
        preview_import,
        relocate_import,
        run_import,
        run_export,
        update_state,
        check_update,
        install_update,
    ]
}

async fn run<T: Send + 'static>(program: Shared<'_>, action: impl FnOnce(&Program) -> Answer<T> + Send + 'static) -> Answer<T> {
    let program = Arc::clone(&program);
    spawn_blocking(move || action(&program)).await.map_err(|_| UNEXPECTED)?
}

async fn ask_engine<T: Send + 'static>(program: Shared<'_>, action: impl FnOnce(&engine::Engine) -> engine::Result<T> + Send + 'static) -> Answer<T> {
    run(program, |program| action(&program.engine).map_err(engine_error)).await
}

#[tauri::command]
async fn list_torrents(app: AppHandle, program: Shared<'_>) -> Answer<Vec<TorrentSummary>> {
    let torrents = ask_engine(program, engine::Engine::list).await?;
    window::screen_opened(&app);
    Ok(torrents)
}

#[tauri::command]
async fn session_stats(program: Shared<'_>) -> Answer<Option<SessionStats>> {
    Ok(program.session_stats())
}

#[tauri::command]
async fn unreadable_torrents(program: Shared<'_>) -> Answer<Vec<TorrentId>> {
    ask_engine(program, engine::Engine::unreadable_torrents).await
}

#[tauri::command]
async fn torrent_details(program: Shared<'_>, id: TorrentId) -> Answer<TorrentDetails> {
    ask_engine(program, |engine| engine.details(id)).await
}

#[tauri::command]
async fn preview_torrent(program: Shared<'_>, source: TorrentSource) -> Answer<TorrentPreview> {
    lock(&program.open_requests).shown(&source);
    run(program, |program| program.preview_torrent(source)).await
}

#[tauri::command]
async fn cancel_preview(program: Shared<'_>, source: TorrentSource) -> Answer<()> {
    run(program, |program| program.cancel_preview(source)).await
}

#[tauri::command]
async fn add_torrent(program: Shared<'_>, request: AddRequest) -> Answer<()> {
    run(program, |program| program.add_torrent(request)).await
}

#[tauri::command]
async fn start_torrents(program: Shared<'_>, ids: Vec<TorrentId>, forced: bool) -> Answer<()> {
    ask_engine(program, move |engine| engine.start_torrents(ids, forced)).await
}

#[tauri::command]
async fn pause_torrents(program: Shared<'_>, ids: Vec<TorrentId>) -> Answer<()> {
    ask_engine(program, |engine| engine.pause_torrents(ids)).await
}

#[tauri::command]
async fn remove_torrents(program: Shared<'_>, ids: Vec<TorrentId>, trash_data: bool) -> Answer<()> {
    run(program, move |program| program.remove_torrents(ids, trash_data)).await
}

#[tauri::command]
async fn set_torrent_priority(program: Shared<'_>, ids: Vec<TorrentId>, priority: TorrentPriority) -> Answer<()> {
    ask_engine(program, move |engine| engine.set_torrent_priority(ids, priority)).await
}

#[tauri::command]
async fn set_file_priorities(program: Shared<'_>, id: TorrentId, indexes: Vec<u32>, priority: FilePriority) -> Answer<()> {
    ask_engine(program, move |engine| engine.set_file_priorities(id, indexes, priority)).await
}

#[tauri::command]
async fn set_torrent_limits(program: Shared<'_>, ids: Vec<TorrentId>, limits: TorrentLimits) -> Answer<()> {
    ask_engine(program, |engine| engine.set_torrent_limits(ids, limits)).await
}

#[tauri::command]
async fn set_torrent_labels(program: Shared<'_>, ids: Vec<TorrentId>, labels: Vec<String>) -> Answer<()> {
    ask_engine(program, |engine| engine.set_torrent_labels(ids, labels)).await
}

#[tauri::command]
async fn move_in_queue(program: Shared<'_>, ids: Vec<TorrentId>, queue_move: QueueMove) -> Answer<()> {
    ask_engine(program, move |engine| engine.move_in_queue(ids, queue_move)).await
}

#[tauri::command]
async fn move_torrent_data(program: Shared<'_>, ids: Vec<TorrentId>, save_path: PathBuf) -> Answer<()> {
    run(program, move |program| program.move_torrent_data(ids, &save_path)).await
}

#[tauri::command]
async fn recheck_torrents(program: Shared<'_>, ids: Vec<TorrentId>) -> Answer<()> {
    ask_engine(program, |engine| engine.recheck_torrents(ids)).await
}

#[tauri::command]
async fn download_missing_files(program: Shared<'_>, ids: Vec<TorrentId>) -> Answer<()> {
    ask_engine(program, |engine| engine.download_missing_files(ids)).await
}

#[tauri::command]
async fn reannounce_torrents(program: Shared<'_>, ids: Vec<TorrentId>) -> Answer<()> {
    ask_engine(program, |engine| engine.reannounce_torrents(ids)).await
}

#[tauri::command]
async fn open_torrent_folder(program: Shared<'_>, id: TorrentId) -> Answer<()> {
    run(program, |program| program.open_torrent_folder(id)).await
}

#[tauri::command]
async fn pick_path(window: WebviewWindow, kind: PathKind) -> Answer<Option<PathBuf>> {
    let dialog = FileDialog::new().set_parent(&window);
    let pick = move || match kind {
        PathKind::Folder => dialog.pick_folder(),
        PathKind::Torrent => dialog.add_filter("Torrentfájl", &["torrent"]).pick_file(),
        PathKind::OpenBackup => dialog.add_filter("Biztonsági mentés", &[BACKUP_EXTENSION]).pick_file(),
        PathKind::SaveBackup => dialog.add_filter("Biztonsági mentés", &[BACKUP_EXTENSION]).set_file_name(format!("torrentek.{BACKUP_EXTENSION}")).save_file(),
    };
    spawn_blocking(pick).await.map_err(|_| UNEXPECTED.to_owned())
}

#[tauri::command]
async fn free_space(path: PathBuf) -> Answer<u64> {
    spawn_blocking(move || paths::free_space(&path)).await.map_err(|_| UNEXPECTED)?
}

#[tauri::command]
async fn get_settings(program: Shared<'_>) -> Answer<Settings> {
    ask_engine(program, engine::Engine::settings).await
}

#[tauri::command]
async fn save_settings(program: Shared<'_>, settings: Settings) -> Answer<()> {
    run(program, |program| program.save_settings(settings)).await
}

#[tauri::command]
async fn preview_import(program: Shared<'_>, source: ImportSource) -> Answer<ImportPreview> {
    run(program, move |program| program.preview_import(&source)).await
}

#[tauri::command]
async fn relocate_import(program: Shared<'_>, token: String, path_replacements: Vec<PathReplacement>) -> Answer<ImportPreview> {
    run(program, |program| program.relocate_import(token, path_replacements)).await
}

#[tauri::command]
async fn run_import(program: Shared<'_>, request: ImportRequest) -> Answer<ImportResult> {
    run(program, |program| program.run_import(request)).await
}

#[tauri::command]
async fn run_export(program: Shared<'_>, request: ExportRequest) -> Answer<ExportResult> {
    run(program, |program| program.run_export(request)).await
}

#[tauri::command]
fn update_state(updating: State<'_, Updating>) -> Option<UpdateState> {
    updating.state()
}

#[tauri::command]
async fn check_update(updating: State<'_, Updating>) -> Answer<()> {
    let Some(updater) = updating.updater() else { return Ok(()) };
    updating::answer(updater.fetch_version().await)
}

#[tauri::command]
async fn install_update(updating: State<'_, Updating>) -> Answer<()> {
    let Some(updater) = updating.updater() else { return Ok(()) };
    updating::answer(updater.install().await)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    fn names<'a>(text: &'a str, before: &str, after: &str) -> BTreeSet<&'a str> {
        text.split(before).skip(1).filter_map(|rest| rest.split(after).next()).collect()
    }

    #[test]
    fn every_command_of_the_interface_is_registered() {
        let source = include_str!("commands.rs");
        let list = source.split("generate_handler![").nth(1).unwrap().split(']').next().unwrap();
        let registered: BTreeSet<_> = list.split(',').map(str::trim).filter(|name| !name.is_empty()).collect();
        assert_eq!(names(include_str!("../../src/lib/api.ts"), "invoke('", "'"), registered);
    }
}
