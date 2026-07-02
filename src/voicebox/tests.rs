
use crate::voicebox::{Emotion, say};

#[tokio::test]
async fn speech() -> anyhow::Result<()> {
    say("This is a test for my speech capabilities! I am Friday, version 3, with a hint of love.", Some(Emotion::Confident)).await
}