use glam::{Quat, Vec3};
use xgo::Motor;

use self::dimensions::{
    BASE_HEIGHT, FEET_BL, FEET_BR, FEET_FL, FEET_FR, LEG_BL, LEG_BR, LEG_FL, LEG_FR,
};

mod dimensions;
mod fmt;
mod leg;
mod pose;

pub struct Soma {
    pub position: Vec3,
    rotation: Quat,
    legs: [Vec3; 4],
    pub feets: [Vec3; 4],
    rotated_feets: [Vec3; 4],
    pub angles: [(Motor, f32); 15],
}

impl Soma {
    pub fn new() -> Self {
        Soma {
            position: Vec3::new(0., BASE_HEIGHT, 0.),
            rotation: Quat::IDENTITY,
            legs: [Vec3::ZERO; 4],
            feets: [FEET_FL, FEET_FR, FEET_BL, FEET_BR],
            rotated_feets: [Vec3::ZERO; 4],
            angles: [(Motor::Claw, 0.); 15],
        }
    }

    pub fn update(&mut self) {
        self.legs[0] = self.position + self.rotation * LEG_FL;
        self.legs[1] = self.position + self.rotation * LEG_FR;
        self.legs[2] = self.position + self.rotation * LEG_BL;
        self.legs[3] = self.position + self.rotation * LEG_BR;

        for i in 0..4 {
            self.rotated_feets[i] = self.rotation * self.feets[i];
        }

        self.front_left();
        self.front_right();
        self.back_left();
        self.back_right();
    }

    fn front_left(&mut self) {
        let (x, y, z) = leg::solve(&self.legs[0], &self.rotated_feets[0], false);
        self.angles[0] = (Motor::ShoulderFL, x);
        self.angles[1] = (Motor::UpperLegFL, y);
        self.angles[2] = (Motor::LowerLegFL, z);
    }

    fn front_right(&mut self) {
        let (x, y, z) = leg::solve(&self.legs[1], &self.rotated_feets[1], false);
        self.angles[3] = (Motor::ShoulderFR, x);
        self.angles[4] = (Motor::UpperLegFR, y);
        self.angles[5] = (Motor::LowerLegFR, z);
    }

    fn back_left(&mut self) {
        let (x, y, z) = leg::solve(&self.legs[2], &self.rotated_feets[2], false);
        self.angles[6] = (Motor::ShoulderBL, x);
        self.angles[7] = (Motor::UpperLegBL, y);
        self.angles[8] = (Motor::LowerLegBL, z);
    }

    fn back_right(&mut self) {
        let (x, y, z) = leg::solve(&self.legs[3], &self.rotated_feets[3], false);
        self.angles[9] = (Motor::ShoulderBR, x);
        self.angles[10] = (Motor::UpperLegBR, y);
        self.angles[11] = (Motor::LowerLegBR, z);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilt_forward_lowers_front_of_body() {
        let mut soma = Soma::new();

        soma.tilt_forward(10.);
        soma.update();

        assert!(soma.legs[0].y < soma.legs[2].y);
        assert!(soma.legs[1].y < soma.legs[3].y);
    }

    #[test]
    fn tilt_right_lowers_right_side_of_body() {
        let mut soma = Soma::new();

        soma.tilt_right(10.);
        soma.update();

        assert!(soma.legs[1].y < soma.legs[0].y);
        assert!(soma.legs[3].y < soma.legs[2].y);
    }

    #[test]
    fn turn_left_rotates_front_toward_left_without_tilting() {
        let mut soma = Soma::new();

        soma.turn_left(10.);
        soma.update();

        let front_z = soma.legs[0].z + soma.legs[1].z;
        let back_z = soma.legs[2].z + soma.legs[3].z;
        assert!(front_z < back_z);
        assert!(
            soma.legs
                .iter()
                .all(|leg| (leg.y - BASE_HEIGHT).abs() < f32::EPSILON)
        );
    }

    #[test]
    fn tilt_forward_adds_to_existing_left_turn() {
        let mut soma = Soma::new();
        soma.turn_left(25.);
        let left_turn = soma.rotation;

        soma.tilt_forward(10.);

        let forward_tilt = Quat::from_rotation_z(-10_f32.to_radians());
        let expected = left_turn * forward_tilt;
        assert!(soma.rotation.abs_diff_eq(expected, f32::EPSILON));
    }

    #[test]
    fn level_restores_identity_rotation() {
        let mut soma = Soma::new();
        soma.rotation(10., -5., 0.);

        soma.level();

        assert_eq!(soma.rotation, Quat::IDENTITY);
    }
}
