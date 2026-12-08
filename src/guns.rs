// As armas: o clique esquerdo com uma arma na mao principal pede um tiro ao servidor, que confere tudo (a arma
// na mao, o intervalo e a municao), gasta a municao e dispara uma flecha. A flecha e um projetil de verdade do
// Minecraft: o motor cuida do voo, da gravidade, da colisao e do dano. Por enquanto e 1 flecha por tiro em todas
// as armas; as pelotas e a dispersao entram depois. A arma leva a municao carregada dentro dela (custom_data.loaded)
// e a tecla de recarga a enche com a do inventario. A flecha quebra blocos frageis no caminho.

use mod_api::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering as AtomicOrdering};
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
    // Quantas flechas saem por tiro (as pelotas) e a dispersao delas, em graus: os valores do mod original. O dano
    // da arma e o total do tiro, dividido entre as pelotas. As armas de 1 flecha tem 1 pelota e nenhuma dispersao.
    pellets: u8,
    spread: f64,
    // A velocidade inicial da bala em blocos por tick e quantos ticks ela dura (speed e life do mod original).
    speed: f64,
    life: u32,
    // A queda do dano com a distancia ate onde atirou: ate `falloff_start` blocos o dano e inteiro, dai cai em linha
    // reta ate `falloff_end` blocos e ali fica com `falloff_min` do dano (o mod original: damageFalloff*, com as distancias 25% maiores; la a queda e em linha reta, aqui e curva).
    falloff_start: f64,
    falloff_end: f64,
    falloff_min: f64,
    // Quanto o campo de visao fecha ao mirar (1.0 nao muda nada, menos que isso aproxima a imagem).
    aim_zoom: f32,
    // O recuo da camera a cada tiro, em graus: quanto ela sobe e o desvio maximo para o lado.
    recoil_up: f32,
    recoil_side: f32,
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
        pellets: 1,
        spread: 0.0,
        speed: 7.0,
        life: 40,
        falloff_start: 35.0,
        falloff_end: 81.25,
        falloff_min: 0.75,
        aim_zoom: 0.6,
        recoil_up: 6.75,
        recoil_side: 0.75,
    },
    Gun {
        id: "scguns:flintlock_pistol",
        ammo: "scguns:powder_and_ball",
        damage: 10.0,
        wear: 1,
        rate: 6,
        magazine: 1,
        reload: 45,
        pellets: 1,
        spread: 0.0,
        speed: 4.0,
        life: 50,
        falloff_start: 15.0,
        falloff_end: 37.5,
        falloff_min: 0.45,
        aim_zoom: 0.8,
        recoil_up: 3.75,
        recoil_side: 0.6,
    },
    Gun {
        id: "scguns:handcannon",
        ammo: "scguns:grapeshot",
        damage: 15.5,
        wear: 1,
        rate: 6,
        magazine: 1,
        reload: 45,
        pellets: 18,
        spread: 6.0,
        speed: 5.0,
        life: 28,
        falloff_start: 5.0,
        falloff_end: 15.0,
        falloff_min: 0.2,
        aim_zoom: 0.9,
        recoil_up: 8.25,
        recoil_side: 1.05,
    },
    Gun {
        id: "scguns:blunderbuss",
        ammo: "scguns:grapeshot",
        damage: 17.0,
        wear: 1,
        rate: 6,
        magazine: 1,
        reload: 100,
        pellets: 25,
        spread: 3.5,
        speed: 5.0,
        life: 35,
        falloff_start: 7.5,
        falloff_end: 22.5,
        falloff_min: 0.3,
        aim_zoom: 0.9,
        recoil_up: 9.75,
        recoil_side: 1.2,
    },
    Gun {
        id: "scguns:doublet",
        ammo: "scguns:grapeshot",
        damage: 16.0,
        wear: 1,
        rate: 16,
        magazine: 2,
        reload: 100,
        pellets: 18,
        spread: 6.0,
        speed: 5.0,
        life: 35,
        falloff_start: 7.5,
        falloff_end: 20.0,
        falloff_min: 0.2,
        aim_zoom: 0.9,
        recoil_up: 9.0,
        recoil_side: 1.05,
    },
];

