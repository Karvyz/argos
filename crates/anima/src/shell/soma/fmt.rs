use glam::{Quat, Vec3};

use super::Soma;

impl std::fmt::Debug for Soma {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fn fmt_vec3(v: &Vec3) -> String {
            format!("({:>8.3}, {:>8.3}, {:>8.3})", v.x, v.y, v.z)
        }

        fn fmt_quat(q: &Quat) -> String {
            format!("({:>8.3}, {:>8.3}, {:>8.3}, {:>8.3})", q.x, q.y, q.z, q.w)
        }

        fn fmt_angle(a: f32) -> String {
            format!("{:>+7.2}°", a)
        }

        writeln!(f, "Soma: ")?;
        writeln!(f, "position:\t{}", fmt_vec3(&self.position))?;
        writeln!(f, "rotation:\t{}", fmt_quat(&self.rotation))?;
        writeln!(
            f,
            "legs:\nFL\t{}\nFR\t{}\nBL\t{}\nBR\t{}",
            fmt_vec3(&self.legs[0]),
            fmt_vec3(&self.legs[1]),
            fmt_vec3(&self.legs[2]),
            fmt_vec3(&self.legs[3]),
        )?;
        writeln!(
            f,
            "feets:\nFL\t{}\nFR\t{}\nBL\t{}\nBR\t{}",
            fmt_vec3(&self.feets[0]),
            fmt_vec3(&self.feets[1]),
            fmt_vec3(&self.feets[2]),
            fmt_vec3(&self.feets[3]),
        )?;
        writeln!(
            f,
            "rotated feets:\nFL\t{}\nFR\t{}\nBL\t{}\nBR\t{}",
            fmt_vec3(&self.rotated_feets[0]),
            fmt_vec3(&self.rotated_feets[1]),
            fmt_vec3(&self.rotated_feets[2]),
            fmt_vec3(&self.rotated_feets[3]),
        )?;
        writeln!(f, "angles:")?;
        for (i, chunk) in self.angles.chunks(3).enumerate() {
            let leg_label = match i {
                0 => "FL",
                1 => "FR",
                2 => "BL",
                3 => "BR",
                _ => "??",
            };
            writeln!(
                f,
                "{}\tshoulder={}\tupper={}\tlower={}",
                leg_label,
                fmt_angle(chunk[0].1),
                fmt_angle(chunk[1].1),
                fmt_angle(chunk[2].1),
            )?;
        }
        write!(f, "}}")?;
        Ok(())
    }
}
