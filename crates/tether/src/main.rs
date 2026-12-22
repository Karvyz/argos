mod app;
mod link;
mod ui;

use std::io::{self, Stdout};
use std::time::{Duration, Instant};

use anyhow::Result;
use crossterm::{
    event::{Event, EventStream},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use futures::StreamExt;
use ratatui::{Terminal, backend::CrosstermBackend};
use synapse::ControlInput;
use tokio::time::{MissedTickBehavior, interval};

use crate::app::{App, AppAction, CONTROL_PUBLISH_PERIOD};
use crate::link::{LinkEvent, SomaLink};

/// Periodic UI refresh interval so telemetry freshness badges update smoothly.
const UI_TICK_PERIOD: Duration = Duration::from_millis(100);

struct TerminalGuard {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl TerminalGuard {
    fn enter() -> Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        Ok(Self { terminal })
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(self.terminal.backend_mut(), LeaveAlternateScreen);
        let _ = self.terminal.show_cursor();
    }
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        default_hook(info);
    }));
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut link = SomaLink::connect().await?;

    install_panic_hook();
    let mut guard = TerminalGuard::enter()?;
    let mut app = App::new();
    app.push_tether_log("Connected to Synapse; waiting for soma/state and soma/log/*");

    let run_result = run_loop(&mut guard.terminal, &mut app, &mut link).await;

    // On exit, send zero velocity and leave soma in its current mode.
    let _ = link.send_control_input(ControlInput::default()).await;

    drop(guard);
    run_result
}

async fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    app: &mut App,
    link: &mut SomaLink,
) -> Result<()> {
    let mut term_events = EventStream::new();

    let mut control_tick = interval(CONTROL_PUBLISH_PERIOD);
    control_tick.set_missed_tick_behavior(MissedTickBehavior::Skip);

    let mut ui_tick = interval(UI_TICK_PERIOD);
    ui_tick.set_missed_tick_behavior(MissedTickBehavior::Skip);

    terminal.draw(|f| ui::draw(f, app))?;

    loop {
        tokio::select! {
            maybe_ev = term_events.next() => {
                let Some(ev_res) = maybe_ev else {
                    break;
                };
                match ev_res? {
                    Event::Key(key) => {
                        let action = app.handle_key(key);
                        execute_action(action, app, link).await;
                        if app.should_quit {
                            break;
                        }
                    }
                    Event::Resize(_, _) => {}
                    _ => {}
                }
                terminal.draw(|f| ui::draw(f, app))?;
            }
            maybe_link = link.recv_event() => {
                let Some(event) = maybe_link else {
                    app.push_tether_log("Synapse event channel closed");
                    break;
                };
                let now = Instant::now();
                match event {
                    LinkEvent::State(state) => app.on_soma_state(state, now),
                    LinkEvent::Log(entry) => app.on_soma_log(entry, now),
                    LinkEvent::Error(msg) => app.push_tether_log(msg),
                }
                terminal.draw(|f| ui::draw(f, app))?;
            }
            _ = control_tick.tick() => {
                if app.is_in_control_mode() {
                    if let Err(err) = link.send_control_input(app.control_input).await {
                        app.push_tether_log(format!("TX error: {err}"));
                    } else {
                        app.record_control_tx(Instant::now());
                    }
                }
            }
            _ = ui_tick.tick() => {
                terminal.draw(|f| ui::draw(f, app))?;
            }
        }
    }

    Ok(())
}

async fn execute_action(action: AppAction, app: &mut App, link: &SomaLink) {
    match action {
        AppAction::None | AppAction::Quit => {}
        AppAction::SendCommand(cmd) => {
            if let Err(err) = link.send_command(cmd).await {
                app.push_tether_log(format!("Command TX error: {err}"));
            }
        }
        AppAction::SendControlInput(input) => {
            if let Err(err) = link.send_control_input(input).await {
                app.push_tether_log(format!("ControlInput TX error: {err}"));
            } else {
                app.record_control_tx(Instant::now());
            }
        }
        AppAction::SendCommandAndZeroVel(cmd) => {
            if let Err(err) = link.send_control_input(ControlInput::default()).await {
                app.push_tether_log(format!("Zero-vel TX error: {err}"));
            }
            if let Err(err) = link.send_command(cmd).await {
                app.push_tether_log(format!("Command TX error: {err}"));
            }
        }
    }
}