// O dano da flecha do Minecraft e velocidade x dano base, entao o dano base e o dano da arma dividido pela
// velocidade da arma. A gravidade da flecha fica ligada: a bala cai aos poucos e as armas nao alcancam longe.
// O maximo de flechas por tiro, por seguranca.
const MAX_PELLETS: u8 = 32;

// Mirando, a dispersao das pelotas fica esta parte do que seria.
const AIM_SPREAD: f64 = 0.5;
// A flecha sai um pouco a frente dos olhos, para nao nascer dentro do jogador.
const MUZZLE: f64 = 0.8;

// A flecha quebra blocos com dureza ate este valor (tocha 0, vidro 0,3, trilho 0,7), menos os da tag
// scguns:bullet_unbreakable (terra, areia, folhas, plantas...). Blocos que a flecha atravessa, como tochas e
// trilhos, so sao pegos porque o servidor confere o caminho dela a cada tick.
const MAX_HARDNESS: f32 = 0.7;
const BREAKABLE_EXCEPTIONS: &str = "scguns:bullet_unbreakable";
// A distancia entre os pontos conferidos no caminho da flecha, em blocos.
const SWEEP_STEP: f64 = 0.5;

// Uma flecha de tiro que o servidor acompanha, para quebrar os blocos frageis por onde ela passa.
struct Bullet {
    id: u32,
    dimension: String,
    gun: &'static Gun,
    // De onde a bala saiu, para a queda do dano com a distancia.
    origin: [f64; 3],
    last: [f64; 3],
    age: u32,
    // O dano que esta bala causa a uma criatura de perto (o total do tiro dividido entre as pelotas).
    damage: f32,
    // Se a bala ja feriu alguem: no fim do tick ela some.
    spent: bool,
}

static BULLETS: Mutex<Vec<Bullet>> = Mutex::new(Vec::new());

// Uma recarga em andamento: ela vale enquanto o jogador segura a mesma arma no mesmo espaco.
struct Reload {
    player: u128,
    gun: &'static Gun,
    slot: usize,
    left: i32,
}

static RELOADS: Mutex<Vec<Reload>> = Mutex::new(Vec::new());

const MOD_ID: &str = "scguns";
// O id da tecla de recarregar (registrada em lib.rs).
const RELOAD_KEY: &str = "reload";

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

// A mensagem "atirar", do cliente para o servidor. O numero que ela leva diz se o jogador estava mirando (1) ou nao (0).
static FIRE: Mutex<Option<ToServer<VarInt>>> = Mutex::new(None);

// A mensagem "recarregar", do cliente para o servidor.
static RELOAD: Mutex<Option<ToServer<VarInt>>> = Mutex::new(None);

pub fn keep(fire: ToServer<VarInt>) {
    *FIRE.lock().unwrap() = Some(fire);
}

// A mensagem "recuo", do servidor para o cliente: o numero e (arma x 2 + 1 se estava mirando).
static RECOIL_MSG: Mutex<Option<ToClient<VarInt>>> = Mutex::new(None);

pub fn keep_recoil(recoil: ToClient<VarInt>) {
    *RECOIL_MSG.lock().unwrap() = Some(recoil);
}

pub fn keep_reload(reload: ToServer<VarInt>) {
    *RELOAD.lock().unwrap() = Some(reload);
}

fn gun_for(host: &dyn Host, stack: &ItemStack) -> Option<&'static Gun> {
    GUNS.iter().find(|gun| {
        Identifier::parse(gun.id)
            .ok()
            .and_then(|id| host.item_key(&id))
            == Some(stack.item())
    })
}

// A arma que o jogador segura na mao principal (no cliente), se for uma das nossas.
fn held_gun(host: &dyn ClientHost) -> Option<&'static Gun> {
    let held = host
        .local_player()
        .and_then(|player| host.living(player.entity()))
        .and_then(|living| living.hand_item(host, Hand::Main))?;
    gun_for(host, &held)
}

// Se o jogador esta mirando: o botao de usar (o direito) segurado, sem tela aberta, com uma de nossas armas na mao
// principal. Devolve a arma.
fn aiming(host: &dyn ClientHost) -> Option<&'static Gun> {
    if !host.playing() {
        return None;
    }
    let down = matches!(host.mapping("key.use"), Ok(Some(mapping)) if mapping.down);
    if !down {
        return None;
    }
    held_gun(host)
}

