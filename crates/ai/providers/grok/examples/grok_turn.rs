//! THE LIVE PROOF: one real Grok turn through the seam.
//!
//! It drives the same [`GrokAcpRuntime`] the app drives, with a read-only
//! grant, so a pass is evidence about the shipped code. An example rather
//! than a test: it needs the operator's real Grok sign-in and the network.
//!
//! The exe finds the tool depot beside itself, so run a copy from the build
//! folder that holds `dptools-deps`:
//!
//! ```text
//! cargo build -p dpl-ai-grok --example grok_turn
//! cp target/debug/examples/grok_turn.exe target/debug/ && target/debug/grok_turn.exe
//! ```

use dpl_ai_grok::{
    GrokAcpRuntime, GrokClientGrant, GrokRuntimeCommand, GrokRuntimeEvent, GrokRuntimeProfile,
    GrokSessionUpdate,
};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const TURN_TIMEOUT: Duration = Duration::from_secs(100);

fn main() -> ExitCode {
    match turn() {
        Ok(answer) => {
            println!("ASSISTANT ANSWER: {answer:?}");
            println!("PROOF: the app's own transport carried a real Grok turn");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("FAILED: {error}");
            ExitCode::FAILURE
        }
    }
}

fn turn() -> Result<String, String> {
    let prompt = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "Reply with exactly: OK".to_owned());
    let folder = std::env::current_dir().map_err(|error| error.to_string())?;
    let profile = GrokRuntimeProfile::discover(&folder).map_err(|error| error.to_string())?;
    println!("executable: {}", profile.executable().display());
    let runtime = GrokAcpRuntime::start(profile, GrokClientGrant::default())
        .map_err(|error| error.to_string())?;
    let send = |command| runtime.try_send(command).map_err(|error| error.to_string());

    let mut answer = String::new();
    let started = Instant::now();
    while started.elapsed() < TURN_TIMEOUT {
        let Some(event) = runtime.try_event().map_err(|error| error.to_string())? else {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        match event {
            GrokRuntimeEvent::Connected { .. } => send(GrokRuntimeCommand::NewSession)?,
            GrokRuntimeEvent::SessionReady {
                provider_session_id,
                ..
            } => send(GrokRuntimeCommand::Prompt {
                provider_session_id,
                text: prompt.clone(),
            })?,
            GrokRuntimeEvent::SessionUpdate { update, .. } => match update {
                GrokSessionUpdate::AssistantText(text) => answer.push_str(&text),
                GrokSessionUpdate::Usage { used, size } => println!("usage: {used} of {size}"),
                _ => {}
            },
            GrokRuntimeEvent::TurnFinished { stop_reason, .. } => {
                println!("stop: {stop_reason}");
                return if answer.trim().is_empty() {
                    Err("the turn finished with no answer".to_owned())
                } else {
                    Ok(answer)
                };
            }
            GrokRuntimeEvent::Failure(failure) => {
                return Err(format!("{:?}: {}", failure.kind, failure.reason));
            }
            GrokRuntimeEvent::Stopped => return Err("Grok stopped before it answered".to_owned()),
            _ => {}
        }
    }
    Err(format!("no answer within {TURN_TIMEOUT:?}"))
}
