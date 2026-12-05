//! Command-processing loop: select over input and swarm events, and spawn the
//! typing-TTL ticker.
//!
//! Swarm events fan out through [`command_events::process_swarm_event`]; the
//! pure state mutations it applies live in [`event_appliers`]. This module only
//! owns the loop, so it stays a thin orchestrator.

use super::command_events::process_swarm_event;
use super::event_source::InputEvent;
use super::input_processor::process_input_event;
use super::main_loop::RenderEvent;
use super::state::SharedState;
use p2p_app::{SwarmCommand, SwarmEvent, p2plog_debug};
use std::sync::Arc;
use tokio::sync::mpsc;

enum Event {
    Input(InputEvent),
    // Boxed: `SwarmEvent` is much larger than `InputEvent` and the enum is
    // stored on every loop iteration.
    SwarmEvent(Box<SwarmEvent>),
}

pub fn spawn_command_processor(
    state: SharedState,
    mut input_rx: mpsc::Receiver<InputEvent>,
    mut swarm_event_rx: mpsc::Receiver<SwarmEvent>,
    render_tx: mpsc::Sender<RenderEvent>,
    swarm_cmd_tx: mpsc::Sender<SwarmCommand>,
) -> (tokio::task::JoinHandle<()>, mpsc::Sender<SwarmCommand>) {
    let cmd_tx_for_return = swarm_cmd_tx.clone();

    // Typing TTLs are wall-clock state, not input events: a small detached task
    // expires them and asks for a redraw when an indicator disappears.
    let typing_state = Arc::clone(&state);
    let typing_render_tx = render_tx.clone();
    drop(tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_millis(500));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if typing_state.lock().await.expire_typing()
                && typing_render_tx.send(RenderEvent).await.is_err()
            {
                break;
            }
        }
    }));

    let handle = tokio::spawn(async move {
        p2plog_debug("CommandProcessor task started".to_string());

        loop {
            let event = tokio::select! {
                Some(input_event) = input_rx.recv() => Some(Event::Input(input_event)),
                Some(swarm_event) = swarm_event_rx.recv() => {
                    Some(Event::SwarmEvent(Box::new(swarm_event)))
                },
                else => None,
            };

            match event {
                Some(Event::Input(input_event)) => {
                    if process_input_event(input_event, &state, &swarm_cmd_tx, &render_tx).await {
                        break;
                    }
                }
                Some(Event::SwarmEvent(swarm_event)) => {
                    process_swarm_event(*swarm_event, &state, &swarm_cmd_tx).await;
                    let _ = render_tx.send(RenderEvent).await;
                }
                None => break,
            }
        }
    });

    (handle, cmd_tx_for_return)
}

#[cfg(test)]
#[path = "../../../tests/unit/unit_bin_tui_command_processor.rs"]
mod tests;
