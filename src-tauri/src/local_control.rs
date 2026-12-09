use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::application_contract::{
    LOCAL_PROTOCOL_VERSION, LocalCommandId, LocalRequest, LocalResponse, MAX_LOCAL_REQUEST_BYTES,
    MAX_LOCAL_RESPONSE_BYTES,
};

#[cfg(not(feature = "native-qa"))]
const KEYCHAIN_SERVICE: &str = "com.cnerd.agentcenter.local-control";
#[cfg(not(feature = "native-qa"))]
const KEYCHAIN_ACCOUNT: &str = "installation-token-v5";
const SOCKET_NAME: &str = "local-control-v1.sock";
const DESCRIPTOR_NAME: &str = "local-control-v1.json";
const MAX_CONCURRENT_CONNECTIONS: usize = 32;
const LOCAL_REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

pub(crate) fn run_wait_duration(payload: &Value) -> std::time::Duration {
    std::time::Duration::from_secs(
        payload
            .get("timeoutSeconds")
            .and_then(Value::as_u64)
            .unwrap_or(60)
            .clamp(1, 60),
    )
}

fn request_deadline(request: &LocalRequest) -> std::time::Duration {
    if request.command == LocalCommandId::RunWait {
        run_wait_duration(&request.payload) + std::time::Duration::from_secs(3)
    } else {
        LOCAL_REQUEST_TIMEOUT
    }
}

/// Every platform bounds request handling the same way, so a stuck command cannot
/// hold a connection slot and worker thread indefinitely.
async fn within_request_deadline(
    request_id: &str,
    deadline: std::time::Duration,
    dispatch: impl std::future::Future<Output = LocalResponse>,
) -> LocalResponse {
    tokio::time::timeout(deadline, dispatch)
        .await
        .unwrap_or_else(|_| {
            LocalResponse::failure(
                request_id,
                "request_timeout",
                "The request timed out. Inspect current state before retrying.",
                false,
            )
        })
}
#[cfg(windows)]
#[cfg(not(feature = "native-qa"))]
const PIPE_NAME: &str = "cnerd-agent-center-local-control-v1";
#[cfg(all(windows, feature = "native-qa"))]
const PIPE_NAME: &str = "cnerd-agent-center-qa-local-control-v1";

// macOS Unix socket paths have a 104-byte limit including the terminator.
// Keep the legacy Normal endpoint; use a short name when nested profile data would overflow.
#[cfg(unix)]
fn unix_socket_path(root: &Path) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    let legacy = root.join(SOCKET_NAME);
    if legacy.as_os_str().as_bytes().len() < 104 {
        legacy
    } else {
        root.join("lc.sock")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RuntimeDescriptor {
    protocol_version: u16,
    app_version: String,
    pid: u32,
    socket_path: String,
    started_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthenticatedRequest {
    token: String,
    request: LocalRequest,
}

struct ConnectionSlot(Arc<AtomicUsize>);

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn try_connection_slot(counter: &Arc<AtomicUsize>) -> Option<ConnectionSlot> {
    counter
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |current| {
            (current < MAX_CONCURRENT_CONNECTIONS).then_some(current + 1)
        })
        .ok()
        .map(|_| ConnectionSlot(counter.clone()))
}

fn ensure_token() -> Result<String, String> {
    #[cfg(feature = "native-qa")]
    {
        crate::native_qa::token(true)
    }
    #[cfg(not(feature = "native-qa"))]
    {
        let entry =
            keyring::v1::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).map_err(|error| {
                format!("The operating-system credential store is unavailable: {error}")
            })?;
        match entry.get_password() {
            Ok(existing) => return validate_token(existing),
            Err(error) if credential_was_missing(&error) => {}
            Err(error) => {
                #[cfg(target_os = "macos")]
                {
                    macos_keychain::refresh_access_for_cnerd_app_and_cli().map_err(|repair_error| {
                    format!(
                        "The existing CNERD local-control token could not be accessed after an application update ({error}). {repair_error}"
                    )
                })?;
                    let existing = entry.get_password().map_err(|retry_error| {
                    format!(
                        "The CNERD Keychain access list was refreshed, but the local-control token still could not be read: {retry_error}"
                    )
                })?;
                    return validate_token(existing);
                }
                #[cfg(not(target_os = "macos"))]
                {
                    return Err(format!(
                        "The local-control token could not be read securely: {error}"
                    ));
                }
            }
        }
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        store_token(&entry, &token)?;
        Ok(token)
    }
}

fn credential_was_missing(error: &keyring::Error) -> bool {
    matches!(error, keyring::Error::NoEntry)
}

fn validate_token(token: String) -> Result<String, String> {
    if token.len() == 64 && token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(token)
    } else {
        Err("The local-control token in the credential store is invalid.".to_string())
    }
}

#[cfg(not(target_os = "macos"))]
#[cfg(not(feature = "native-qa"))]
fn store_token(entry: &keyring::v1::Entry, token: &str) -> Result<(), String> {
    entry
        .set_password(token)
        .map_err(|error| format!("The local-control token could not be stored securely: {error}"))
}

#[cfg(target_os = "macos")]
#[cfg(not(feature = "native-qa"))]
fn store_token(_entry: &keyring::v1::Entry, token: &str) -> Result<(), String> {
    macos_keychain::store_for_cnerd_app_and_cli(token)
}

#[cfg(target_os = "macos")]
#[cfg(not(feature = "native-qa"))]
mod macos_keychain {
    use std::{
        ffi::{CString, c_void},
        os::unix::ffi::OsStrExt,
        path::{Path, PathBuf},
        ptr,
    };

