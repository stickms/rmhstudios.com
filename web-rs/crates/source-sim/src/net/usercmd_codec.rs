//! `net/usercmd-codec.ts`: the client's commands on the wire. The seed is never sent: both sides derive
//! it from the command number, so a client cannot choose its spread.

use super::bitbuf::{BitReader, BitWriter};
use crate::game::v::js;
use crate::random::hash_seed;
use crate::types::UserCmd;

pub const INPUT_TAG: u32 = 0x49;
pub const MAX_CMDS_PER_PACKET: usize = 4;
pub const MAX_MOVE: f64 = 450.0;
pub const INPUT_MAX_BYTES: usize = 512;
const MAX_WEAPON_SELECT: i32 = 15;

#[derive(Clone, Debug, PartialEq)]
pub struct InputPacket {
    /// Newest snapshot tick the client decoded; 0 before the first.
    pub ack_tick: f64,
    pub interp_ticks: f64,
    /// Oldest first, consecutive command numbers.
    pub cmds: Vec<UserCmd>,
}

/// The shared-random seed for a command.
pub fn command_seed(command_number: i32) -> i32 {
    hash_seed(command_number)
}

fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

fn clamp_move(v: f64) -> f64 {
    let c = js::max(-MAX_MOVE, js::min(MAX_MOVE, js::round(finite(v))));
    if c == 0.0 { 0.0 } else { c }
}

fn angle32(v: f64) -> f64 {
    js::fround(finite(v))
}

/// Rounds a command to wire precision and derives its seed. A client runs every command through this
/// before predicting it.
pub fn canonicalize_user_cmd(cmd: &mut UserCmd) {
    cmd.command_number = cmd.command_number.max(0);
    cmd.tick_count = cmd.tick_count.max(0);
    cmd.view_angles.x = angle32(cmd.view_angles.x);
    cmd.view_angles.y = angle32(cmd.view_angles.y);
    cmd.view_angles.z = angle32(cmd.view_angles.z);
    cmd.forward_move = clamp_move(cmd.forward_move);
    cmd.side_move = clamp_move(cmd.side_move);
    cmd.up_move = clamp_move(cmd.up_move);
    cmd.weapon_select = cmd.weapon_select.clamp(0, MAX_WEAPON_SELECT);
    cmd.random_seed = command_seed(cmd.command_number);
}

fn write_fields(w: &mut BitWriter, cmd: &UserCmd, from: &UserCmd) {
    let a = cmd.view_angles;
    let p = from.view_angles;
    for (v, prev) in [(a.x, p.x), (a.y, p.y), (a.z, p.z)] {
        let v = angle32(v);
        let changed = v != angle32(prev);
        w.write_bit(changed);
        if changed {
            w.write_float32(v);
        }
    }
    for (v, prev) in [
        (cmd.forward_move, from.forward_move),
        (cmd.side_move, from.side_move),
        (cmd.up_move, from.up_move),
    ] {
        let v = clamp_move(v);
        let changed = v != clamp_move(prev);
        w.write_bit(changed);
        if changed {
            w.write_var_int(v);
        }
    }
    let changed = cmd.buttons != from.buttons;
    w.write_bit(changed);
    if changed {
        w.write_var_uint(f64::from(cmd.buttons));
    }
    let slot = cmd.weapon_select.clamp(0, MAX_WEAPON_SELECT);
    w.write_bit(slot != 0);
    if slot != 0 {
        w.write_bits(slot as u32, 4);
    }
}

fn read_fields(r: &mut BitReader, out: &mut UserCmd, from: &UserCmd) {
    let p = from.view_angles;
    out.view_angles.x = if r.read_bit() { r.read_float32() } else { p.x };
    out.view_angles.y = if r.read_bit() { r.read_float32() } else { p.y };
    out.view_angles.z = if r.read_bit() { r.read_float32() } else { p.z };
    out.forward_move = if r.read_bit() { clamp_move(r.read_var_int()) } else { from.forward_move };
    out.side_move = if r.read_bit() { clamp_move(r.read_var_int()) } else { from.side_move };
    out.up_move = if r.read_bit() { clamp_move(r.read_var_int()) } else { from.up_move };
    out.buttons = if r.read_bit() { super::bitbuf::to_uint32(r.read_var_uint()) } else { from.buttons };
    out.weapon_select = if r.read_bit() { r.read_bits(4) as i32 } else { 0 };
}

/// Packs a packet; an error when the commands are not 1 to 4 consecutive ones.
pub fn encode_input_packet(packet: &InputPacket) -> Result<Vec<u8>, &'static str> {
    let cmds = &packet.cmds;
    if cmds.is_empty() || cmds.len() > MAX_CMDS_PER_PACKET {
        return Err("input packet: wrong number of commands");
    }
    if cmds.windows(2).any(|c| c[0].command_number.checked_add(1) != Some(c[1].command_number)) {
        return Err("input packet: commands not consecutive");
    }
    let mut w = BitWriter::new();
    w.write_u8(f64::from(INPUT_TAG));
    w.write_var_uint(packet.ack_tick);
    w.write_u8(js::max(0.0, js::min(255.0, js::round(finite(packet.interp_ticks)))));
    w.write_bits(cmds.len() as u32 - 1, 2);
    let mut prev = UserCmd::default();
    for (i, c) in cmds.iter().enumerate() {
        if i == 0 {
            w.write_var_uint(f64::from(c.command_number));
            w.write_var_uint(f64::from(c.tick_count));
        } else {
            let same = c.tick_count == prev.tick_count.wrapping_add(1);
            w.write_bit(same);
            if !same {
                w.write_var_int(f64::from(c.tick_count) - f64::from(prev.tick_count));
            }
        }
        write_fields(&mut w, c, &prev);
        prev = *c;
    }
    if w.byte_length() > INPUT_MAX_BYTES {
        return Err("input packet over the 512-byte cap");
    }
    Ok(w.to_bytes())
}

/// Unpacks a packet; `None` when malformed. Numbers past 32 bits are refused here, where the
/// TypeScript would carry them.
pub fn decode_input_packet(bytes: &[u8]) -> Option<InputPacket> {
    if bytes.len() < 4 || bytes.len() > INPUT_MAX_BYTES {
        return None;
    }
    let mut r = BitReader::new(bytes);
    if r.read_u8() != INPUT_TAG {
        return None;
    }
    let whole = |v: f64| (v >= f64::from(i32::MIN) && v <= f64::from(i32::MAX)).then_some(v as i32);
    let ack_tick = r.read_var_uint();
    let interp_ticks = f64::from(r.read_u8());
    let count = r.read_bits(2) as usize + 1;
    let mut cmds = Vec::with_capacity(count);
    let mut prev = UserCmd::default();
    for i in 0..count {
        let mut c = UserCmd::default();
        if i == 0 {
            c.command_number = whole(r.read_var_uint())?;
            c.tick_count = whole(r.read_var_uint())?;
        } else {
            c.command_number = prev.command_number.checked_add(1)?;
            let delta = if r.read_bit() { 1.0 } else { r.read_var_int() };
            c.tick_count = whole(f64::from(prev.tick_count) + delta)?;
        }
        read_fields(&mut r, &mut c, &prev);
        if r.overflowed {
            return None;
        }
        let a = c.view_angles;
        if !a.x.is_finite() || !a.y.is_finite() || !a.z.is_finite() {
            return None;
        }
        c.random_seed = command_seed(c.command_number);
        cmds.push(c);
        prev = c;
    }
    if r.overflowed || r.bits_left() >= 8 {
        return None;
    }
    Some(InputPacket { ack_tick, interp_ticks, cmds })
}
