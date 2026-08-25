use std::time::Duration;

use synapse::{MotorCommand, Publisher, Synapse, topics::MotorCommands};
use tokio::{
    sync::mpsc,
    time::{MissedTickBehavior, interval},
};

use crate::{action::Action, shell::soma::Soma};

mod soma;

pub struct Shell {
    motors: Publisher<MotorCommands>,
    soma: Soma,
    rx: mpsc::Receiver<Action>,
}

impl Shell {
    pub async fn new(rx: mpsc::Receiver<Action>, synapse: Synapse) -> Self {
        let motors = synapse.publisher::<MotorCommands>().await.unwrap();

        Shell {
            motors,
            soma: Soma::new(),
            rx,
        }
    }

    pub async fn run(&mut self) {
        let mut timer = interval(Duration::from_millis(200));
        timer.set_missed_tick_behavior(MissedTickBehavior::Skip);

        // let mut i: f32 = 0.;
        // let mut k = 0;

        self.soma.update();
        // println!("{:?}", self.soma);
        // let position = self.soma.position;
        // let rot = self.soma.rotation;

        // let feetpos = self.soma.feets[0];

        loop {
            timer.tick().await;

            let angles = self.soma.angles.map(|(_, angle)| angle);
            self.motors.send(MotorCommand { angles }).await.unwrap();
            // println!("{imu:?}");
            // let offset = Vec3::X * (i/*  + PI / 2. */).cos() + Vec3::Z * i.sin();
            // println!("offset: {offset}");
            // self.soma.position = position + offset;
            //

            self.soma.update();
            // println!("{:?}", self.soma);
            // i += 0.1;
            // k = (k + 1) % 4;
            match self.rx.try_recv() {
                Ok(a) => match a {
                    Action::Circle => (),
                    Action::Exit => break,
                },
                Err(_) => (),
            }
            // let duration = instant.elapsed();
            // println!("{duration:?}");
        }
    }
}