    use core_foundation::{
        array::CFArray,
        base::{CFTypeID, TCFType},
        declare_TCFType, impl_TCFType,
        string::CFString,
    };
    use security_framework::os::macos::access::SecAccess;
    use security_framework::os::macos::keychain_item::SecKeychainItem;
    use security_framework_sys::base::{
        SecAccessRef, SecKeychainAttribute, SecKeychainAttributeList, SecKeychainItemRef,
    };
    use security_framework_sys::keychain::SecKeychainFindGenericPassword;

    use super::{KEYCHAIN_ACCOUNT, KEYCHAIN_SERVICE};

    pub enum OpaqueSecTrustedApplication {}
    pub type SecTrustedApplicationRef = *mut OpaqueSecTrustedApplication;

    declare_TCFType! {
        SecTrustedApplication, SecTrustedApplicationRef
    }
    impl_TCFType!(
        SecTrustedApplication,
        SecTrustedApplicationRef,
        SecTrustedApplicationGetTypeID
    );

    const GENERIC_PASSWORD_ITEM_CLASS: u32 = u32::from_be_bytes(*b"genp");
    const SERVICE_ATTRIBUTE: u32 = u32::from_be_bytes(*b"svce");
    const ACCOUNT_ATTRIBUTE: u32 = u32::from_be_bytes(*b"acct");

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecTrustedApplicationGetTypeID() -> CFTypeID;
        fn SecTrustedApplicationCreateFromPath(
            path: *const std::ffi::c_char,
            application: *mut SecTrustedApplicationRef,
        ) -> i32;
        fn SecAccessCreate(
            descriptor: core_foundation::string::CFStringRef,
            trusted_list: core_foundation::array::CFArrayRef,
            access: *mut SecAccessRef,
        ) -> i32;
        fn SecKeychainItemCreateFromContent(
            item_class: u32,
            attributes: *mut SecKeychainAttributeList,
            length: u32,
            data: *const c_void,
            keychain: *mut c_void,
            initial_access: SecAccessRef,
            item: *mut SecKeychainItemRef,
        ) -> i32;
        fn SecKeychainItemSetAccess(item: SecKeychainItemRef, access: SecAccessRef) -> i32;
    }

    pub(super) fn store_for_cnerd_app_and_cli(token: &str) -> Result<(), String> {
        let access = access_for_cnerd_app_and_cli()?;
        let mut attributes = [
            keychain_attribute(SERVICE_ATTRIBUTE, KEYCHAIN_SERVICE),
            keychain_attribute(ACCOUNT_ATTRIBUTE, KEYCHAIN_ACCOUNT),
        ];
        let mut attribute_list = SecKeychainAttributeList {
            count: attributes.len() as u32,
            attr: attributes.as_mut_ptr(),
        };
        check_status(
            unsafe {
                SecKeychainItemCreateFromContent(
                    GENERIC_PASSWORD_ITEM_CLASS,
                    &mut attribute_list,
                    token.len() as u32,
                    token.as_ptr().cast(),
                    ptr::null_mut(),
                    access.as_concrete_TypeRef(),
                    ptr::null_mut(),
                )
            },
            "store the CNERD local-control token",
        )
    }

    pub(super) fn refresh_access_for_cnerd_app_and_cli() -> Result<(), String> {
        let access = access_for_cnerd_app_and_cli()?;
        let mut item_ref = ptr::null_mut();
        check_status(
            unsafe {
                SecKeychainFindGenericPassword(
                    ptr::null(),
                    KEYCHAIN_SERVICE.len() as u32,
                    KEYCHAIN_SERVICE.as_ptr().cast(),
                    KEYCHAIN_ACCOUNT.len() as u32,
                    KEYCHAIN_ACCOUNT.as_ptr().cast(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                    &mut item_ref,
                )
            },
            "find the existing CNERD local-control token",
        )?;
        let item = unsafe { SecKeychainItem::wrap_under_create_rule(item_ref) };
        check_status(
            unsafe {
                SecKeychainItemSetAccess(item.as_concrete_TypeRef(), access.as_concrete_TypeRef())
            },
            "refresh the CNERD Keychain access list",
        )
    }

    fn access_for_cnerd_app_and_cli() -> Result<SecAccess, String> {
        let trusted_paths = trusted_application_paths()?;
        let trusted_applications = trusted_paths
            .iter()
            .map(|path| trusted_application(path))
            .collect::<Result<Vec<_>, _>>()?;
        let trusted_array = CFArray::from_CFTypes(&trusted_applications);
        let descriptor = CFString::new("CNERD local application control");
        let mut access_ref = ptr::null_mut();
        check_status(
            unsafe {
                SecAccessCreate(
                    descriptor.as_concrete_TypeRef(),
                    trusted_array.as_concrete_TypeRef(),
                    &mut access_ref,
                )
            },
            "create the CNERD Keychain access list",
        )?;
        Ok(unsafe { SecAccess::wrap_under_create_rule(access_ref) })
    }

    fn trusted_application_paths() -> Result<Vec<PathBuf>, String> {
        let executable = std::env::current_exe()
            .map_err(|error| format!("The CNERD executable path is unavailable: {error}"))?;
        let executable_directory = executable
            .parent()
            .ok_or_else(|| "The CNERD executable has no parent directory.".to_string())?
            .to_path_buf();
        let mut paths = vec![executable];
        let cli = executable_directory.join("cnerd");
        if cli.is_file() {
            paths.push(cli);
        }
        Ok(paths)
    }

    fn trusted_application(path: &Path) -> Result<SecTrustedApplication, String> {
        let encoded = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| "The CNERD executable path contains an embedded null byte.".to_string())?;
        let mut application_ref = ptr::null_mut();
        check_status(
            unsafe { SecTrustedApplicationCreateFromPath(encoded.as_ptr(), &mut application_ref) },
            "register a trusted CNERD executable",
        )?;
        Ok(unsafe { SecTrustedApplication::wrap_under_create_rule(application_ref) })
    }

    fn keychain_attribute(tag: u32, value: &'static str) -> SecKeychainAttribute {
        SecKeychainAttribute {
            tag,
            length: value.len() as u32,
            data: value.as_ptr().cast_mut().cast(),
        }
    }

    fn check_status(status: i32, action: &str) -> Result<(), String> {
        if status == 0 {
            Ok(())
        } else {
            Err(format!(
                "Could not {action}: {}",
                security_framework::base::Error::from_code(status)
            ))
        }
    }

    #[test]
    fn trusted_application_paths_include_the_current_executable() {
        let current = std::env::current_exe().expect("test executable path");
        let paths = trusted_application_paths().expect("trusted paths");
        assert_eq!(paths.first(), Some(&current));
    }
}

