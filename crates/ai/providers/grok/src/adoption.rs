//! Adopting the operator's official Grok Build into the tool depot.
//!
//! The same law as Codex's adoption (R278: vendor CLIs "can be easily updated
//! once they have the binary"). The operator installs and updates Grok the
//! vendor's way; adoption copies that build into DevPULSE's depot, and only
//! after proving it:
//!
//! 1. **Signed by xAI.** The executable carries a valid code signature from
//!    one of xAI's publishing names ([`PUBLISHERS`]). xAI publishes no
//!    checksum for its Windows build, so the signature is the vendor's word.
//! 2. **Qualified.** It reports a version inside the activation band.
//! 3. **The protocol still fits.** `--no-auto-update agent stdio` answers
//!    `initialize` with ACP protocol 1, the version this adapter speaks.
//!
//! Then [`dpl_tools_deps::install_tool`] swaps it in. The app never runs Grok
//! from the operator's install folder; it only offers to adopt from it.

use crate::{outside_project, probe_version, profiled_command, GrokVersion};
use dpl_ai_core::activation::{Signature, SignatureCheck};
use std::fmt;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;
use std::time::Duration;

/// The signers an adopted Grok may carry: X Corp. signs the 1.x builds;
/// X.AI LLC signed the 0.2 line.
pub const PUBLISHERS: &[&str] = &["X Corp.", "X.AI LLC"];

/// The ACP protocol version this adapter speaks.
const PROTOCOL_VERSION: u64 = 1;

/// How long the candidate gets to answer `initialize`.
const HANDSHAKE_DEADLINE: Duration = Duration::from_secs(20);

/// What adoption asks of a candidate. The real one runs the operating system
/// and the candidate itself ([`SystemInspector`]); tests use fakes.
pub trait Inspector {
    fn signature(&self, file: &Path) -> Result<Signature, String>;
    fn version(&self, executable: &Path) -> Result<GrokVersion, String>;
    /// The protocol version the candidate's `initialize` answer names.
    fn protocol_version(&self, executable: &Path) -> Result<u64, String>;
}

/// Why a build was not adopted. Every refusal names what failed, so the
/// operator sees what to fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdoptionError {
    NotFound(PathBuf),
    Unsigned { file: String, status: String },
    WrongPublisher { file: String, subject: String },
    Inspect(String),
    Unqualified(GrokVersion),
    Protocol(u64),
    Install(String),
}

impl fmt::Display for AdoptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(path) => write!(f, "no Grok was found at {}", path.display()),
            Self::Unsigned { file, status } => write!(
                f,
                "{file} is not validly signed (Windows says {status}), so it was not adopted"
            ),
            Self::WrongPublisher { file, subject } => write!(
                f,
                "{file} is signed by someone other than xAI ({subject}), so it was not adopted"
            ),
            Self::Inspect(reason) => write!(f, "this Grok could not be checked: {reason}"),
            Self::Unqualified(version) => write!(
                f,
                "Grok Build {version} is not a version DevPULSE has qualified, so it was not adopted"
            ),
            Self::Protocol(version) => write!(
                f,
                "this Grok speaks ACP protocol {version}, not {PROTOCOL_VERSION}, so it was not adopted"
            ),
            Self::Install(reason) => write!(f, "Grok could not be installed: {reason}"),
        }
    }
}

impl std::error::Error for AdoptionError {}

/// A build that passed every check, ready to install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    pub executable: PathBuf,
    pub version: GrokVersion,
}

/// Prove a candidate without changing anything.
pub fn verify(executable: &Path, inspector: &dyn Inspector) -> Result<Verified, AdoptionError> {
    if !executable.is_file() {
        return Err(AdoptionError::NotFound(executable.to_path_buf()));
    }
    let name = executable
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let signature = inspector
        .signature(executable)
        .map_err(|reason| AdoptionError::Inspect(format!("{name}: {reason}")))?;
    if signature.status != "Valid" {
        return Err(AdoptionError::Unsigned {
            file: name,
            status: signature.status,
        });
    }
    if !PUBLISHERS
        .iter()
        .any(|publisher| signature.is_valid_from(publisher))
    {
        return Err(AdoptionError::WrongPublisher {
            file: name,
            subject: signature.subject,
        });
    }
    let version = inspector
        .version(executable)
        .map_err(AdoptionError::Inspect)?;
    if !version.is_activation_supported() {
        return Err(AdoptionError::Unqualified(version));
    }
    let protocol = inspector
        .protocol_version(executable)
        .map_err(AdoptionError::Inspect)?;
    if protocol != PROTOCOL_VERSION {
        return Err(AdoptionError::Protocol(protocol));
    }
    Ok(Verified {
        executable: executable.to_path_buf(),
        version,
    })
}