// O campo de visao ao mirar: fecha pela quantidade da arma. O jogo ja suaviza a troca (entrar e sair da mira).
pub fn compute_fov_modifier(host: &dyn ClientHost, event: &mut ComputeFovModifierEvent<'_>) {
    if let Some(gun) = aiming(host) {
        event.modifier *= gun.aim_zoom;
    }
}

// O recuo da camera, no cliente: quantos graus ainda faltam subir, virar de lado e voltar.
struct Recoil {
    rise: f32,
    side: f32,
    recover: f32,
    // Quantos ticks a camera ainda fica levantada antes de comecar a descer.
    hold: u32,
}

static RECOIL: Mutex<Recoil> = Mutex::new(Recoil {
    rise: 0.0,
    side: 0.0,
    recover: 0.0,
    hold: 0,
});

// Que parte do que falta subir (e virar de lado) a camera cobre a cada tick.
const RECOIL_CLIMB: f32 = 0.75;

// O tempo (em ticks) que a camera fica levantada no alto do recuo, antes de descer. Cada tiro novo comeca a espera
// de novo, entao uma rajada continua subindo.
const RECOIL_HOLD: u32 = 2;

// Quando faltam menos graus que isto para subir (ou para descer), a camera termina o movimento de uma vez, sem o
// rastro lento do fim.
const RECOIL_SNAP: f32 = 0.25;

// Que parte da subida volta sozinha depois do tiro (o resto fica: uma rajada faz a mira derivar para cima).
const RECOIL_RECOVER: f32 = 0.5;

// Mirando, o recuo fica esta parte do que seria.
const AIM_RECOIL: f32 = 0.5;

// O servidor avisou que o tiro saiu: soma o recuo da arma ao que ja falta aplicar.
pub fn recoiled(value: i32) -> Result<(), String> {
    let aiming = value & 1 != 0;
    let Some(gun) = usize::try_from(value >> 1).ok().and_then(|index| GUNS.get(index)) else {
        return Ok(());
    };
    let scale = if aiming { AIM_RECOIL } else { 1.0 };
    let side = (random() as f32 * 2.0 - 1.0) * gun.recoil_side * scale;
    let mut recoil = RECOIL.lock().unwrap();
    recoil.rise += gun.recoil_up * scale;
    recoil.recover += gun.recoil_up * scale * RECOIL_RECOVER;
    recoil.side += side;
    recoil.hold = RECOIL_HOLD;
    *KICK.lock().unwrap() = Some(Kick {
        start: CLIENT_TICKS.load(AtomicOrdering::Relaxed),
        back: gun.recoil_up * scale * KICK_BACK_PER_DEGREE,
        tilt: gun.recoil_up * scale * KICK_TILT_PER_DEGREE,
    });
    Ok(())
}

// Um passo do recuo por tick: a camera sobe (RECOIL_CLIMB do que falta a cada tick, e o fim de uma vez), fica levantada
// por RECOIL_HOLD ticks e so entao uma parte volta (um quarto do que falta a cada tick). Vira de lado do mesmo jeito
// que sobe. No Minecraft o angulo vertical negativo e olhar para cima.
fn apply_recoil(host: &mut dyn ClientHost) {
    let (pitch_by, yaw_by) = {
        let mut recoil = RECOIL.lock().unwrap();
        let mut pitch = 0.0_f32;
        if recoil.rise > RECOIL_SNAP {
            let step = recoil.rise * RECOIL_CLIMB;
            recoil.rise -= step;
            pitch -= step;
        } else if recoil.rise > 0.0 {
            pitch -= recoil.rise;
            recoil.rise = 0.0;
        } else if recoil.hold > 0 {
            recoil.hold -= 1;
        } else if recoil.recover > RECOIL_SNAP {
            let step = recoil.recover * 0.25;
            recoil.recover -= step;
            pitch += step;
        } else {
            pitch += recoil.recover;
            recoil.recover = 0.0;
        }
        let yaw = if recoil.side.abs() > 0.01 {
            let step = recoil.side * RECOIL_CLIMB;
            recoil.side -= step;
            step
        } else {
            recoil.side = 0.0;
            0.0
        };
        (pitch, yaw)
    };
    if pitch_by == 0.0 && yaw_by == 0.0 {
        return;
    }
    // O angulo atual vem da camera do jogo (o cliente nao le a rotacao do jogador de outro jeito).
    let Some(camera) = host.camera() else {
        return;
    };
    let _ = host.set_local_rotation(camera.yaw + yaw_by, camera.pitch + pitch_by);
}

