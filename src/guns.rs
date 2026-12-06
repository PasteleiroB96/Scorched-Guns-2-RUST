// As armas: o clique esquerdo com uma arma na mao principal pede um tiro ao servidor, que confere tudo (a arma
// na mao, o intervalo e a municao), gasta a municao e dispara uma flecha. A flecha e um projetil de verdade do
// Minecraft: o motor cuida do voo, da gravidade, da colisao e do dano. Por enquanto e 1 flecha por tiro em todas
// as armas; as pelotas, a dispersao e a recarga manual entram depois. A flecha quebra blocos frageis no caminho.

use mod_api::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

struct Gun {
    id: &'static str,
    // A municao que o tiro gasta (1 por tiro).
    ammo: &'static str,
    // O dano que o jogo original mostra na arma.
    damage: f64,
    // A durabilidade gasta por tiro. O total de cada arma fica no JSON do item (minecraft:max_damage).
    wear: i32,
    // O ritmo do mod original: o intervalo entre tiros do mesmo carregador (rate), quantos tiros ele leva
    // (maxAmmo) e o tempo da recarga (reloadTimer), tudo em ticks.
    rate: i32,
    magazine: u8,
    reload: i32,
}

static GUNS: [Gun; 5] = [
    Gun {
        id: "scguns:musket",
        ammo: "scguns:powder_and_ball",
        damage: 12.0,
        wear: 1,
        rate: 6,
        magazine: 1,
        reload: 50,
    },
    Gun {
        id: "scguns:flintlock_pistol",
        ammo: "scguns:powder_and_ball",
        damage: 10.0,
        wear: 1,
        rate: 6,
        magazine: 1,
        reload: 45,
    },
    Gun {
        id: "scguns:handcannon",
        ammo: "scguns:grapeshot",
        damage: 15.5,
        wear: 1,
        rate: 6,
        magazine: 1,
        reload: 45,
    },
    Gun {
        id: "scguns:blunderbuss",
        ammo: "scguns:grapeshot",
        damage: 17.0,
        wear: 1,
        rate: 6,
        magazine: 1,
        reload: 100,
    },
    Gun {
        id: "scguns:doublet",
        ammo: "scguns:grapeshot",
        damage: 16.0,
        wear: 1,
        rate: 16,
        magazine: 2,
        reload: 100,
    },
];

// A velocidade da flecha em blocos por tick. O dano da flecha do Minecraft e velocidade x dano base, entao o
// dano base e o dano da arma dividido por ela.
const SPEED: f64 = 3.0;
// A flecha sai um pouco a frente dos olhos, para nao nascer dentro do jogador.
const MUZZLE: f64 = 0.8;

// A flecha quebra blocos com dureza ate este valor (tocha 0, vidro 0,3, trilho 0,7), menos os da tag
// scguns:bullet_unbreakable (terra, areia, folhas, plantas...). Blocos que a flecha atravessa, como tochas e
// trilhos, so sao pegos porque o servidor confere o caminho dela a cada tick.
const MAX_HARDNESS: f32 = 0.7;
const BREAKABLE_EXCEPTIONS: &str = "scguns:bullet_unbreakable";
// Uma flecha deixa de ser acompanhada depois disto (em ticks) ou quando para.
const MAX_BULLET_AGE: u32 = 200;
// A distancia entre os pontos conferidos no caminho da flecha, em blocos.
const SWEEP_STEP: f64 = 0.5;

// Uma flecha de tiro que o servidor acompanha, para quebrar os blocos frageis por onde ela passa.
struct Bullet {
    id: u32,
    dimension: String,
    last: [f64; 3],
    age: u32,
}

static BULLETS: Mutex<Vec<Bullet>> = Mutex::new(Vec::new());

