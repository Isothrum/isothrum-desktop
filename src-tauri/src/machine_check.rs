//! The machine check the app shows when it first opens (and again from Help › Machine check): what
//! this computer has of what the labs need, through isothrum-machine's check
//! ([`isothrum_machine::check::check`]): Docker and its daemon, Docker Compose, Vagrant and a
//! hypervisor; and Wireshark, found on the PATH. Each missing one says how to get it.

use std::path::Path;

use isothrum_machine::docker::{Engine, NoAnswer};
use isothrum_machine::tools::Tool;
use isothrum_machine::wsl::Marks;
use isothrum_machine::{HostOs, providers::Provider};
use serde::{Deserialize, Serialize};

use crate::runner::RunError;

/// The file in the app's data folder that says the check was shown once.
const SEEN: &str = "machine-check-seen";

/// Whether the check was shown once (it opens by itself until then).
pub fn seen(data: &Path) -> bool {
    data.join(SEEN).is_file()
}

/// Remembers the check was shown.
pub fn mark_seen(data: &Path) -> Result<(), RunError> {
    std::fs::create_dir_all(data)
        .and_then(|()| std::fs::write(data.join(SEEN), env!("CARGO_PKG_VERSION")))
        .map_err(|e| RunError::Io(format!("couldn't write {}: {e}", data.join(SEEN).display())))
}

/// What the labs need, one line of the check each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Need {
    Docker,
    DockerRunning,
    Compose,
    Vagrant,
    Hypervisor,
    Wireshark,
}

/// One line of the check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub need: Need,
    pub name: &'static str,
    /// Every lab needs it (Docker's); else only some do (labs with VMs, live captures).
    pub required: bool,
    pub ok: bool,
    /// What was found: a version, the engine, the hypervisors.
    pub found: Option<String>,
    /// What it is for, or what to do when it's missing.
    pub hint: String,
    /// A command that fixes it, to copy.
    pub command: Option<&'static str>,
    /// Whether it has a download page ([`page`]).
    pub page: bool,
}

/// The check: each line, and whether the required ones are all there.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub os: &'static str,
    /// The check was shown before (it then opens on its summary, not on its tour).
    pub seen: bool,
    pub ready: bool,
    pub items: Vec<Item>,
}

/// What the check found, of what the labs need.
#[derive(Debug, Clone)]
pub struct Found {
    pub docker: Tool,
    pub compose: Tool,
    /// The daemon answered (with the engine behind it, when known), or why not.
    pub daemon: Result<Option<Engine>, NoAnswer>,
    pub vagrant: Tool,
    /// The local hypervisors ready for a lab's VMs.
    pub hypervisors: Vec<Provider>,
    pub wireshark: bool,
}

/// Checks this computer.
pub async fn check() -> Report {
    let cx = crate::terminal::this_machine();
    let c = isothrum_machine::check::check(&cx, Marks::default()).await;
    let daemon = match c.daemon.answer {
        Ok(_) => Ok(c.daemon.engine),
        Err(e) => Err(e),
    };
    let found = Found {
        docker: c.docker,
        compose: c.compose,
        daemon,
        vagrant: c.vagrant,
        hypervisors: c.ready,
        wireshark: crate::tools::has("wireshark"),
    };
    report(&found, cx.host.os)
}

/// The check's lines for what was `found` on `os`.
pub fn report(found: &Found, os: HostOs) -> Report {
    let items = items(found, os);
    Report {
        os: os_id(os),
        seen: false,
        ready: items.iter().all(|i| i.ok || !i.required),
        items,
    }
}

