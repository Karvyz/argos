use anima::{action::Action, ghost::Ghost, shell::Shell};
use anyhow::Result;
use tokio::{
    sync::mpsc::{self, Sender},
    task::JoinHandle,
};

#[tokio::main]
async fn main() -> Result<()> {
    let (tx, rx) = mpsc::channel(10);
    let synapse = synapse::Synapse::open().await?;
    let mut shell = Shell::new(rx, synapse.clone()).await;
    let ghost = spawn_ghost("http://192.168.1.201:8080".to_string(), tx, synapse).await;
    shell.run().await;
    ghost.await?;
    println!("Goodbye");
    Ok(())
}

async fn spawn_ghost(url: String, tx: Sender<Action>, synapse: synapse::Synapse) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ghost = Ghost::new(&url, tx, synapse).await;
        ghost.run().await
    })
}
