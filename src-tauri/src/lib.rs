mod bookmarks;
mod commands;
mod diagnostics;
mod drop_review;
mod file_search;
mod fonts;
mod ftp_client;
mod google_drive;
mod preview;
mod remote_fs;
mod s3_client;
mod samba_client;
mod secret_store;
mod sftp_client;
mod ssh;
mod sync;
mod webdav_client;
mod workspace;
mod workspace_tabs;

use commands::AppState;
use std::sync::Arc;
use tauri::Manager;

#[cfg(target_os = "macos")]
fn align_workspace_window_buttons(window: &tauri::Window) {
    use objc2_app_kit::{NSWindow, NSWindowButton, NSWindowStyleMask};

    // Keep the native controls aligned with --window-title-bar-height in file-browser.css.
    const TITLE_BAR_HEIGHT: f64 = 36.0;

    if window.label() != "main" && !window.label().starts_with("main-") {
        return;
    }

    let workspace = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(handle) = workspace.ns_window() else { return };
        // The handle belongs to this live Tauri window and is used only on the AppKit thread.
        let Some(native) = (unsafe { handle.cast::<NSWindow>().as_ref() }) else { return };
        if native.styleMask().contains(NSWindowStyleMask::FullScreen) {
            return;
        }
        let Some(close) = native.standardWindowButton(NSWindowButton::CloseButton) else { return };
        // AppKit owns the controls and their enclosing views for the lifetime of the window.
        let Some(title_bar) = (unsafe { close.superview().and_then(|view| view.superview()) }) else {
            return;
        };
        let window_height = native.frame().size.height;
        let mut title_frame = title_bar.frame();
        if title_frame.size.height < TITLE_BAR_HEIGHT {
            title_frame.size.height = TITLE_BAR_HEIGHT;
            title_frame.origin.y = window_height - TITLE_BAR_HEIGHT;
            title_bar.setFrame(title_frame);
        }

        let red = close.convertRect_toView(close.bounds(), None);
        let horizontal_shift = (TITLE_BAR_HEIGHT - red.size.height) / 2.0 - red.origin.x;
        let center = window_height - TITLE_BAR_HEIGHT / 2.0;
        for button in [
            Some(close),
            native.standardWindowButton(NSWindowButton::MiniaturizeButton),
            native.standardWindowButton(NSWindowButton::ZoomButton),
        ]
        .into_iter()
        .flatten()
        {
            let Some(parent) = (unsafe { button.superview() }) else { continue };
            let mut frame = button.convertRect_toView(button.bounds(), None);
            frame.origin.x += horizontal_shift;
            frame.origin.y = center - frame.size.height / 2.0;
            button.setFrameOrigin(parent.convertRect_fromView(frame, None).origin);
        }
    });
}

pub fn run() {
    tracing_subscriber::fmt::init();
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.on_page_load(|webview, _| align_workspace_window_buttons(&webview.window()));

    builder
        .manage(fonts::FontCatalog::default())
        .register_asynchronous_uri_scheme_protocol("harborfont", fonts::serve)
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_drag::init())
        .plugin(tauri_plugin_fs::init())
        .on_window_event(|window, event| {
            #[cfg(target_os = "macos")]
            if matches!(event, tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(true)) {
                align_workspace_window_buttons(window);
            }
            if matches!(event, tauri::WindowEvent::Destroyed) {
                if let Some(state) = window.try_state::<Arc<AppState>>() {
                    state.remove_workspace_link(window.label());
                    for label in state.drop_reviews.close(window.label()) {
                        if let Some(review) = window.app_handle().get_webview_window(&label) {
                            let _ = review.destroy();
                        }
                    }
                }
            }
        })
        .setup(|app| {
            let data_directory = app.path().app_data_dir().map_err(|error| error.to_string())?;
            let cache_directory = app.path().app_cache_dir().map_err(|error| error.to_string())?;
            diagnostics::migrate_legacy_data_directory(&data_directory)?;
            diagnostics::install_local_panic_reporter(&data_directory.join("diagnostics"));
            app.manage(Arc::new(
                AppState::new(data_directory, cache_directory).map_err(|error| error.to_string())?,
            ));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::drop_review_open,
            commands::drop_review_load,
            commands::drop_review_submit,
            commands::connection_connect,
            commands::connection_disconnect,
            commands::connection_list,
            commands::sftp_probe_host_key,
            commands::google_drive_authorize,
            commands::google_drive_authorization_status,
            commands::google_drive_locations,
            commands::google_drive_import_credentials,
            commands::google_drive_disconnect,
            commands::google_drive_open_setup_page,
            commands::bookmarks_list,
            commands::bookmark_save,
            commands::bookmarks_reorder,
            commands::bookmark_delete,
            commands::connection_history_list,
            commands::connection_history_record,
            commands::connection_history_clear,
            commands::transfer_history_list,
            commands::transfer_history_record,
            commands::transfer_history_clear,
            commands::transfer_jobs_list,
            commands::transfer_log_list,
            commands::transfer_log_clear,
            commands::transfer_job_delete,
            commands::transfer_jobs_clear,
            commands::sync_history_list,
            commands::sync_history_clear,
            commands::credential_load,
            commands::credential_save,
            commands::credential_delete,
            commands::ssh_keys_list,
            commands::remote_list,
            commands::remote_search,
            commands::quick_look,
            commands::quick_look_close,
            commands::local_search,
            commands::search_cancel,
            commands::sync_preview,
            commands::sync_execute,
            commands::remote_create_directory,
            commands::remote_rename,
            commands::remote_paste,
            commands::workspace_transfer,
            commands::workspace_compare_checksum,
            commands::workspace_compare_snapshot,
            commands::workspace_prepare_destination,
            commands::workspace_places_list,
            commands::workspace_document_load,
            commands::workspace_document_save,
            commands::workspace_place_save,
            commands::workspace_place_delete,
            commands::workspace_link_set,
            commands::workspace_link_resolve,
            commands::remote_set_metadata,
            commands::remote_delete,
            commands::remote_delete_tree,
            commands::remote_edit_open,
            commands::remote_edit_reopen,
            commands::remote_edit_poll,
            commands::remote_edit_close,
            commands::drag_export_prepare,
            commands::drag_export_cleanup,
            commands::transfer_upload,
            commands::transfer_download,
            commands::local_path_info,
            commands::local_default_directory,
            commands::local_directory_list,
            commands::transfer_upload_directory,
            commands::transfer_pause,
            commands::transfer_resume,
            commands::transfer_cancel,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Harbor Transfer");
}
