use serde_json::json;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{get_ipc_response, mock_builder, INVOKE_KEY};
use tauri::webview::InvokeRequest;

#[test]
fn workspace_windows_are_allowed_to_finish_closing() {
    let app = mock_builder().build(tauri::generate_context!()).unwrap();
    let url = if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" };

    for (label, allowed) in [("main", true), ("main-test", true), ("ssh-key-manager", false)] {
        let window = tauri::WebviewWindowBuilder::new(&app, label, Default::default()).build().unwrap();
        let result = get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "plugin:window|destroy".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.parse().unwrap(),
                body: InvokeBody::Json(json!({ "label": label })),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.into(),
            },
        );
        assert_eq!(result.is_ok(), allowed, "Unexpected close permission for {label}: {result:?}");
    }
}
