// As armas: o clique esquerdo com uma arma na mao principal pede um tiro ao servidor, que confere tudo (a arma
// na mao, o intervalo e a municao), gasta a municao e dispara uma flecha. A flecha e um projetil de verdade do
// Minecraft: o motor cuida do voo, da gravidade, da colisao e do dano. Por enquanto e 1 flecha por tiro em todas
// as armas; as pelotas, a dispersao e o ritmo de cada arma entram depois.

use mod_api::*;
use std::sync::Mutex;

struct Gun {
    id: &'static str,
    // A municao que o tiro gasta (1 por tiro).
    ammo: &'static str,
    // O dano do mod original (data/scguns/guns/*.json).
    damage: f64,
}

static GUNS: [Gun; 5] = [
    Gun {
        id: "scguns:musket",
        ammo: "scguns:powder_and_ball",
        damage: 12.0,
    },
    Gun {
        id: "scguns:flintlock_pistol",
        ammo: "scguns:powder_and_ball",
        damage: 10.0,
    },
    Gun {
        id: "scguns:handcannon",
        ammo: "scguns:grapeshot",
        damage: 16.5,
    },
    Gun {
        id: "scguns:blunderbuss",
        ammo: "scguns:grapeshot",
        damage: 17.5,
    },
    Gun {
        id: "scguns:doublet",
        ammo: "scguns:grapeshot",
        damage: 16.5,
    },
];

// A velocidade da flecha em blocos por tick. O dano da flecha do Minecraft e velocidade x dano base, entao o
// dano base e o dano da arma dividido por ela.
const SPEED: f64 = 3.0;
// O intervalo entre tiros, em ticks (20 = 1 segundo).
const COOLDOWN_TICKS: i32 = 20;
// A flecha sai um pouco a frente dos olhos, para nao nascer dentro do jogador.
const MUZZLE: f64 = 0.8;

// A mensagem "atirar", do cliente para o servidor (o numero que ela leva nao e usado).
static FIRE: Mutex<Option<ToServer<VarInt>>> = Mutex::new(None);

pub fn keep(token: ToServer<VarInt>) {
    *FIRE.lock().unwrap() = Some(token);
}

fn gun_for(host: &dyn Host, stack: &ItemStack) -> Option<&'static Gun> {
    GUNS.iter().find(|gun| {
        Identifier::parse(gun.id)
            .ok()
            .and_then(|id| host.item_key(&id))
            == Some(stack.item())
    })
}

// O clique esquerdo no cliente. Com uma arma na mao principal ele nunca ataca nem quebra bloco: e cancelado, e
// um clique novo (nao a tecla segurada) pede o tiro ao servidor.
pub fn attack_key(
    host: &mut dyn ClientHost,
    event: &mut InteractionKeyMappingTriggeredEvent,
) -> Flow {
    if event.key != InteractionKey::Attack || event.hand != Hand::Main {
        return Flow::Continue;
    }
    let held = host
        .local_player()
        .and_then(|player| host.living(player.entity()))
        .and_then(|living| living.hand_item(host, Hand::Main));
    let Some(held) = held else {
        return Flow::Continue;
    };
    if gun_for(host, &held).is_none() {
        return Flow::Continue;
    }
    if event.attempt == InteractionAttempt::Press {
        if let Some(token) = FIRE.lock().unwrap().as_ref() {
            let _ = token.send(host, &VarInt(0));
        }
    }
    Flow::Cancel
}

// O pedido de tiro chegou ao servidor.
pub fn fire(cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|_| "sem jogador".to_string())?;
    let host = cx.server_host().map_err(|_| "sem servidor".to_string())?;
    shoot(host, player);
    Ok(())
}

// O servidor nao confia no cliente: a arma, a direcao, o intervalo e a municao saem do que ele mesmo ve.
fn shoot(host: &mut dyn ServerHost, player: PlayerRef) {
    let entity = player.entity();
    let Some(living) = host.living(entity) else {
        return;
    };
    let Some(held) = living.hand_item(host, Hand::Main) else {
        return;
    };
    let Some(gun) = gun_for(host, &held) else {
        return;
    };
    if player.has_item_cooldown(host, gun.id) != Some(false) {
        return;
    }
    let (Some(eye), Some(look), Some(level), Some(dimension)) = (
        entity.eye_position(host),
        entity.view_vector(host),
        player.level(host),
        player.dimension(host),
    ) else {
        return;
    };

    // A municao: no Criativo nao gasta; senao precisa de uma no inventario.
    let mut spent = None;
    if player.has_infinite_materials(host) != Some(true) {
        let ammo = Identifier::parse(gun.ammo)
            .ok()
            .and_then(|id| host.item_key(&id));
        spent = ammo.and_then(|key| {
            player
                .inventory_slots(host)?
                .into_iter()
                .find(|(_, stack)| stack.item() == key)
        });
        if spent.is_none() {
            // Sem municao: so o clique da arma vazia.
            let _ = level.play_sound(
                host,
                "minecraft:block.dispenser.fail",
                eye,
                SoundSource::Players,
                0.6,
                1.4,
            );
            return;
        }
    }

    // A flecha: nasce a frente dos olhos, com a velocidade na direcao do olhar. O dono e o dano base ficam
    // por conta do motor, e ela nao pode ser recolhida (ninguem fabrica flechas atirando).
    let pos = [
        eye[0] + look[0] * MUZZLE,
        eye[1] - 0.1 + look[1] * MUZZLE,
        eye[2] + look[2] * MUZZLE,
    ];
    let Some(id) = host.summon(
        &dimension.to_string(),
        "minecraft:arrow",
        pos,
        Compound::new(),
    ) else {
        return;
    };
    let Some(arrow) = host.entity(id) else {
        return;
    };
    let Some(projectile) = host.projectile(arrow) else {
        return;
    };
    let _ = arrow.set_velocity(
        host,
        [look[0] * SPEED, look[1] * SPEED, look[2] * SPEED],
    );
    let _ = projectile.set_owner(host, Some(entity));
    let _ = projectile.set_base_damage(host, gun.damage / SPEED);
    let _ = projectile.set_pickup(host, ArrowPickup::Disallowed);

    // So depois do tiro sair e que a municao e gasta.
    if let Some((slot, stack)) = spent {
        let _ = player.set_inventory_slot(host, slot, stack.shrink(1));
    }
    let _ = player.set_item_cooldown(host, gun.id, COOLDOWN_TICKS);
    let _ = level.play_sound(
        host,
        "minecraft:entity.firework_rocket.blast",
        eye,
        SoundSource::Players,
        1.0,
        1.0,
    );
}