// O coice da arma na mao (primeira pessoa): quando o tiro saiu e o quanto a arma recua e inclina.
#[derive(Clone, Copy)]
struct Kick {
    start: u32,
    // Quanto a arma vem para tras (em blocos) e inclina o cano para cima (em graus) no pico do coice.
    back: f32,
    tilt: f32,
}

static KICK: Mutex<Option<Kick>> = Mutex::new(None);

// Os ticks do cliente, para saber ha quanto tempo o tiro saiu.
static CLIENT_TICKS: AtomicU32 = AtomicU32::new(0);

// O coice e proporcional ao recuo da camera da arma: blocos e graus de coice por grau de recuo.
const KICK_BACK_PER_DEGREE: f32 = 0.018;
const KICK_TILT_PER_DEGREE: f32 = 1.4;

// A duracao do coice, em ticks: sobe ao pico rapido e volta devagar.
const KICK_RISE: f32 = 1.0;
const KICK_FALL: f32 = 5.0;

// A forma do coice (0 a 1) `ticks` depois do tiro.
fn kick_curve(ticks: f32) -> f32 {
    if ticks <= 0.0 {
        0.0
    } else if ticks < KICK_RISE {
        let u = ticks / KICK_RISE;
        1.0 - (1.0 - u) * (1.0 - u)
    } else if ticks < KICK_RISE + KICK_FALL {
        let u = (ticks - KICK_RISE) / KICK_FALL;
        (1.0 - u) * (1.0 - u)
    } else {
        0.0
    }
}

// A arma na mao principal, em primeira pessoa, a cada quadro: o coice a empurra para tras e inclina o cano para cima.
// No espaco da mao +z vem para o jogador, e um giro positivo em torno do eixo x levanta o que esta a frente.
pub fn render_hand(host: &dyn ClientHost, event: &mut RenderHandEvent<'_, '_>) -> Flow {
    if !matches!(event.render.hand, Hand::Main) {
        return Flow::Continue;
    }
    let Some(stack) = event.render.stack else {
        return Flow::Continue;
    };
    if gun_for(host, stack).is_none() {
        return Flow::Continue;
    }
    let Some(kick) = *KICK.lock().unwrap() else {
        return Flow::Continue;
    };
    let ticks = CLIENT_TICKS
        .load(AtomicOrdering::Relaxed)
        .saturating_sub(kick.start) as f32
        + event.render.partial;
    let amount = kick_curve(ticks);
    if amount > 0.0 {
        event.render.translation[2] += kick.back * amount;
        event.render.rotation[0] += kick.tilt * amount;
    }
    Flow::Continue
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
    if held_gun(host).is_none() {
        return Flow::Continue;
    }
    if event.attempt == InteractionAttempt::Press {
        let aim = i32::from(aiming(host).is_some());
        if let Some(token) = FIRE.lock().unwrap().as_ref() {
            let _ = token.send(host, &VarInt(aim));
        }
    }
    // Cancelar o clique nao impede o braco de balancar: sem isto o balanco padrao do jogo levanta a arma a cada tiro
    // e se mistura com o coice (e os outros jogadores veem o braco batendo).
    event.swing_hand = false;
    Flow::Cancel
}

// A tecla de recarregar, conferida a cada tick do cliente. O clique da tecla e sempre consumido (sem tela
// aberta), e so vira pedido ao servidor com uma de nossas armas na mao.
pub fn client_tick(host: &mut dyn ClientHost) {
    CLIENT_TICKS.fetch_add(1, AtomicOrdering::Relaxed);
    apply_recoil(host);
    if host.consume_click(MOD_ID, RELOAD_KEY) && held_gun(host).is_some() {
        if let Some(token) = RELOAD.lock().unwrap().as_ref() {
            let _ = token.send(host, &VarInt(0));
        }
    }
}

