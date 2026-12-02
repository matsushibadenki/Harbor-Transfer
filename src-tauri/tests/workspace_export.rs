use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use std::path::Path;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{get_ipc_response, mock_builder, MockRuntime, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::WebviewWindow;
use tauri_plugin_fs::FsExt;

fn write_bookmarks(
    window: &WebviewWindow<MockRuntime>,
    path: &Path,
    content: &str,
) -> Result<(), serde_json::Value> {
    let mut headers = tauri::http::HeaderMap::new();
    let encoded_path = utf8_percent_encode(path.to_str().unwrap(), NON_ALPHANUMERIC);
    headers.insert("path", encoded_path.to_string().parse().unwrap());
    let url = if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" };
    get_ipc_response(
        window,
        InvokeRequest {
            cmd: "plugin:fs|write_text_file".into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.parse().unwrap(),
            body: InvokeBody::Raw(content.as_bytes().to_vec()),
            headers,
            invoke_key: INVOKE_KEY.into(),
        },
    )
    .map(|_| ())
}

#[test]
fn workspace_can_write_bookmarks_to_the_selected_path() {
    let app = mock_builder().plugin(tauri_plugin_fs::init()).build(tauri::generate_context!()).unwrap();
    let directory = tempfile::Builder::new().prefix("harbor-export-").tempdir().unwrap();
    let unselected = directory.path().join("unselected.json");
    let content = r#"{"format":"harbor-transfer-bookmarks","version":1,"bookmarks":[{"name":"公開サイト"}]}"#;

    for label in ["main", "main-test"] {
        let window = tauri::WebviewWindowBuilder::new(&app, label, Default::default()).build().unwrap();
        let selected = directory.path().join(format!("ブックマーク {label}.json"));
        // The dialog plugin grants this scope when the user confirms a save path.
        window.fs_scope().allow_file(&selected).unwrap();

        write_bookmarks(&window, &selected, content).unwrap();
        assert_eq!(std::fs::read_to_string(selected).unwrap(), content);
        assert!(write_bookmarks(&window, &unselected, content).is_err());
        assert!(!unselected.exists());
    }
}
