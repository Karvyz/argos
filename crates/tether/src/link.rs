use anyhow::{Context, Result};
use synapse::{
    ControlInput, Publisher, SomaCommand, SomaLogEntry, SomaState, Synapse,
    topics::{ControlInputs, SomaCommands, SomaStates},
};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

#[derive(Debug)]
pub enum LinkEvent {
    State(SomaState),
    Log(SomaLogEntry),
    Error(String),
}

pub struct SomaLink {
    /// Keep the Zenoh session open for the lifetime of all publishers and subscribers.
    _synapse: Synapse,
    cmd_pub: Publisher<SomaCommands>,
    input_pub: Publisher<ControlInputs>,
    events_rx: mpsc::UnboundedReceiver<LinkEvent>,
    tasks: Vec<JoinHandle<()>>,
}

impl SomaLink {
    pub async fn connect() -> Result<Self> {
        let synapse = Synapse::open()
            .await
            .context("failed to open Synapse Zenoh session")?;

        let cmd_pub = synapse
            .publisher::<SomaCommands>()
            .await
            .context("failed to declare soma/command publisher")?;
        let input_pub = synapse
            .publisher::<ControlInputs>()
            .await
            .context("failed to declare soma/control/input publisher")?;
        let state_sub = synapse
            .subscriber::<SomaStates>()
            .await
            .context("failed to subscribe to soma/state")?;
        let log_sub = synapse
            .soma_log_subscriber()
            .await
            .context("failed to subscribe to soma/log/*")?;

        let (tx, rx) = mpsc::unbounded_channel();

        let state_tx = tx.clone();
        let state_task = tokio::spawn(async move {
            loop {
                match state_sub.recv().await {
                    Ok(state) => {
                        if state_tx.send(LinkEvent::State(state)).is_err() {
                            break;
                        }
                    }
                    Err(err) => {
                        let closed = matches!(err, synapse::Error::Transport(_));
                        let _ = state_tx.send(LinkEvent::Error(format!(
                            "soma/state recv error: {err}"
                        )));
                        if closed {
                            break;
                        }
                    }
                }
            }
        });

        let log_tx = tx;
        let log_task = tokio::spawn(async move {
            loop {
                match log_sub.recv().await {
                    Ok(entry) => {
                        if log_tx.send(LinkEvent::Log(entry)).is_err() {
                            break;
                        }
                    }
                    Err(err) => {
                        let closed = matches!(err, synapse::Error::Transport(_));
                        let _ = log_tx.send(LinkEvent::Error(format!(
                            "soma/log recv error: {err}"
                        )));
                        if closed {
                            break;
                        }
                    }
                }
            }
        });

        Ok(Self {
            _synapse: synapse,
            cmd_pub,
            input_pub,
            events_rx: rx,
            tasks: vec![state_task, log_task],
        })
    }

    pub async fn send_command(&self, cmd: SomaCommand) -> Result<()> {
        self.cmd_pub
            .send(cmd)
            .await
            .context("failed to publish SomaCommand")
    }

    pub async fn send_control_input(&self, input: ControlInput) -> Result<()> {
        self.input_pub
            .send(input)
            .await
            .context("failed to publish ControlInput")
    }

    pub async fn recv_event(&mut self) -> Option<LinkEvent> {
        self.events_rx.recv().await
    }
}

impl Drop for SomaLink {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}
