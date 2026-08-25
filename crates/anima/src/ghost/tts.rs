use kokoro_micro::TtsEngine;
use synapse::{AudioFrame, Synapse, topics::SpeakerAudio};
use tokio::sync::mpsc::{self, Sender};

pub struct TTS {}

impl TTS {
    pub async fn run(synapse: Synapse) -> Sender<String> {
        let (tx, mut rx) = mpsc::channel::<String>(10);
        tokio::spawn(async move {
            let mut tts = TtsEngine::new().await.expect("TTS failed to load");
            let speaker = synapse
                .publisher::<SpeakerAudio>()
                .await
                .expect("Failed to open default audio stream");

            while let Some(message) = rx.recv().await {
                let audio = tts
                    .synthesize_with_options(
                        &message,
                        None,       // voice: None = default "af_sky"
                        1.0,        // speed: 1.0 = normal
                        1.0,        // gain: 1.0 = normal volume
                        Some("en"), // language
                    )
                    .expect("Failed to synthesize audio");

                speaker
                    .send(AudioFrame {
                        sample_rate: 24_000,
                        channels: 1,
                        samples: audio,
                    })
                    .await
                    .expect("Failed to publish audio");
            }
        });
        tx
    }
}
