//! The player's commands (CInput::CreateMove and CL_SendMove): one a tick, numbered, rounded to what the wire carries
//! so that prediction runs what the server will, and sent with the three before it, since a packet may be lost.

use source_formats::math::js;
use source_sim::net::usercmd_codec::{InputPacket, MAX_CMDS_PER_PACKET, canonicalize_user_cmd, encode_input_packet};
use source_sim::types::UserCmd;

#[derive(Clone, Debug, Default)]
pub struct Sender {
    recent: Vec<UserCmd>,
    last: i32,
}

impl Sender {
    /// Goes on after a number: somebody who comes back keeps counting.
    pub fn after(last: i32) -> Self {
        Self { recent: Vec::new(), last }
    }

    pub fn last(&self) -> i32 {
        self.last
    }

    /// The next command. `made` has the angles, the moves, the buttons and the weapon; its number, its tick and its
    /// seed are set here.
    pub fn command(&mut self, tick: f64, made: UserCmd) -> UserCmd {
        self.last = self.last.saturating_add(1);
        let tick_count = js::max(0.0, tick.floor()) as i32;
        let mut cmd = UserCmd { command_number: self.last, tick_count, ..made };
        canonicalize_user_cmd(&mut cmd);
        self.recent.push(cmd);
        if self.recent.len() > MAX_CMDS_PER_PACKET {
            self.recent.remove(0);
        }
        cmd
    }

    /// The newest commands, with the snapshot we have and how far behind others are drawn, in ticks.
    pub fn packet(&self, ack_tick: f64, interp_ticks: f64) -> Option<Vec<u8>> {
        encode_input_packet(&InputPacket { ack_tick, interp_ticks, cmds: self.recent.clone() }).ok()
    }
}