// Quantos tiros de cada carregador cada jogador ja deu com cada arma. O servidor so precisa disto para as armas
// de mais de um tiro (o Duplete): a ultima do carregador espera a recarga inteira.
static MAGAZINES: Mutex<BTreeMap<(u128, &'static str), u8>> = Mutex::new(BTreeMap::new());

// O tempo ate o proximo tiro, em ticks. As armas de 1 tiro precisam recarregar a cada disparo, entao esperam a
// recarga inteira (o `rate` de 6 ticks do original so vale entre tiros do mesmo carregador).
fn next_wait(player: u128, gun: &'static Gun) -> i32 {
    if gun.magazine <= 1 {
        return gun.reload;
    }
    let mut fired = MAGAZINES.lock().unwrap();
    let count = fired.entry((player, gun.id)).or_insert(0);
    *count += 1;
    if *count >= gun.magazine {
        *count = 0;
        gun.reload
    } else {
        gun.rate
    }
}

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
    let dimension = dimension.to_string();
    let Some(id) = host.summon(
        &dimension,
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

    BULLETS.lock().unwrap().push(Bullet {
        id,
        dimension,
        last: pos,
        age: 0,
    });

    // So depois do tiro sair e que a municao e gasta, e a arma se desgasta.
    if let Some((slot, stack)) = spent {
        let _ = player.set_inventory_slot(host, slot, stack.shrink(1));
    }
    let _ = living.hurt_and_break(host, EquipmentSlot::MainHand, gun.wear);
    let _ = player.set_item_cooldown(host, gun.id, next_wait(player.uuid(), gun));
    let _ = level.play_sound(
        host,
        "minecraft:entity.firework_rocket.blast",
        eye,
        SoundSource::Players,
        1.0,
        1.0,
    );
}

// O tick do servidor: cada flecha de tiro tem o caminho conferido, e os blocos frageis nele se quebram.
pub fn server_tick(host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
    if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
        return;
    }
    let mut bullets = std::mem::take(&mut *BULLETS.lock().unwrap());
    if bullets.is_empty() {
        return;
    }
    bullets.retain_mut(|bullet| follow(host, bullet));
    BULLETS.lock().unwrap().extend(bullets);
}

// Confere o que a flecha percorreu neste tick. Devolve se continua sendo acompanhada: nao quando ela some,
// para (cravada num bloco) ou fica velha.
fn follow(host: &mut dyn ServerHost, bullet: &mut Bullet) -> bool {
    bullet.age += 1;
    let Some(arrow) = host.entity(bullet.id) else {
        return false;
    };
    let Some(now) = arrow.position(host) else {
        return false;
    };
    let Some(level) = host.level(&bullet.dimension) else {
        return false;
    };
    let moved = distance(bullet.last, now);
    if moved > 0.0001 && moved < 64.0 {
        sweep(host, level, bullet.last, now);
    }
    bullet.last = now;
    moved > 0.0001 && bullet.age < MAX_BULLET_AGE
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (x, y, z) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    (x * x + y * y + z * z).sqrt()
}

// Confere os blocos ao longo do caminho, de SWEEP_STEP em SWEEP_STEP, e um pouco alem do fim: o bloco onde a
// flecha parou (vidro, Glowstone...) fica logo depois do ponto em que ela foi detida.
fn sweep(host: &mut dyn ServerHost, level: LevelRef, from: [f64; 3], to: [f64; 3]) {
    let length = distance(from, to);
    let dir = [
        (to[0] - from[0]) / length,
        (to[1] - from[1]) / length,
        (to[2] - from[2]) / length,
    ];
    let mut tested: Option<[i32; 3]> = None;
    let mut along = 0.0;
    loop {
        let reach = f64::min(along, length + 0.3);
        let pos = [
            (from[0] + dir[0] * reach).floor() as i32,
            (from[1] + dir[1] * reach).floor() as i32,
            (from[2] + dir[2] * reach).floor() as i32,
        ];
        if tested != Some(pos) {
            tested = Some(pos);
            break_if_fragile(host, level, pos);
        }
        if along >= length + 0.3 {
            break;
        }
        along += SWEEP_STEP;
    }
}

// Quebra o bloco se for fragil: nao e ar nem planta solta, a dureza e baixa e ele nao esta na tag de excecoes.
fn break_if_fragile(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    let Some(state) = level.block_state(host, pos) else {
        return;
    };
    {
        let facts = host.block_states();
        if facts.replaceable(state) != Some(false) {
            return;
        }
        match facts.destroy_speed(state) {
            Some(hardness) if (0.0..=MAX_HARDNESS).contains(&hardness) => {}
            _ => return,
        }
    }
    let Some(key) = level.block(host, pos) else {
        return;
    };
    // So quebra com certeza de que o bloco nao esta na lista de excecoes (se a tag nao estiver disponivel, nao quebra).
    if host.block_in_tag(key, BREAKABLE_EXCEPTIONS) != Some(false) {
        return;
    }
    let _ = level.destroy_block(host, pos, true, None, false);
}