#[cfg(test)]
mod token_tests {
    use super::{credential_was_missing, validate_token};

    #[test]
    fn only_a_no_entry_error_means_the_token_is_missing() {
        assert!(credential_was_missing(&keyring::Error::NoEntry));
        assert!(!credential_was_missing(&keyring::Error::BadEncoding(
            Vec::new()
        )));
    }

    #[test]
    fn local_control_tokens_require_exactly_64_hex_characters() {
        assert!(validate_token("a".repeat(64)).is_ok());
        assert!(validate_token("a".repeat(63)).is_err());
        assert!(validate_token(format!("{}z", "a".repeat(63))).is_err());
    }
}

fn load_token() -> Result<String, String> {
    #[cfg(feature = "native-qa")]
    {
        crate::native_qa::token(false)
    }
    #[cfg(not(feature = "native-qa"))]
    {
        let entry =
            keyring::v1::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).map_err(|error| {
                format!("The operating-system credential store is unavailable: {error}")
            })?;
        let token = entry
            .get_password()
            .map_err(|_| "Open CNerd Forge once before using its command line.".to_string())?;
        if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("The local-control token in the credential store is invalid.".to_string());
        }
        Ok(token)
    }
}

pub fn start_in_background(app: tauri::AppHandle, app_data_root: PathBuf) -> Result<(), String> {
    std::thread::Builder::new()
        .name("cnerd-local-control-startup".to_string())
        .spawn(move || {
            let handle = app.clone();
            let result = start(app, &app_data_root);
            let error = result
                .as_ref()
                .err()
                .map(|error| crate::provider_lifecycle::diagnostic(error));
            crate::provider_lifecycle::service_result("local-control", result);
            let _ = tauri::Emitter::emit(
                &handle,
                crate::scheduler::EVENT_NAME,
                serde_json::json!({"error":error}),
            );
        })
        .map(|_| ())
        .map_err(|error| format!("The local-control startup worker could not start: {error}"))
}