// O pedido de tiro chegou ao servidor.
pub fn fire(aim: i32, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|_| "sem jogador".to_string())?;
    let host = cx.server_host().map_err(|_| "sem servidor".to_string())?;
    let aiming = aim != 0;
    let shot = shoot(host, player, aiming);
    // O tiro saiu: avisa o atirador para o cliente dele dar o recuo da camera (arma e se estava mirando).
    if let (Some(index), Some(token)) = (shot, RECOIL_MSG.lock().unwrap().as_ref()) {
        let _ = token.reply(cx, &VarInt(index * 2 + i32::from(aiming)));
    }
    Ok(())
}

// Quantas balas a arma tem carregadas (custom_data.loaded).
fn loaded(stack: &ItemStack) -> i32 {
    let Some(components) = stack.components() else {
        return 0;
    };
    let nbt = components.as_nbt();
    let Some(Tag::Compound(data)) = nbt.get(&"minecraft:custom_data".into()) else {
        return 0;
    };
    match data.get(&"loaded".into()) {
        Some(Tag::Int(count)) => *count,
        _ => 0,
    }
}

// A mesma arma com `count` balas carregadas, sem apagar o resto do custom_data.
fn with_loaded(stack: &ItemStack, count: i32) -> Option<ItemStack> {
    let mut data = crate::blueprint::stored_data(stack);
    data.insert("loaded".into(), Tag::Int(count));
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(data));
    let mut new = stack.clone();
    new.apply_components(&patch).ok()?;
    Some(new)
}

// Os montes de municao desta arma no inventario do jogador: (espaco, monte).
fn ammo_stacks(host: &dyn Host, player: PlayerRef, gun: &Gun) -> Vec<(u32, ItemStack)> {
    let key = Identifier::parse(gun.ammo)
        .ok()
        .and_then(|id| host.item_key(&id));
    let (Some(key), Some(slots)) = (key, player.inventory_slots(host)) else {
        return Vec::new();
    };
    slots
        .into_iter()
        .filter(|(_, stack)| stack.item() == key)
        .collect()
}

// Toca um som na posicao dos olhos do jogador, para quem estiver perto.
fn sound(host: &mut dyn ServerHost, player: PlayerRef, name: &str, volume: f32, pitch: f32) {
    if let (Some(level), Some(at)) = (player.level(host), player.entity().eye_position(host)) {
        let _ = level.play_sound(host, name, at, SoundSource::Players, volume, pitch);
    }
}

// O servidor nao confia no cliente: a arma, a direcao, o intervalo e a municao saem do que ele mesmo ve.
fn shoot(host: &mut dyn ServerHost, player: PlayerRef, aiming: bool) -> Option<i32> {
    let entity = player.entity();
    let Some(living) = host.living(entity) else {
        return None;
    };
    let Some(held) = living.hand_item(host, Hand::Main) else {
        return None;
    };
    let Some(gun) = gun_for(host, &held) else {
        return None;
    };
    let index = GUNS.iter().position(|each| std::ptr::eq(each, gun))? as i32;
    if player.has_item_cooldown(host, gun.id) != Some(false) {
        return None;
    }
    let (Some(eye), Some(look), Some(dimension)) = (
        entity.eye_position(host),
        entity.view_vector(host),
        player.dimension(host),
    ) else {
        return None;
    };

    // Fora do Criativo a arma precisa ter municao carregada (a tecla de recarga enche a arma).
    let creative = player.has_infinite_materials(host) == Some(true);
    let rounds = loaded(&held);
    if !creative && rounds < 1 {
        sound(host, player, "minecraft:block.dispenser.fail", 0.6, 1.4);
        return None;
    }

    // As flechas: nascem a frente dos olhos, na direcao do olhar (espalhada, se a arma tiver dispersao). O dano
    // do tiro e dividido por igual entre elas. Se nenhuma sair, nada e gasto.
    let pos = [
        eye[0] + look[0] * MUZZLE,
        eye[1] - 0.1 + look[1] * MUZZLE,
        eye[2] + look[2] * MUZZLE,
    ];
    let dimension = dimension.to_string();
    let pellets = gun.pellets.clamp(1, MAX_PELLETS);
    let mut fired = 0;
    let damage = gun.damage / f64::from(pellets);
    let spread = if aiming {
        gun.spread * AIM_SPREAD
    } else {
        gun.spread
    };
    for _ in 0..pellets {
        let direction = if spread > 0.0 {
            scatter(look, spread)
        } else {
            look
        };
        if fire_arrow(host, entity, &dimension, pos, direction, gun, damage) {
            fired += 1;
        }
    }
    if fired == 0 {
        return None;
    }

    // So depois do tiro sair e que a municao carregada e gasta, e a arma se desgasta. No Criativo a espera
    // segue o carregador da arma; fora dele, a espera entre os tiros do carregador e o `rate`.
    let wait = if creative {
        next_wait(player.uuid(), gun)
    } else {
        if let (Some(new), Some(slot)) = (with_loaded(&held, rounds - 1), player.selected_slot(host)) {
            let _ = player.set_inventory_slot(host, slot as u32, Some(new));
        }
        gun.rate
    };
    let _ = living.hurt_and_break(host, EquipmentSlot::MainHand, gun.wear);
    let _ = player.set_item_cooldown(host, gun.id, wait);
    sound(host, player, "minecraft:entity.firework_rocket.blast", 1.0, 1.0);
    Some(index)
}

