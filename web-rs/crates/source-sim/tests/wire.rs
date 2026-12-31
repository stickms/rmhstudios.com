//! `net/bitbuf.test.ts` and `net/usercmd-codec.test.ts`.

use source_sim::constants::*;
use source_sim::net::bitbuf::*;
use source_sim::net::usercmd_codec::*;
use source_sim::random::UniformRandomStream;
use source_sim::types::UserCmd;
use source_sim::{Vec3, math::js};

#[test]
fn raw_bits_of_every_width() {
    let mut rng = UniformRandomStream::new(5);
    let mut w = BitWriter::new();
    let mut values = Vec::new();
    for _ in 0..2000 {
        let n = rng.random_int(1, 32) as u32;
        let v = if n == 32 {
            (rng.random_int(0, 0x7fff_ffff) as u32).wrapping_mul(2).wrapping_add(rng.random_int(0, 1) as u32)
        } else {
            rng.random_int(0, (1 << n.min(30)) - 1) as u32
        };
        values.push((v, n));
        w.write_bits(v, n);
    }
    let mut r = BitReader::new(w.view());
    for (v, n) in values {
        assert_eq!(r.read_bits(n), v);
    }
    assert!(!r.overflowed && r.bits_left() < 8);
}

#[test]
fn varints() {
    let us = [
        0.0,
        1.0,
        127.0,
        128.0,
        255.0,
        16383.0,
        16384.0,
        2147483648.0,
        4294967295.0,
        1099511627779.0,
        9007199254740991.0,
    ];
    let ss = [0.0, -1.0, 1.0, -64.0, 63.0, -65.0, 2147483647.0, -2147483648.0, 35184372088832.0, -35184372088832.0];
    let mut w = BitWriter::new();
    w.write_bit(true);
    us.iter().for_each(|&v| w.write_var_uint(v));
    ss.iter().for_each(|&v| w.write_var_int(v));
    let mut r = BitReader::new(w.view());
    r.read_bit();
    for v in us {
        assert_eq!(r.read_var_uint(), v);
    }
    for v in ss {
        assert_eq!(r.read_var_int(), v);
    }
    let mut one = BitWriter::new();
    one.write_var_uint(100.0);
    assert_eq!(one.byte_length(), 1);
}

#[test]
fn floats_and_angles() {
    let mut w = BitWriter::new();
    w.write_bits(5, 3);
    w.write_float32(1.1);
    w.write_float64(std::f64::consts::PI);
    w.write_quantized(0.3, 0.0, 1.0, 10);
    w.write_angle(-90.0, 8);
    w.write_angle(359.99, 16);
    w.write_angle(123.456, 16);
    let mut r = BitReader::new(w.view());
    assert_eq!(r.read_bits(3), 5);
    assert_eq!(r.read_float32(), js::fround(1.1));
    assert_eq!(r.read_float64(), std::f64::consts::PI);
    assert!((r.read_quantized(0.0, 1.0, 10) - 0.3).abs() < 5e-4);
    assert!((r.read_angle(8) + 90.0).abs() < 1e-6);
    assert!((r.read_angle(16) - quantize_angle(359.99, 16)).abs() < 1e-9);
    let a = r.read_angle(16);
    assert!((a - 123.456).abs() <= 360.0 / 65536.0);
    assert_eq!(a, quantize_angle(123.456, 16));
}

#[test]
fn coords() {
    let mut rng = UniformRandomStream::new(9);
    let mut vals = vec![0.0, 0.01, -0.01, 1.0, -1.0, 0.5, 15.97, -4095.25, 16383.9, 20000.0, -20000.0];
    vals.extend((0..500).map(|_| rng.random_float(-16000.0, 16000.0)));
    let mut w = BitWriter::new();
    let low = COORD_FRACTIONAL_BITS_MP_LOWPRECISION;
    vals.iter().for_each(|&v| w.write_coord(v, COORD_FRACTIONAL_BITS));
    vals.iter().for_each(|&v| w.write_coord(v, low));
    let mut r = BitReader::new(w.view());
    for (bits, tolerance) in [(COORD_FRACTIONAL_BITS, 1.0 / 64.0), (low, 1.0 / 16.0)] {
        for &v in &vals {
            let d = r.read_coord(bits);
            assert_eq!(d, quantize_coord(v, bits));
            if v.abs() < 16383.0 {
                assert!((d - v).abs() <= tolerance + 1e-9);
            }
        }
    }
    let mut z = BitWriter::new();
    z.write_coord(0.0, COORD_FRACTIONAL_BITS);
    assert_eq!(z.bit_length(), 2);
}