#[cfg(unix)]
pub fn start(app: tauri::AppHandle, app_data_root: &Path) -> Result<(), String> {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        os::unix::{
            fs::OpenOptionsExt,
            net::{UnixListener, UnixStream},
        },
        time::Duration,
    };

    let token = ensure_token()?;
    let socket_path = unix_socket_path(app_data_root);
    let descriptor_path = app_data_root.join(DESCRIPTOR_NAME);
    if descriptor_path.exists() {
        if let Ok(bytes) = fs::read(&descriptor_path)
            && let Ok(descriptor) = serde_json::from_slice::<RuntimeDescriptor>(&bytes)
            && process_is_live(descriptor.pid)
            && Path::new(&descriptor.socket_path) == socket_path
            && validate_unix_socket(&socket_path).is_ok()
            && UnixStream::connect(&socket_path).is_ok()
        {
            return Err("Another live CNERD instance already owns local control.".to_string());
        }
        fs::remove_file(&descriptor_path).map_err(|error| {
            format!("A stale local-control descriptor could not be removed: {error}")
        })?;
    }
    if socket_path.exists() {
        use std::os::unix::fs::{FileTypeExt, MetadataExt};
        let metadata = fs::symlink_metadata(&socket_path).map_err(|error| {
            format!("The stale local-control socket could not be inspected: {error}")
        })?;
        if !metadata.file_type().is_socket() || metadata.uid() != unsafe { libc::geteuid() } {
            return Err(
                "The local-control socket path is not a current-user socket; nothing was removed."
                    .to_string(),
            );
        }
        fs::remove_file(&socket_path).map_err(|error| {
            format!("A stale local-control socket could not be removed: {error}")
        })?;
    }
    let listener = UnixListener::bind(&socket_path)
        .map_err(|error| format!("The local-control socket could not be opened: {error}"))?;
    fs::set_permissions(
        &socket_path,
        std::os::unix::fs::PermissionsExt::from_mode(0o600),
    )
    .map_err(|error| format!("The local-control socket could not be protected: {error}"))?;
    let descriptor = RuntimeDescriptor {
        protocol_version: LOCAL_PROTOCOL_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        pid: std::process::id(),
        socket_path: socket_path.to_string_lossy().to_string(),
        started_at: chrono::Utc::now().to_rfc3339(),
    };
    let descriptor_json = serde_json::to_vec_pretty(&descriptor)
        .map_err(|error| format!("The local-control descriptor could not be encoded: {error}"))?;
    let mut descriptor_file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(&descriptor_path)
        .map_err(|error| format!("The local-control descriptor could not be created: {error}"))?;
    fs::set_permissions(
        &descriptor_path,
        std::os::unix::fs::PermissionsExt::from_mode(0o600),
    )
    .map_err(|error| format!("The local-control descriptor could not be protected: {error}"))?;
    descriptor_file
        .write_all(&descriptor_json)
        .map_err(|error| format!("The local-control descriptor could not be saved: {error}"))?;

    let connections = Arc::new(AtomicUsize::new(0));
    std::thread::Builder::new()
        .name("cnerd-local-control".to_string())
        .spawn(move || {
            for incoming in listener.incoming() {
                let Ok(mut stream) = incoming else { continue };
                let Some(slot) = try_connection_slot(&connections) else {
                    let _ = write_response(
                        &mut stream,
                        &LocalResponse::failure(
                            "unknown",
                            "server_busy",
                            "CNERD is already handling the maximum number of local requests.",
                            true,
                        ),
                    );
                    continue;
                };
                let app = app.clone();
                let token = token.clone();
                let _ = std::thread::Builder::new()
                    .name("cnerd-local-request".to_string())
                    .spawn(move || {
                        let _slot = slot;
                        if !peer_is_current_user(&stream) {
                            return;
                        }
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
                        let reader_stream = match stream.try_clone() {
                            Ok(stream) => stream,
                            Err(_) => return,
                        };
                        let mut bytes = Vec::new();
                        let read = BufReader::new(reader_stream)
                            .take((MAX_LOCAL_REQUEST_BYTES + 1) as u64)
                            .read_until(b'\n', &mut bytes);
                        if read.is_err() || bytes.len() > MAX_LOCAL_REQUEST_BYTES {
                            let response = LocalResponse::failure(
                                "unknown",
                                "request_too_large",
                                "The local-control request exceeded its size limit.",
                                false,
                            );
                            let _ = write_response(&mut stream, &response);
                            return;
                        }
                        let response = match authenticate_request(&token, &bytes) {
                            Ok(request) => {
                                let request_id = request.request_id.clone();
                                tauri::async_runtime::block_on(within_request_deadline(
                                    &request_id,
                                    request_deadline(&request),
                                    crate::dispatch_local_request(app, request),
                                ))
                            }
                            Err(response) => response,
                        };
                        let _ = write_response(&mut stream, &response);
                    });
            }
        })
        .map_err(|error| format!("The local-control worker could not start: {error}"))?;
    Ok(())
}

#[cfg(unix)]
fn write_response(
    stream: &mut std::os::unix::net::UnixStream,
    response: &LocalResponse,
) -> Result<(), String> {
    use std::io::Write;

    let mut encoded = serde_json::to_vec(response)
        .map_err(|error| format!("The local response could not be encoded: {error}"))?;
    if encoded.len() > MAX_LOCAL_RESPONSE_BYTES {
        encoded = serde_json::to_vec(&LocalResponse::failure(
            response.request_id.clone(),
            "response_too_large",
            "The local response exceeded its size limit.",
            false,
        ))
        .map_err(|error| format!("The local response could not be encoded: {error}"))?;
    }
    encoded.push(b'\n');
    stream
        .write_all(&encoded)
        .map_err(|error| format!("The local response could not be written: {error}"))
}

#[cfg(target_os = "macos")]
fn peer_is_current_user(stream: &std::os::unix::net::UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let mut uid: libc::uid_t = 0;
    let mut gid: libc::gid_t = 0;
    // SAFETY: getpeereid only writes the two provided scalar output values for a valid socket fd.
    let result = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
    result == 0 && uid == unsafe { libc::geteuid() }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn peer_is_current_user(stream: &std::os::unix::net::UnixStream) -> bool {
    use std::{mem::size_of, os::fd::AsRawFd};
    let mut credentials = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut length = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: SO_PEERCRED writes a libc::ucred into the correctly sized output buffer.
    let result = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut credentials as *mut libc::ucred).cast(),
            &mut length,
        )
    };
    result == 0 && credentials.uid == unsafe { libc::geteuid() }
}

#[cfg(unix)]
fn process_is_live(pid: u32) -> bool {
    if pid == 0 || pid > i32::MAX as u32 {
        return false;
    }
    // SAFETY: signal 0 performs existence/permission checking and does not signal the process.
    let result = unsafe { libc::kill(pid as i32, 0) };
    result == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(windows)]
