
use friday3::audiogrid::ListenEvent;
use friday3::brain::{self, ChatMessage};
use friday3::voicebox::{self, Emotion};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;

static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

const MAX_RELAY_DEPTH: usize = 5;

#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // Start ollama serve on a dedicated port we own.
    let ollama_child = tokio::process::Command::new("ollama")
        .arg("serve")
        .env("OLLAMA_HOST", "127.0.0.1:9000")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;

    let ollama = Arc::new(Mutex::new(ollama_child));

    // Give ollama a moment to bind its port before the first request.
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;

    // Shared HTTP client — connection pool is reused across all LLM calls.
    let http = reqwest::Client::new();

    // Warm up the model so it is pre-loaded for the first real command.
    print!("[Loading model...]\r");
    std::io::stdout().flush()?;
    if let Err(e) = brain::warmup(&http).await {
        print!("\r\x1b[K[Warning] Model warmup failed: {}\n", e);
        std::io::stdout().flush()?;
    } else {
        print!("\r\x1b[K[Ready]\n");
        std::io::stdout().flush()?;
    }

    // Graceful shutdown: kill ollama on SIGINT (^C) or SIGTERM.
    let ollama_for_signal = Arc::clone(&ollama);
    tokio::spawn(async move {
        use tokio::signal::unix::{signal, SignalKind};
        let mut sigint = signal(SignalKind::interrupt()).expect("SIGINT handler failed");
        let mut sigterm = signal(SignalKind::terminate()).expect("SIGTERM handler failed");

        tokio::select! {
            _ = sigint.recv() => {}
            _ = sigterm.recv() => {}
        }

        SHUTTING_DOWN.store(true, Ordering::SeqCst);
        println!("\n[Shutdown] Stopping ollama...");
        let _ = ollama_for_signal.lock().await.kill().await;
        std::process::exit(0);
    });

    loop {
        print!("[Standby]\r");
        std::io::stdout().flush()?;

        match friday3::audiogrid::listen_for_hotword("friday").await {
            Ok(()) => {}
            Err(e) => {
                if SHUTTING_DOWN.load(Ordering::SeqCst) {
                    return Ok(());
                }
                print!("\r\x1b[K[Warning] Hotword session crashed: {}. Restarting...\n", e);
                std::io::stdout().flush()?;
                // Brief pause before respawning so CoreAudio releases the device.
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                continue;
            }
        }

        print!("\r\x1b[K[Activated] Go ahead...\n");
        std::io::stdout().flush()?;
        let _ = voicebox::say("yeah", Some(Emotion::Calm)).await;

        // Capture the command utterance.
        let session = match friday3::audiogrid::listen().await {
            Ok(s) => s,
            Err(e) => {
                print!("\r\x1b[K[Warning] Listen session failed: {}. Restarting...\n", e);
                std::io::stdout().flush()?;
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                continue;
            }
        };
        let mut session = session;
        let mut partial_count = 0u32;
        let mut command_text: Option<String> = None;

        while let Some(event) = session.rx.recv().await {
            match event {
                ListenEvent::Partial(partial) => {
                    let status = if partial_count < 1 { "[Speech Detected]" } else { "[Live]" };
                    partial_count += 1;
                    print!("\r\x1b[K{} {}", status, partial);
                    std::io::stdout().flush()?;
                }
                ListenEvent::Final(text) => {
                    print!("\r\x1b[K[U] {}\n", text);
                    std::io::stdout().flush()?;
                    command_text = Some(text);
                    break;
                }
            }
        }

        // Await full process exit before potentially starting a new listen() session.
        session.close().await;

        if let Some(input) = command_text {
            let cwd = std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "unknown".to_string());
            let contextualized = format!("{input}\n\n[Context: current working directory is {cwd}]");
            let mut messages: Vec<ChatMessage> = brain::initial_messages(&contextualized);
            let mut step = 0usize;

            loop {
                if step >= MAX_RELAY_DEPTH {
                    print!("[Error] Max steps reached without completing task.\n");
                    std::io::stdout().flush()?;
                    break;
                }
                step += 1;

                print!("[Thinking...]\r");
                std::io::stdout().flush()?;

                let action = match brain::chat(&http, &messages).await {
                    Ok(a) => a,
                    Err(e) => {
                        print!("\r\x1b[K[Error] {}\n", e);
                        std::io::stdout().flush()?;
                        let _ = voicebox::say(&format!("Something went wrong. {}", e), Some(Emotion::Soft)).await;
                        break;
                    }
                };

                // Display the proposed command and ask for voice confirmation.
                if action.r#type == "relay" {
                    print!(
                        "\r\x1b[K[Relay {}/{}] {}\n[$] {}\n",
                        step, MAX_RELAY_DEPTH, action.instructions, action.command
                    );
                } else {
                    print!("\r\x1b[K[->] {}\n[$] {}\n", action.instructions, action.command);
                }
                // Speak the step description.
                let speech = if action.speech.is_empty() {
                    action.instructions.clone()
                } else {
                    action.speech.clone()
                };
                let _ = voicebox::say(&speech, Some(Emotion::Confident)).await;
                // Speak the confirmation prompt.
                let confirm_speech = if action.confirm_speech.is_empty() {
                    "Should I go ahead?".to_string()
                } else {
                    action.confirm_speech.clone()
                };
                let _ = voicebox::say(&confirm_speech, Some(Emotion::Neutral)).await;
                print!("[Confirm?] Go ahead...\n");
                std::io::stdout().flush()?;

                // Listen for a voice confirmation utterance.
                let mut conf_session = friday3::audiogrid::listen().await?;
                let mut conf_text = String::new();
                while let Some(event) = conf_session.rx.recv().await {
                    match event {
                        ListenEvent::Partial(p) => {
                            print!("\r\x1b[K[Live] {}", p);
                            std::io::stdout().flush()?;
                        }
                        ListenEvent::Final(t) => {
                            print!("\r\x1b[K[You] {}\n", t);
                            std::io::stdout().flush()?;
                            conf_text = t;
                            break;
                        }
                    }
                }
                conf_session.close().await;

                let confirmed = brain::is_positive_confirmation(&http, &conf_text)
                    .await
                    .unwrap_or(false);

                let action_json = serde_json::json!({
                    "type": action.r#type,
                    "instructions": action.instructions,
                    "command": action.command,
                })
                .to_string();

                if !confirmed {
                    print!("[Rejected] Regenerating...\n");
                    std::io::stdout().flush()?;
                    let _ = voicebox::say("Got it, let me try a different approach.", Some(Emotion::Soft)).await;
                    messages.push(ChatMessage {
                        role: "assistant".to_string(),
                        content: action_json,
                    });
                    messages.push(ChatMessage {
                        role: "user".to_string(),
                        content: format!(
                            "User rejected that command. Feedback: '{}'. Please generate a different approach.",
                            conf_text
                        ),
                    });
                    continue;
                }

                if action.r#type == "relay" {
                    // Confirmed relay: run and feed output back to LLM.
                    let output = tokio::process::Command::new("sh")
                        .arg("-c")
                        .arg(&action.command)
                        .output()
                        .await
                        .map(|o| {
                            let stdout = String::from_utf8_lossy(&o.stdout).into_owned();
                            let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
                            if stdout.is_empty() { stderr } else { stdout }
                        })
                        .unwrap_or_default();

                    let capped = if output.len() > 8000 { &output[..8000] } else { &output };

                    messages.push(ChatMessage {
                        role: "assistant".to_string(),
                        content: action_json,
                    });
                    messages.push(ChatMessage {
                        role: "user".to_string(),
                        content: format!("Command output:\n{capped}\n\nContinue."),
                    });
                    // Fall through to next loop iteration.
                } else {
                    // Confirmed execute: fire and forget.
                    let _ = voicebox::say("Running it now.", Some(Emotion::Assertive)).await;
                    let _ = tokio::process::Command::new("sh")
                        .arg("-c")
                        .arg(&action.command)
                        .spawn();
                    break;
                }
            }
        }
    }
}