/// Prove `executable`, then install it into the depot at `tools_root` as the
/// current Grok.
pub fn adopt(
    executable: &Path,
    tools_root: &Path,
    inspector: &dyn Inspector,
) -> Result<(Verified, dpl_tools_deps::Installed), AdoptionError> {
    let verified = verify(executable, inspector)?;
    let version = verified.version.to_string();
    let installed = dpl_tools_deps::install_tool(
        tools_root,
        &dpl_tools_deps::ToolSource {
            id: dpl_tools_deps::GROK,
            version: &version,
            path: &verified.executable,
            entrypoint: None,
        },
    )
    .map_err(AdoptionError::Install)?;
    Ok((verified, installed))
}

/// Where xAI's own installer puts Grok Build (`~/.grok/bin`, or `GROK_BIN_DIR`
/// when the operator set one). Found ONLY to offer adoption; nothing is ever
/// run from here.
pub fn installed_grok() -> Option<PathBuf> {
    let bin = match std::env::var_os("GROK_BIN_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => {
            #[cfg(windows)]
            let home = std::env::var_os("USERPROFILE")?;
            #[cfg(not(windows))]
            let home = std::env::var_os("HOME")?;
            PathBuf::from(home).join(".grok").join("bin")
        }
    };
    let executable = bin.join(format!("grok{}", std::env::consts::EXE_SUFFIX));
    executable.is_file().then_some(executable)
}

/// The operator's installed Grok and its version, when it is newer than the
/// depot's current build: the build "Update Grok" would adopt. Asks the
/// installed copy for its version only; nothing else runs from there.
pub fn newer_installed() -> Option<(PathBuf, GrokVersion)> {
    let installed = installed_grok()?;
    let current = dpl_tools_deps::resolve_current(dpl_tools_deps::GROK).ok()?;
    let current = GrokVersion::parse(current.version())?;
    let version = probe_version(&installed).ok()?;
    (version > current).then_some((installed, version))
}

/// The real inspector: the operating system checks the signature (through
/// `signature`, `dpl_ai_host::signature::authenticode` in the app and in
/// xtask), and the candidate reports its own version and protocol.
#[derive(Debug, Clone, Copy)]
pub struct SystemInspector {
    pub signature: SignatureCheck,
}

impl Inspector for SystemInspector {
    fn signature(&self, file: &Path) -> Result<Signature, String> {
        (self.signature)(file)
    }

    fn version(&self, executable: &Path) -> Result<GrokVersion, String> {
        probe_version(executable).map_err(|error| error.to_string())
    }

    fn protocol_version(&self, executable: &Path) -> Result<u64, String> {
        handshake(executable)
    }
}

/// Start `agent stdio`, send `initialize`, and read the protocol version from
/// its answer. The child runs beside the executable, never in a project, and
/// is killed as soon as it has answered (or the deadline passes).
fn handshake(executable: &Path) -> Result<u64, String> {
    let mut command = profiled_command(executable, outside_project(executable));
    command
        .args(["--no-auto-update", "agent", "stdio"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|error| format!("agent stdio could not start: {error}"))?;
    let outcome = (|| {
        let mut stdin = child.stdin.take().ok_or("agent stdio exposed no stdin")?;
        let stdout = child.stdout.take().ok_or("agent stdio exposed no stdout")?;
        let initialize = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "initialize",
            "params": {
                "protocolVersion": PROTOCOL_VERSION,
                "clientCapabilities": {
                    "fs": { "readTextFile": false, "writeTextFile": false },
                    "terminal": false
                }
            }
        });
        writeln!(stdin, "{initialize}")
            .and_then(|()| stdin.flush())
            .map_err(|error| format!("initialize could not be sent: {error}"))?;
        let (sender, receiver) = mpsc::channel();
        std::thread::Builder::new()
            .name("devpulse-grok-handshake".to_owned())
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    if sender.send(line).is_err() {
                        break;
                    }
                }
            })
            .map_err(|error| format!("the answer could not be read: {error}"))?;
        let deadline = std::time::Instant::now() + HANDSHAKE_DEADLINE;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let line = receiver
                .recv_timeout(left)
                .map_err(|_| "agent stdio did not answer initialize in time".to_owned())?;
            if let Some(version) = initialize_answer(&line)? {
                return Ok(version);
            }
        }
    })();
    let _ = child.kill();
    let _ = child.wait();
    outcome
}

