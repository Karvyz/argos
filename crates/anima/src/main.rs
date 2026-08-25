use anyhow::Result;
use anima::{action::Action, ghost::Ghost, shell::Shell};
use tokio::{
    sync::mpsc::{self, Sender},
    task::JoinHandle,
};

#[tokio::main]
async fn main() -> Result<()> {
    let (tx, rx) = mpsc::channel(10);
    let comms = comms::Comms::open().await?;
    let mut shell = Shell::new(rx, comms.clone()).await;
    let ghost = spawn_ghost("http://192.168.1.201:8080".to_string(), tx, comms).await;
    shell.run().await;
    ghost.await?;
    println!("Goodbye");
    Ok(())
}

async fn spawn_ghost(url: String, tx: Sender<Action>, comms: comms::Comms) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ghost = Ghost::new(&url, tx, comms).await;
        ghost.run().await
    })
}
