use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use crate::error::AppError;

#[derive(Debug)]
pub struct SynthesizedAudio {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub provider: &'static str,
    pub sample_rate: u32,
}

#[async_trait]
pub trait TtsProvider: Send + Sync {
    async fn synthesize(
        &self,
        text: &str,
        cancellation: &CancellationToken,
    ) -> Result<SynthesizedAudio, AppError>;
}