// Cria uma flecha com o dono, o dano base e a velocidade da arma na direcao dada. O dono e o dano base ficam por
// conta do motor, e a flecha nao pode ser recolhida (ninguem fabrica flechas atirando). Devolve se ela nasceu.
fn fire_arrow(
    host: &mut dyn ServerHost,
    owner: EntityRef,
    dimension: &str,
    pos: [f64; 3],
    direction: [f64; 3],
    gun: &'static Gun,
    damage: f64,
) -> bool {
    let Some(id) = host.summon(dimension, "minecraft:arrow", pos, Compound::new()) else {
        return false;
    };
    let Some(arrow) = host.entity(id) else {
        return false;
    };
    let Some(projectile) = host.projectile(arrow) else {
        return false;
    };
    let _ = arrow.set_velocity(
        host,
        [
            direction[0] * gun.speed,
            direction[1] * gun.speed,
            direction[2] * gun.speed,
        ],
    );
    let _ = projectile.set_owner(host, Some(owner));
    let _ = projectile.set_base_damage(host, damage / gun.speed);
    let _ = projectile.set_pickup(host, ArrowPickup::Disallowed);
    BULLETS.lock().unwrap().push(Bullet {
        id,
        dimension: dimension.to_string(),
        gun,
        origin: pos,
        last: pos,
        age: 0,
        damage: damage as f32,
        spent: false,
    });
    true
}

// Uma direcao dentro de um cone de `degrees` graus em volta de `look` (um vetor de tamanho 1).
fn scatter(look: [f64; 3], degrees: f64) -> [f64; 3] {
    let helper = if look[1].abs() < 0.99 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let right = normalize(cross(look, helper));
    let up = cross(right, look);
    // A raiz do sorteio espalha os pontos por igual no disco do cone, e nao so no centro.
    let tilt = random().sqrt() * degrees.to_radians();
    let turn = random() * std::f64::consts::TAU;
    let (along_right, along_up) = (tilt.tan() * turn.cos(), tilt.tan() * turn.sin());
    normalize([
        look[0] + right[0] * along_right + up[0] * along_up,
        look[1] + right[1] * along_right + up[1] * along_up,
        look[2] + right[2] * along_right + up[2] * along_up,
    ])
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(v: [f64; 3]) -> [f64; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length < 1e-9 {
        return v;
    }
    [v[0] / length, v[1] / length, v[2] / length]
}

// Um numero entre 0 e 1 (xorshift), semeado pelo relogio no primeiro uso. So a dispersao usa, e nao precisa de
// mais que isso.
static RANDOM: Mutex<u64> = Mutex::new(0);

fn random() -> f64 {
    let mut state = RANDOM.lock().unwrap();
    if *state == 0 {
        *state = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|time| time.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            | 1;
    }
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
}

// O pedido de recarga chegou ao servidor.
pub fn reload(cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|_| "sem jogador".to_string())?;
    let host = cx.server_host().map_err(|_| "sem servidor".to_string())?;
    start_reload(host, player);
    Ok(())
}

