//! Opening the system's terminal on a console, as GNS3's consoles do: isothrum-machine's
//! terminal (`isothrum_machine::terminal::open`), the window titled as the caller says. When no
//! window opens, the error says why it likely didn't (macOS's Automation permission) and gives
//! the console's command, to run by hand.

use std::process::{Command, Stdio};
use std::sync::Arc;

use isothrum_machine::terminal::NotOpened;
use isothrum_machine::{Context, Devices, Host, HostOs};
use isothrum_runner::{ShellCommand, SystemProcesses, this_arch, this_host};

use crate::console::Console;
use crate::runner::RunError;

/// Opens the system's terminal running `console`, titled `title`.
pub async fn open_terminal(title: &str, console: &Console) -> Result<(), RunError> {
    let Some((program, args)) = console.argv.split_first() else {
        return Err(RunError::Io(
            "couldn't open a terminal: nothing to run".into(),
        ));
    };
    // A console with no folder of its own (a container's shell) runs from the temp folder.
    let cwd = console.dir.clone().unwrap_or_else(std::env::temp_dir);
    let command = ShellCommand::new(program, args, cwd);
    let machine = this_machine();
    isothrum_machine::terminal::open(&machine, title, &command, &std::env::temp_dir())
        .await
        .map_err(|e| not_opened(&e, machine.host.os, console))
}

/// The error for a terminal that didn't open. On macOS, `osascript` asks Terminal to open the
/// window: the first time, macOS holds that until the user answers its Automation prompt (or
/// refuses it, `-1743`), so a refusal and a timeout both point there.
fn not_opened(e: &NotOpened, os: HostOs, console: &Console) -> RunError {
    let automation = match e {
        NotOpened::Automation { .. } => true,
        NotOpened::Failed { .. } => os == HostOs::Macos,
        _ => false,
    };
    let said = match e {
        // Its own words end with the command, which the error gives anyway.
        NotOpened::NoTerminal { tried, .. } => format!("none started of {}", tried.join(", ")),
        e => e.to_string(),
    };
    RunError::TerminalNotOpened {
        automation,
        said,
        command: command_line(console, os == HostOs::Windows),
    }
}

/// The console as one line to paste in a terminal (`docker exec -it web sh`), in its folder when
/// it has one: quoted for `cmd` on Windows, for a POSIX shell elsewhere.
fn command_line(console: &Console, windows: bool) -> String {
    let words: Vec<String> = console.argv.iter().map(|w| quoted(w, windows)).collect();
    let line = words.join(" ");
    match &console.dir {
        Some(dir) if windows => format!(
            "cd /d {} && {line}",
            quoted(&dir.display().to_string(), true)
        ),
        Some(dir) => format!("cd {} && {line}", quoted(&dir.display().to_string(), false)),
        None => line,
    }
}

/// `word` as a shell reads it back: as it is when plain, else quoted (single quotes for a POSIX
/// shell, double quotes for `cmd`).
fn quoted(word: &str, windows: bool) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-.,/:@%+=".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        word.to_string()
    } else if windows {
        format!("\"{word}\"")
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// This computer, its tools started as processes of this app's.
pub fn this_machine() -> Context {
    let os = this_host();
    let host = Host {
        os,
        arch: this_arch(),
        packages: None,
        devices: Devices::here(os),
    };
    Context::new(Arc::new(SystemProcesses::default()), host)
}

/// Opens `url` (`vnc://...`, `spice://...`) with the system's handler for it: Screen Sharing for
/// VNC on macOS, the desktop's default viewer elsewhere.
pub fn open_url(url: &str) -> Result<(), RunError> {
    let mut c = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    } else {
        Command::new("xdg-open")
    };
    c.arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| RunError::Io(format!("couldn't open {url}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn a_console_is_given_as_a_line_to_paste() {
        let shell = Console::new(&["docker", "exec", "-it", "lab-web-1", "sh"]);
        let vm = Console::new(&["vagrant", "ssh", "pc"]).in_dir(Path::new("/labs/it's mine"));
        let cases = [
            (&shell, false, "docker exec -it lab-web-1 sh"),
            (&shell, true, "docker exec -it lab-web-1 sh"),
            (&vm, false, r"cd '/labs/it'\''s mine' && vagrant ssh pc"),
            (&vm, true, r#"cd /d "/labs/it's mine" && vagrant ssh pc"#),
        ];
        for (console, windows, line) in cases {
            assert_eq!(command_line(console, windows), line, "windows: {windows}");
        }
    }

    /// macOS holds Terminal's window until its Automation prompt is answered: a refusal, and a
    /// starter that times out or fails there, point to that permission; nowhere else.
    #[test]
    fn a_terminal_that_macos_holds_back_points_to_the_automation_permission() {
        let console = Console::new(&["docker", "exec", "-it", "web", "sh"]);
        let refused = || NotOpened::Automation {
            said: "Not authorized to send Apple events to Terminal. (-1743)".into(),
        };
        let timed_out = || NotOpened::Failed {
            program: "osascript".into(),
            said: "no answer within 30 s".into(),
        };
        let cases = [
            (refused(), HostOs::Macos, true),
            (timed_out(), HostOs::Macos, true),
            (timed_out(), HostOs::Windows, false),
            (
                NotOpened::NoTerminal {
                    tried: vec!["xterm".into()],
                    line: String::new(),
                },
                HostOs::Linux,
                false,
            ),
        ];
        for (e, os, automation) in cases {
            match not_opened(&e, os, &console) {
                RunError::TerminalNotOpened {
                    automation: got,
                    command,
                    ..
                } => {
                    assert_eq!(got, automation, "{e:?} on {os:?}");
                    assert_eq!(command, "docker exec -it web sh");
                }
                other => panic!("{other:?}"),
            }
        }
    }
}
