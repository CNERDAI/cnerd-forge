//! App and CLI share the existing platform data location; QA is disposable.
use std::path::PathBuf;
use tauri::{Manager, Runtime};

pub fn validate_activation() -> Result<(), String> {
    #[cfg(feature = "native-qa")]
    {
        crate::native_qa::profile().map(|_| ())
    }
    #[cfg(not(feature = "native-qa"))]
    {
        if has_qa_activation(
            std::env::vars_os().map(|(key, _)| key.to_string_lossy().into_owned()),
            std::env::args(),
        ) {
            Err("QA overrides are forbidden in a production build.".into())
        } else {
            Ok(())
        }
    }
}

pub(crate) fn app_data_dir<R: Runtime>(_app: &impl Manager<R>) -> Result<PathBuf, String> {
    client_app_data_dir()
}

pub(crate) fn client_app_data_dir() -> Result<PathBuf, String> {
    validate_activation()?;
    Ok(crate::app_profiles::current()?.data_dir.clone())
}

pub(crate) fn home_dir<R: Runtime>(app: &impl Manager<R>) -> Result<PathBuf, String> {
    #[cfg(feature = "native-qa")]
    {
        let _ = app;
        Ok(crate::native_qa::profile()?.join("home"))
    }
    #[cfg(not(feature = "native-qa"))]
    {
        app.path().home_dir().map_err(|error| error.to_string())
    }
}

#[cfg(any(test, not(feature = "native-qa")))]
fn has_qa_activation(
    keys: impl IntoIterator<Item = String>,
    args: impl IntoIterator<Item = String>,
) -> bool {
    keys.into_iter().any(|key| key.starts_with("CNERD_QA_"))
        || args.into_iter().any(|arg| arg.starts_with("--qa-"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn production_rejects_qa_flags_and_environment_without_touching_paths() {
        assert!(has_qa_activation(["CNERD_QA_ROOT".into()], []));
        assert!(has_qa_activation([], ["--qa-smoke".into()]));
        assert!(!has_qa_activation(
            ["CNERD_CODEX_BIN".into()],
            ["--version".into()]
        ));
    }
}