pub fn start(app: tauri::AppHandle, app_data_root: &Path) -> Result<(), String> {
    use interprocess::{
        local_socket::{GenericNamespaced, ListenerOptions, tokio::prelude::*},
        os::windows::{local_socket::ListenerOptionsExt, security_descriptor::SecurityDescriptor},
    };
    use tokio::io::AsyncWriteExt;
    use widestring::U16CString;
    let token = ensure_token()?;
    let name = PIPE_NAME
        .to_ns_name::<GenericNamespaced>()
        .map_err(|e| format!("Invalid local pipe name: {e}"))?;
    let sddl = U16CString::from_str("D:P(A;;GA;;;OW)(A;;GA;;;SY)")
        .map_err(|_| "Invalid local pipe permissions")?;
    let security = SecurityDescriptor::deserialize(&sddl)
        .map_err(|e| format!("Could not create local pipe permissions: {e}"))?;
    let listener = tauri::async_runtime::block_on(async {
        ListenerOptions::new()
            .name(name)
            .security_descriptor(security)
            .create_tokio()
    })
    .map_err(|e| format!("Could not open local-control pipe: {e}"))?;
    write_descriptor(app_data_root, PIPE_NAME)?;
    let connections = Arc::new(AtomicUsize::new(0));
    tauri::async_runtime::spawn(async move {
        loop {
            let stream = match listener.accept().await {
                Ok(stream) => stream,
                Err(error) => {
                    crate::provider_lifecycle::service_result(
                        "local-control",
                        Err(format!("Pipe accept failed: {error}")),
                    );
                    break;
                }
            };
            let Some(slot) = try_connection_slot(&connections) else {
                let mut sender = &stream;
                if let Ok(encoded) = encode_response(&LocalResponse::failure(
                    "unknown",
                    "server_busy",
                    "The local request capacity is full.",
                    true,
                )) {
                    let _ = tokio::time::timeout(
                        std::time::Duration::from_secs(1),
                        sender.write_all(&encoded),
                    )
                    .await;
                }
                continue;
            };
            let app = app.clone();
            let token = token.clone();
            tauri::async_runtime::spawn(async move {
                let _slot = slot;
                let mut reader = &stream;
                let bytes = match read_async_frame(
                    &mut reader,
                    MAX_LOCAL_REQUEST_BYTES,
                    std::time::Duration::from_secs(10),
                )
                .await
                {
                    Ok(bytes) => bytes,
                    Err(_) => return,
                };
                let response = match authenticate_request(&token, &bytes) {
                    Ok(request) => {
                        let request_id = request.request_id.clone();
                        within_request_deadline(
                            &request_id,
                            request_deadline(&request),
                            crate::dispatch_local_request(app, request),
                        )
                        .await
                    }
                    Err(response) => response,
                };
                if let Ok(encoded) = encode_response(&response) {
                    let mut sender = &stream;
                    let _ = tokio::time::timeout(
                        std::time::Duration::from_secs(30),
                        sender.write_all(&encoded),
                    )
                    .await;
                }
            });
        }
    });
    Ok(())
}

#[cfg(any(windows, test))]
async fn read_async_frame(
    reader: &mut (impl tokio::io::AsyncRead + Unpin),
    limit: usize,
    deadline: std::time::Duration,
) -> Result<Vec<u8>, String> {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
    tokio::time::timeout(deadline, async {
        let mut bounded = BufReader::new(reader.take((limit + 1) as u64));
        let mut bytes = Vec::new();
        bounded
            .read_until(b'\n', &mut bytes)
            .await
            .map_err(|e| format!("Local transport read failed: {e}"))?;
        if bytes.len() > limit {
            return Err("Local transport frame exceeded its limit".into());
        }
        if bytes.last() != Some(&b'\n') {
            return Err("Local transport disconnected before a complete frame".into());
        }
        Ok(bytes)
    })
    .await
    .map_err(|_| "Local transport deadline exceeded".to_string())?
}

#[cfg(windows)]
fn write_descriptor(app_data_root: &Path, endpoint: &str) -> Result<(), String> {
    let descriptor = RuntimeDescriptor {
        protocol_version: LOCAL_PROTOCOL_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        pid: std::process::id(),
        socket_path: endpoint.to_string(),
        started_at: chrono::Utc::now().to_rfc3339(),
    };
    let descriptor_json = serde_json::to_vec_pretty(&descriptor)
        .map_err(|error| format!("The local-control descriptor could not be encoded: {error}"))?;
    fs::write(app_data_root.join(DESCRIPTOR_NAME), descriptor_json)
        .map_err(|error| format!("The local-control descriptor could not be saved: {error}"))
}

fn authenticate_request(token: &str, bytes: &[u8]) -> Result<LocalRequest, LocalResponse> {
    match serde_json::from_slice::<AuthenticatedRequest>(bytes) {
        Ok(authenticated) if constant_time_equal(&authenticated.token, token) => {
            if authenticated.request.protocol_version != LOCAL_PROTOCOL_VERSION {
                Err(LocalResponse::failure(
                    authenticated.request.request_id,
                    "protocol_mismatch",
                    "The CLI and desktop app use different local-contract versions.",
                    false,
                ))
            } else {
                Ok(authenticated.request)
            }
        }
        Ok(authenticated) => Err(LocalResponse::failure(
            authenticated.request.request_id,
            "authentication_failed",
            "The CLI could not authenticate this local request.",
            false,
        )),
        Err(_) => Err(LocalResponse::failure(
            "unknown",
            "invalid_request",
            "The local-control request was not valid JSON.",
            false,
        )),
    }
}

#[cfg(windows)]
fn encode_response(response: &LocalResponse) -> Result<Vec<u8>, String> {
    let mut encoded = serde_json::to_vec(response)
        .map_err(|error| format!("The local response could not be encoded: {error}"))?;
    if encoded.len() > MAX_LOCAL_RESPONSE_BYTES {
        encoded = serde_json::to_vec(&LocalResponse::failure(
            response.request_id.clone(),
            "response_too_large",
            "The local response exceeded its size limit.",
            false,
        ))
        .map_err(|error| format!("The local response could not be encoded: {error}"))?;
    }
    encoded.push(b'\n');
    Ok(encoded)
}