#[test]
fn normals() {
    let mut rng = UniformRandomStream::new(3);
    let mut w = BitWriter::new();
    let ns: Vec<Vec3> = (0..200)
        .map(|_| {
            let x = rng.random_float(-1.0, 1.0);
            let y = rng.random_float(-1.0, 1.0);
            let z = rng.random_float(-1.0, 1.0);
            let l = js::hypot(&[x, y, z]);
            Vec3::new(x / l, y / l, z / l)
        })
        .collect();
    ns.iter().for_each(|n| w.write_normal(n.x, n.y, n.z));
    let mut r = BitReader::new(w.view());
    for n in ns {
        let out = r.read_normal();
        assert!((out.x - n.x).abs() < 1e-3 && (out.y - n.y).abs() < 1e-3);
        assert!(js::sign(out.z) == js::sign(n.z) || n.z.abs() < 0.05);
        assert!((out.z - n.z).abs() < 0.05);
    }
}

#[test]
fn strings_and_bit_copies() {
    let mut w = BitWriter::new();
    w.write_bits(3, 2);
    w.write_string("Weapon_RocketLauncher.Single", 1024);
    w.write_string("Ünïcødé ✓ 漢字", 1024);
    w.write_string(&"x".repeat(50), 10);
    let mut r = BitReader::new(w.view());
    assert_eq!(r.read_bits(2), 3);
    assert_eq!(r.read_string(1024), "Weapon_RocketLauncher.Single");
    assert_eq!(r.read_string(1024), "Ünïcødé ✓ 漢字");
    assert_eq!(r.read_string(1024), "x".repeat(10));

    let mut src = BitWriter::new();
    (0..77).for_each(|i| src.write_bit(i % 3 == 0));
    let mut dst = BitWriter::new();
    dst.write_bits(1, 3);
    dst.write_bits_from(src.view(), src.bit_length());
    dst.write_bits(0x5a, 8);
    let mut r = BitReader::new(dst.view());
    assert_eq!(r.read_bits(3), 1);
    for i in 0..77 {
        assert_eq!(r.read_bit(), i % 3 == 0);
    }
    assert_eq!(r.read_bits(8), 0x5a);
}

#[test]
fn rollback_cap_and_truncation() {
    let mut w = BitWriter::with_limit(4);
    w.write_bits(0xabc, 12);
    let mark = w.mark();
    w.write_bits(0xffff, 16);
    assert!(!w.overflowed);
    w.write_bits(0xff, 8);
    assert!(w.overflowed);
    w.rollback(mark);
    assert!(!w.overflowed);
    assert_eq!(w.bit_length(), 12);
    w.write_bits(5, 4);
    let mut r = BitReader::new(w.view());
    assert_eq!((r.read_bits(12), r.read_bits(4), r.read_bits(8)), (0xabc, 5, 0));
    assert!(r.overflowed);

    let mut w = BitWriter::new();
    w.write_string("hello world", 1024);
    let mut r = BitReader::new(&w.view()[..4]);
    assert_eq!(r.read_string(1024), "");
    assert!(r.overflowed);
}

fn make_cmd(n: i32, rng: &mut UniformRandomStream) -> UserCmd {
    let mut c = UserCmd { command_number: n, tick_count: 1000 + n, ..UserCmd::default() };
    let x = rng.random_float(-89.0, 89.0);
    let y = rng.random_float(-180.0, 180.0);
    c.view_angles = Vec3::new(x, y, 0.0);
    c.forward_move = if rng.random_int(0, 2) != 0 { 450.0 } else { 0.0 };
    c.side_move = rng.random_float(-450.0, 450.0);
    let forward = if rng.random_int(0, 1) != 0 { IN_FORWARD } else { 0 };
    let jump = if rng.random_int(0, 5) == 0 { IN_JUMP } else { 0 };
    let attack = if rng.random_int(0, 3) == 0 { IN_ATTACK } else { 0 };
    c.buttons = forward | jump | attack;
    c.weapon_select = if rng.random_int(0, 10) == 0 { rng.random_int(1, 6) } else { 0 };
    canonicalize_user_cmd(&mut c);
    c
}

fn encode(ack: f64, interp: f64, cmds: Vec<UserCmd>) -> Result<Vec<u8>, &'static str> {
    encode_input_packet(&InputPacket { ack_tick: ack, interp_ticks: interp, cmds })
}

