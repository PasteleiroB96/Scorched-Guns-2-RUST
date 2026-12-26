// As armas: o clique esquerdo com uma arma na mao principal pede um tiro ao servidor, que confere tudo (a arma
// na mao, o intervalo e a municao), gasta a municao e dispara uma bala, calculada pelo proprio mod (veja bullets.rs),
// sem usar flechas. As armas de Metralha (Canhao de Mao,
// Bacamarte e Duplete) soltam varias pelotas por tiro, com o dano do tiro repartido entre elas e uma pequena
// dispersao; as outras soltam 1 bala. A arma leva a municao carregada dentro dela (custom_data.loaded)
// e a tecla de recarga a enche com a do inventario. A bala quebra blocos frageis no caminho.

mod ammo;
mod impact;
pub mod headshot;
pub mod hud;
pub mod mannequin;
mod quirks;
pub mod mobs;
mod world;

use crate::animation;
use crate::effects;
use crate::gun_types;
use crate::bullets::{self, Tracer};
use mod_api::serde_json::{self, Value};
use mod_api::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, AtomicBool, AtomicU32, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;
use crate::locks::{MutexExt, RwLockExt};
use crate::particles::{muzzle_point, GunParticles, KNOWN};
use crate::sounds::{due, GunSounds};

// Os dados de uma arma, lidos de `data/<namespace>/guns/<arma>.json` a cada recarga dos dados do mundo (um datapack
// ou add-on acrescenta ou troca uma arma com um arquivo). O nome do arquivo e a id do item da arma: `musket.json` em
// `data/scguns/guns/` vale para o item `scguns:musket`. Todo campo e opcional (usa o padrao). O que so o cliente
// usa fica nos arquivos de animacao (`assets/.../gun_animations`): o zoom, o recuo da camera e as poses.
struct Gun {
    // A id da arma: a do item e a do arquivo.
    id: String,
    // A unica municao aceita (campo `ammo`); sem ela valem as que cabem no `type`.
    ammo: Option<String>,
    kind: Option<String>,
    // O dano total do tiro (dividido entre as pelotas).
    damage: f64,
    // A durabilidade gasta por tiro. O total de cada arma fica no JSON do item (minecraft:max_damage).
    wear: i32,
    // O intervalo entre tiros do mesmo carregador (rate), quantos tiros ele leva (magazine) e o tempo da recarga
    // (reload), tudo em ticks.
    rate: i32,
    magazine: u8,
    reload: i32,
    // Quantas balas saem por tiro (as pelotas) e a dispersao delas, em graus.
    pellets: u8,
    spread: f64,
    // A velocidade inicial da bala em blocos por tick e quantos ticks ela dura.
    speed: f64,
    life: u32,
    // Quanto a bala cai, em blocos por tick a cada tick (0: voa reto, como no original).
    gravity: f64,
    // Arma pesada: quebra tambem os blocos da tag scguns:bullet_heavy_only.
    heavy: bool,
    // Ticks in hand before the first shot, targets a bullet goes through, and recoil factor when crouching still.
    draw: i32,
    pierce: u8,
    steady: f64,
    // Contra um escudo: a durabilidade que um tiro gasta e a chance (0 a 1) de po-lo em recarga, como o machado.
    shield_wear: i32,
    shield_disable: f64,
    // A queda do dano com a distancia ate onde atirou: ate `falloff_start` blocos o dano e inteiro, dai cai em curva
    // ate `falloff_end` blocos e ali fica com `falloff_min` do dano.
    falloff_start: f64,
    falloff_end: f64,
    falloff_min: f64,
    // Os sons da arma (o bloco `sounds` do arquivo): o do tiro, os da recarga e os que tocam depois do tiro.
    sounds: GunSounds,
    // As particulas do tiro (clarao e fumaca) e o ajuste do ponto do cano de onde elas saem.
    particles: GunParticles,
}

// A municao de uma arma sem o campo `ammo`.
const DEFAULT_AMMO: &str = "scguns:powder_and_ball";

// As armas lidas dos dados, pela id (`scguns:musket`).
static GUNS: RwLock<BTreeMap<String, Arc<Gun>>> = RwLock::new(BTreeMap::new());

// Monta uma arma do arquivo; um campo que falta ou nao serve usa o padrao (sem queda de dano, 1 tiro, 1 pelota).
fn read_gun(id: &str, json: &Value) -> Gun {
    let number = |key: &str, default: f64| json.get(key).and_then(Value::as_f64).unwrap_or(default);
    let fall = |key: &str, default: f64| {
        json.get("falloff")
            .and_then(|object| object.get(key))
            .and_then(Value::as_f64)
            .unwrap_or(default)
    };
    let start = fall("start", 1000.0);
    Gun {
        id: id.to_string(),
        ammo: json.get("ammo").and_then(Value::as_str).map(str::to_string),
        kind: json.get("type").and_then(Value::as_str).map(str::to_string),
        damage: number("damage", 10.0),
        wear: number("wear", 1.0) as i32,
        rate: number("rate", 6.0) as i32,
        magazine: number("magazine", 1.0).clamp(1.0, 255.0) as u8,
        reload: number("reload", 50.0) as i32,
        pellets: number("pellets", 1.0).clamp(1.0, 255.0) as u8,
        spread: number("spread", 0.0),
        speed: number("speed", 5.0).max(0.1),
        life: number("life", 40.0).max(1.0) as u32,
        gravity: number("gravity", 0.0).clamp(0.0, 1.0),
        heavy: json["heavy"].as_bool().unwrap_or(false),
        draw: json["draw"].as_i64().unwrap_or(0).clamp(0, 200) as i32,
        pierce: json["pierce"].as_u64().unwrap_or(0).min(8) as u8,
        steady: json["steady"].as_f64().unwrap_or(1.0).clamp(0.0, 1.0),
        shield_wear: json["shield"]["wear"].as_i64().unwrap_or(5).clamp(0, 1000) as i32,
        shield_disable: json["shield"]["disable_chance"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0),
        falloff_start: start,
        falloff_end: fall("end", 2000.0).max(start + 0.01),
        falloff_min: fall("min", 1.0),
        sounds: GunSounds::read(json),
        particles: GunParticles::read(json),
    }
}

// O leitor da pasta `data/*/guns`, registrado no lib.rs: le as armas a cada recarga dos dados.
struct Listener;

impl ServerReloadListener for Listener {
    fn prepare(
        &self,
        context: &ServerReloadContext,
    ) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        let mut guns = BTreeMap::new();
        for id in context.list() {
            // Um arquivo que nao le fica de fora, e o resto segue.
            let Some(json) = context
                .read(id)
                .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
            else {
                continue;
            };
            let key = format!("{}:{}", id.namespace(), id.path());
            guns.insert(key.clone(), Arc::new(read_gun(&key, &gun_types::expand(&json))));
        }
        Ok(<dyn ReloadApply>::new(move || {
            *GUNS.write_guard() = guns;
            ITEMS.guard().clear();
        }))
    }
}

pub fn register(event: &mut AddServerReloadListenersEvent<'_>) {
    ammo::register(event);
    if let (Ok(id), Ok(converter)) = (
        Identifier::parse("scguns:guns"),
        FileToIdConverter::json("guns"),
    ) {
        let _ = event.listeners.add_listener(id, converter, Arc::new(Listener));
    }
}

// O maximo de balas por tiro, por seguranca.
const MAX_PELLETS: u8 = 32;

// Mirando, a dispersao das pelotas fica esta parte do que seria.
const AIM_SPREAD: f64 = 0.5;
// A que distancia dos olhos ficam as particulas do tiro, antes do `muzzle` da arma.
const MUZZLE: f64 = 0.8;

