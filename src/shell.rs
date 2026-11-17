use clap::{Args, Subcommand};
use std::process::Command;

#[derive(Args, Debug, Clone)]
pub struct ShellArgs {
    #[arg(short, long, help = "Start twili-shell.service (or quickshell)")]
    pub start: bool,
    #[arg(short, long, help = "Stop twili-shell.service / quickshell")]
    pub kill: bool,
    #[arg(short, long, help = "Restart twili-shell.service")]
    pub restart: bool,
    #[arg(long, help = "Show twili-shell.service status")]
    pub status: bool,
    #[arg(short, long, help = "Print shell logs")]
    pub log: bool,
    #[arg(long, value_name = "RULES", help = "Filter logs with qs log -r <RULES>")]
    pub log_rules: Option<String>,
    #[command(subcommand)]
    pub command: Option<ShellSubcommand>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ShellSubcommand {
    /// Inspect or call Quickshell IPC handlers
    Ipc {
        #[command(subcommand)]
        action: IpcAction,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum IpcAction {
    /// List available Quickshell IPC targets (qs ipc show)
    List,
    /// Call a Quickshell IPC target (qs ipc call <target> <args...>)
    Call {
        target: String,
        #[arg(trailing_var_arg = true)]
        args: Vec<String>,
    },
}

pub fn build_ipc_args(action: &IpcAction) -> Vec<String> {
    match action {
        IpcAction::List => vec!["ipc".into(), "show".into()],
        IpcAction::Call { target, args } => {
            let mut out = vec!["ipc".into(), "call".into(), target.clone()];
            out.extend(args.iter().cloned());
            out
        }
    }
}

pub fn build_log_command(log_rules: Option<&str>) -> (&'static str, Vec<String>) {
    if let Some(rules) = log_rules {
        ("qs", vec!["log".into(), "-r".into(), rules.into()])
    } else {
        (
            "journalctl",
            vec![
                "--user".into(),
                "-u".into(),
                "twili-shell.service".into(),
                "-n".into(),
                "100".into(),
                "--no-pager".into(),
            ],
        )
    }
}

pub fn systemctl_action_for(args: &ShellArgs) -> Option<&'static str> {
    if args.kill {
        Some("stop")
    } else if args.restart {
        Some("restart")
    } else if args.status {
        Some("status")
    } else if args.start {
        Some("start")
    } else {
        None
    }
}

pub fn run_shell(args: ShellArgs) -> Result<(), String> {
    if let Some(ShellSubcommand::Ipc { action }) = &args.command {
        let qs_args = build_ipc_args(action);
        let status = Command::new("qs")
            .args(&qs_args)
            .status()
            .map_err(|e| format!("qs {}: {e}", qs_args.join(" ")))?;
        if !status.success() {
            return Err(format!("qs salió con código {}", status.code().unwrap_or(1)));
        }
        return Ok(());
    }

    if args.log || args.log_rules.is_some() {
        let (bin, cmd_args) = build_log_command(args.log_rules.as_deref());
        let status = Command::new(bin)
            .args(&cmd_args)
            .status()
            .map_err(|e| format!("{bin}: {e}"))?;
        if !status.success() {
            return Err(format!("{bin} salió con código {}", status.code().unwrap_or(1)));
        }
        return Ok(());
    }

    let action = systemctl_action_for(&args).unwrap_or("status");
    let status = Command::new("systemctl")
        .args(["--user", action, "twili-shell.service"])
        .status()
        .map_err(|e| format!("systemctl: {e}"))?;

    if !status.success() && matches!(action, "start" | "restart") {
        // Fallback directo a quickshell si el servicio systemd no está disponible
        if action == "restart" {
            let _ = Command::new("pkill").args(["-x", "quickshell"]).status();
        }
        Command::new("quickshell")
            .spawn()
            .map_err(|e| format!("quickshell fallback: {e}"))?;
        return Ok(());
    }

    if !status.success() && action == "stop" {
        let _ = Command::new("pkill").args(["-x", "quickshell"]).status();
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_ipc_args_list_and_call() {
        assert_eq!(build_ipc_args(&IpcAction::List), vec!["ipc", "show"]);
        let call = IpcAction::Call {
            target: "audio".into(),
            args: vec!["mute".into(), "toggle".into()],
        };
        assert_eq!(build_ipc_args(&call), vec!["ipc", "call", "audio", "mute", "toggle"]);
    }

    #[test]
    fn test_build_log_cmd_with_rules() {
        let (bin1, args1) = build_log_command(None);
        assert_eq!(bin1, "journalctl");
        assert!(args1.contains(&"twili-shell.service".to_string()));

        let (bin2, args2) = build_log_command(Some("quickshell.dbus=false"));
        assert_eq!(bin2, "qs");
        assert_eq!(args2, vec!["log", "-r", "quickshell.dbus=false"]);
    }

    #[test]
    fn test_systemctl_action_mapping() {
        let base = ShellArgs {
            start: false,
            kill: false,
            restart: false,
            status: false,
            log: false,
            log_rules: None,
            command: None,
        };
        assert_eq!(systemctl_action_for(&base), None);
        assert_eq!(systemctl_action_for(&ShellArgs { start: true, ..base.clone() }), Some("start"));
        assert_eq!(systemctl_action_for(&ShellArgs { kill: true, ..base.clone() }), Some("stop"));
        assert_eq!(systemctl_action_for(&ShellArgs { restart: true, ..base.clone() }), Some("restart"));
        assert_eq!(systemctl_action_for(&ShellArgs { status: true, ..base }), Some("status"));
    }
}
