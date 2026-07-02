
#[derive(Clone)]
pub enum Emotion {
    Neutral,
    Confident,
    Soft,
    Calm,
    Assertive,
}

impl Emotion {

    #[inline]
    #[must_use]
    #[allow(dead_code)]
    fn to_arg(&self) -> &'static str {
        match self {
            Emotion::Neutral => "neutral",
            Emotion::Confident => "confident",
            Emotion::Soft => "soft",
            Emotion::Calm => "calm",
            Emotion::Assertive => "assertive",
        }
    }
}

pub async fn say(text: &str, emotion: Option<Emotion>) -> anyhow::Result<()> {
    let emotion = emotion.unwrap_or(Emotion::Neutral);
    let mut speech = tokio::process::Command::new("voice-macos/friday-v3");

    speech.arg(text);
    speech.arg(emotion.to_arg());

    speech.stdin(std::process::Stdio::null())
          .stdout(std::process::Stdio::null())
          .stderr(std::process::Stdio::inherit())
          .spawn()?
          .wait()
          .await?;
    
    Ok(())
}

#[cfg(test)]
mod tests;