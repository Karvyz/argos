use glam::Quat;

use super::Soma;

impl Soma {
    pub fn rotation(&mut self, pitch: f32, roll: f32, yaw: f32) {
        let qpitch = Quat::from_rotation_z(-pitch.to_radians());
        let qroll = Quat::from_rotation_x(roll.to_radians());
        let qyaw = Quat::from_rotation_y(yaw.to_radians());
        self.rotation = qyaw * qpitch * qroll;
    }

    pub fn rotate(&mut self, pitch: f32, roll: f32, yaw: f32) {
        let qpitch = Quat::from_rotation_z(-pitch.to_radians());
        let qroll = Quat::from_rotation_x(roll.to_radians());
        let qyaw = Quat::from_rotation_y(yaw.to_radians());
        self.rotation = (self.rotation * qyaw * qpitch * qroll).normalize();
    }

    pub fn tilt_forward(&mut self, degrees: f32) {
        self.rotate(degrees, 0., 0.);
    }

    pub fn tilt_backward(&mut self, degrees: f32) {
        self.rotate(-degrees, 0., 0.);
    }

    pub fn tilt_left(&mut self, degrees: f32) {
        self.rotate(0., -degrees, 0.);
    }

    pub fn tilt_right(&mut self, degrees: f32) {
        self.rotate(0., degrees, 0.);
    }

    pub fn turn_left(&mut self, degrees: f32) {
        self.rotate(0., 0., degrees);
    }

    pub fn turn_right(&mut self, degrees: f32) {
        self.rotate(0., 0., -degrees);
    }

    pub fn level(&mut self) {
        self.rotation = Quat::IDENTITY;
    }
}