fn items(found: &Found, os: HostOs) -> Vec<Item> {
    let linux = os == HostOs::Linux;
    let item = |need, name, required, ok, found: Option<String>, hint: &str| Item {
        need,
        name,
        required,
        ok,
        found,
        hint: hint.to_string(),
        command: None,
        page: page(need, os).is_some(),
    };

    let docker = item(
        Need::Docker,
        "Docker",
        true,
        found.docker.installed,
        found.docker.version.clone(),
        if linux {
            "Every lab runs on Docker. Install Docker Engine (your distribution's package, or Docker's)."
        } else {
            "Every lab runs on Docker. Install Docker Desktop (or OrbStack, Colima, Rancher Desktop)."
        },
    );

    let running = match &found.daemon {
        Ok(engine) => item(
            Need::DockerRunning,
            "Docker running",
            true,
            true,
            engine.map(|e| engine_name(e).to_string()),
            "Docker answers this account.",
        ),
        Err(why) => {
            let (hint, command) = if !found.docker.installed {
                ("Install Docker first.", None)
            } else if why.denied() && linux {
                (
                    "Docker runs but refuses your account: add it to the docker group, then log out and in again.",
                    Some("sudo usermod -aG docker $USER"),
                )
            } else if why.denied() {
                (
                    "Docker runs but refuses your account: allow it in your Docker engine's settings.",
                    None,
                )
            } else if linux {
                (
                    "Docker isn't running: start its service, then check again.",
                    Some("sudo systemctl start docker"),
                )
            } else {
                (
                    "Docker isn't running: start Docker Desktop (or your Docker engine), wait until it's up, then check again.",
                    None,
                )
            };
            Item {
                command,
                ..item(
                    Need::DockerRunning,
                    "Docker running",
                    true,
                    false,
                    None,
                    hint,
                )
            }
        }
    };

    let compose = item(
        Need::Compose,
        "Docker Compose",
        true,
        found.compose.installed,
        found.compose.version.clone(),
        if linux {
            "Labs start with `docker compose`: install the Compose plugin (`docker-compose-plugin`)."
        } else {
            "Labs start with `docker compose`: Docker Desktop includes it."
        },
    );

    let vagrant = item(
        Need::Vagrant,
        "Vagrant",
        false,
        found.vagrant.installed,
        found.vagrant.version.clone(),
        "For labs with VMs.",
    );

    let hypervisor = item(
        Need::Hypervisor,
        "A hypervisor",
        false,
        !found.hypervisors.is_empty(),
        (!found.hypervisors.is_empty()).then(|| {
            found
                .hypervisors
                .iter()
                .map(|p| provider_name(*p))
                .collect::<Vec<_>>()
                .join(", ")
        }),
        match (found.vagrant.installed, linux) {
            (false, _) => {
                "For labs with VMs: install Vagrant, then VirtualBox (or libvirt on Linux)."
            }
            (true, true) => {
                "For labs with VMs: install VirtualBox, or libvirt with the vagrant-libvirt plugin."
            }
            (true, false) => "For labs with VMs: install VirtualBox.",
        },
    );

    let wireshark = item(
        Need::Wireshark,
        "Wireshark",
        false,
        found.wireshark,
        None,
        "To watch captures live; without it, a capture is saved as a .pcap file.",
    );

    vec![docker, running, compose, vagrant, hypervisor, wireshark]
}

/// Where to download what `need` names on `os`.
pub fn page(need: Need, os: HostOs) -> Option<&'static str> {
    Some(match (need, os) {
        (Need::Docker, HostOs::Linux) => "https://docs.docker.com/engine/install/",
        (Need::Docker, _) => "https://www.docker.com/products/docker-desktop/",
        (Need::DockerRunning, _) => return None,
        (Need::Compose, _) => "https://docs.docker.com/compose/install/",
        (Need::Vagrant, _) => "https://developer.hashicorp.com/vagrant/install",
        (Need::Hypervisor, _) => "https://www.virtualbox.org/wiki/Downloads",
        (Need::Wireshark, _) => "https://www.wireshark.org/download.html",
    })
}

fn os_id(os: HostOs) -> &'static str {
    match os {
        HostOs::Macos => "macos",
        HostOs::Windows => "windows",
        HostOs::Linux => "linux",
    }
}

fn engine_name(e: Engine) -> &'static str {
    match e {
        Engine::DockerDesktop => "Docker Desktop",
        Engine::Orbstack => "OrbStack",
        Engine::Colima => "Colima",
        Engine::RancherDesktop => "Rancher Desktop",
        Engine::Podman => "Podman",
        Engine::Native => "Docker Engine",
    }
}

