use std::{
    env,
    io::{Read, Write},
    path::Path,
    sync::Mutex,
    thread,
};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

const TERMINAL_OUTPUT_EVENT: &str = "terminal://output";
const TERMINAL_EXIT_EVENT: &str = "terminal://exit";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSessionInfo {
    pub id: String,
    pub project_id: String,
    pub working_directory: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TerminalOutput {
    session_id: String,
    data: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TerminalExit {
    session_id: String,
}

pub struct TerminalManager {
    active: Mutex<Option<TerminalProcess>>,
}

struct TerminalProcess {
    info: TerminalSessionInfo,
    child: Box<dyn Child + Send + Sync>,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
}

impl Default for TerminalManager {
    fn default() -> Self {
        Self {
            active: Mutex::new(None),
        }
    }
}

impl TerminalManager {
    pub fn start(
        &self,
        app: AppHandle,
        project_id: &str,
        working_directory: &str,
    ) -> Result<TerminalSessionInfo, String> {
        let workspace = Path::new(working_directory);
        if !workspace.is_absolute() || !workspace.is_dir() {
            return Err("The selected project directory is no longer available.".to_string());
        }

        let mut active = self.lock()?;
        stop_process(active.take());

        let pair = native_pty_system()
            .openpty(PtySize {
                rows: 24,
                cols: 100,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(terminal_error)?;
        let mut command = CommandBuilder::new(default_shell());
        command.cwd(workspace);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        #[cfg(unix)]
        command.arg("-l");

        let child = pair.slave.spawn_command(command).map_err(terminal_error)?;
        drop(pair.slave);
        let reader = pair.master.try_clone_reader().map_err(terminal_error)?;
        let writer = pair.master.take_writer().map_err(terminal_error)?;
        let info = TerminalSessionInfo {
            id: Uuid::new_v4().to_string(),
            project_id: project_id.to_string(),
            working_directory: working_directory.to_string(),
        };
        forward_output(app, info.id.clone(), reader);
        *active = Some(TerminalProcess {
            info: info.clone(),
            child,
            master: pair.master,
            writer,
        });
        Ok(info)
    }

    pub fn write(&self, session_id: &str, data: &str) -> Result<(), String> {
        if data.is_empty() {
            return Ok(());
        }
        let mut active = self.lock()?;
        let process = active
            .as_mut()
            .filter(|process| process.info.id == session_id)
            .ok_or_else(|| "The terminal session is no longer active.".to_string())?;
        process
            .writer
            .write_all(data.as_bytes())
            .and_then(|_| process.writer.flush())
            .map_err(terminal_error)
    }

    pub fn resize(&self, session_id: &str, rows: u16, cols: u16) -> Result<(), String> {
        if !(2..=200).contains(&rows) || !(2..=400).contains(&cols) {
            return Err("The terminal size is outside the supported range.".to_string());
        }
        let active = self.lock()?;
        let process = active
            .as_ref()
            .filter(|process| process.info.id == session_id)
            .ok_or_else(|| "The terminal session is no longer active.".to_string())?;
        process
            .master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(terminal_error)
    }

    pub fn stop(&self, session_id: &str) -> Result<(), String> {
        let mut active = self.lock()?;
        let matches = active
            .as_ref()
            .is_some_and(|process| process.info.id == session_id);
        if matches {
            stop_process(active.take());
        }
        Ok(())
    }

    pub fn has_open_terminal(&self) -> Result<bool, String> {
        let mut active = self.lock()?;
        if let Some(process) = active.as_mut() {
            if process.child.try_wait().map_err(terminal_error)?.is_some() {
                *active = None;
            }
        }
        Ok(active.is_some())
    }

    pub fn shutdown(&self) {
        if let Ok(mut active) = self.active.lock() {
            stop_process(active.take());
        }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Option<TerminalProcess>>, String> {
        self.active
            .lock()
            .map_err(|_| "The terminal manager lock was poisoned.".to_string())
    }
}

fn forward_output(app: AppHandle, session_id: String, mut reader: Box<dyn Read + Send>) {
    thread::spawn(move || {
        let mut buffer = [0_u8; 8192];
        let mut decoder = Utf8Decoder::default();
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => {
                    let data = decoder.push(&buffer[..read]);
                    if data.is_empty() {
                        continue;
                    }
                    let _ = app.emit(
                        TERMINAL_OUTPUT_EVENT,
                        TerminalOutput {
                            session_id: session_id.clone(),
                            data,
                        },
                    );
                }
                Err(_) => break,
            }
        }
        let tail = decoder.finish();
        if !tail.is_empty() {
            let _ = app.emit(
                TERMINAL_OUTPUT_EVENT,
                TerminalOutput {
                    session_id: session_id.clone(),
                    data: tail,
                },
            );
        }
        let _ = app.emit(TERMINAL_EXIT_EVENT, TerminalExit { session_id });
    });
}

#[derive(Default)]
struct Utf8Decoder {
    pending: Vec<u8>,
}
impl Utf8Decoder {
    fn push(&mut self, bytes: &[u8]) -> String {
        self.pending.extend_from_slice(bytes);
        let mut output = String::new();
        loop {
            match std::str::from_utf8(&self.pending) {
                Ok(text) => {
                    output.push_str(text);
                    self.pending.clear();
                    break;
                }
                Err(error) => {
                    let valid = error.valid_up_to();
                    output.push_str(
                        std::str::from_utf8(&self.pending[..valid])
                            .expect("validated UTF-8 prefix"),
                    );
                    match error.error_len() {
                        Some(length) => {
                            output.push('\u{fffd}');
                            self.pending.drain(..valid + length);
                        }
                        None => {
                            self.pending.drain(..valid);
                            break;
                        }
                    }
                }
            }
        }
        output
    }
    fn finish(&mut self) -> String {
        let result = String::from_utf8_lossy(&self.pending).into_owned();
        self.pending.clear();
        result
    }
}

#[cfg(test)]
mod decoding_tests {
    use super::*;
    #[test]
    fn every_utf8_byte_boundary_preserves_terminal_output() {
        let text = "Hello 🦀 日本語 café\r\n";
        for split in 0..=text.len() {
            let mut decoder = Utf8Decoder::default();
            let mut actual = decoder.push(&text.as_bytes()[..split]);
            actual += &decoder.push(&text.as_bytes()[split..]);
            actual += &decoder.finish();
            assert_eq!(actual, text);
        }
        let mut decoder = Utf8Decoder::default();
        let mut actual = String::new();
        for byte in text.as_bytes() {
            actual += &decoder.push(&[*byte]);
            assert!(decoder.pending.len() <= 3);
        }
        actual += &decoder.finish();
        assert_eq!(actual, text);
    }
    #[test]
    fn invalid_and_truncated_utf8_matches_whole_stream_lossy_decoding() {
        let bytes = b"valid\xff\xe2\x82\xac\xf0\x9f";
        let mut decoder = Utf8Decoder::default();
        let mut actual = String::new();
        for byte in bytes {
            actual += &decoder.push(&[*byte]);
        }
        actual += &decoder.finish();
        assert_eq!(actual, String::from_utf8_lossy(bytes));
    }

    #[cfg(unix)]
    #[test]
    fn immediately_exiting_real_pty_preserves_multibyte_output() {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        let mut command = CommandBuilder::new("/bin/sh");
        command.args(["-c", "printf 'café 雪 🛠'"]);
        let mut child = pair.slave.spawn_command(command).unwrap();
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let mut decoder = Utf8Decoder::default();
            let mut result = String::new();
            let mut byte = [0];
            while let Ok(n) = reader.read(&mut byte) {
                if n == 0 {
                    break;
                }
                result += &decoder.push(&byte[..n]);
            }
            result += &decoder.finish();
            let _ = send.send(result);
        });
        let output = receive.recv_timeout(std::time::Duration::from_secs(5));
        if output.is_err() {
            let _ = child.kill();
        }
        assert!(child.wait().unwrap().success());
        assert_eq!(output.unwrap(), "café 雪 🛠");
    }
}

fn stop_process(process: Option<TerminalProcess>) {
    if let Some(mut process) = process {
        let _ = process.child.kill();
        let _ = process.child.wait();
    }
}

#[cfg(unix)]
fn default_shell() -> String {
    env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string())
}

#[cfg(windows)]
fn default_shell() -> String {
    env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string())
}

fn terminal_error(error: impl std::fmt::Display) -> String {
    format!("The project terminal could not continue: {error}")
}
