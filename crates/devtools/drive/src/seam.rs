//! Reaching the running app: its agent seam, found through the token file the
//! app writes each launch (`<library>/.userdata/seam.json`, the port and the
//! token). The file is read for every call, so a restarted app is found
//! again.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long an action may wait: the operator decides on a card first.
pub(crate) const ACT_WAIT: Duration = Duration::from_secs(16 * 60);
/// How long a read may take.
pub(crate) const READ_WAIT: Duration = Duration::from_secs(30);

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Seam {
    pub(crate) port: u16,
    pub(crate) token: String,
}

/// The checkout: the host's project folder when it names one, else the
/// current folder, walked up to the folder that holds `.ai/`.
fn repo_root() -> Result<PathBuf, String> {
    let start = ["CLAUDE_PROJECT_DIR", "CURSOR_PROJECT_DIR"]
        .iter()
        .find_map(std::env::var_os)
        .map(PathBuf::from)
        .map_or_else(
            || std::env::current_dir().map_err(|e| format!("current folder: {e}")),
            Ok,
        )?;
    start
        .ancestors()
        .find(|dir| dir.join(".ai/.claude-plugin/plugin.json").is_file())
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("no `.ai/` at or above {}", start.display()))
}

/// Where the token file is: `DPL_SEAM_FILE`, else in the library a
/// DevPULSE built at the checkout opens (its `roots.toml`, else this
/// computer's last library; M8), as the dev run and the release exe do.
pub(crate) fn token_file() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("DPL_SEAM_FILE") {
        return Ok(PathBuf::from(path));
    }
    let checkout = repo_root()?;
    let layout = dpl_roots::library_for(&checkout).map_err(|error| {
        format!(
            "DevPULSE built at {} has no library to open yet ({error})",
            checkout.display()
        )
    })?;
    Ok(layout.userdata.join("seam.json"))
}

pub(crate) fn parse(text: &str) -> Result<Seam, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|e| format!("the seam file does not parse: {e}"))?;
    if value.get("schema").and_then(Value::as_str) != Some("dpl.seam/1") {
        return Err("the seam file is not dpl.seam/1".to_owned());
    }
    let port = value
        .get("port")
        .and_then(Value::as_u64)
        .and_then(|port| u16::try_from(port).ok())
        .ok_or("the seam file names no port")?;
    let token = value
        .get("token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
        .ok_or("the seam file names no token")?;
    Ok(Seam {
        port,
        token: token.to_owned(),
    })
}

pub(crate) fn find() -> Result<Seam, String> {
    let path = token_file()?;
    let text = std::fs::read_to_string(&path).map_err(|_| {
        format!(
            "DevPULSE is not running with its seam ({} is missing). Start it with `cargo xtask dev`.",
            path.display()
        )
    })?;
    parse(&text)
}

impl Seam {
    /// One request; the body's JSON comes back for any status, so the
    /// seam's own message ("not in this build", "needs the token") reaches
    /// the AI as it was written.
    pub(crate) fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        wait: Duration,
    ) -> Result<Value, String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(wait))
            .http_status_as_error(false)
            .build()
            .into();
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        let bearer = format!("Bearer {}", self.token);
        let response = match (method, body) {
            ("POST", Some(body)) => agent
                .post(&url)
                .header("Authorization", &bearer)
                .header("Content-Type", "application/json")
                .send(body.to_string()),
            _ => agent.get(&url).header("Authorization", &bearer).call(),
        };
        let mut response =
            response.map_err(|e| format!("DevPULSE's seam could not be reached: {e}"))?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("the seam's answer could not be read: {e}"))?;
        let value: Value = serde_json::from_str(&text).unwrap_or(Value::String(text));
        if (200..300).contains(&status) {
            Ok(value)
        } else {
            Err(match value.get("error").and_then(Value::as_str) {
                Some(error) => format!("HTTP {status}: {error}"),
                None => format!("HTTP {status}: {value}"),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seam_file_is_read_strictly() {
        assert_eq!(
            parse(r#"{"schema":"dpl.seam/1","port":7341,"token":"abc","pid":1}"#),
            Ok(Seam {
                port: 7341,
                token: "abc".to_owned()
            })
        );
        assert!(parse(r#"{"schema":"dpl.other/1","port":7341,"token":"abc"}"#).is_err());
        assert!(parse(r#"{"schema":"dpl.seam/1","token":"abc"}"#).is_err());
        assert!(parse(r#"{"schema":"dpl.seam/1","port":7341,"token":""}"#).is_err());
        assert!(parse(r#"{"schema":"dpl.seam/1","port":99999,"token":"abc"}"#).is_err());
        assert!(parse("not json").is_err());
    }
}
