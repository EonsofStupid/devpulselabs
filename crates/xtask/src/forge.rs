//! `cargo xtask forge-status [<rev>]`: the private forge lane's verdict on a
//! commit (docs/runbook/ci-runners.md, "Forge CI"). The forge is this
//! checkout's `forge` remote, so no server address lives in the code. The
//! token comes from git's credential store and is never printed.

use serde::Deserialize;
use std::process::{Command, Stdio};

/// Where the forge's API is, from the `forge` remote's URL.
#[derive(Debug, PartialEq, Eq)]
struct Forge {
    /// `scheme://host[:port]`, without any user name.
    base: String,
    protocol: String,
    host: String,
    /// `owner/repo`.
    repo: String,
}

impl Forge {
    fn parse(url: &str) -> Result<Self, String> {
        let (protocol, rest) = url
            .split_once("://")
            .filter(|(protocol, _)| matches!(*protocol, "http" | "https"))
            .ok_or_else(|| format!("forge-status: `{url}` is not an http(s) remote"))?;
        let rest = rest
            .rsplit_once('@')
            .map_or(rest, |(_, host_and_path)| host_and_path);
        let (host, path) = rest
            .split_once('/')
            .ok_or_else(|| format!("forge-status: `{url}` names no repository"))?;
        let repo = path.trim_end_matches('/').trim_end_matches(".git");
        if host.is_empty() || repo.split('/').filter(|part| !part.is_empty()).count() != 2 {
            return Err(format!(
                "forge-status: `{url}` is not <host>/<owner>/<repo>"
            ));
        }
        Ok(Self {
            base: format!("{protocol}://{host}"),
            protocol: protocol.to_owned(),
            host: host.to_owned(),
            repo: repo.to_owned(),
        })
    }
}

/// Forgejo's combined status for a commit.
#[derive(Debug, Deserialize)]
struct Combined {
    #[serde(default)]
    state: String,
    #[serde(default)]
    statuses: Vec<Status>,
}

#[derive(Debug, Deserialize)]
struct Status {
    #[serde(default)]
    context: String,
    /// Forgejo names the field `status`; GitHub's shape calls it `state`.
    #[serde(default, alias = "state")]
    status: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    target_url: String,
}

/// The report, and whether it is a failure.
fn verdict(sha: &str, json: &str) -> Result<(String, bool), String> {
    let combined: Combined = serde_json::from_str(json)
        .map_err(|error| format!("forge-status: the forge's answer is not a status: {error}"))?;
    let short = &sha[..sha.len().min(10)];
    if combined.statuses.is_empty() {
        return Ok((
            format!(
                "forge: no run for {short} yet (pushed? the hook forwards each push to origin)"
            ),
            false,
        ));
    }
    let mut lines = vec![format!("forge: {} for {short}", combined.state)];
    for status in &combined.statuses {
        lines.push(format!(
            "  {} — {} {} {}",
            status.context, status.status, status.description, status.target_url
        ));
    }
    let failed = matches!(combined.state.as_str(), "failure" | "error");
    Ok((lines.join("\n"), failed))
}

