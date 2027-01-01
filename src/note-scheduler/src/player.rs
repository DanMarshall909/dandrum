//! What the audio thread runs. Nothing here allocates or waits once it is made.

use std::sync::Arc;

use rtrb::Consumer;

use crate::control::{Command, Shared};
use crate::transport::Transport;

/// The audio thread's half.
pub struct Player {
    commands: Consumer<Command>,
    shared: Arc<Shared>,
    transport: Transport,
    is_playing: bool,
}

impl Player {
    pub(crate) fn new(sample_rate: f64, commands: Consumer<Command>, shared: Arc<Shared>) -> Self {
        Self {
            commands,
            shared,
            transport: Transport::new(sample_rate),
            is_playing: false,
        }
    }

    /// Plays one block, as many frames as `levels` has room for.
    pub fn render(&mut self, levels: &mut [f32]) {
        self.take_commands();
        if self.is_playing {
            self.transport.advance(levels.len());
        }
        self.shared
            .publish(self.transport.position(), self.is_playing);
    }

    /// Takes what had arrived when it was called, so that a busy sender cannot
    /// keep the audio thread here.
    fn take_commands(&mut self) {
        for _ in 0..self.commands.slots() {
            match self.commands.pop() {
                Ok(Command::Play) => {
                    self.transport.rewind();
                    self.is_playing = true;
                }
                Ok(Command::Tempo(tempo)) => self.transport.set_tempo(tempo),
                Err(_) => break,
            }
        }
    }
}