// Comeca a recarga se a arma na mao tem lugar, ha municao no inventario e a arma nao esta esperando. A espera
// do item (e a barra sobre ele) dura a recarga inteira, e tambem impede o tiro enquanto ela corre.
fn start_reload(host: &mut dyn ServerHost, player: PlayerRef) {
    let Some(living) = host.living(player.entity()) else {
        return;
    };
    let Some(held) = living.hand_item(host, Hand::Main) else {
        return;
    };
    let Some(gun) = gun_for(host, &held) else {
        return;
    };
    // No Criativo nao ha recarga, e uma arma cheia nao recarrega.
    if player.has_infinite_materials(host) == Some(true)
        || player.has_item_cooldown(host, gun.id) != Some(false)
        || loaded(&held) >= i32::from(gun.magazine)
    {
        return;
    }
    let Some(slot) = player.selected_slot(host) else {
        return;
    };
    if ammo_stacks(host, player, gun).is_empty() {
        sound(host, player, "minecraft:block.dispenser.fail", 0.6, 1.4);
        return;
    }
    RELOADS.lock().unwrap().push(Reload {
        player: player.uuid(),
        gun,
        slot,
        left: gun.reload,
    });
    let _ = player.set_item_cooldown(host, gun.id, gun.reload);
    sound(host, player, "minecraft:item.crossbow.loading_start", 0.8, 1.0);
}

// O tick das recargas em andamento.
fn tick_reloads(host: &mut dyn ServerHost) {
    let mut reloads = std::mem::take(&mut *RELOADS.lock().unwrap());
    if reloads.is_empty() {
        return;
    }
    reloads.retain_mut(|reload| reload_step(host, reload));
    RELOADS.lock().unwrap().extend(reloads);
}

// Um tick de recarga. Devolve se ela continua: nao quando o jogador saiu, trocou de arma ou de espaco, ou ela
// terminou.
fn reload_step(host: &mut dyn ServerHost, reload: &mut Reload) -> bool {
    let Some(player) = host.player(reload.player) else {
        return false;
    };
    let same_gun = host
        .living(player.entity())
        .and_then(|living| living.hand_item(host, Hand::Main))
        .and_then(|held| gun_for(host, &held))
        .is_some_and(|gun| gun.id == reload.gun.id);
    if !same_gun || player.selected_slot(host) != Some(reload.slot) {
        let _ = player.remove_item_cooldown(host, reload.gun.id);
        return false;
    }
    reload.left -= 1;
    if reload.left > 0 {
        return true;
    }
    finish_reload(host, player, reload.gun, reload.slot);
    false
}

// A recarga terminou: passa a municao do inventario para a arma, ate encher o carregador.
fn finish_reload(host: &mut dyn ServerHost, player: PlayerRef, gun: &'static Gun, slot: usize) {
    let Some(held) = host
        .living(player.entity())
        .and_then(|living| living.hand_item(host, Hand::Main))
    else {
        return;
    };
    let have = loaded(&held).max(0);
    let mut needed = u32::from(gun.magazine).saturating_sub(have as u32);
    let mut taken = 0;
    for (index, stack) in ammo_stacks(host, player, gun) {
        if needed == 0 {
            break;
        }
        let take = needed.min(stack.count());
        let _ = player.set_inventory_slot(host, index, stack.shrink(take));
        needed -= take;
        taken += take;
    }
    if taken == 0 {
        return;
    }
    if let Some(new) = with_loaded(&held, have + taken as i32) {
        let _ = player.set_inventory_slot(host, slot as u32, Some(new));
    }
    sound(host, player, "minecraft:item.crossbow.loading_end", 0.8, 1.0);
}