#[cfg(windows)]
fn read_descriptor() -> Result<RuntimeDescriptor, String> {
    let data_root = client_app_data_dir()?;
    let descriptor_bytes = fs::read(data_root.join(DESCRIPTOR_NAME))
        .map_err(|_| "CNerd Forge is not running. Use `cnerd app open` first.".to_string())?;
    let descriptor: RuntimeDescriptor = serde_json::from_slice(&descriptor_bytes)
        .map_err(|_| "The CNERD local-control descriptor is invalid.".to_string())?;
    if descriptor.socket_path != PIPE_NAME {
        return Err(
            "The CNERD local-control descriptor contains an unexpected endpoint.".to_string(),
        );
    }
    Ok(descriptor)
}

#[cfg(not(any(unix, windows)))]
pub fn start(_app: tauri::AppHandle, _app_data_root: &Path) -> Result<(), String> {
    Err("The CNERD local transport is not available on this platform.".to_string())
}

pub fn stop(app_data_root: &Path) {
    let descriptor_path = app_data_root.join(DESCRIPTOR_NAME);
    let descriptor = fs::read(&descriptor_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<RuntimeDescriptor>(&bytes).ok());
    let Some(descriptor) = descriptor.filter(|value| value.pid == std::process::id()) else {
        return;
    };
    let _ = fs::remove_file(&descriptor_path);
    #[cfg(unix)]
    {
        let socket_path = unix_socket_path(app_data_root);
        if Path::new(&descriptor.socket_path) == socket_path
            && validate_unix_socket(&socket_path).is_ok()
        {
            let _ = fs::remove_file(socket_path);
        }
    }
}

#[cfg(unix)]
pub fn send(command: LocalCommandId, payload: Value) -> Result<LocalResponse, String> {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        os::unix::net::UnixStream,
        time::Duration,
    };

    let data_root = client_app_data_dir()?;
    let descriptor = read_unix_descriptor(&data_root)?;
    if descriptor.protocol_version != LOCAL_PROTOCOL_VERSION {
        return Err(
            "The installed CLI and desktop app use different contract versions.".to_string(),
        );
    }
    if !process_is_live(descriptor.pid) {
        return Err(
            "The CNERD local-control descriptor is stale; reopen the application.".to_string(),
        );
    }
    let expected_socket = unix_socket_path(&data_root);
    if Path::new(&descriptor.socket_path) != expected_socket {
        return Err(
            "The CNERD local-control descriptor contains an unexpected endpoint.".to_string(),
        );
    }
    validate_unix_socket(&expected_socket)?;
    let token = load_token()?;
    let request_id = uuid::Uuid::new_v4().to_string();
    let authenticated = AuthenticatedRequest {
        token,
        request: LocalRequest {
            protocol_version: LOCAL_PROTOCOL_VERSION,
            request_id: request_id.clone(),
            command,
            payload,
        },
    };
    let mut encoded = serde_json::to_vec(&authenticated)
        .map_err(|error| format!("The CLI request could not be encoded: {error}"))?;
    if encoded.len() > MAX_LOCAL_REQUEST_BYTES {
        return Err("The CLI request is too large.".to_string());
    }
    encoded.push(b'\n');
    let mut stream = UnixStream::connect(&descriptor.socket_path)
        .map_err(|_| "CNerd Forge is not accepting local commands.".to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(65)))
        .map_err(|error| format!("The CLI timeout could not be configured: {error}"))?;
    stream
        .write_all(&encoded)
        .map_err(|error| format!("The CLI request could not be sent: {error}"))?;
    let mut response = Vec::new();
    BufReader::new(stream)
        .take((MAX_LOCAL_RESPONSE_BYTES + 1) as u64)
        .read_until(b'\n', &mut response)
        .map_err(|error| format!("The CLI response could not be read: {error}"))?;
    if response.len() > MAX_LOCAL_RESPONSE_BYTES {
        return Err("The CLI response exceeded its size limit.".to_string());
    }
    let response: LocalResponse = serde_json::from_slice(&response)
        .map_err(|_| "The CNERD local response was invalid.".to_string())?;
    if response.request_id != request_id {
        return Err("The CNERD local response did not match this request.".to_string());
    }
    Ok(response)
}

#[cfg(unix)]
fn read_unix_descriptor(data_root: &Path) -> Result<RuntimeDescriptor, String> {
    use std::os::unix::fs::MetadataExt;

    let descriptor_path = data_root.join(DESCRIPTOR_NAME);
    let metadata = fs::symlink_metadata(&descriptor_path)
        .map_err(|_| "CNerd Forge is not running. Use `cnerd app open` first.".to_string())?;
    if !metadata.file_type().is_file()
        || metadata.file_type().is_symlink()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
    {
        return Err(
            "The CNERD local-control descriptor is not a protected current-user file.".to_string(),
        );
    }
    let descriptor_bytes = fs::read(&descriptor_path)
        .map_err(|_| "The CNERD local-control descriptor could not be read.".to_string())?;
    serde_json::from_slice(&descriptor_bytes)
        .map_err(|_| "The CNERD local-control descriptor is invalid.".to_string())
}

#[cfg(unix)]
fn validate_unix_socket(socket_path: &Path) -> Result<(), String> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};

    let metadata = fs::symlink_metadata(socket_path)
        .map_err(|_| "CNerd Forge is not accepting local commands.".to_string())?;
    if !metadata.file_type().is_socket()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
    {
        return Err(
            "The CNERD local-control socket is not protected for the current user.".to_string(),
        );
    }
    Ok(())
}

