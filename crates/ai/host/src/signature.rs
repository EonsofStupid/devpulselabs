//! A vendor file's code signature, asked of the operating system.
//!
//! Adopting a provider's build into the tool depot ("Update Codex", "Update
//! Grok") first proves every file is validly signed by that vendor. This
//! workspace denies `unsafe`, so the trust check is the OS's own, run as a
//! quiet subprocess; each provider's adoption decides which signer it
//! accepts (`Signature::is_valid_from`).

use dpl_ai_core::activation::Signature;
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;
#[cfg(windows)]
use std::process::{Command, Stdio};

/// Ask Windows for `file`'s Authenticode signature. The path travels in an
/// environment variable, never in the script text, so no file name can
/// change what the script does.
#[cfg(windows)]
pub fn authenticode(file: &Path) -> Result<Signature, String> {
    let system_root = std::env::var_os("SystemRoot")
        .ok_or_else(|| "the Windows folder is unknown (SystemRoot is unset)".to_owned())?;
    let powershell = PathBuf::from(system_root)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let mut command = Command::new(powershell);
    dpl_proc::quiet(&mut command);
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "$s = Get-AuthenticodeSignature -LiteralPath $env:DPL_SIGNED_FILE; \
             [Console]::Out.Write(\"$($s.Status)|$($s.SignerCertificate.Subject)\")",
        ])
        .env("DPL_SIGNED_FILE", file)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let output = command
        .output()
        .map_err(|error| format!("Windows could not be asked: {error}"))?;
    parse(&String::from_utf8_lossy(&output.stdout))
}

/// Only Windows can vouch here. Off Windows, adoption is refused rather than
/// allowed unchecked; Linux gets its own proof (published digests) in a
/// later pass.
#[cfg(not(windows))]
pub fn authenticode(_file: &Path) -> Result<Signature, String> {
    Err("signature checks run on Windows only".to_owned())
}

/// `Valid|CN="OpenAI OpCo, LLC", O=…` → its two halves. Only Windows asks
/// (and the tests check the parsing on every OS).
#[cfg(any(windows, test))]
fn parse(output: &str) -> Result<Signature, String> {
    let (status, subject) = output
        .trim()
        .split_once('|')
        .ok_or_else(|| "Windows gave no signature answer".to_owned())?;
    Ok(Signature {
        status: status.trim().to_owned(),
        subject: subject.trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_answer_splits_into_status_and_subject() {
        assert_eq!(
            parse("Valid|CN=\"OpenAI OpCo, LLC\", O=\"OpenAI OpCo, LLC\"\r\n"),
            Ok(Signature {
                status: "Valid".to_owned(),
                subject: "CN=\"OpenAI OpCo, LLC\", O=\"OpenAI OpCo, LLC\"".to_owned(),
            })
        );
        assert!(parse("").is_err());
    }
}
