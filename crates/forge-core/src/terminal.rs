use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalOutputEvent {
    pub session_id: String,
    pub stream: String, // "stdout" | "stderr" | "system"
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalExitEvent {
    pub session_id: String,
    pub exit_code: i32,
    pub cwd: String,
}

#[derive(Debug, Clone)]
pub enum TerminalEvent {
    Output(TerminalOutputEvent),
    Exit(TerminalExitEvent),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalExecResult {
    pub session_id: String,
    pub exit_code: i32,
    pub cwd: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AvailableShell {
    pub id: String,
    pub label: String,
    pub path: String,
    pub is_installed: bool,
    pub is_default: bool,
}

pub struct TerminalManager {
    cwds: Mutex<HashMap<String, PathBuf>>,
    active_children: Mutex<HashMap<String, Arc<Mutex<Option<Child>>>>>,
}

impl Default for TerminalManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalManager {
    pub fn new() -> Self {
        Self {
            cwds: Mutex::new(HashMap::new()),
            active_children: Mutex::new(HashMap::new()),
        }
    }

    pub fn resolve_cwd(&self, session_id: &str, repo_fallback: &str) -> PathBuf {
        if let Ok(map) = self.cwds.lock() {
            if let Some(p) = map.get(session_id) {
                if p.exists() {
                    return p.clone();
                }
            }
        }
        let p = PathBuf::from(repo_fallback);
        if p.exists() {
            p
        } else {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        }
    }

    pub fn set_cwd(&self, session_id: &str, cwd: PathBuf) {
        if let Ok(mut map) = self.cwds.lock() {
            map.insert(session_id.to_string(), cwd);
        }
    }

    pub fn kill_session(&self, session_id: &str) -> Result<(), String> {
        if let Ok(mut map) = self.active_children.lock() {
            if let Some(child_arc) = map.remove(session_id) {
                if let Ok(mut guard) = child_arc.lock() {
                    if let Some(mut child) = guard.take() {
                        let _ = child.kill();
                    }
                }
            }
        }
        Ok(())
    }

    pub fn list_available_shells() -> Vec<AvailableShell> {
        let mut shells = Vec::new();
        #[cfg(target_os = "windows")]
        {
            shells.push(AvailableShell {
                id: "powershell".into(),
                label: "Windows PowerShell".into(),
                path: "powershell.exe".into(),
                is_installed: true,
                is_default: true,
            });
            shells.push(AvailableShell {
                id: "cmd".into(),
                label: "Command Prompt".into(),
                path: "cmd.exe".into(),
                is_installed: true,
                is_default: false,
            });
        }
        #[cfg(not(target_os = "windows"))]
        {
            let default_shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
            for (id, label, path) in [
                ("zsh", "Zsh", "/bin/zsh"),
                ("bash", "Bash", "/bin/bash"),
                ("fish", "Fish", "/usr/bin/fish"),
                ("sh", "POSIX sh", "/bin/sh"),
            ] {
                let exists = Path::new(path).exists();
                shells.push(AvailableShell {
                    id: id.into(),
                    label: label.into(),
                    path: path.into(),
                    is_installed: exists,
                    is_default: default_shell == path,
                });
            }
        }
        shells
    }

    pub fn exec_command(
        &self,
        session_id: &str,
        command: &str,
        repo_fallback: &str,
        tx: Option<Sender<TerminalEvent>>,
    ) -> Result<TerminalExecResult, String> {
        self.exec_command_with_shell(session_id, command, repo_fallback, None, tx)
    }

    pub fn exec_command_with_shell(
        &self,
        session_id: &str,
        command: &str,
        repo_fallback: &str,
        shell_kind: Option<&str>,
        tx: Option<Sender<TerminalEvent>>,
    ) -> Result<TerminalExecResult, String> {
        let cwd = self.resolve_cwd(session_id, repo_fallback);
        let trimmed = command.trim();
        if let Some(rest) = trimmed.strip_prefix("cd ") {
            let target = rest.trim().trim_matches('"').trim_matches('\'');
            let next = if Path::new(target).is_absolute() {
                PathBuf::from(target)
            } else {
                cwd.join(target)
            };
            if next.exists() && next.is_dir() {
                let canonical = next.canonicalize().unwrap_or(next);
                self.set_cwd(session_id, canonical.clone());
                let cwd_str = canonical.to_string_lossy().to_string();
                if let Some(ref sender) = tx {
                    let _ = sender.send(TerminalEvent::Exit(TerminalExitEvent {
                        session_id: session_id.to_string(),
                        exit_code: 0,
                        cwd: cwd_str.clone(),
                    }));
                }
                return Ok(TerminalExecResult {
                    session_id: session_id.to_string(),
                    exit_code: 0,
                    cwd: cwd_str,
                });
            } else {
                return Err(format!("Directory not found: {}", next.display()));
            }
        }

        #[cfg(target_os = "windows")]
        let mut cmd = match shell_kind
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("cmd") => {
                let mut c = crate::system::command_no_window("cmd.exe");
                c.args(["/D", "/S", "/C", command]);
                c
            }
            Some("bash") => {
                let mut c = crate::system::command_no_window("bash");
                c.args(["-lc", command]);
                c
            }
            _ => {
                let mut c = crate::system::command_no_window("powershell.exe");
                c.args(["-NoLogo", "-NoProfile", "-Command", command]);
                c
            }
        };
        #[cfg(not(target_os = "windows"))]
        let mut cmd = {
            let shell = match shell_kind
                .map(str::trim)
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("zsh") if Path::new("/bin/zsh").exists() => "/bin/zsh".to_string(),
                Some("bash") if Path::new("/bin/bash").exists() => "/bin/bash".to_string(),
                Some("fish") if Path::new("/usr/bin/fish").exists() => "/usr/bin/fish".to_string(),
                Some("sh") if Path::new("/bin/sh").exists() => "/bin/sh".to_string(),
                _ => std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into()),
            };
            let mut c = crate::system::command_no_window(shell);
            c.args(["-c", command]);
            c
        };

        cmd.current_dir(&cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|e| format!("Failed to spawn: {e}"))?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let child_arc = Arc::new(Mutex::new(Some(child)));
        if let Ok(mut map) = self.active_children.lock() {
            map.insert(session_id.to_string(), child_arc.clone());
        }

        let sid_out = session_id.to_string();
        let tx_out = tx.clone();
        let out_handle = std::thread::spawn(move || {
            if let Some(out) = stdout {
                let reader = BufReader::new(out);
                for line in reader.lines().map_while(Result::ok) {
                    if let Some(ref sender) = tx_out {
                        let _ = sender.send(TerminalEvent::Output(TerminalOutputEvent {
                            session_id: sid_out.clone(),
                            stream: "stdout".to_string(),
                            text: line,
                        }));
                    }
                }
            }
        });

        let sid_err = session_id.to_string();
        let tx_err = tx.clone();
        let err_handle = std::thread::spawn(move || {
            if let Some(err) = stderr {
                let reader = BufReader::new(err);
                for line in reader.lines().map_while(Result::ok) {
                    if let Some(ref sender) = tx_err {
                        let _ = sender.send(TerminalEvent::Output(TerminalOutputEvent {
                            session_id: sid_err.clone(),
                            stream: "stderr".to_string(),
                            text: line,
                        }));
                    }
                }
            }
        });

        let exit_code = loop {
            let status_opt = {
                let mut guard = child_arc.lock().map_err(|_| "Lock poisoned".to_string())?;
                match guard.as_mut() {
                    Some(c) => c.try_wait().map_err(|e| e.to_string())?,
                    None => break -1,
                }
            };
            if let Some(status) = status_opt {
                break status.code().unwrap_or(-1);
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        };

        let _ = out_handle.join();
        let _ = err_handle.join();
        if let Ok(mut map) = self.active_children.lock() {
            map.remove(session_id);
        }

        let cwd_str = cwd.to_string_lossy().to_string();
        if let Some(ref sender) = tx {
            let _ = sender.send(TerminalEvent::Exit(TerminalExitEvent {
                session_id: session_id.to_string(),
                exit_code,
                cwd: cwd_str.clone(),
            }));
        }

        Ok(TerminalExecResult {
            session_id: session_id.to_string(),
            exit_code,
            cwd: cwd_str,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_manager_lists_shells_and_execs_echo() {
        let shells = TerminalManager::list_available_shells();
        assert!(!shells.is_empty());

        let tm = TerminalManager::new();
        let (tx, rx) = std::sync::mpsc::channel();
        let res = tm
            .exec_command("test-1", "echo hello_forge_terminal", ".", Some(tx))
            .expect("exec_command should succeed");
        assert_eq!(res.exit_code, 0);

        let events: Vec<_> = rx.try_iter().collect();
        assert!(events.iter().any(|e| matches!(
            e,
            TerminalEvent::Output(o) if o.text.contains("hello_forge_terminal")
        )));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn terminal_manager_execs_cmd_shell_directly() {
        let tm = TerminalManager::new();
        let (tx, rx) = std::sync::mpsc::channel();
        let res = tm
            .exec_command_with_shell("test-cmd", "echo %OS%", ".", Some("cmd"), Some(tx))
            .expect("cmd exec should succeed");
        assert_eq!(res.exit_code, 0);

        let events: Vec<_> = rx.try_iter().collect();
        assert!(events.iter().any(|e| matches!(
            e,
            TerminalEvent::Output(o) if o.text.contains("Windows_NT")
        )));
    }
}