/// The protocol version in an `initialize` answer (`id` 0), `None` for any
/// other line, an error when the answer is an error.
fn initialize_answer(line: &str) -> Result<Option<u64>, String> {
    let Ok(frame) = serde_json::from_str::<serde_json::Value>(line) else {
        return Ok(None);
    };
    if frame.get("id").and_then(serde_json::Value::as_u64) != Some(0) {
        return Ok(None);
    }
    if let Some(error) = frame.get("error") {
        return Err(format!("initialize was refused: {error}"));
    }
    frame
        .pointer("/result/protocolVersion")
        .and_then(serde_json::Value::as_u64)
        .map(Some)
        .ok_or_else(|| "the initialize answer named no protocol version".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    const X_CORP: &str = "CN=X Corp., O=X Corp., L=Bastrop, S=Texas, C=US";

    struct Fake {
        status: &'static str,
        subject: &'static str,
        version: GrokVersion,
        protocol: u64,
    }

    impl Fake {
        fn good() -> Self {
            Self {
                status: "Valid",
                subject: X_CORP,
                version: crate::QUALIFIED_VERSION,
                protocol: PROTOCOL_VERSION,
            }
        }
    }

    impl Inspector for Fake {
        fn signature(&self, _file: &Path) -> Result<Signature, String> {
            Ok(Signature {
                status: self.status.to_owned(),
                subject: self.subject.to_owned(),
            })
        }

        fn version(&self, _executable: &Path) -> Result<GrokVersion, String> {
            Ok(self.version)
        }

        fn protocol_version(&self, _executable: &Path) -> Result<u64, String> {
            Ok(self.protocol)
        }
    }

    fn candidate() -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "dpl-grok-adoption-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&folder).expect("folder");
        let executable = folder.join("grok.exe");
        std::fs::write(&executable, b"grok").expect("candidate");
        executable
    }

    #[test]
    fn an_xai_signed_qualified_build_is_verified() {
        let executable = candidate();
        let verified = verify(&executable, &Fake::good()).expect("verified");
        assert_eq!(verified.version, crate::QUALIFIED_VERSION);
        assert_eq!(verified.executable, executable);
    }

    #[test]
    fn every_failed_check_refuses_by_name() {
        let executable = candidate();
        let refused = |fake: Fake| verify(&executable, &fake).expect_err("refused");
        assert!(matches!(
            refused(Fake {
                status: "NotSigned",
                ..Fake::good()
            }),
            AdoptionError::Unsigned { .. }
        ));
        assert!(matches!(
            refused(Fake {
                subject: "CN=Someone Else",
                ..Fake::good()
            }),
            AdoptionError::WrongPublisher { .. }
        ));
        assert_eq!(
            refused(Fake {
                version: GrokVersion::new(0, 2, 112),
                ..Fake::good()
            }),
            AdoptionError::Unqualified(GrokVersion::new(0, 2, 112))
        );
        assert_eq!(
            refused(Fake {
                protocol: 2,
                ..Fake::good()
            }),
            AdoptionError::Protocol(2)
        );
        assert!(matches!(
            verify(&executable.with_file_name("missing.exe"), &Fake::good()),
            Err(AdoptionError::NotFound(_))
        ));
    }

    #[test]
    fn the_initialize_answer_names_the_protocol() {
        // Grok 1.0.116's own answer, shortened.
        let answer = r#"{"jsonrpc":"2.0","id":0,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true}}}"#;
        assert_eq!(initialize_answer(answer), Ok(Some(1)));
        assert_eq!(
            initialize_answer(r#"{"jsonrpc":"2.0","method":"note"}"#),
            Ok(None)
        );
        assert_eq!(initialize_answer("not json"), Ok(None));
        assert!(initialize_answer(r#"{"id":0,"error":{"code":-32600}}"#).is_err());
        assert!(initialize_answer(r#"{"id":0,"result":{}}"#).is_err());
    }
}