#[cfg(not(unix))]
#[cfg(windows)]
pub fn send(command: LocalCommandId, payload: Value) -> Result<LocalResponse, String> {
    use interprocess::local_socket::{
        GenericNamespaced,
        tokio::{Stream, prelude::*},
    };
    use tokio::io::AsyncWriteExt;

    let descriptor = read_descriptor()?;
    if descriptor.protocol_version != LOCAL_PROTOCOL_VERSION {
        return Err(
            "The installed CLI and desktop app use different contract versions.".to_string(),
        );
    }
    let name = descriptor
        .socket_path
        .to_ns_name::<GenericNamespaced>()
        .map_err(|error| format!("The local-control pipe name is invalid: {error}"))?;
    let token = load_token()?;
    let request_id = uuid::Uuid::new_v4().to_string();
    let authenticated = AuthenticatedRequest {
        token,
        request: LocalRequest {
            protocol_version: LOCAL_PROTOCOL_VERSION,
            request_id: request_id.clone(),
            command,
            payload,
        },
    };
    let mut encoded = serde_json::to_vec(&authenticated)
        .map_err(|error| format!("The CLI request could not be encoded: {error}"))?;
    if encoded.len() > MAX_LOCAL_REQUEST_BYTES {
        return Err("The CLI request is too large.".to_string());
    }
    encoded.push(b'\n');
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Could not start CLI transport runtime: {e}"))?;
    let response = runtime.block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(65), async {
            let stream = Stream::connect(name)
                .await
                .map_err(|_| "CNerd Forge is not accepting local commands.".to_string())?;
            let mut sender = &stream;
            sender
                .write_all(&encoded)
                .await
                .map_err(|e| format!("Could not send CLI request: {e}"))?;
            let mut receiver = &stream;
            read_async_frame(
                &mut receiver,
                MAX_LOCAL_RESPONSE_BYTES,
                std::time::Duration::from_secs(65),
            )
            .await
        })
        .await
        .map_err(|_| {
            "The CLI request timed out; inspect current state before retrying.".to_string()
        })?
    })?;
    let response: LocalResponse = serde_json::from_slice(&response)
        .map_err(|_| "The CNERD local response was invalid.".to_string())?;
    if response.request_id != request_id {
        return Err("The CNERD local response did not match this request.".to_string());
    }
    Ok(response)
}

#[cfg(not(any(unix, windows)))]
pub fn send(_command: LocalCommandId, _payload: Value) -> Result<LocalResponse, String> {
    Err("The CNERD CLI local transport is not available on this platform.".to_string())
}

pub fn client_app_data_dir() -> Result<PathBuf, String> {
    crate::native_paths::client_app_data_dir()
}

fn constant_time_equal(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.as_bytes()
        .iter()
        .zip(right.as_bytes())
        .fold(0_u8, |difference, (left, right)| {
            difference | (left ^ right)
        })
        == 0
}

#[cfg(test)]
mod tests {
    #[test]
    fn run_wait_deadline_leaves_time_to_return_history() {
        let mut request = LocalRequest {
            request_id: "wait".into(),
            protocol_version: LOCAL_PROTOCOL_VERSION,
            command: LocalCommandId::RunWait,
            payload: serde_json::json!({}),
        };
        assert_eq!(request_deadline(&request).as_secs(), 63);
        request.payload = serde_json::json!({"timeoutSeconds": 10});
        assert_eq!(request_deadline(&request).as_secs(), 13);
        request.payload = serde_json::json!({"timeoutSeconds": 100});
        assert_eq!(request_deadline(&request).as_secs(), 63);
        request.command = LocalCommandId::RunCancel;
        assert_eq!(request_deadline(&request).as_secs(), 60);
    }

    #[tokio::test]
    async fn request_dispatch_is_bounded_by_the_shared_deadline() {
        let response = within_request_deadline(
            "request-1",
            std::time::Duration::from_millis(20),
            std::future::pending::<LocalResponse>(),
        )
        .await;
        assert_eq!(response.request_id, "request-1");
        assert!(!response.ok);
        assert_eq!(response.error.unwrap().code, "request_timeout");
    }

    use super::*;
    #[cfg(unix)]
    #[test]
    fn nested_test_profile_socket_fits_macos_and_binds() {
        use std::os::unix::{ffi::OsStrExt, net::UnixListener};
        let normal = Path::new("/Users/example/Library/Application Support/com.cnerd.agentcenter");
        assert_eq!(unix_socket_path(normal), normal.join(SOCKET_NAME));
        let test = normal.join("profiles/test");
        assert!(unix_socket_path(&test).as_os_str().as_bytes().len() < 104);
        let temp = std::env::temp_dir().canonicalize().unwrap();
        let base = temp.join(format!(
            "cs-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..6]
        ));
        let padding = 82usize.saturating_sub(base.as_os_str().as_bytes().len());
        let root = base.join("x".repeat(padding.max(1)));
        fs::create_dir_all(&root).unwrap();
        let path = unix_socket_path(&root);
        assert!(path.as_os_str().as_bytes().len() < 104);
        let listener = UnixListener::bind(&path).unwrap();
        drop(listener);
        fs::remove_dir_all(base).unwrap();
    }

