use std::io::Write;

use base64::Engine;
use colored::Colorize;
use futures::FutureExt;
use rig_core::message::{Audio, Message};
use rustyline_async::{Readline, ReadlineEvent};
use synapse::{Subscriber, Synapse, topics::Voice};
use tokio::sync::mpsc::Sender;

use crate::{action::Action, ghost::llm::LLM};

mod audio;
mod llm;
mod tts;

pub struct Ghost {
    llm: LLM,
    tx: Sender<Action>,
    voice: Subscriber<Voice>,
}

impl Ghost {
    pub async fn new(url: &str, tx: Sender<Action>, synapse: Synapse) -> Self {
        Ghost {
            llm: LLM::new(url, tx.clone(), synapse.clone()).await,
            tx,
            voice: synapse
                .subscriber::<Voice>()
                .await
                .expect("Failed to subscribe to voice"),
        }
    }

    pub async fn run(&mut self) {
        let (mut readline, mut stdout) =
            Readline::new(format!("{} ", ">>".cyan().bold())).expect("Failed to create readline");
        loop {
            let message: Option<Message> = tokio::select! {
                result = self.voice.recv() => match result {
                    Ok(frame) => {
                        let wav = audio::to_wav(frame);
                        let wav_base64 =
                            base64::engine::general_purpose::STANDARD.encode(wav);
                        Some(Audio {
                            data: rig_core::message::DocumentSourceKind::Base64(wav_base64),
                            media_type: Some(rig_core::message::AudioMediaType::WAV),
                            additional_params: None,
                        }.into())
                    }
                    Err(err) => {
                        eprintln!("Voice subscriber error: {err}");
                        self.tx.send(Action::Exit).await.unwrap();
                        break;
                    }
                },
                command = readline.readline().fuse() =>match command {
                    Ok(ReadlineEvent::Line(line)) => {
                        let line = line.trim();
                        readline.add_history_entry(line.to_owned());
                        Some(line.into())
                    },
                    Ok(ReadlineEvent::Eof) => { writeln!(stdout, "Exiting...").unwrap(); break },
                    Ok(ReadlineEvent::Interrupted) => {
                            writeln!(stdout, "^C").unwrap();
                            None
                        }
                    Err(err) => {
                        writeln!(stdout, "Received err: {:?}", err).unwrap();
                        writeln!(stdout, "Exiting...").unwrap();
                        self.tx.send(Action::Exit).await.unwrap();
                        break
                    },
                }
            };

            if let Some(message) = message {
                self.llm.ask(&mut stdout, message).await;
            }
        }
    }
}