fn git(args: &[&str]) -> Result<String, String> {
    // spawn-audit: exempt(developer CLI, not launched from production UI)
    let output = Command::new("git")
        .args(args)
        .output()
        .map_err(|error| format!("forge-status: git could not run: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(format!(
            "forge-status: git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// The forge token from git's credential store, asked for without a prompt.
fn token(forge: &Forge) -> Result<String, String> {
    use std::io::Write;
    let mut child = Command::new("git")
        .args(["credential", "fill"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("forge-status: git credential could not run: {error}"))?;
    if let Some(stdin) = child.stdin.as_mut() {
        write!(
            stdin,
            "protocol={}\nhost={}\n\n",
            forge.protocol, forge.host
        )
        .map_err(|error| format!("forge-status: git credential: {error}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("forge-status: git credential: {error}"))?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| line.strip_prefix("password="))
        .map(str::to_owned)
        .filter(|token| !token.is_empty())
        .ok_or_else(|| {
            format!(
                "forge-status: no stored credential for {} (docs/runbook/ci-runners.md, \"Forge CI\")",
                forge.host
            )
        })
}

pub(super) fn run(args: &[String]) -> Result<(), String> {
    let rev = match args {
        [] => "HEAD",
        [rev] => rev.as_str(),
        _ => return Err("usage: cargo xtask forge-status [<rev>]".into()),
    };
    let forge = Forge::parse(&git(&["remote", "get-url", "forge"]).map_err(|_| {
        "forge-status: this checkout has no `forge` remote (docs/runbook/ci-runners.md, \"Forge CI\")"
            .to_owned()
    })?)?;
    let sha = git(&["rev-parse", "--verify", &format!("{rev}^{{commit}}")])?;
    let token = token(&forge)?;
    let url = format!(
        "{}/api/v1/repos/{}/commits/{sha}/status",
        forge.base, forge.repo
    );
    // spawn-audit: exempt(developer CLI, not launched from production UI)
    let output = Command::new("curl")
        .args(["-sS", "--fail-with-body", "-m", "20", "-H"])
        .arg(format!("Authorization: token {token}"))
        .arg(&url)
        .output()
        .map_err(|error| format!("forge-status: curl could not run: {error}"))?;
    let body = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        return Err(format!(
            "forge-status: the forge did not answer {url}: {}{}",
            String::from_utf8_lossy(&output.stderr).trim(),
            body.trim()
        ));
    }
    let (report, failed) = verdict(&sha, &body)?;
    println!("{report}");
    println!("  web: {}/{}/actions", forge.base, forge.repo);
    if failed {
        Err("forge-status: the forge lane failed".into())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_forge_comes_from_the_remote_url() {
        let forge = Forge::parse("http://100.64.0.9:3000/hades/devpulselabs.git").unwrap();
        assert_eq!(
            forge,
            Forge {
                base: "http://100.64.0.9:3000".into(),
                protocol: "http".into(),
                host: "100.64.0.9:3000".into(),
                repo: "hades/devpulselabs".into(),
            }
        );
        let with_user = Forge::parse("https://hades@forge.example/hades/devpulselabs/").unwrap();
        assert_eq!(with_user.base, "https://forge.example");
        assert_eq!(with_user.repo, "hades/devpulselabs");
        for bad in [
            "git@forge.example:hades/devpulselabs.git",
            "http://forge.example",
            "http://forge.example/devpulselabs",
            "http:///hades/devpulselabs",
        ] {
            assert!(Forge::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_failed_run_is_a_failure_and_a_passing_one_is_not() {
        let failed = r#"{"state":"failure","statuses":[{"context":"green / green-linux (push)","status":"failure","description":"Failing after 7m","target_url":"http://f/x/actions/runs/3"}]}"#;
        let (report, is_failure) = verdict("0123456789abcdef", failed).unwrap();
        assert!(is_failure);
        assert!(report.starts_with("forge: failure for 0123456789"));
        assert!(report.contains("green / green-linux (push) — failure Failing after 7m"));

        let passed = r#"{"state":"success","statuses":[{"context":"green","state":"success"}]}"#;
        assert!(!verdict("abc", passed).unwrap().1);
        let pending = r#"{"state":"pending","statuses":[{"context":"green","status":"pending"}]}"#;
        assert!(!verdict("abc", pending).unwrap().1);
    }

    #[test]
    fn no_run_yet_is_said_plainly_and_garbage_is_refused() {
        let (report, failed) = verdict("abc", r#"{"state":"","statuses":[]}"#).unwrap();
        assert!(!failed);
        assert!(report.contains("no run for abc yet"));
        assert!(verdict("abc", "<html>").is_err());
    }
}
