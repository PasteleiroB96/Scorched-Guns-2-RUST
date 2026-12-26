// What a bullet does to some blocks: releases bees and bone meal, forces iron doors. Linked to: guns (`fly`,
// `break_if_fragile`), tag `scguns:bullet_forced_doors`.

use super::*;

const FORCED_DOORS: &str = "scguns:bullet_forced_doors";
// Quanto tempo as abelhas soltas ficam bravas (ticks).
const ANGER_TICKS: i64 = 600;

// O que um bloco guarda, lido antes de ele quebrar.
pub(super) struct Contents {
    bees: Vec<Compound>,
    bone_meal: bool,
}

pub(super) fn contents(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Contents {
    let data = host
        .block_entity(level, pos)
        .and_then(|block_entity| block_entity.data(host));
    let mut bees = Vec::new();
    if let Some(Tag::List(stored)) = data.as_ref().and_then(|data| data.get(&"bees".into())) {
        for bee in stored {
            if let Tag::Compound(bee) = bee {
                if let Some(Tag::Compound(entity)) = bee.get(&"entity_data".into()) {
                    bees.push(entity.clone());
                }
            }
        }
    }
    // So a composteira pronta (nivel 8) tem um item dentro.
    let bone_meal = level.block_property(host, pos, "level").as_deref() == Some("8")
        && level.block_property(host, pos, "honey_level").is_none();
    Contents { bees, bone_meal }
}

// Depois de o bloco quebrar: solta o que havia nele. As abelhas saem bravas com quem atirou.
pub(super) fn release(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    contents: Contents,
    dimension: &str,
    shooter: u128,
) {
    let at = [
        f64::from(pos[0]) + 0.5,
        f64::from(pos[1]) + 0.2,
        f64::from(pos[2]) + 0.5,
    ];
    if contents.bone_meal {
        let mut item = Compound::new();
        item.insert("id".into(), Tag::String("minecraft:bone_meal".into()));
        item.insert("count".into(), Tag::Int(1));
        let mut data = Compound::new();
        data.insert("Item".into(), Tag::Compound(item));
        let _ = host.summon("minecraft:item", dimension, at, data);
    }
    if contents.bees.is_empty() {
        return;
    }
    let angry_until = level.game_time(host).unwrap_or(0) + ANGER_TICKS;
    let target = host.player(shooter).map(|player| player.entity());
    for mut data in contents.bees {
        data.insert("anger_end_time".into(), Tag::Long(angry_until));
        let parts = std::array::from_fn::<i32, 4, _>(|part| (shooter >> (96 - 32 * part)) as i32);
        data.insert("angry_at".into(), Tag::IntArray(parts.to_vec()));
        let bee = host
            .summon("minecraft:bee", dimension, at, data)
            .and_then(|id| host.entity(id))
            .or_else(|| level.spawn_mob(host, "minecraft:bee", at, SpawnReason::Triggered));
        let Some(mob) = bee.and_then(|bee| host.mob(bee)) else {
            continue;
        };
        if let Some(living) = target.and_then(|target| host.living(target)) {
            let _ = mob.set_target(host, Some(living));
        }
    }
}

// Uma arma pesada contra uma porta de ferro, "aberta" ou "fechada" para o jogo (o que vale e de que lado do bloco a
// folha esta): no sentido em que ela gira, ela vai; contra o batente, quebra. Devolve se a porta foi atingida assim.
pub(super) fn force_door(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    velocity: [f64; 3],
) -> bool {
    let Some(key) = level.block(host, pos) else {
        return false;
    };
    if host.block_in_tag(key, FORCED_DOORS) != Some(true) {
        return false;
    }
    let facing = match level.block_property(host, pos, "facing").as_deref() {
        Some("north") => [0.0, -1.0],
        Some("south") => [0.0, 1.0],
        Some("west") => [-1.0, 0.0],
        Some("east") => [1.0, 0.0],
        _ => return false,
    };
    let open = level.block_property(host, pos, "open").as_deref() == Some("true");
    let right = level.block_property(host, pos, "hinge").as_deref() == Some("right");
    // O lado das dobradicas: a direita de quem olha para `facing`, ou a esquerda.
    let turn = if right { 1.0 } else { -1.0 };
    let hinge = [-facing[1] * turn, facing[0] * turn];
    // O sentido do empurrao que move a folha: fechada, para o `facing`; aberta, para longe das dobradicas.
    let swing = if open {
        [-hinge[0], -hinge[1]]
    } else {
        facing
    };
    let along = velocity[0] * swing[0] + velocity[2] * swing[1];
    let speed = velocity.iter().map(|value| value * value).sum::<f64>().sqrt();
    // Um tiro de raspao, na quina da folha, nao move nem quebra.
    if along.abs() < speed * 0.2 {
        return false;
    }
    let upper = level.block_property(host, pos, "half").as_deref() == Some("upper");
    let lower = [pos[0], pos[1] - i32::from(upper), pos[2]];
    let center = [
        f64::from(pos[0]) + 0.5,
        f64::from(pos[1]) + 0.5,
        f64::from(pos[2]) + 0.5,
    ];
    let sound = if along > 0.0 {
        let state = if open { "false" } else { "true" };
        for half in [lower, [lower[0], lower[1] + 1, lower[2]]] {
            let _ = host.set_block_property(half, "open", state);
        }
        if open {
            "minecraft:block.iron_door.close"
        } else {
            "minecraft:block.iron_door.open"
        }
    } else {
        let _ = level.destroy_block(host, lower, true, None, false);
        "minecraft:entity.zombie.break_wooden_door"
    };
    let _ = level.play_sound(host, sound, center, SoundSource::Blocks, 1.0, 0.9);
    true
}
