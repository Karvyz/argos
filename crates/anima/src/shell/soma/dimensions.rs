use glam::Vec3;

pub(super) const SHOULDER_LENGTH: f32 = 2.86;
pub(super) const UPPER_LENGTH: f32 = 5.5;
pub(super) const LOWER_LENGTH: f32 = 6.68;
pub(super) const BODY_WIDTH: f32 = 5.;
pub(super) const BODY_LENGTH: f32 = 20.;
pub(super) const BASE_HEIGHT: f32 = 10.;

pub(super) const LEG_FR: Vec3 = Vec3::new(BODY_LENGTH / 2., 0., BODY_WIDTH / 2.);
pub(super) const LEG_FL: Vec3 = Vec3::new(BODY_LENGTH / 2., 0., -BODY_WIDTH / 2.);
pub(super) const LEG_BR: Vec3 = Vec3::new(-BODY_LENGTH / 2., 0., BODY_WIDTH / 2.);
pub(super) const LEG_BL: Vec3 = Vec3::new(-BODY_LENGTH / 2., 0., -BODY_WIDTH / 2.);

pub(super) const FEET_FR: Vec3 = Vec3::new(BODY_LENGTH / 2., 0., BODY_WIDTH / 2. + SHOULDER_LENGTH);
pub(super) const FEET_FL: Vec3 =
    Vec3::new(BODY_LENGTH / 2., 0., -BODY_WIDTH / 2. - SHOULDER_LENGTH);
pub(super) const FEET_BR: Vec3 =
    Vec3::new(-BODY_LENGTH / 2., 0., BODY_WIDTH / 2. + SHOULDER_LENGTH);
pub(super) const FEET_BL: Vec3 =
    Vec3::new(-BODY_LENGTH / 2., 0., -BODY_WIDTH / 2. - SHOULDER_LENGTH);