    #[tokio::test]
    async fn async_transport_limits_deadlines_disconnects_and_releases_capacity() {
        use tokio::io::AsyncWriteExt;
        let counter = Arc::new(AtomicUsize::new(0));
        {
            let _slot = try_connection_slot(&counter).unwrap();
            let (_idle, mut reader) = tokio::io::duplex(32);
            assert!(
                read_async_frame(&mut reader, 16, std::time::Duration::from_millis(20))
                    .await
                    .unwrap_err()
                    .contains("deadline")
            );
        }
        assert_eq!(counter.load(Ordering::Acquire), 0);
        let (mut writer, mut reader) = tokio::io::duplex(64);
        writer.write_all(b"123456789\n").await.unwrap();
        assert!(
            read_async_frame(&mut reader, 9, std::time::Duration::from_secs(1))
                .await
                .unwrap_err()
                .contains("limit")
        );
        let (mut writer, mut reader) = tokio::io::duplex(64);
        writer.write_all(b"partial").await.unwrap();
        drop(writer);
        assert!(
            read_async_frame(&mut reader, 64, std::time::Duration::from_secs(1))
                .await
                .unwrap_err()
                .contains("disconnected")
        );
        let (mut writer, mut reader) = tokio::io::duplex(64);
        writer.write_all(b"valid\n").await.unwrap();
        assert_eq!(
            read_async_frame(&mut reader, 6, std::time::Duration::from_secs(1))
                .await
                .unwrap(),
            b"valid\n"
        );
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn windows_named_pipe_deadline_and_successful_frame() {
        use interprocess::local_socket::{
            GenericNamespaced, ListenerOptions,
            tokio::{Stream, prelude::*},
        };
        use tokio::io::AsyncWriteExt;
        let endpoint = format!("cnerd-m7-fixture-{}", uuid::Uuid::new_v4());
        let listener = ListenerOptions::new()
            .name(endpoint.as_str().to_ns_name::<GenericNamespaced>().unwrap())
            .create_tokio()
            .unwrap();
        let client = Stream::connect(endpoint.as_str().to_ns_name::<GenericNamespaced>().unwrap())
            .await
            .unwrap();
        let server = listener.accept().await.unwrap();
        let mut receiver = &server;
        assert!(
            read_async_frame(&mut receiver, 64, std::time::Duration::from_millis(30))
                .await
                .is_err()
        );
        drop(server);
        drop(client);
        let client = Stream::connect(endpoint.as_str().to_ns_name::<GenericNamespaced>().unwrap())
            .await
            .unwrap();
        let server = listener.accept().await.unwrap();
        let mut sender = &client;
        sender.write_all(b"request\n").await.unwrap();
        let mut receiver = &server;
        assert_eq!(
            read_async_frame(&mut receiver, 64, std::time::Duration::from_secs(1))
                .await
                .unwrap(),
            b"request\n"
        );
    }

    #[test]
    fn token_comparison_checks_every_byte() {
        assert!(constant_time_equal("same", "same"));
        assert!(!constant_time_equal("same", "sand"));
        assert!(!constant_time_equal("short", "longer"));
    }

    #[test]
    fn authentication_rejects_wrong_tokens_and_protocol_versions() {
        let encode = |token: &str, version: u16| {
            serde_json::to_vec(&AuthenticatedRequest {
                token: token.to_string(),
                request: LocalRequest {
                    protocol_version: version,
                    request_id: "request-1".to_string(),
                    command: LocalCommandId::Status,
                    payload: serde_json::json!({}),
                },
            })
            .expect("encode authenticated request")
        };
        let request = authenticate_request("expected", &encode("expected", LOCAL_PROTOCOL_VERSION))
            .expect("accept current contract");
        assert_eq!(request.request_id, "request-1");

        let wrong_token =
            authenticate_request("expected", &encode("unexpected", LOCAL_PROTOCOL_VERSION))
                .expect_err("reject wrong token");
        assert_eq!(
            wrong_token.error.expect("authentication error").code,
            "authentication_failed"
        );

        let wrong_protocol =
            authenticate_request("expected", &encode("expected", LOCAL_PROTOCOL_VERSION + 1))
                .expect_err("reject protocol mismatch");
        assert_eq!(
            wrong_protocol.error.expect("protocol error").code,
            "protocol_mismatch"
        );
    }

    #[test]
    fn local_connection_count_is_bounded() {
        let counter = Arc::new(AtomicUsize::new(0));
        let slots = (0..MAX_CONCURRENT_CONNECTIONS)
            .map(|_| try_connection_slot(&counter).expect("available slot"))
            .collect::<Vec<_>>();
        assert!(try_connection_slot(&counter).is_none());
        drop(slots);
        assert!(try_connection_slot(&counter).is_some());
    }

    #[cfg(unix)]
    #[test]
    fn descriptor_reader_rejects_group_or_world_access() {
        use std::os::unix::fs::PermissionsExt;

        let root = std::env::temp_dir().join(format!("cnerd-ipc-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create IPC fixture");
        let descriptor = RuntimeDescriptor {
            protocol_version: LOCAL_PROTOCOL_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            pid: std::process::id(),
            socket_path: root.join(SOCKET_NAME).to_string_lossy().to_string(),
            started_at: "2026-09-02T00:00:00Z".to_string(),
        };
        let path = root.join(DESCRIPTOR_NAME);
        fs::write(
            &path,
            serde_json::to_vec(&descriptor).expect("encode descriptor"),
        )
        .expect("write descriptor");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644))
            .expect("make descriptor unsafe");
        assert!(read_unix_descriptor(&root).is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("protect descriptor");
        assert_eq!(
            read_unix_descriptor(&root)
                .expect("read protected descriptor")
                .pid,
            std::process::id()
        );
        fs::remove_dir_all(root).expect("remove IPC fixture");
    }
}