#[test]
fn commands_round_trip() {
    let mut rng = UniformRandomStream::new(11);
    let mut cmds: Vec<UserCmd> = (1..=4).map(|n| make_cmd(500 + n, &mut rng)).collect();
    cmds[2].tick_count += 3;
    let bytes = encode(12345.0, 4.0, cmds.clone()).unwrap();
    assert_eq!(u32::from(bytes[0]), INPUT_TAG);
    let p = decode_input_packet(&bytes).unwrap();
    assert_eq!((p.ack_tick, p.interp_ticks), (12345.0, 4.0));
    assert_eq!(p.cmds, cmds);
    assert!(p.cmds.iter().all(|c| c.random_seed == command_seed(c.command_number)));
}

/// Command numbers here are `i32`: a match would take a year to run out of them.
#[test]
fn far_below_the_cap() {
    let cmds: Vec<UserCmd> = (0..MAX_CMDS_PER_PACKET as i32)
        .map(|i| {
            let odd = i % 2 == 1;
            let f = f64::from(i);
            let mut c = UserCmd {
                command_number: i32::MAX - 4 + i,
                tick_count: (i % 2) * (i32::MAX - 1),
                view_angles: Vec3::new(89.123 - f, -179.5 + f, 3.3 * f),
                forward_move: if odd { 450.0 } else { -450.0 },
                side_move: if odd { -450.0 } else { 450.0 },
                up_move: if odd { 450.0 } else { -450.0 },
                buttons: u32::MAX - i as u32,
                weapon_select: 15 - i,
                random_seed: 0,
            };
            canonicalize_user_cmd(&mut c);
            c
        })
        .collect();
    let bytes = encode(2147483648.0, 255.0, cmds.clone()).unwrap();
    assert!(bytes.len() < INPUT_MAX_BYTES / 4);
    assert_eq!(decode_input_packet(&bytes).unwrap().cmds, cmds);
    let mut rng = UniformRandomStream::new(1);
    let steady = (1..=4)
        .map(|n| {
            let mut c = make_cmd(n, &mut rng);
            (c.buttons, c.side_move, c.forward_move, c.weapon_select) = (IN_FORWARD, 0.0, 450.0, 0);
            c
        })
        .collect();
    assert!(encode(10.0, 4.0, steady).unwrap().len() < 48);
}

#[test]
fn malformed_packets_and_clamps() {
    let mut rng = UniformRandomStream::new(2);
    let good = encode(1.0, 4.0, vec![make_cmd(1, &mut rng), make_cmd(2, &mut rng)]).unwrap();
    assert!(decode_input_packet(&[1, 2, 3]).is_none());
    let mut bad = good.clone();
    bad[0] = 0;
    assert!(decode_input_packet(&bad).is_none());
    assert!(decode_input_packet(&good[..good.len() - 3]).is_none());
    let mut padded = good.clone();
    padded.extend([0; 4]);
    assert!(decode_input_packet(&padded).is_none());
    assert!(decode_input_packet(&[0; 600]).is_none());
    assert!(encode(0.0, 0.0, Vec::new()).is_err());
    assert!(encode(0.0, 0.0, vec![make_cmd(1, &mut rng), make_cmd(5, &mut rng)]).is_err());

    let mut c = UserCmd {
        command_number: 1,
        forward_move: 9000.0,
        side_move: f64::NAN,
        view_angles: Vec3::new(f64::INFINITY, 10.123456789, 0.0),
        weapon_select: 99,
        ..UserCmd::default()
    };
    canonicalize_user_cmd(&mut c);
    assert_eq!((c.forward_move, c.side_move, c.view_angles.x, c.weapon_select), (450.0, 0.0, 0.0, 15));
    assert_eq!(c.view_angles.y, js::fround(10.123456789));
}

#[test]
fn every_command_survives_loss() {
    let mut rng = UniformRandomStream::new(77);
    let mut sent: Vec<UserCmd> = Vec::new();
    let mut received = std::collections::HashMap::new();
    let (mut last, mut burst) = (0, 0);
    for n in 1..=5000 {
        sent.push(make_cmd(n, &mut rng));
        let window = sent[sent.len().saturating_sub(MAX_CMDS_PER_PACKET)..].to_vec();
        let bytes = encode(f64::from(n), 4.0, window).unwrap();
        let forced = n % 1000 < 3 && n > 3;
        let lost = forced || (burst < 3 && rng.random_float(0.0, 1.0) < 0.02);
        burst = if lost { burst + 1 } else { 0 };
        if lost {
            continue;
        }
        for c in decode_input_packet(&bytes).unwrap().cmds {
            if c.command_number > last {
                received.insert(c.command_number, c);
                last = c.command_number;
            }
        }
    }
    for n in 1..=last {
        assert_eq!(received.get(&n), Some(&sent[n as usize - 1]), "cmd {n}");
    }
    assert!(last > 4990);
}
