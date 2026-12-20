//! Local Steam client bridge.
//!
//! The app deliberately has no Steam session of its own: it talks to the official client
//! that is already running on this machine. Steam exposes the same URL commands its own
//! Friends menu uses, so a status change looks exactly like the user picking it manually.
//!
//! - Process detection uses the Toolhelp snapshot (no `tasklist` child process).
//! - URL dispatch uses `ShellExecuteW` (no `cmd /c start` console flash).

use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Presence the app can ask the local client for. Never Offline: the app leaves the
/// client alone when it is closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Persona {
    Online,
    Invisible,
}

impl Persona {
    pub fn label(self) -> &'static str {
        match self {
            Persona::Online => "Online",
            Persona::Invisible => "Invisible",
        }
    }

    fn url(self) -> &'static str {
        match self {
            Persona::Online => "steam://friends/status/online",
            Persona::Invisible => "steam://friends/status/invisible",
        }
    }
}

/// The Steam client's executable name, as it appears in the process list.
const STEAM_EXE: &str = "steam.exe";

/// Is the official Steam client (steam.exe) running?
pub fn is_running() -> bool {
    has_process(None)
}

#[cfg(windows)]
pub(crate) fn has_process(expected_pid: Option<u32>) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return false;
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        let mut found = false;
        let mut has_entry = Process32FirstW(snapshot, &mut entry) != 0;
        while has_entry {
            let name_len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..name_len]);
            if expected_pid.is_none_or(|pid| pid == entry.th32ProcessID)
                && name.eq_ignore_ascii_case(STEAM_EXE)
            {
                found = true;
                break;
            }
            has_entry = Process32NextW(snapshot, &mut entry) != 0;
        }

        CloseHandle(snapshot);
        found
    }
}

#[cfg(not(windows))]
fn has_process(_: Option<u32>) -> bool {
    false
}

/// Keeps presence commands ordered even if the Windows shell takes longer than our timeout.
#[derive(Default)]
pub struct PresenceDispatch {
    pending: Option<mpsc::Receiver<Result<(), String>>>,
    timed_out_at: Option<Instant>,
}

impl PresenceDispatch {
    pub fn is_stalled(&self) -> bool {
        self.timed_out_at
            .is_some_and(|at| at.elapsed() >= Duration::from_secs(15))
    }

    pub fn send(&mut self, persona: Persona) -> Result<(), String> {
        self.dispatch(Duration::from_secs(2), move || {
            send_url_blocking(persona.url())
        })
    }

    fn dispatch(
        &mut self,
        timeout: Duration,
        send: impl FnOnce() -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        if let Some(previous) = &self.pending {
            if previous.try_recv() == Err(mpsc::TryRecvError::Empty) {
                return Err("A previous Steam presence command is still pending".into());
            }
            self.pending = None;
            self.timed_out_at = None;
        }

        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(send());
        });
        match receiver.recv_timeout(timeout) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Keep the receiver so a subsequent request cannot overtake this one.
                // The core retries its latest target instead of queuing stale commands.
                self.pending = Some(receiver);
                self.timed_out_at = Some(Instant::now());
                Err("Timed out waiting for the Steam presence command".into())
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                Err("ShellExecuteW worker stopped unexpectedly".into())
            }
        }
    }
}

/// Opens the Steam client, or focuses it when it is already running.
pub fn open_main() -> Result<(), String> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(send_url_blocking("steam://open/main"));
    });

    match receiver.recv_timeout(Duration::from_secs(2)) {
        Ok(result) => result,
        Err(mpsc::RecvTimeoutError::Timeout) => Ok(()),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            Err("ShellExecuteW worker stopped unexpectedly".into())
        }
    }
}

#[cfg(windows)]
fn send_url_blocking(url: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let operation = to_wide("open");
    let file = to_wide(url);

    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL as i32,
        )
    };

    // ShellExecuteW returns a value <= 32 when it fails; anything above is success.
    if result as isize <= 32 {
        Err(format!(
            "ShellExecuteW failed with code {}",
            result as isize
        ))
    } else {
        Ok(())
    }
}

#[cfg(windows)]
fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(not(windows))]
fn send_url_blocking(_url: &str) -> Result<(), String> {
    Err("Steam control is only supported on Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_presence_can_send_only_after_a_timed_out_send_finishes() {
        let mut dispatch = PresenceDispatch::default();
        let (release, blocked) = mpsc::channel();
        let (sent, received) = mpsc::channel();
        let first = sent.clone();
        let timeout = Duration::from_secs(2);
        let result = dispatch.dispatch(Duration::ZERO, move || {
            blocked.recv().unwrap();
            first.send(Persona::Online).unwrap();
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(
            dispatch.dispatch(Duration::ZERO, || panic!("overlapping send")),
            Err("A previous Steam presence command is still pending".into())
        );

        release.send(()).unwrap();
        let previous = dispatch.pending.take().unwrap();
        assert_eq!(previous.recv_timeout(timeout), Ok(Ok(())));
        assert_eq!(
            previous.recv_timeout(timeout),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        // A completed worker with no result left is treated as finished on the next send.
        dispatch.pending = Some(previous);
        dispatch
            .dispatch(timeout, move || {
                sent.send(Persona::Invisible).unwrap();
                Ok(())
            })
            .unwrap();
        assert_eq!(
            received.try_iter().collect::<Vec<_>>(),
            [Persona::Online, Persona::Invisible]
        );
    }
}