// A bala quebra blocos com dureza ate este valor (tocha 0, vidro 0,3, trilho 0,7), menos os da tag
// scguns:bullet_unbreakable (terra, areia, folhas, plantas...). Blocos que a bala atravessa, como tochas e
// trilhos, so sao pegos porque o servidor confere o caminho dela a cada tick.
const MAX_HARDNESS: f32 = 0.7;
const BREAKABLE_EXCEPTIONS: &str = "scguns:bullet_unbreakable";
// Blocos que so as armas pesadas quebram.
const DAMAGE_TYPES: [&str; 5] = [
    "scguns:bullet_killed",
    "scguns:bullet_eliminated",
    "scguns:bullet_executed",
    "scguns:bullet_annihilated",
    "scguns:bullet_decimated",
];
const ALWAYS_BREAKS: &str = "scguns:bullet_always_breaks";
const HEAVY_ONLY: &str = "scguns:bullet_heavy_only";
// A distancia entre os pontos conferidos no caminho da bala, em blocos.
const SWEEP_STEP: f64 = 0.5;

// Uma bala em voo, calculada pelo servidor (nao e uma entidade do jogo).
struct Bullet {
    owner: u128,
    // O mob que atirou (nada num tiro de jogador).
    mob: Option<u32>,
    dimension: String,
    gun: Arc<Gun>,
    // De onde saiu (para a queda do dano) e de onde o rastro comeca (o cano).
    origin: [f64; 3],
    muzzle: [f64; 3],
    at: [f64; 3],
    velocity: [f64; 3],
    age: u32,
    // O relogio do mundo quando a bala andou pela ultima vez: com o mundo parado (/tick freeze) ela espera.
    clock: Option<i64>,
    // Ticks seguidos com o relogio parado.
    stalled: u8,
    // Targets it can still go through, and the one it just went through.
    pierce: u8,
    passed: Option<u128>,
    // Ja entrou na agua.
    wet: bool,
    ammo: Option<Arc<ammo::Ammo>>,
    // O tiro de onde veio: o escudo paga uma vez por tiro, e nao por pelota.
    shot: u64,
    // O dano de perto desta bala (o total do tiro dividido entre as pelotas).
    damage: f32,
}

static BULLETS: Mutex<Vec<Bullet>> = Mutex::new(Vec::new());

// Uma recarga em andamento: ela vale enquanto o jogador segura a mesma arma no mesmo espaco.
struct Reload {
    player: u128,
    gun: Arc<Gun>,
    slot: usize,
    left: i32,
}

static RELOADS: Mutex<Vec<Reload>> = Mutex::new(Vec::new());

const MOD_ID: &str = "scguns";
// O id da tecla de recarregar (registrada em lib.rs).
const RELOAD_KEY: &str = "reload";

// Quantos tiros de cada carregador cada jogador ja deu com cada arma. O servidor so precisa disto para as armas
// de mais de um tiro (o Duplete): a ultima do carregador espera a recarga inteira.
static MAGAZINES: Mutex<BTreeMap<(u128, String), u8>> = Mutex::new(BTreeMap::new());

// O tempo ate o proximo tiro, em ticks. As armas de 1 tiro precisam recarregar a cada disparo, entao esperam a
// recarga inteira (o `rate` de 6 ticks do original so vale entre tiros do mesmo carregador).
fn next_wait(player: u128, gun: &Gun) -> i32 {
    if gun.magazine <= 1 {
        return gun.reload;
    }
    let mut fired = MAGAZINES.guard();
    let count = fired.entry((player, gun.id.clone())).or_insert(0);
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
    *FIRE.guard() = Some(fire);
}

// A mensagem "recuo", do servidor para o cliente: o numero e 1 se o jogador estava mirando e 0 se nao.
static RECOIL_MSG: Mutex<Option<ToClient<VarInt>>> = Mutex::new(None);

pub fn keep_recoil(recoil: ToClient<VarInt>) {
    *RECOIL_MSG.guard() = Some(recoil);
}

// A mensagem "recarga comecou", do servidor para o cliente: o numero e a duracao da recarga em ticks.
static RELOAD_MSG: Mutex<Option<ToClient<VarInt>>> = Mutex::new(None);

pub fn keep_reload_start(message: ToClient<VarInt>) {
    *RELOAD_MSG.guard() = Some(message);
}

pub fn keep_reload(reload: ToServer<VarInt>) {
    *RELOAD.guard() = Some(reload);
}

// A arma lida dos dados para o item na mao, se for uma delas (no servidor).
// Os itens das armas ja resolvidos (a chave do item e a arma), refeitos quando os dados sao recarregados.
static ITEMS: Mutex<Vec<(ItemKey, Arc<Gun>)>> = Mutex::new(Vec::new());

fn gun_for(host: &dyn Host, stack: &ItemStack) -> Option<Arc<Gun>> {
    let key = |name: &str| Identifier::parse(name).ok().and_then(|id| host.item_key(&id));
    {
        let mut items = ITEMS.guard();
        if items.is_empty() {
            *items = GUNS
                .read_guard()
                .values()
                .filter_map(|gun| Some((key(&gun.id)?, gun.clone())))
                .collect();
        }
        if let Some((_, gun)) = items.iter().find(|(item, _)| *item == stack.item()) {
            return Some(gun.clone());
        }
    }
    // So uma besta pode ser uma arma disfarcada; os outros itens nem tem os dados lidos.
    if key("minecraft:crossbow") != Some(stack.item()) {
        return None;
    }
    let tag = mobs::disguised_as(stack)?;
    GUNS.read_guard()
        .values()
        .find(|gun| tag == Tag::String(gun.id.as_str().into()))
        .cloned()
}

// A id da arma de um item (no cliente): uma das armas que as animacoes conhecem.
pub fn gun_id(host: &dyn Host, stack: &ItemStack) -> Option<String> {
    animation::find_gun(|id| {
        Identifier::parse(id)
            .ok()
            .and_then(|key| host.item_key(&key))
            == Some(stack.item())
    })
}

// A id da arma que o jogador segura na mao principal (no cliente), se for uma das conhecidas.
fn held_gun(host: &dyn ClientHost) -> Option<String> {
    let held = host
        .local_player()
        .and_then(|player| host.living(player.entity()))
        .and_then(|living| living.hand_item(host, Hand::Main))?;
    gun_id(host, &held)
}

// Os ticks seguidos em que o botao de usar (o direito) esta segurado com uma de nossas armas na mao principal.
static USE_HELD: AtomicU32 = AtomicU32::new(0);

// Se houve um clique no botao de usar com a arma na mao desde o ultimo tick (o clique foi cancelado no gancho).
static USE_PRESSED: AtomicBool = AtomicBool::new(false);

// Os ticks que faltam em que um clique refeito passa pelo gancho sem ser cancelado.
static USE_REPLAY: AtomicU32 = AtomicU32::new(0);

// Quantos ticks o botao precisa ficar segurado para virar mira: um clique mais curto que isso e so um clique e funciona
// como sempre (abrir porta, por bloco, usar o item da outra mao).
const AIM_DELAY: u32 = 3;

// Se o jogador esta mirando: o botao de usar (o direito) segurado por AIM_DELAY ticks, sem tela aberta, com uma de
// nossas armas na mao principal. Devolve a id da arma.
fn aiming(host: &dyn ClientHost) -> Option<String> {
    if !host.playing() || USE_HELD.load(AtomicOrdering::Relaxed) < AIM_DELAY {
        return None;
    }
    let down = matches!(host.mapping("key.use"), Ok(Some(mapping)) if mapping.down);
    if !down {
        return None;
    }
    held_gun(host)
}

// A cada tick: conta ha quanto tempo o botao direito esta segurado com a arma. O gancho cancela todo uso do botao com
// a arma na mao (mirar nao usa nada), entao um clique rapido, solto antes de virar mira, e refeito aqui para
// funcionar normalmente.
fn track_use(host: &mut dyn ClientHost) {
    let replay = USE_REPLAY.load(AtomicOrdering::Relaxed);
    if replay > 0 {
        USE_REPLAY.store(replay - 1, AtomicOrdering::Relaxed);
    }
    let using = host.playing()
        && matches!(host.mapping("key.use"), Ok(Some(mapping)) if mapping.down)
        && held_gun(host).is_some();
    if using {
        USE_HELD.fetch_add(1, AtomicOrdering::Relaxed);
        return;
    }
    let held = USE_HELD.swap(0, AtomicOrdering::Relaxed);
    let pressed = USE_PRESSED.swap(false, AtomicOrdering::Relaxed);
    if (held > 0 || pressed) && held < AIM_DELAY && held_gun(host).is_some() {
        USE_REPLAY.store(3, AtomicOrdering::Relaxed);
        let _ = host.click_mapping("key.use");
    }
}

