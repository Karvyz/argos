use glam::Vec3;

use super::dimensions::{LOWER_LENGTH, SHOULDER_LENGTH, UPPER_LENGTH};

/// Inverse kinematics for one leg: returns (shoulder, upper, lower) angles in degrees.
pub(super) fn solve(origin: &Vec3, objective: &Vec3, debug: bool) -> (f32, f32, f32) {
    let dx = objective.x - origin.x;
    let dy = origin.y - objective.y;
    let dz = objective.z - origin.z;

    let dyz = (dy * dy + dz * dz).sqrt();
    let a = ((dyz * dyz + dy * dy - dz * dz) / (2. * dyz * dy)).acos();

    let leg_length = (dyz * dyz - SHOULDER_LENGTH * SHOULDER_LENGTH).sqrt();
    let b = ((SHOULDER_LENGTH * SHOULDER_LENGTH + dyz * dyz - leg_length * leg_length)
        / (2. * SHOULDER_LENGTH * dyz))
        .acos();
    let shoulder = (a.to_degrees() + b.to_degrees()) - 90.;
    let dd = (leg_length * leg_length + dx * dx).sqrt(); //2*dp*e*cos(90 deg) = 0
    let j = ((leg_length * leg_length + dd * dd - dx * dx) / (2. * dd * leg_length)).acos();
    let j = match dx > 0. {
        true => -j,
        false => j,
    };

    let k = ((dd * dd + UPPER_LENGTH * UPPER_LENGTH - LOWER_LENGTH * LOWER_LENGTH)
        / (2. * UPPER_LENGTH * dd))
        .acos();

    let lower = ((UPPER_LENGTH * UPPER_LENGTH + LOWER_LENGTH * LOWER_LENGTH - dd * dd)
        / (2. * UPPER_LENGTH * LOWER_LENGTH))
        .acos()
        .to_degrees()
        - 90.;
    let upper = k.to_degrees() + j.to_degrees();

    if debug {
        println!("--- leg debug ---");
        println!(
            "  origin:    ({:>8.3}, {:>8.3}, {:>8.3})",
            origin.x, origin.y, origin.z
        );
        println!(
            "  objective: ({:>8.3}, {:>8.3}, {:>8.3})",
            objective.x, objective.y, objective.z
        );
        println!("  dx={:.3}  dy={:.3}  dz={:.3}", dx, dy, dz);
        println!("  dyz={:.3}", dyz);
        println!(
            "  a={:.3}°  b={:.3}°  shoulder={:.3}°",
            a.to_degrees(),
            b.to_degrees(),
            shoulder
        );
        println!("  leg_length={:.3}  dd={:.3}", leg_length, dd);
        println!(
            "  j={:.3}°  k={:.3}°  upper={:.3}°",
            j.to_degrees(),
            k.to_degrees(),
            upper
        );
        println!("  lower={:.3}°", lower);
        println!("---");
    }

    (shoulder, upper, lower)
}
