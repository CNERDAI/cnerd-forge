fn main() {
    println!("cargo:rerun-if-env-changed=TAURI_CONFIG");
    let qa = std::env::var_os("CARGO_FEATURE_NATIVE_QA").is_some();
    let overlay: serde_json::Value = std::env::var("TAURI_CONFIG")
        .map(|value| serde_json::from_str(&value).expect("valid TAURI_CONFIG"))
        .unwrap_or_default();
    let identifier = overlay
        .get("identifier")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("com.cnerd.agentcenter");
    assert_eq!(
        identifier == "com.cnerd.agentcenter.qa",
        qa,
        "Native QA requires its separate identifier; production cannot use the QA identifier"
    );
    tauri_build::build()
}