// O campo de visao ao mirar: fecha pela quantidade da arma. O jogo ja suaviza a troca (entrar e sair da mira).
pub fn compute_fov_modifier(host: &dyn ClientHost, event: &mut ComputeFovModifierEvent<'_>) {
    if let Some(gun) = aiming(host) {
        event.modifier *= animation::zoom(&gun);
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

// O servidor avisou que uma recarga comecou (e quantos ticks ela leva). O cliente toca o clipe de recarga da arma que o
// jogador segura, com essa duracao.
static PENDING_RELOAD: Mutex<Option<i32>> = Mutex::new(None);

pub fn reloading(ticks: i32) -> Result<(), String> {
    *PENDING_RELOAD.guard() = Some(ticks);
    Ok(())
}

fn start_reload_clip(host: &dyn ClientHost) {
    let Some(ticks) = PENDING_RELOAD.guard().take() else {
        return;
    };
    if let Some(gun) = held_gun(host) {
        animation::play_clip(&gun, "reload", Some(ticks as f32));
    }
}

// A arma que o jogador segurava no tick anterior: quando muda para uma de nossas armas, toca o clipe de sacar.
static LAST_HELD: Mutex<Option<String>> = Mutex::new(None);

fn track_held(host: &dyn ClientHost) {
    let now = held_gun(host);
    let mut last = LAST_HELD.guard();
    if *last != now {
        if let Some(gun) = &now {
            animation::play_clip(gun, "draw", None);
        }
        *last = now;
    }
}

// O servidor avisou que o tiro saiu (e se o jogador estava mirando). O cliente dá o recuo no proximo tick, com a arma
// que o jogador segura: assim o recuo e os numeros da arma vem dos arquivos de animacao do proprio cliente.
static PENDING_SHOT: Mutex<Option<bool>> = Mutex::new(None);

pub fn recoiled(value: i32) -> Result<(), String> {
    if let Some(click) = *CLICK_AT.guard() {
        let answer = click.elapsed().as_millis() as u64;
        *TIMING.guard() = Some((SERVER_GOT.load(AtomicOrdering::Relaxed), answer));
    }
    // Este tiro ja teve coice e som no clique.
    let left = PREDICTED.load(AtomicOrdering::Relaxed);
    if left > 0 {
        PREDICTED.store(left - 1, AtomicOrdering::Relaxed);
    } else {
        *PENDING_SHOT.guard() = Some(value & 1 != 0);
    }
    Ok(())
}

// Medidor do atraso (opcao do mod, desligada por padrao): quando foi o clique, quanto o pedido levou ate o servidor (so no mundo local, onde
// os dois estao no mesmo processo) e o que mostrar na tela.
pub const DELAY_METER: &str = "delay_meter";
static CLICK_AT: Mutex<Option<Instant>> = Mutex::new(None);
static SERVER_GOT: AtomicU64 = AtomicU64::new(0);
static SERVER_SPENT: AtomicU64 = AtomicU64::new(0);
static TIMING: Mutex<Option<(u64, u64)>> = Mutex::new(None);
// Tiros que o cliente ja mostrou e o servidor ainda nao confirmou, e os ticks ate desistir deles e ate o proximo.
static PREDICTED: AtomicU32 = AtomicU32::new(0);
static PREDICT_FOR: AtomicU32 = AtomicU32::new(0);
static NEXT_SHOT: AtomicU32 = AtomicU32::new(0);
const DEFAULT_FIRE: &str = "scguns:item.blackpowder.fire";

// Mostra o coice, o clarao e o som na hora do clique, sem esperar o servidor, quando o tiro deve sair.
fn predict(host: &mut dyn ClientHost, aiming: bool) {
    if NEXT_SHOT.load(AtomicOrdering::Relaxed) > 0 {
        return;
    }
    let Some(player) = host.local_player() else {
        return;
    };
    // The game's own cooldown of the held item: nothing is shown while it runs.
    if host.local_held_cooldown_percent(Hand::Main).is_some_and(|left| left > 0.0) {
        return;
    }
    // Wet gun or still being drawn: no prediction.
    if player.entity().is_under_water(host) == Some(true) || !hud::drawn() {
        return;
    }
    let Some(held) = host
        .living(player.entity())
        .and_then(|living| living.hand_item(host, Hand::Main))
    else {
        return;
    };
    if loaded(&held) < 1 && player.has_infinite_materials(host) != Some(true) {
        return;
    }
    let Some(name) = held_gun(host) else {
        return;
    };
    // No mundo local os dados da arma estao a mao; num servidor, vale o padrao.
    let gun = GUNS.read_guard().get(&name).cloned();
    let (sound_name, wait) = gun.map_or((DEFAULT_FIRE.to_string(), 6), |gun| {
        (gun.sounds.fire().to_string(), gun.rate.max(1) as u32)
    });
    let own = effects::Cue {
        name: sound_name,
        emitter: player.entity().id(),
        volume: 1.0,
        pitch: 1.0,
        range: effects::SHOT_RANGE,
        heard_by_emitter: false,
    };
    effects::play(host, &own);
    *PENDING_SHOT.guard() = Some(aiming);
    start_recoil(host);
    PREDICTED.fetch_add(1, AtomicOrdering::Relaxed);
    PREDICT_FOR.store(20, AtomicOrdering::Relaxed);
    NEXT_SHOT.store(wait, AtomicOrdering::Relaxed);
}

fn predict_tick(host: &mut dyn ClientHost) {
    let wait = NEXT_SHOT.load(AtomicOrdering::Relaxed);
    NEXT_SHOT.store(wait.saturating_sub(1), AtomicOrdering::Relaxed);
    let left = PREDICT_FOR.load(AtomicOrdering::Relaxed);
    PREDICT_FOR.store(left.saturating_sub(1), AtomicOrdering::Relaxed);
    // Um tiro previsto que o servidor recusou nao pode calar o proximo.
    if left == 0 {
        PREDICTED.store(0, AtomicOrdering::Relaxed);
    }
    let shown = TIMING.guard().take();
    if let Some((got, answer)) = shown.filter(|_| host.setting_bool(DELAY_METER) == Some(true)) {
        let spent = SERVER_SPENT.load(AtomicOrdering::Relaxed);
        let line = format!("Tiro: chegou em {got} ms, calculo {spent} ms, resposta {answer} ms");
        let _ = host.show_action_bar(Text::literal(line));
    }
}

// Soma o recuo da arma ao que ja falta aplicar e comeca o coice dela na mao.
fn start_recoil(host: &dyn ClientHost) {
    let Some(aiming) = PENDING_SHOT.guard().take() else {
        return;
    };
    let Some(gun) = held_gun(host) else {
        return;
    };
    let (up, side) = animation::camera_kick(&gun);
    let mut scale = if aiming { AIM_RECOIL } else { 1.0 };
    // Crouching and standing still steadies a rifle.
    let still = host.local_player().is_some_and(|player| {
        let entity = player.entity();
        entity.is_shift_key_down(host) == Some(true)
            && entity
                .velocity(host)
                .is_some_and(|velocity| velocity[0].hypot(velocity[2]) < 0.02)
    });
    if still {
        scale *= hud::steady();
    }
    let drift = (random() as f32 * 2.0 - 1.0) * side * scale;
    let mut recoil = RECOIL.guard();
    recoil.rise += up * scale;
    recoil.recover += up * scale * RECOIL_RECOVER;
    recoil.side += drift;
    recoil.hold = RECOIL_HOLD;
    animation::play_shot(&gun, scale, aiming);
    animation::flash(&gun, random() as f32, random() < 0.5);
}

// Para esconder a particula de clarao do proprio atirador em primeira pessoa (ele ve o clarao desenhado na arma):
// quantos ticks desde o ultimo clique ela ainda pode chegar, e os olhos dele quando a camera e a dele.
static SHOT_WINDOW: AtomicU32 = AtomicU32::new(0);
static OWN_EYE: Mutex<Option<[f64; 3]>> = Mutex::new(None);
const SHOT_WINDOW_TICKS: u32 = 20;
// A particula de clarao nasce a menos que isto dos olhos de quem atirou.
const OWN_FLASH_RANGE: f64 = 3.0;

fn track_eye(host: &dyn ClientHost) {
    let left = SHOT_WINDOW.load(AtomicOrdering::Relaxed);
    SHOT_WINDOW.store(left.saturating_sub(1), AtomicOrdering::Relaxed);
    let eye = if host.camera_type().is_first_person() {
        host.camera().map(|camera| camera.position)
    } else {
        None
    };
    *OWN_EYE.guard() = eye;
}

pub fn particle_added(event: &mut ClientParticleAddedEvent<'_>) -> Flow {
    if SHOT_WINDOW.load(AtomicOrdering::Relaxed) == 0 {
        return Flow::Continue;
    }
    let is_flash = PARTICLE_KEYS
        .guard()
        .iter()
        .any(|(name, key)| *name == "scguns:muzzle_flash" && *key == event.options.ty);
    if !is_flash {
        return Flow::Continue;
    }
    let near = OWN_EYE
        .guard()
        .is_some_and(|eye| distance(eye, event.position) < OWN_FLASH_RANGE);
    let drawn = LAST_HELD.guard().as_deref().is_some_and(animation::draws_flash);
    if near && drawn {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

// Um passo do recuo por tick: a camera sobe (RECOIL_CLIMB do que falta a cada tick, e o fim de uma vez), fica levantada
// por RECOIL_HOLD ticks e so entao uma parte volta (um quarto do que falta a cada tick). Vira de lado do mesmo jeito
// que sobe. No Minecraft o angulo vertical negativo e olhar para cima.
fn apply_recoil(host: &mut dyn ClientHost) {
    let (pitch_by, yaw_by) = {
        let mut recoil = RECOIL.guard();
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
    // Na camera de frente a camera olha ao contrario do jogador: desvira antes de aplicar.
    let (yaw, pitch) = if host.camera_type().is_mirrored() {
        (camera.yaw - 180.0, -camera.pitch)
    } else {
        (camera.yaw, camera.pitch)
    };
    let _ = host.set_local_rotation(yaw + yaw_by, pitch + pitch_by);
}

// O balanco da visao ao andar, em blocos (para a direita, para cima). O jogo o multiplica na projecao, e a translacao
// dele fica na ultima coluna da matriz (dividida pela escala de cada eixo). Sem balanco a coluna e zero.
fn view_bob(host: &dyn ClientHost) -> [f32; 2] {
    let Some(camera) = host.camera() else {
        return [0.0, 0.0];
    };
    let (px, py) = (camera.projection[0], camera.projection[5]);
    if px.abs() < 1e-4 || py.abs() < 1e-4 {
        return [0.0, 0.0];
    }
    [
        (camera.projection[12] / px).clamp(-BOB_LIMIT, BOB_LIMIT),
        (camera.projection[13] / py).clamp(-BOB_LIMIT, BOB_LIMIT),
    ]
}

// O balanco que se aceita ler (em blocos): um valor maior que isso nao e balanco de andar.
const BOB_LIMIT: f32 = 0.25;

// A arma na mao principal, em primeira pessoa, a cada quadro: se e uma de nossas armas, o motor das animacoes
// soma a pose da mira e o coice a pose da mao.
pub fn render_hand(host: &dyn ClientHost, event: &mut RenderHandEvent<'_, '_>) -> Flow {
    if matches!(event.render.hand, Hand::Off) {
        // A mao secundaria: se a principal tem uma de nossas armas, o item dela desce enquanto se mira.
        if let Some(gun) = held_gun(host) {
            animation::offhand(&gun, &mut event.render.translation);
        }
        return Flow::Continue;
    }
    if !matches!(event.render.hand, Hand::Main) {
        return Flow::Continue;
    }
    let Some(stack) = event.render.stack else {
        return Flow::Continue;
    };
    let Some(gun) = gun_id(host, stack) else {
        return Flow::Continue;
    };
    let is_aiming = aiming(host).is_some();
    let left_handed = host.gui_options().main_hand_left;
    let partial = event.render.partial;
    if animation::has_model(&gun) {
        // A arma tem modelo proprio: desenhamos a mao com caixas no lugar do desenho do jogo. Se nada for desenhado
        // (a textura nao foi achada, por exemplo), o jogo desenha como sempre.
        let mut translation = [0.0_f32; 3];
        let mut rotation = [0.0_f32; 3];
        animation::apply(
            &gun,
            is_aiming,
            left_handed,
            view_bob(host),
            partial,
            &mut translation,
            &mut rotation,
        );
        let hold = animation::hold(&gun, left_handed);
        for axis in 0..3 {
            translation[axis] += hold[axis];
        }
        let side = if left_handed { -1.0 } else { 1.0 };
        let equip = event.render.equip;
        if animation::draw_model(
            &mut *event.draw,
            &gun,
            translation,
            rotation,
            side,
            equip,
            partial,
            host.local_player_arm_skin(),
        ) {
            return Flow::Cancel;
        }
    }
    animation::apply(
        &gun,
        is_aiming,
        left_handed,
        view_bob(host),
        partial,
        &mut event.render.translation,
        &mut event.render.rotation,
    );
    Flow::Continue
}

// O clique esquerdo no cliente. Com uma arma na mao principal ele nunca ataca nem quebra bloco: e cancelado, e
// um clique novo (nao a tecla segurada) pede o tiro ao servidor.
pub fn attack_key(
    host: &mut dyn ClientHost,
    event: &mut InteractionKeyMappingTriggeredEvent,
) -> Flow {
    if event.key == InteractionKey::Use {
        // Com uma arma na mao principal o botao direito mira (segurado) e nao usa nada: sem isto a mira repetia o uso a
        // cada 4 ticks (por tocha, abrir porta...). Um clique rapido e refeito no client_tick e passa aqui.
        if held_gun(host).is_none() || USE_REPLAY.load(AtomicOrdering::Relaxed) > 0 {
            return Flow::Continue;
        }
        if event.attempt == InteractionAttempt::Press {
            USE_PRESSED.store(true, AtomicOrdering::Relaxed);
        }
        event.swing_hand = false;
        return Flow::Cancel;
    }
    if event.key != InteractionKey::Attack || event.hand != Hand::Main {
        return Flow::Continue;
    }
    if held_gun(host).is_none() {
        return Flow::Continue;
    }
    if event.attempt == InteractionAttempt::Press {
        SHOT_WINDOW.store(SHOT_WINDOW_TICKS, AtomicOrdering::Relaxed);
        let aim = i32::from(aiming(host).is_some());
        *CLICK_AT.guard() = Some(Instant::now());
        if let Some(token) = FIRE.guard().as_ref() {
            let _ = token.send(host, &VarInt(aim));
        }
        predict(host, aim != 0);
    }
    // Cancelar o clique nao impede o braco de balancar: sem isto o balanco padrao do jogo levanta a arma a cada tiro
    // e se mistura com o coice (e os outros jogadores veem o braco batendo).
    event.swing_hand = false;
    Flow::Cancel
}

// A tecla de recarregar, conferida a cada tick do cliente. O clique da tecla e sempre consumido (sem tela
// aberta), e so vira pedido ao servidor com uma de nossas armas na mao.
pub fn client_tick(host: &mut dyn ClientHost) {
    animation::tick();
    track_eye(host);
    bullets::client_tick(host);
    effects::client_tick(host, |name| {
        PARTICLE_KEYS
            .guard()
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, key)| *key)
    });
    predict_tick(host);
    track_use(host);
    track_held(host);
    start_reload_clip(host);
    hud::client_tick(host);
    start_recoil(host);
    apply_recoil(host);
    if host.consume_click(MOD_ID, RELOAD_KEY) && held_gun(host).is_some() {
        if let Some(token) = RELOAD.guard().as_ref() {
            let _ = token.send(host, &VarInt(0));
        }
    }
}

// O pedido de tiro chegou ao servidor.
pub fn fire(aim: i32, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|_| "sem jogador".to_string())?;
    let host = cx.server_host().map_err(|_| "sem servidor".to_string())?;
    let aiming = aim != 0;
    if let Some(click) = *CLICK_AT.guard() {
        SERVER_GOT.store(click.elapsed().as_millis() as u64, AtomicOrdering::Relaxed);
    }
    let started = Instant::now();
    let shot = shoot(host, player, aiming);
    SERVER_SPENT.store(started.elapsed().as_millis() as u64, AtomicOrdering::Relaxed);
    // O tiro saiu: avisa o atirador para o cliente dele dar o recuo da camera (e se estava mirando).
    if shot {
        if let Some(token) = RECOIL_MSG.guard().as_ref() {
            let _ = token.reply(cx, &VarInt(i32::from(aiming)));
        }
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
fn with_loaded(stack: &ItemStack, count: i32, round: Option<&str>) -> Option<ItemStack> {
    let mut data = crate::blueprint::stored_data(stack);
    data.insert("loaded".into(), Tag::Int(count));
    if let Some(round) = round {
        ammo::mark(&mut data, round);
    }
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(data));
    let mut new = stack.clone();
    new.apply_components(&patch).ok()?;
    Some(new)
}

// Um som de arma do jogador, para quem estiver perto: cada cliente o toca no mundo, acompanhando quem o fez.
fn sound(host: &mut dyn ServerHost, player: PlayerRef, name: &str, volume: f32, pitch: f32) {
    cue(host, player.entity(), name, volume, pitch, effects::HANDLING_RANGE, false);
}

pub(crate) fn cue(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    name: &str,
    volume: f32,
    pitch: f32,
    range: f64,
    heard_by_emitter: bool,
) {
    if let (Some(level), Some(at)) = (entity.level(host), entity.eye_position(host)) {
        let cue = effects::Cue {
            name: name.to_string(),
            emitter: entity.id(),
            volume,
            pitch,
            range,
            heard_by_emitter,
        };
        effects::send_cue(host, level, at, cue);
    }
}

// As chaves das particulas do tiro. O jogo so resolve as particulas na hora do registro, entao todas as que uma arma
// pode usar (a lista KNOWN) sao pedidas la e guardadas aqui.
static PARTICLE_KEYS: Mutex<Vec<(&'static str, ParticleKey)>> = Mutex::new(Vec::new());

pub fn register_particles(registrar: &mut dyn Registrar) {
    let mut keys = PARTICLE_KEYS.guard();
    keys.clear();
    for &name in KNOWN {
        keys.push((name, registrar.particle_key(name)));
    }
}

// Uma rajada de particulas que espera alguns ticks depois do tiro (o `delay` dela), com o ponto de onde vai sair.
struct PendingParticles {
    player: u128,
    left: i32,
    name: String,
    at: [f64; 3],
    spread: f64,
    speed: f64,
    count: i32,
    ring: f64,
}

static PENDING_PARTICLES: Mutex<Vec<PendingParticles>> = Mutex::new(Vec::new());

// Manda uma rajada ao nivel, com a chave do tipo dela. Um tipo sem chave so deixa a rajada de fora.
fn send_burst(
    host: &mut dyn ServerHost,
    level: LevelRef,
    name: &str,
    at: [f64; 3],
    spread: f64,
    speed: f64,
    count: i32,
    ring: f64,
) {
    let key = PARTICLE_KEYS
        .guard()
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, key)| key.clone());
    let Some(key) = key else {
        return;
    };
    if ring > 0.0 {
        // O cliente monta o anel: uma mensagem em vez de uma por nuvem.
        let ring = effects::Ring {
            particle: name.to_string(),
            center: at,
            radius: ring,
            spread,
            count,
        };
        effects::send_ring(host, level, ring);
        return;
    }
    let _ = level.send_particles(
        host,
        &ParticleOptions::simple(key),
        None,
        at,
        [spread; 3],
        speed,
        count,
    );
}

// Solta as particulas do tiro (o clarao e a fumaca da arma) na frente do atirador, mais o `muzzle` da arma e o `offset`
// de cada rajada. As que tem `delay` esperam na fila alguns ticks. O servidor as manda a quem esta perto.
fn spawn_particles(
    host: &mut dyn ServerHost,
    level: LevelRef,
    // O jogador das rajadas atrasadas; sem ele (um mob) todas saem na hora.
    player: Option<u128>,
    gun: &Gun,
    origin: [f64; 3],
    look: [f64; 3],
) {
    if gun.particles.bursts.is_empty() {
        return;
    }
    let muzzle = muzzle_point(origin, look, gun.particles.muzzle);
    for burst in &gun.particles.bursts {
        let at = muzzle_point(muzzle, look, burst.offset);
        if let Some(player) = player.filter(|_| burst.delay > 0) {
            PENDING_PARTICLES.guard().push(PendingParticles {
                player,
                left: burst.delay,
                name: burst.name.clone(),
                at,
                spread: burst.spread,
                speed: burst.speed,
                count: burst.count,
                ring: burst.ring,
            });
        } else {
            send_burst(
                host, level, &burst.name, at, burst.spread, burst.speed, burst.count, burst.ring,
            );
        }
    }
}

// O tick da fila de particulas: manda as rajadas que chegaram a hora e descarta as de quem saiu do jogo.
fn tick_pending_particles(host: &mut dyn ServerHost) {
    let mut pending = std::mem::take(&mut *PENDING_PARTICLES.guard());
    if pending.is_empty() {
        return;
    }
    pending.retain_mut(|burst| {
        burst.left -= 1;
        if burst.left > 0 {
            return true;
        }
        if let Some(player) = host.player(burst.player) {
            if let Some(level) = player.level(host) {
                send_burst(
                    host,
                    level,
                    &burst.name,
                    burst.at,
                    burst.spread,
                    burst.speed,
                    burst.count,
                    burst.ring,
                );
            }
        }
        false
    });
    PENDING_PARTICLES.guard().extend(pending);
}

// O servidor nao confia no cliente: a arma, a direcao, o intervalo e a municao saem do que ele mesmo ve.
fn shoot(host: &mut dyn ServerHost, player: PlayerRef, aiming: bool) -> bool {
    let entity = player.entity();
    let Some(living) = host.living(entity) else {
        return false;
    };
    let Some(held) = living.hand_item(host, Hand::Main) else {
        return false;
    };
    let Some(gun) = gun_for(host, &held) else {
        return false;
    };
    if player.has_item_cooldown(host, &gun.id) != Some(false) {
        return false;
    }
    let (Some(eye), Some(look), Some(dimension)) = (
        entity.eye_position(host),
        entity.view_vector(host),
        player.dimension(host),
    ) else {
        return false;
    };

    // Fora do Criativo a arma precisa ter municao carregada (a tecla de recarga enche a arma).
    let creative = player.has_infinite_materials(host) == Some(true);
    let rounds = loaded(&held);
    if !creative && rounds < 1 {
        sound(host, player, "minecraft:block.dispenser.fail", 0.6, 1.4);
        return false;
    }

    // Draw time (pistols have none).
    if !quirks::draw_ready(host, player, gun.draw) {
        return false;
    }
    if quirks::wet_powder(host, entity, eye) {
        sound(host, player, "minecraft:block.fire.extinguish", 0.5, 1.8);
        let _ = player.set_item_cooldown(host, &gun.id, gun.rate.max(10));
        return false;
    }
    if gun.heavy {
        quirks::jump_boost(host, entity, look);
    }

    // As balas saem dos olhos (assim uma parede colada no jogador as segura), na direcao do olhar, espalhada se a
    // arma tiver dispersao. O dano do tiro e dividido por igual entre elas. `pos`, a frente, e de onde saem as
    // particulas.
    let start = [eye[0], eye[1] - 0.1, eye[2]];
    let pos = [
        start[0] + look[0] * MUZZLE,
        start[1] + look[1] * MUZZLE,
        start[2] + look[2] * MUZZLE,
    ];
    let muzzle = muzzle_point(pos, look, gun.particles.muzzle);
    let dimension = dimension.to_string();
    let pellets = gun.pellets.clamp(1, MAX_PELLETS);
    let damage = gun.damage / f64::from(pellets);
    let spread = if aiming {
        gun.spread * AIM_SPREAD
    } else {
        gun.spread
    };
    let round = ammo::for_shot(host, player, &gun, &held, creative);
    let shot = SHOTS.fetch_add(1, AtomicOrdering::Relaxed);
    for _ in 0..pellets {
        let direction = if spread > 0.0 {
            scatter(look, spread)
        } else {
            look
        };
        BULLETS.guard().push(Bullet {
            owner: player.uuid(),
            mob: None,
            dimension: dimension.clone(),
            gun: gun.clone(),
            origin: start,
            muzzle,
            at: start,
            velocity: direction.map(|value| value * gun.speed),
            age: 0,
            clock: None,
            stalled: 0,
            pierce: gun.pierce,
            passed: None,
            wet: false,
            ammo: round.clone(),
            shot,
            damage: damage as f32,
        });
    }

    // So depois do tiro sair e que a municao carregada e gasta, e a arma se desgasta. No Criativo a espera
    // segue o carregador da arma; fora dele, a espera entre os tiros do carregador e o `rate`.
    let wait = if creative {
        next_wait(player.uuid(), &gun)
    } else {
        if let (Some(new), Some(slot)) = (with_loaded(&held, rounds - 1, None), player.selected_slot(host)) {
            let _ = player.set_inventory_slot(host, slot as u32, Some(new));
        }
        gun.rate
    };
    let _ = living.hurt_and_break(host, EquipmentSlot::MainHand, gun.wear);
    let _ = player.set_item_cooldown(host, &gun.id, wait);
    // O atirador ja o ouviu no clique.
    let (name, volume) = (gun.sounds.fire(), gun.sounds.fire_volume());
    cue(host, player.entity(), name, volume, 1.0, effects::SHOT_RANGE, true);
    queue_shot_sounds(player.uuid(), &gun);
    // O primeiro trecho sai ja, sem esperar o fim do tick.
    let (mut mine, others): (Vec<Bullet>, Vec<Bullet>) = std::mem::take(&mut *BULLETS.guard())
        .into_iter()
        .partition(|bullet| bullet.shot == shot);
    let mut batch = Batch::default();
    mine.retain_mut(|bullet| fly(host, bullet, &mut batch));
    batch.send(host);
    BULLETS.guard().extend(others.into_iter().chain(mine));
    if let Some(level) = player.level(host) {
        spawn_particles(host, level, Some(player.uuid()), &gun, pos, look);
        world::noise(host, level, player);
    }
    true
}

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

pub fn random() -> f64 {
    let mut state = RANDOM.guard();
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
    let started = start_reload(host, player);
    // A recarga comecou: avisa o jogador (e quanto ela leva) para o cliente tocar a animacao.
    if let Some(ticks) = started {
        if let Some(token) = RELOAD_MSG.guard().as_ref() {
            let _ = token.reply(cx, &VarInt(ticks));
        }
    }
    Ok(())
}

// Comeca a recarga se a arma na mao tem lugar, ha municao no inventario e a arma nao esta esperando. A espera
// do item (e a barra sobre ele) dura a recarga inteira, e tambem impede o tiro enquanto ela corre.
fn start_reload(host: &mut dyn ServerHost, player: PlayerRef) -> Option<i32> {
    let Some(living) = host.living(player.entity()) else {
        return None;
    };
    let Some(held) = living.hand_item(host, Hand::Main) else {
        return None;
    };
    let Some(gun) = gun_for(host, &held) else {
        return None;
    };
    // No Criativo nao ha recarga, e uma arma cheia nao recarrega.
    if player.has_infinite_materials(host) == Some(true)
        || player.has_item_cooldown(host, &gun.id) != Some(false)
        || loaded(&held) >= i32::from(gun.magazine)
    {
        return None;
    }
    let Some(slot) = player.selected_slot(host) else {
        return None;
    };
    let next = ammo::next(host, player, &gun, &held, loaded(&held));
    if next.is_none_or(|id| ammo::stacks(host, player, &id).is_empty()) {
        sound(host, player, "minecraft:block.dispenser.fail", 0.6, 1.4);
        return None;
    }
    RELOADS.guard().push(Reload {
        player: player.uuid(),
        gun: gun.clone(),
        slot,
        left: gun.reload,
    });
    let _ = player.set_item_cooldown(host, &gun.id, gun.reload);
    // Uma arma com sons de recarga toca os dela, marcados no tempo; sem eles, ficam os dois do jogo, o de comecar e
    // o de terminar.
    if gun.sounds.reload.is_empty() {
        sound(host, player, "minecraft:item.crossbow.loading_start", 0.8, 1.0);
    } else {
        play_reload_cues(host, player, &gun, -1, 0);
    }
    Some(gun.reload)
}

// O tick das recargas em andamento.
fn tick_reloads(host: &mut dyn ServerHost) {
    let mut reloads = std::mem::take(&mut *RELOADS.guard());
    if reloads.is_empty() {
        return;
    }
    reloads.retain_mut(|reload| reload_step(host, reload));
    RELOADS.guard().extend(reloads);
}

// Toca os sons da recarga que caem entre dois momentos dela (em ticks desde o comeco): `previous` exclusive e
// `now` inclusive. Os que passam do tempo da recarga nunca tocam, e uma recarga cancelada nao toca os que faltam.
fn play_reload_cues(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    gun: &Gun,
    previous: i32,
    now: i32,
) {
    for cue in due(&gun.sounds.reload, previous, now) {
        sound(host, player, &cue.name, cue.volume, cue.pitch);
    }
}

// Um som que toca um pouco depois do tiro (o `shot` dos sons da arma), esperando na fila.
struct PendingSound {
    player: u128,
    left: i32,
    name: String,
    volume: f32,
    pitch: f32,
}

static PENDING_SOUNDS: Mutex<Vec<PendingSound>> = Mutex::new(Vec::new());

// Poe na fila os sons que tocam depois do tiro, cada um com os ticks que faltam.
fn queue_shot_sounds(player: u128, gun: &Gun) {
    if gun.sounds.shot.is_empty() {
        return;
    }
    PENDING_SOUNDS
        .guard()
        .extend(gun.sounds.shot.iter().map(|cue| PendingSound {
            player,
            left: cue.at,
            name: cue.name.clone(),
            volume: cue.volume,
            pitch: cue.pitch,
        }));
}

// O tick da fila: toca o que chegou a hora, e descarta o de quem saiu do jogo.
fn tick_shot_sounds(host: &mut dyn ServerHost) {
    let mut pending = std::mem::take(&mut *PENDING_SOUNDS.guard());
    if pending.is_empty() {
        return;
    }
    pending.retain_mut(|sound_left| {
        sound_left.left -= 1;
        if sound_left.left > 0 {
            return true;
        }
        if let Some(player) = host.player(sound_left.player) {
            sound(
                host,
                player,
                &sound_left.name,
                sound_left.volume,
                sound_left.pitch,
            );
        }
        false
    });
    PENDING_SOUNDS.guard().extend(pending);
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
        let _ = player.remove_item_cooldown(host, &reload.gun.id);
        return false;
    }
    reload.left -= 1;
    let elapsed = reload.gun.reload - reload.left;
    play_reload_cues(host, player, &reload.gun, elapsed - 1, elapsed);
    if reload.left > 0 {
        return true;
    }
    finish_reload(host, player, &reload.gun, reload.slot);
    false
}

// A recarga terminou: passa a municao do inventario para a arma, ate encher o carregador.
fn finish_reload(host: &mut dyn ServerHost, player: PlayerRef, gun: &Gun, slot: usize) {
    let Some(held) = host
        .living(player.entity())
        .and_then(|living| living.hand_item(host, Hand::Main))
    else {
        return;
    };
    let have = loaded(&held).max(0);
    let mut needed = u32::from(gun.magazine).saturating_sub(have as u32);
    let mut taken = 0;
    let Some(round) = ammo::next(host, player, gun, &held, have) else {
        return;
    };
    for (index, stack) in ammo::stacks(host, player, &round) {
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
    if let Some(new) = with_loaded(&held, have + taken as i32, Some(&round)) {
        let _ = player.set_inventory_slot(host, slot as u32, Some(new));
    }
    if gun.sounds.reload.is_empty() {
        sound(host, player, "minecraft:item.crossbow.loading_end", 0.8, 1.0);
    }
}

// O tick do servidor: cada bala anda o seu trecho.
pub fn server_tick(host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
    if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
        return;
    }
    tick_reloads(host);
    tick_shot_sounds(host);
    tick_pending_particles(host);
    mobs::tick(host);
    mannequin::tick(host);
    world::tick(host);
    let mut bullets = std::mem::take(&mut *BULLETS.guard());
    if bullets.is_empty() {
        return;
    }
    let mut batch = Batch::default();
    bullets.retain_mut(|bullet| fly(host, bullet, &mut batch));
    batch.send(host);
    BULLETS.guard().extend(bullets);
}

static SHOTS: AtomicU64 = AtomicU64::new(0);
// Os pares (tiro, alvo) que ja gastaram o escudo.
static SHIELDED: Mutex<Vec<(u64, u128)>> = Mutex::new(Vec::new());
// A penalidade do machado: 5 segundos.
const SHIELD_COOLDOWN: i32 = 100;

// Se o alvo segura a bala no escudo: esta bloqueando e de frente para de onde ela vem. O mod decide pela direcao da
// bala (vale ate para o proprio tiro), gasta o escudo e, conforme a arma, o poe em recarga.
fn shield_stops(host: &mut dyn ServerHost, victim: EntityRef, bullet: &Bullet) -> bool {
    let Some(living) = host.living(victim) else {
        return false;
    };
    if living.is_blocking(host) != Some(true) {
        return false;
    }
    let Some(view) = victim.view_vector(host) else {
        return false;
    };
    // So conta o rumo na horizontal, como no jogo.
    if view[0] * bullet.velocity[0] + view[2] * bullet.velocity[2] >= 0.0 {
        return false;
    }
    let slot = match living.used_item_hand(host) {
        Some(Hand::Main) => EquipmentSlot::MainHand,
        _ => EquipmentSlot::OffHand,
    };
    let Some(uuid) = victim.uuid(host) else {
        return true;
    };
    {
        let mut paid = SHIELDED.guard();
        if paid.contains(&(bullet.shot, uuid)) {
            return true;
        }
        if paid.len() >= 64 {
            paid.remove(0);
        }
        paid.push((bullet.shot, uuid));
    }
    let shield = living.equipment(host, slot);
    let at = bullet.at;
    if let Some(level) = victim.level(host) {
        let spot = victim.eye_position(host).unwrap_or(at);
        let _ = level.play_sound(host, "minecraft:item.shield.block", spot, SoundSource::Players, 1.0, 1.0);
    }
    let _ = living.hurt_and_break(host, slot, bullet.gun.shield_wear);
    if random() < bullet.gun.shield_disable {
        if let (Some(shield), Some(player)) = (shield, host.player(uuid)) {
            let group = host.item_cooldown_group(&shield);
            let _ = player.set_item_cooldown(host, &group, SHIELD_COOLDOWN);
            let _ = living.release_using_item(host);
        }
    }
    true
}

// A bala parada no ar: um risco curto onde ela esta, reenviado a cada tick.
fn show_still(batch: &mut Batch, bullet: &Bullet) {
    let direction = normalize(bullet.velocity);
    batch.tracers.push((
        bullet.dimension.clone(),
        Tracer {
            from: std::array::from_fn(|axis| bullet.at[axis] - direction[axis] * 0.6),
            to: bullet.at,
            first: true,
            hit_block: false,
        },
    ));
}

// Um tick de voo: para na primeira parede (quebrando os blocos frageis) ou na primeira criatura do caminho. Devolve
// se a bala continua.
// Uma entidade viva por perto: a referencia, a caixa e o uuid.
type Near = (EntityRef, [[f64; 3]; 2], Option<u128>);

// O que as balas de uma mesma leva (um tiro, ou um tick) dividem, para nao perguntar tudo de novo a cada pelota.
#[derive(Default)]
struct Batch {
    // Blocos ja conferidos sem nada fragil para quebrar, e sem agua.
    swept: BTreeSet<[i32; 3]>,
    dry: BTreeSet<[i32; 3]>,
    // Blocos que ja fizeram som, fumaca e lascas, e portas ja arrombadas.
    struck: BTreeSet<[i32; 3]>,
    doors: BTreeSet<[i32; 3]>,
    // A ultima busca de entidades: a caixa e o que havia nela.
    near: Option<([f64; 3], [f64; 3], Vec<Near>)>,
    // Head boxes already measured, by entity uuid.
    heads: BTreeMap<u128, Option<[[f64; 3]; 2]>>,
    // Os trechos de voo, por dimensao, enviados juntos no fim.
    tracers: Vec<(String, Tracer)>,
}

impl Batch {
    // As entidades vivas na caixa; uma busca maior serve as pelotas seguintes.
    fn living(
        &mut self,
        host: &mut dyn ServerHost,
        level: LevelRef,
        low: [f64; 3],
        high: [f64; 3],
    ) -> &[Near] {
        let covered = self.near.as_ref().is_some_and(|(min, max, _)| {
            (0..3).all(|axis| min[axis] <= low[axis] && max[axis] >= high[axis])
        });
        if !covered {
            let low = low.map(|value| value - 3.0);
            let high = high.map(|value| value + 3.0);
            let mut found = Vec::new();
            for entity in level.entities_in(host, low, high).unwrap_or_default() {
                if host.living(entity).is_none() {
                    continue;
                }
                let Some(corners) = entity.bounding_box(host) else {
                    continue;
                };
                found.push((entity, corners, entity.uuid(host)));
            }
            self.near = Some((low, high, found));
        }
        self.near
            .as_ref()
            .map_or(&[][..], |(_, _, found)| found.as_slice())
    }

    fn send(mut self, host: &mut dyn ServerHost) {
        while let Some((dimension, _)) = self.tracers.first().cloned() {
            let (here, rest): (Vec<_>, Vec<_>) = self
                .tracers
                .into_iter()
                .partition(|(other, _)| *other == dimension);
            self.tracers = rest;
            if let Some(level) = host.level(&dimension) {
                bullets::send(host, level, here.into_iter().map(|(_, tracer)| tracer).collect());
            }
        }
    }
}

fn fly(host: &mut dyn ServerHost, bullet: &mut Bullet, batch: &mut Batch) -> bool {
    // A bala segue mesmo que quem atirou tenha morrido ou saido.
    let Some(level) = host.level(&bullet.dimension) else {
        return false;
    };
    let from = bullet.at;
    // O primeiro trecho sai sempre; depois, so quando o relogio do mundo anda.
    let clock = level.game_time(host);
    if bullet.clock.is_some() && bullet.clock == clock {
        // Um tick igual e so o do proprio disparo; dois ou mais, o mundo esta parado.
        bullet.stalled = bullet.stalled.saturating_add(1);
        if bullet.stalled > 1 {
            show_still(batch, bullet);
        }
        return true;
    }
    bullet.clock = clock;
    bullet.stalled = 0;
    bullet.age += 1;
    let mut to: [f64; 3] = std::array::from_fn(|axis| from[axis] + bullet.velocity[axis]);
    let mut wall = false;
    // O bloco em que ela parou.
    let mut struck = None;
    // Cada bloco fragil acertado quebra e o caminho e conferido de novo.
    for attempt in 0..8 {
        let Some(hit) = level.clip(host, from, to, ClipBlock::Collider, ClipFluid::None) else {
            // Um trecho fora do mundo carregado.
            return false;
        };
        if hit.miss {
            break;
        }
        if attempt < 7 && break_if_fragile(
            host,
            level,
            hit.block,
            bullet.gun.heavy,
            &bullet.dimension,
            bullet.owner,
        ) {
            continue;
        }
        to = hit.location;
        struck = Some(hit.block);
        // Uma porta arrombada nao fica com a marca do tiro.
        wall = !(bullet.gun.heavy && {
            // A porta leva um empurrao por leva, e nao um por pelota.
            let column = [hit.block[0], 0, hit.block[2]];
            batch.doors.contains(&column)
                || (impact::force_door(host, level, hit.block, bullet.velocity)
                    && batch.doors.insert(column))
        });
        break;
    }
    // Os frageis sem colisao (tochas, por exemplo).
    if distance(from, to) > 0.0001 {
        sweep(
            host,
            level,
            from,
            to,
            bullet.gun.heavy,
            &bullet.dimension,
            bullet.owner,
            &mut batch.swept,
        );
    }
    let low = std::array::from_fn(|axis| from[axis].min(to[axis]) - 1.0);
    let high = std::array::from_fn(|axis| from[axis].max(to[axis]) + 1.0);
    let mut target: Option<(f64, EntityRef, bool)> = None;
    // A little past this tick's end, for a head just beyond it.
    let reach: [f64; 3] = std::array::from_fn(|axis| to[axis] + bullet.velocity[axis] * 0.15);
    let nearby = batch.living(host, level, low, high).to_vec();
    for (entity, corners, uuid) in nearby {
        // O atirador so e ignorado na saida do cano.
        if (bullet.age == 1 && uuid == Some(bullet.owner))
            || (uuid.is_some() && uuid == bullet.passed)
        {
            continue;
        }
        let body = bullets::hit_box(from, to, corners);
        // Heads of long bodies stick out of the body box.
        let wide = [
            corners[0].map(|value| value - 1.2),
            corners[1].map(|value| value + 1.2),
        ];
        if bullets::hit_box(from, to, wide).is_none() {
            continue;
        }
        let head = match uuid {
            Some(uuid) => *batch
                .heads
                .entry(uuid)
                .or_insert_with(|| headshot::head_box(host, entity)),
            None => headshot::head_box(host, entity),
        };
        let on_head = head.and_then(|head| headshot::crosses(from, reach, head));
        // A head outside the body box is a hit on its own, but only within this tick's stretch.
        let head_only = head.and_then(|head| headshot::crosses(from, to, head));
        if let Some(t) = body.or(head_only) {
            if target.is_none_or(|(best, _, _)| t < best) {
                target = Some((t, entity, on_head.is_some()));
            }
        }
    }
    if let Some((t, _, _)) = target {
        to = std::array::from_fn(|axis| from[axis] + (to[axis] - from[axis]) * t);
        wall = false;
    }
    // O alvo, a TNT, o sino, o som e as lascas do bloco; a TNT nao fica com marca.
    let mut stopped = false;
    if let Some(pos) = struck.filter(|_| wall && target.is_none()) {
        // Som, lascas e fumaca uma vez por bloco; a marca fica para cada pelota.
        if batch.struck.insert(pos) {
            stopped = true;
            wall = world::strike(host, level, pos, to, &bullet.dimension);
        }
    }
    let first = bullet.age == 1;
    batch.tracers.push((
        bullet.dimension.clone(),
        Tracer {
            from: if first { bullet.muzzle } else { from },
            to,
            first,
            hit_block: wall,
        },
    ));
    if let Some((_, victim, critical)) = target {
        if shield_stops(host, victim, bullet) {
            send_burst(host, level, "minecraft:crit", to, 0.05, 0.1, 4, 0.0);
            return false;
        }
        let owner = match bullet.mob {
            Some(mob) => host.entity(mob),
            None => host.player(bullet.owner).map(|player| player.entity()),
        };
        let extra = bullet
            .ammo
            .as_deref()
            .map_or(1.0, |ammo| ammo::multiplier(host, ammo, victim));
        let head = if critical { headshot::MULTIPLIER } else { 1.0 };
        let damage =
            bullet.damage * head * (falloff(&bullet.gun, distance(bullet.origin, to)) * extra) as f32;
        if critical {
            headshot::effects(host, level, to);
        }
        // Zera a espera de dano para cada pelota contar. O atirador como causador direto faz o empurrao (e o
        // escudo) valerem a partir dele.
        let _ = victim.set_damage_cooldown_time(host, 0);
        // Cada morte sorteia uma das mensagens. Se o tipo de dano nao pegar, vale o da flecha.
        let pick = (random() * DAMAGE_TYPES.len() as f64) as usize % DAMAGE_TYPES.len();
        if victim.hurt(host, DAMAGE_TYPES[pick], damage, owner, owner) != Some(true) {
            let _ = victim.hurt(host, "minecraft:arrow", damage, owner, owner);
        }
        if bullet.gun.heavy {
            let away = distance(bullet.origin, to);
            quirks::point_blank(host, victim, bullet.shot, away, bullet.velocity);
        }
        if let (Some(ammo), Some(living)) = (bullet.ammo.as_deref(), host.living(victim)) {
            ammo::affect(host, ammo, victim, living, bullet.shot);
        }
        send_burst(host, level, "minecraft:crit", to, 0.05, 0.1, 4, 0.0);
        // A rifle bullet goes through the first target and keeps half of its damage.
        if bullet.pierce > 0 {
            bullet.pierce -= 1;
            bullet.damage *= 0.5;
            bullet.passed = victim.uuid(host);
            bullet.at = to;
            return true;
        }
        return false;
    }
    if stopped {
        send_burst(host, level, "minecraft:smoke", to, 0.03, 0.01, 3, 0.0);
    }
    if struck.is_some() && target.is_none() && (stopped || wall) {
        return false;
    }
    if !world::water(host, level, bullet, from, to, &mut batch.dry) {
        return false;
    }
    bullet.at = to;
    bullet.velocity[1] -= bullet.gun.gravity;
    bullet.age < bullet.gun.life
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (x, y, z) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    (x * x + y * y + z * z).sqrt()
}

// Confere os blocos ao longo do caminho, de SWEEP_STEP em SWEEP_STEP, e um pouco alem do fim: o bloco onde a
// bala parou (vidro, Glowstone...) fica logo depois do ponto em que ela foi detida.
fn sweep(
    host: &mut dyn ServerHost,
    level: LevelRef,
    from: [f64; 3],
    to: [f64; 3],
    heavy: bool,
    dimension: &str,
    shooter: u128,
    swept: &mut BTreeSet<[i32; 3]>,
) {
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
            if !swept.contains(&pos)
                && !break_if_fragile(host, level, pos, heavy, dimension, shooter)
            {
                swept.insert(pos);
            }
        }
        if along >= length + 0.3 {
            break;
        }
        along += SWEEP_STEP;
    }
}