// O tick do servidor: cada flecha de tiro tem o caminho conferido, e os blocos frageis nele se quebram.
pub fn server_tick(host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
    if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
        return;
    }
    tick_reloads(host);
    let mut bullets = std::mem::take(&mut *BULLETS.lock().unwrap());
    if bullets.is_empty() {
        return;
    }
    bullets.retain_mut(|bullet| follow(host, bullet));
    BULLETS.lock().unwrap().extend(bullets);
}

// Confere o que a flecha percorreu neste tick. Devolve se continua sendo acompanhada: nao quando ela some,
// para (cravada num bloco) ou chega ao fim da vida da arma.
fn follow(host: &mut dyn ServerHost, bullet: &mut Bullet) -> bool {
    bullet.age += 1;
    let Some(arrow) = host.entity(bullet.id) else {
        return false;
    };
    if bullet.spent {
        // A bala ja feriu alguem (o impacto foi cancelado e o dano, causado pelo mod): some.
        let _ = arrow.discard(host);
        return false;
    }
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
    let alive = moved > 0.0001 && bullet.age < bullet.gun.life;
    if !alive {
        // Uma bala parada ou no fim da vida nao fica cravada no bloco: some, para as flechas nao sujarem o mundo.
        let _ = arrow.discard(host);
    }
    alive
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

// O impacto de uma bala em uma criatura. O jogo reune os impactos do tick e roda este aviso para todos, em
// sequencia, so depois aplicando os danos: zerar o tempo de espera de dano aqui nao adiantaria, porque as
// 18 pelotas ainda feririam uma por vez com a espera de volta (so a primeira valeria). Entao o mod causa o dano
// de cada bala aqui mesmo, zerando a espera antes, e cancela o impacto para a flecha nao ferir de novo. O dano cai
// com a distancia ate onde o tiro saiu. A flecha some no fim do tick. (Uma bala que acerta um jogador nao passa por
// aqui e fere como uma flecha comum, sem a queda do dano.)
pub fn impact(host: &mut dyn ServerHost, event: &mut ProjectileImpactEvent<'_>) -> Flow {
    // So os acertos em criaturas: um bloco segue o caminho normal.
    let Some(target) = event.entity else {
        return Flow::Continue;
    };
    let (gun, origin, damage, already) = {
        let mut bullets = BULLETS.lock().unwrap();
        let Some(bullet) = bullets.iter_mut().find(|bullet| bullet.id == event.projectile) else {
            return Flow::Continue;
        };
        let already = bullet.spent;
        bullet.spent = true;
        (bullet.gun, bullet.origin, bullet.damage, already)
    };
    if already {
        // O impacto repetido de uma bala que ja feriu: nao fere de novo.
        return Flow::Cancel;
    }
    let Some(victim) = host.entity(target) else {
        return Flow::Cancel;
    };
    let arrow = host.entity(event.projectile);
    let owner = if event.owner == 0 {
        None
    } else {
        host.entity(event.owner)
    };
    let reach = arrow
        .and_then(|arrow| arrow.position(host))
        .map_or(0.0, |at| distance(origin, at));
    let _ = victim.set_damage_cooldown_time(host, 0);
    // O empurrao: o jogo empurra para onde a flecha do golpe voava, e cada pelota voa num angulo um pouco diferente,
    // entao o mob era empurrado para varios lados. Com o atirador como causador direto o empurrao sai do atirador
    // (como num golpe corpo a corpo), igual para todas as pelotas. Sem atirador, volta a ser a flecha.
    let _ = victim.hurt(
        host,
        "minecraft:arrow",
        damage * falloff(gun, reach) as f32,
        owner.or(arrow),
        owner,
    );
    Flow::Cancel
}

// A parte do dano que sobra a esta distancia (em blocos): tudo ate `falloff_start`, `falloff_min` a partir de
// `falloff_end`. Entre os dois a perda cresce com o quadrado da distancia: o dano cai devagar no comeco e cada vez
// mais rapido perto do fim, como a trajetoria da bala.
fn falloff(gun: &Gun, blocks: f64) -> f64 {
    if blocks <= gun.falloff_start {
        1.0
    } else if blocks >= gun.falloff_end {
        gun.falloff_min
    } else {
        let t = (blocks - gun.falloff_start) / (gun.falloff_end - gun.falloff_start);
        1.0 - (1.0 - gun.falloff_min) * t * t
    }
}
