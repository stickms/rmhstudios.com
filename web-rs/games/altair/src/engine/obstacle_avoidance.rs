//! `engine/obstacle-avoidance.ts`: repulsion and tangent steering around props, their boxes grown by the radius.

use super::spatial_hash::SpatialHash;
use super::tile_generator::{DestructibleProp, PROP_COLLISION_OFFSET_Y};

const LOOK_AHEAD: f64 = 60.0;
const REPULSION_STRENGTH: f64 = 80000.0;
const MIN_DISTANCE: f64 = 4.0;
const TANGENT_THRESHOLD: f64 = 0.7;

/// (vx, vy)
pub fn avoid_obstacles(
    x: f64,
    y: f64,
    radius: f64,
    desired_vx: f64,
    desired_vy: f64,
    speed: f64,
    prop_hash: &SpatialHash<DestructibleProp>,
) -> (f64, f64) {
    if speed < 0.1 {
        return (desired_vx, desired_vy);
    }

    let nearby = prop_hash.query(x, y, LOOK_AHEAD + radius);
    if nearby.is_empty() {
        return (desired_vx, desired_vy);
    }

    let mut rep_x = 0.0;
    let mut rep_y = 0.0;
    let mut closest_block_dist = f64::INFINITY;
    let mut block_nx = 0.0;
    let mut block_ny = 0.0;

    for prop in &nearby {
        let box_cx = prop.x;
        let box_cy = prop.y + PROP_COLLISION_OFFSET_Y;

        let half_w = prop.half_w + radius;
        let half_h = prop.half_h + radius;

        let closest_x = f64::max(box_cx - half_w, f64::min(x, box_cx + half_w));
        let closest_y = f64::max(box_cy - half_h, f64::min(y, box_cy + half_h));

        let dx = x - closest_x;
        let dy = y - closest_y;
        let mut dist = (dx * dx + dy * dy).sqrt();
        if dist < MIN_DISTANCE {
            dist = MIN_DISTANCE;
        }

        // Only repel when moving toward the obstacle.
        let to_prop_x = box_cx - x;
        let to_prop_y = box_cy - y;
        let dot = desired_vx * to_prop_x + desired_vy * to_prop_y;
        if dot <= 0.0 {
            continue;
        }

        let force = REPULSION_STRENGTH / (dist * dist);
        let nx = dx / dist;
        let ny = dy / dist;

        rep_x += nx * force;
        rep_y += ny * force;

        if dist < closest_block_dist {
            closest_block_dist = dist;
            block_nx = nx;
            block_ny = ny;
        }
    }

    let mut out_vx = desired_vx + rep_x;
    let mut out_vy = desired_vy + rep_y;

    // Repulsion against the desired direction (stuck on a wall): slide along it.
    let rep_mag = (rep_x * rep_x + rep_y * rep_y).sqrt();
    if rep_mag > 0.1 && closest_block_dist < LOOK_AHEAD {
        let d_mag = (desired_vx * desired_vx + desired_vy * desired_vy).sqrt();
        if d_mag > 0.1 {
            let d_nx = desired_vx / d_mag;
            let d_ny = desired_vy / d_mag;

            let oppose_dot = -(d_nx * block_nx + d_ny * block_ny);

            if oppose_dot > TANGENT_THRESHOLD {
                let tan_ax = -block_ny;
                let tan_ay = block_nx;
                let tan_bx = block_ny;
                let tan_by = -block_nx;

                let dot_a = tan_ax * desired_vx + tan_ay * desired_vy;
                let dot_b = tan_bx * desired_vx + tan_by * desired_vy;

                let tan_x = if dot_a >= dot_b { tan_ax } else { tan_bx };
                let tan_y = if dot_a >= dot_b { tan_ay } else { tan_by };

                let strength = oppose_dot * speed * 1.5;
                out_vx += tan_x * strength;
                out_vy += tan_y * strength;
            }
        }
    }

    // Keep the original speed.
    let out_speed = (out_vx * out_vx + out_vy * out_vy).sqrt();
    if out_speed > 0.1 {
        out_vx = (out_vx / out_speed) * speed;
        out_vy = (out_vy / out_speed) * speed;
    }

    (out_vx, out_vy)
}