// Quebra o bloco se for fragil: nao e ar nem planta solta, a dureza e baixa e ele nao esta na tag de excecoes.
fn break_if_fragile(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    heavy: bool,
    dimension: &str,
    shooter: u128,
) -> bool {
    let Some(state) = level.block_state(host, pos) else {
        return false;
    };
    // Blocks in this tag break whatever their hardness (pointed dripstone: what hangs below falls, as in vanilla).
    let always = level
        .block(host, pos)
        .is_some_and(|key| host.block_in_tag(key, ALWAYS_BREAKS) == Some(true));
    if !always {
        let facts = host.block_states();
        if facts.replaceable(state) != Some(false) {
            return false;
        }
        match facts.destroy_speed(state) {
            Some(hardness) if (0.0..=MAX_HARDNESS).contains(&hardness) => {}
            _ => return false,
        }
    }
    let Some(key) = level.block(host, pos) else {
        return false;
    };
    // So quebra com certeza de que o bloco nao esta na lista de excecoes (se a tag nao estiver disponivel, nao quebra).
    if host.block_in_tag(key, BREAKABLE_EXCEPTIONS) != Some(false) {
        return false;
    }
    if quirks::is_lit_flame(host, level, pos) {
        return false;
    }
    if !heavy && host.block_in_tag(key, HEAVY_ONLY) != Some(false) {
        return false;
    }
    let contents = impact::contents(host, level, pos);
    let _ = level.destroy_block(host, pos, true, None, false);
    impact::release(host, level, pos, contents, dimension, shooter);
    true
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
