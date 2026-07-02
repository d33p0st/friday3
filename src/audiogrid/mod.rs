
use tokio::io::AsyncBufReadExt;

/// Events emitted by a [`ListenSession`].
#[derive(Debug, Clone)]
pub enum ListenEvent {
    /// A live partial transcription.
    Partial(String),
    /// The final, committed transcription. No more events follow.
    Final(String),
}

/// An active speech-recognition session.
///
/// Call `.close().await` to stop it cleanly (closes stdin pipe → Swift tears
/// down AVAudioEngine before exiting).
pub struct ListenSession {
    pub rx: tokio::sync::mpsc::Receiver<ListenEvent>,
    child: tokio::process::Child,
    task: tokio::task::JoinHandle<()>,
    /// Write-end of Swift's stdin pipe.  Dropping this sends EOF → Swift quits.
    stdin: Option<tokio::process::ChildStdin>,
}

impl ListenSession {
    /// Close the session cleanly:
    ///   1. Drop stdin write-end  → Swift receives EOF → calls teardown() + exit(0).
    ///   2. Wait up to 400 ms for the process to exit.
    ///   3. Fall back to SIGKILL if still alive.
    ///   4. Brief pause so CoreAudio fully releases the hardware device.
    pub async fn close(mut self) {
        self.task.abort();

        // Closing stdin signals Swift to quit cleanly (fastest path).
        drop(self.stdin.take());

        let deadline = tokio::time::Instant::now()
            + std::time::Duration::from_millis(400);
        loop {
            if let Ok(Some(_)) = self.child.try_wait() {
                // Exited cleanly — small pause for CoreAudio kernel teardown.
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                std::mem::forget(self);
                return;
            }
            if tokio::time::Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }

        // Fallback SIGKILL.
        let _ = self.child.kill().await;
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        std::mem::forget(self);
    }
}

impl Drop for ListenSession {
    fn drop(&mut self) {
        drop(self.stdin.take()); // close stdin → Swift gets EOF
        self.task.abort();
        let _ = self.child.start_kill(); // last-resort fallback
    }
}

// ── Internal spawn helper ────────────────────────────────────────────────────

async fn spawn_session(continuous: bool) -> anyhow::Result<ListenSession> {
    let mut cmd = tokio::process::Command::new("speech-recognition-macos/friday-v3");
    if continuous {
        cmd.arg("--continuous");
    }
    cmd.stdout(std::process::Stdio::piped())
        .stdin(std::process::Stdio::piped())
        .stderr(std::process::Stdio::inherit());

    let mut child = cmd.spawn()?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow::anyhow!("Failed to capture stdout"))?;

    let stdin = child.stdin.take(); // keep write-end alive in ListenSession

    let (tx, rx) = tokio::sync::mpsc::channel::<ListenEvent>(64);

    let task = tokio::spawn(async move {
        let reader = tokio::io::BufReader::with_capacity(256, stdout);
        let mut lines = reader.lines();
        let mut started = false;

        while let Ok(Some(line)) = lines.next_line().await {
            if line == "READY" {
                started = true;
                continue;
            }
            if !started {
                continue;
            }
            if let Some(text) = line.strip_prefix("PARTIAL ") {
                let _ = tx.send(ListenEvent::Partial(text.to_string())).await;
            } else if let Some(text) = line.strip_prefix("FINAL ") {
                let _ = tx.send(ListenEvent::Final(text.to_string())).await;
                if !continuous {
                    return; // single-shot: one FINAL then done
                }
                // continuous: keep reading — Swift will produce more PARTIAL/FINAL
            }
        }
    });

    Ok(ListenSession { rx, child, task, stdin })
}

// ── Public API ───────────────────────────────────────────────────────────────

/// Spawn a single-shot speech-recognition session.
/// The session ends after one FINAL event.
pub async fn listen() -> anyhow::Result<ListenSession> {
    spawn_session(false).await
}

/// Block until any partial or final transcription contains `hotword`
/// (case-insensitive), then stop the session and return immediately.
///
/// Swift is spawned **once** in `--continuous` mode and kept alive across
/// multiple utterances — no per-attempt startup overhead.
pub async fn listen_for_hotword(hotword: &str) -> anyhow::Result<()> {
    let hotword_lower = hotword.to_lowercase();

    // One long-lived continuous session for all hotword utterances.
    let mut session = spawn_session(true).await?;

    while let Some(event) = session.rx.recv().await {
        match event {
            ListenEvent::Partial(ref text) | ListenEvent::Final(ref text)
                if text.to_lowercase().contains(&hotword_lower) =>
            {
                session.close().await;
                return Ok(());
            }
            _ => {} // not the hotword — keep listening
        }
    }

    // Channel closed without a hotword — Swift process exited unexpectedly.
    Err(anyhow::anyhow!("Speech recognition process exited unexpectedly"))
}
