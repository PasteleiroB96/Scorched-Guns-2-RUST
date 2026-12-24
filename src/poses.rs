// A pose de apontar (terceira pessoa): o braco esticado, acompanhando a altura do olhar. A pose `spear` do jogo so
// aponta com lancas de verdade, entao o mod registra as suas: uma a cada 5 graus de inclinacao, porque o jogo diz
// qual e a entidade ao escolher a pose, mas nao ao aplicar os angulos.

use crate::locks::MutexExt;
use crate::{animation, guns};
use mod_api::*;
use std::sync::Mutex;

const STEP: f32 = 5.0;
// De -90 (olhando para cima) a 90 graus.
const STEPS: usize = 37;

static POSES: Mutex<Vec<CustomArmPose>> = Mutex::new(Vec::new());

pub fn register(registrar: &mut dyn Registrar) {
    let mut poses = POSES.guard();
    poses.clear();
    for step in 0..STEPS {
        poses.push(registrar.register_arm_pose(&format!("scguns:point_{step}"), false, false));
    }
}

// A pose da mao que segura uma arma cujo modelo pede `"pose": "point"`.
pub fn choose(host: &dyn ClientHost, event: &mut GetArmPoseEvent<'_>) -> Option<ArmPose> {
    let gun = guns::gun_id(host, event.stack)?;
    if !animation::points_arm(&gun) {
        return None;
    }
    let pitch = host.entity(event.entity_id)?.rotation(host)?[1];
    let step = ((pitch.clamp(-90.0, 90.0) + 90.0) / STEP).round() as usize;
    POSES.guard().get(step).copied().map(ArmPose::Custom)
}

pub fn apply(event: &mut ArmPoseTransformEvent<'_>) {
    let Some(step) = POSES.guard().iter().position(|pose| *pose == event.pose) else {
        return;
    };
    let pitch = (step as f32 * STEP - 90.0).to_radians();
    // Um quarto de volta leva o braco para a frente; o pequeno giro traz a mao para o meio, como na mira do arco.
    let lift = pitch - std::f32::consts::FRAC_PI_2;
    if event.right_arm {
        event.angles.right = [lift, -0.1, 0.0];
    } else {
        event.angles.left = [lift, 0.1, 0.0];
    }
}
