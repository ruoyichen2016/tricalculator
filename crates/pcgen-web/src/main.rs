//! `pcgen-web` entrypoint: binds a local axum server.

use anyhow::Context;
use axum::Router;
use pcgen_web::{app_with_warmup, WebConfig};
use std::net::SocketAddr;
use std::path::PathBuf;

const USAGE: &str = "\
pcgen-web — local character builder server

Usage: pcgen-web [OPTIONS]

Options:
      --data-root <DIR>         PCGen data root (default: .)
      --cohort-root <DIR>       Cohort definitions root (default: cwd)
      --characters-root <DIR>   Where character saves live (default: characters)
      --allow-host <HOST>       Also accept this host name / IP besides loopback
                                (repeatable; `*` accepts any host). No auth:
                                only use on trusted networks.
  -h, --help                    Print this message

Environment:
  PCGEN_WEB_ADDR            Listen address (default: 127.0.0.1:8787)
  PCGEN_WEB_ALLOWED_HOSTS   Comma-separated extra hosts, same as --allow-host

Example (open from a Windows browser via the WSL address):
  PCGEN_WEB_ADDR=0.0.0.0:8787 pcgen-web --allow-host 172.20.10.5
";

/// What the entrypoint should do, after reading `argv`.
enum Action {
    Serve(WebConfig),
    Help,
    Fail(String),
}

/// Read `argv`.
///
/// Unknown arguments are refused rather than ignored.  They used to be skipped
/// silently, so `pcgen-web --help` started a server instead of printing usage,
/// and a mistyped `--data-rot` started one against the current directory with
/// no warning at all — which looks like the data failed to load rather than
/// like the flag was wrong.
fn parse_args(args: impl Iterator<Item = String>) -> Action {
    let mut data_root = PathBuf::from(".");
    let mut cohort_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut characters_root = PathBuf::from("characters");
    let mut allowed_hosts = Vec::new();

    let mut args = args.peekable();
    while let Some(arg) = args.next() {
        if arg == "-h" || arg == "--help" {
            return Action::Help;
        }
        if arg == "--allow-host" {
            match args.next() {
                Some(value) if !value.trim().is_empty() => {
                    allowed_hosts.push(value.trim().to_string());
                    continue;
                }
                _ => return Action::Fail("--allow-host needs a host name or IP".to_string()),
            }
        }
        let target = match arg.as_str() {
            "--data-root" => &mut data_root,
            "--cohort-root" => &mut cohort_root,
            "--characters-root" => &mut characters_root,
            other => return Action::Fail(format!("unknown argument: {other}")),
        };
        match args.next() {
            Some(value) => *target = PathBuf::from(value),
            None => {
                return Action::Fail(format!("{arg} needs a directory"));
            }
        }
    }

    Action::Serve(WebConfig {
        data_root,
        cohort_root,
        characters_root,
        allowed_hosts,
    })
}

/// Hosts from `PCGEN_WEB_ALLOWED_HOSTS` (comma-separated).
fn env_allowed_hosts(value: Option<String>) -> Vec<String> {
    value
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|host| !host.is_empty())
        .map(str::to_string)
        .collect()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut config = match parse_args(std::env::args().skip(1)) {
        Action::Serve(config) => config,
        Action::Help => {
            print!("{USAGE}");
            return Ok(());
        }
        Action::Fail(message) => {
            eprintln!("error: {message}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    let addr: SocketAddr = match std::env::var("PCGEN_WEB_ADDR") {
        Ok(value) if !value.trim().is_empty() => match value.trim().parse() {
            Ok(addr) => addr,
            Err(error) => {
                eprintln!("error: invalid PCGEN_WEB_ADDR {value:?}: {error}");
                std::process::exit(2);
            }
        },
        _ => SocketAddr::from(([127, 0, 0, 1], 8787)),
    };
    config.allowed_hosts.extend(env_allowed_hosts(
        std::env::var("PCGEN_WEB_ALLOWED_HOSTS").ok(),
    ));
    // A concrete non-loopback bind address is reachable by that IP, so accept it.
    let ip = addr.ip();
    if !ip.is_loopback() && !ip.is_unspecified() {
        config.allowed_hosts.push(ip.to_string());
    }
    if ip.is_unspecified() && config.allowed_hosts.is_empty() {
        eprintln!(
            "note: listening on {addr}, but only loopback Host headers are accepted; \
             pass --allow-host <IP-or-name> (or PCGEN_WEB_ALLOWED_HOSTS) to open it from another address"
        );
    }
    if !config.allowed_hosts.is_empty() {
        eprintln!(
            "warning: also accepting hosts {:?}; pcgen-web has no authentication",
            config.allowed_hosts
        );
    }
    let router: Router = app_with_warmup(config);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("bind pcgen-web listener on {addr}"))?;
    eprintln!("pcgen-web listening on http://{addr}");
    axum::serve(listener, router)
        .await
        .context("serve pcgen-web")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> impl Iterator<Item = String> {
        items
            .iter()
            .map(|item| item.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn help_is_not_a_server_start() {
        assert!(matches!(parse_args(args(&["--help"])), Action::Help));
        assert!(matches!(parse_args(args(&["-h"])), Action::Help));
    }

    #[test]
    fn an_unknown_flag_is_refused() {
        // The typo that used to start a server against the wrong directory.
        match parse_args(args(&["--data-rot", "/tmp"])) {
            Action::Fail(message) => assert!(message.contains("--data-rot")),
            _ => panic!("a mistyped flag must not be ignored"),
        }
    }

    #[test]
    fn a_flag_without_a_value_is_refused() {
        match parse_args(args(&["--data-root"])) {
            Action::Fail(message) => assert!(message.contains("--data-root")),
            _ => panic!("a flag with no value must not be ignored"),
        }
    }

    #[test]
    fn paths_are_read() {
        match parse_args(args(&[
            "--data-root",
            "/data",
            "--characters-root",
            "/chars",
        ])) {
            Action::Serve(config) => {
                assert_eq!(config.data_root, PathBuf::from("/data"));
                assert_eq!(config.characters_root, PathBuf::from("/chars"));
            }
            _ => panic!("expected a serve action"),
        }
    }

    #[test]
    fn allow_host_is_repeatable_and_env_list_is_split() {
        match parse_args(args(&[
            "--allow-host",
            "172.20.10.5",
            "--allow-host",
            "pc.lan",
        ])) {
            Action::Serve(config) => {
                assert_eq!(config.allowed_hosts, vec!["172.20.10.5", "pc.lan"]);
            }
            _ => panic!("expected a serve action"),
        }
        assert!(matches!(
            parse_args(args(&["--allow-host"])),
            Action::Fail(_)
        ));
        assert_eq!(
            env_allowed_hosts(Some(" a.lan, ,10.0.0.2 ".into())),
            vec!["a.lan", "10.0.0.2"]
        );
        assert!(env_allowed_hosts(None).is_empty());
    }

    #[test]
    fn no_arguments_serves_with_defaults() {
        assert!(matches!(parse_args(args(&[])), Action::Serve(_)));
    }
}
