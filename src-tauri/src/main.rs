#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod commands;
mod competition;
mod db;
mod exchange;
mod models;
mod planning;
mod sync;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

fn executable_directory() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(Path::to_path_buf)
}

fn data_directory(app: &tauri::App) -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("OJ_INSIGHT_COACH_DATA_DIR") {
        return Ok(PathBuf::from(path));
    }
    if let Some(config) = executable_directory().map(|directory| directory.join("Coach.workspace"))
    {
        match std::fs::read_to_string(&config) {
            Ok(text) => {
                let path = PathBuf::from(text.trim_start_matches('\u{feff}').trim());
                if !path.is_absolute() {
                    return Err(format!(
                        "工作区配置 {} 必须指定绝对目录。",
                        config.display()
                    ));
                }
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("无法读取工作区配置 {}：{error}", config.display())),
        }
    }
    let base = if cfg!(target_os = "windows") {
        app.path().app_local_data_dir()
    } else {
        app.path().app_data_dir()
    };
    base.map_err(|error| format!("无法确定当前用户的数据目录：{error}"))
}

fn initialize(app: &tauri::App, directory: &Path) -> Result<(), String> {
    std::fs::create_dir_all(directory)
        .map_err(|error| format!("无法创建数据目录 {}：{error}", directory.display()))?;
    let path = directory.join("coach.sqlite3");
    if std::env::var_os("OJ_INSIGHT_COACH_DATA_DIR").is_none() && !path.is_file() {
        let nearby = executable_directory().map(|exe| exe.join("CoachData").join("coach.sqlite3"));
        let earlier = app
            .path()
            .app_data_dir()
            .ok()
            .map(|root| root.join("coach.sqlite3"));
        if let Some(legacy) = nearby
            .into_iter()
            .chain(earlier)
            .find(|entry| entry.is_file())
        {
            db::import_legacy_once(&legacy, &path)
                .map_err(|error| format!("无法迁移旧主档 {}：{error}", legacy.display()))?;
        }
    }
    let connection = db::open(&path)
        .map_err(|error| format!("无法以可写模式打开主档 {}：{error}", path.display()))?;
    app.manage(commands::Storage {
        path,
        db: Mutex::new(connection),
        network: tokio::sync::Mutex::new(()),
    });
    open_main_window(app, directory)
}

fn open_main_window(app: &tauri::App, data: &Path) -> Result<(), String> {
    let window = &app.config().app.windows[0];
    let open = |profile| {
        tauri::WebviewWindowBuilder::from_config(app.handle(), window)?
            .data_directory(profile)
            .build()
            .map(|_| ())
    };
    let primary = data.join("webview");
    let Err(error) = open(primary.clone()) else {
        return Ok(());
    };
    if let Some(fallback) = executable_directory().map(|folder| folder.join("CoachWebView")) {
        return open(fallback.clone()).map_err(|fallback_error| {
            format!(
                "无法打开主窗口（WebView）。\n{}：{error}\n{}：{fallback_error}",
                primary.display(),
                fallback.display()
            )
        });
    }
    Err(format!("无法打开主窗口（WebView）：{error}"))
}

fn report_startup_failure(app: &tauri::App, directory: Option<&Path>, reason: &str) {
    use std::io::Write;
    let timestamp = chrono::Utc::now().to_rfc3339();
    let log = directory
        .map(Path::to_path_buf)
        .into_iter()
        .chain(executable_directory())
        .chain(std::iter::once(std::env::temp_dir()))
        .map(|directory| directory.join("Coach-startup.log"))
        .find(|path| {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .and_then(|mut file| writeln!(file, "{timestamp} {reason}"))
                .is_ok()
        });
    let message = match log {
        Some(path) => format!("{reason}\n\n启动日志：{}", path.display()),
        None => reason.to_owned(),
    };
    let handle = app.handle().clone();
    app.dialog()
        .message(message)
        .title("OJ Insight Coach 无法启动")
        .kind(MessageDialogKind::Error)
        .show(move |_| handle.exit(1));
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            match data_directory(app) {
                Ok(path) => {
                    if let Err(reason) = initialize(app, &path) {
                        report_startup_failure(app, Some(&path), &reason);
                    }
                }
                Err(reason) => report_startup_failure(app, None, &reason),
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::workspace,
            commands::save_member,
            commands::member_history,
            commands::create_round,
            commands::list_applications,
            commands::review_application,
            commands::read_roster_file,
            commands::import_roster,
            commands::create_camp,
            commands::camp_members,
            commands::finish_camp,
            commands::save_session,
            commands::session_members,
            commands::save_results,
            commands::import_scores,
            commands::export_session,
            commands::export_camp,
            commands::member_accounts,
            commands::bind_account,
            commands::import_snapshot,
            commands::sync_account,
            commands::save_plan,
            commands::import_problem_set,
            commands::create_task,
            commands::task_members,
            commands::review_task,
            commands::save_team,
            commands::team_members,
            commands::change_team_roster,
            commands::save_event,
            commands::event_entries,
            commands::add_event_entry,
            commands::update_event_entry,
            commands::export_event,
            commands::backup,
            commands::restore,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start OJ Insight Coach");
}