fn provider_name(p: Provider) -> &'static str {
    match p {
        Provider::Virtualbox => "VirtualBox",
        Provider::VmwareDesktop => "VMware",
        Provider::Hyperv => "Hyper-V",
        Provider::Parallels => "Parallels",
        Provider::Libvirt => "libvirt",
        Provider::Qemu => "QEMU",
        Provider::Utm => "UTM",
        Provider::VmwareEsxi => "VMware ESXi",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn everything() -> Found {
        Found {
            docker: Tool::installed(Some("Docker version 27.3.1".into())),
            compose: Tool::installed(Some("Docker Compose version v2.29.7".into())),
            daemon: Ok(Some(Engine::DockerDesktop)),
            vagrant: Tool::installed(Some("Vagrant 2.4.3".into())),
            hypervisors: vec![Provider::Virtualbox],
            wireshark: true,
        }
    }

    fn missing(r: &Report) -> Vec<Need> {
        r.items.iter().filter(|i| !i.ok).map(|i| i.need).collect()
    }

    #[test]
    fn the_check_is_shown_until_it_was_seen_once() {
        let dir = TempDir::new("machine-check");
        let data = dir.join("data");
        assert!(!seen(&data));
        mark_seen(&data).unwrap();
        assert!(seen(&data));
    }

    /// Docker, its daemon and Compose are needed by every lab; Vagrant, a hypervisor and
    /// Wireshark only by some: missing those still leaves the machine ready.
    #[test]
    fn a_machine_is_ready_when_it_has_what_every_lab_needs() {
        let no_vms = Found {
            vagrant: Tool::MISSING,
            hypervisors: vec![],
            wireshark: false,
            ..everything()
        };
        let stopped = Found {
            daemon: Err(NoAnswer::Down("Cannot connect to the Docker daemon".into())),
            ..everything()
        };
        let no_docker = Found {
            docker: Tool::MISSING,
            compose: Tool::MISSING,
            daemon: Err(NoAnswer::NoCli),
            ..everything()
        };
        let cases = [
            (everything(), true, vec![]),
            (
                no_vms,
                true,
                vec![Need::Vagrant, Need::Hypervisor, Need::Wireshark],
            ),
            (stopped, false, vec![Need::DockerRunning]),
            (
                no_docker,
                false,
                vec![Need::Docker, Need::DockerRunning, Need::Compose],
            ),
        ];
        for (found, ready, lacking) in cases {
            let r = report(&found, HostOs::Macos);
            assert_eq!((r.ready, missing(&r)), (ready, lacking), "{found:?}");
        }
    }

    #[test]
    fn what_was_found_is_shown_by_name() {
        let found = Found {
            hypervisors: vec![Provider::Virtualbox, Provider::Libvirt],
            ..everything()
        };
        let r = report(&found, HostOs::Linux);
        let of = |need| {
            r.items
                .iter()
                .find(|i| i.need == need)
                .unwrap()
                .found
                .clone()
        };
        assert_eq!(of(Need::DockerRunning).as_deref(), Some("Docker Desktop"));
        assert_eq!(of(Need::Hypervisor).as_deref(), Some("VirtualBox, libvirt"));
        assert_eq!(of(Need::Docker).as_deref(), Some("Docker version 27.3.1"));
    }

    /// An account Docker refuses on Linux joins the docker group; a stopped service is started.
    #[test]
    fn docker_not_answering_on_linux_gives_the_command_that_fixes_it() {
        let cases = [
            (
                NoAnswer::Denied("permission denied … docker.sock".into()),
                HostOs::Linux,
                Some("sudo usermod -aG docker $USER"),
            ),
            (
                NoAnswer::Down("Cannot connect".into()),
                HostOs::Linux,
                Some("sudo systemctl start docker"),
            ),
            (NoAnswer::Down("Cannot connect".into()), HostOs::Macos, None),
        ];
        for (why, os, command) in cases {
            let found = Found {
                daemon: Err(why.clone()),
                ..everything()
            };
            let r = report(&found, os);
            let running = r
                .items
                .iter()
                .find(|i| i.need == Need::DockerRunning)
                .unwrap();
            assert_eq!(running.command, command, "{why:?} on {os:?}");
        }
    }

    #[test]
    fn every_tool_but_the_daemon_has_a_download_page() {
        for os in [HostOs::Macos, HostOs::Linux, HostOs::Windows] {
            for item in report(&everything(), os).items {
                assert_eq!(item.page, item.need != Need::DockerRunning, "{item:?}");
            }
        }
        assert_ne!(
            page(Need::Docker, HostOs::Linux),
            page(Need::Docker, HostOs::Macos)
        );
    }

    #[test]
    #[ignore = "needs Docker"]
    fn the_check_finds_docker_here() {
        let r = tauri::async_runtime::block_on(check());
        let ok = |need| r.items.iter().any(|i| i.need == need && i.ok);
        assert!(ok(Need::Docker) && ok(Need::DockerRunning), "{r:?}");
    }
}
