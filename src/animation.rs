// O motor das animacoes das armas na mao (primeira pessoa): so o essencial para elas acontecerem.
// Cada animacao e um arquivo JSON em `assets/<namespace>/gun_animations/<tipo>/<arma>.json`, lido na recarga dos
// recursos (resource packs podem trocar ou acrescentar). Uma arma sem arquivo usa a animacao padrao do tipo.
// Tipos hoje: `shot` (o coice do tiro e o recuo da camera), `aim` (onde a arma termina ao mirar e o zoom), `model` (o
// modelo da arma em ossos para desenhar a mao com caixas) e `clip` (as animacoes dos ossos: tiro, sacar, recarga),
// os dois ultimos so para as armas que ja tem. Os hooks que o jogo chama ficam no lib.rs e so
// repassam para ca. Translacoes em blocos e rotacoes em graus, no espaco da mao: +x direita, +y cima, +z vem para o
// jogador, e um giro positivo no eixo x levanta o cano.

use mod_api::serde_json::{self, Value};
use mod_api::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex, RwLock};
use crate::locks::{MutexExt, RwLockExt};

// A pasta de assets lida, e as subpastas de cada tipo.
const DIRECTORY: &str = "gun_animations";
const SHOT: &str = "shot";
const AIM: &str = "aim";
const MODEL: &str = "model";
const CLIP: &str = "clip";

// Um coice: a pose no pico e os ticks que ele leva para subir ao pico e para voltar, e o recuo da camera a cada tiro
// (`camera_up` e o quanto ela sobe e `camera_side` o desvio maximo para o lado, em graus).
#[derive(Clone, Copy)]
struct Shot {
    translation: [f32; 3],
    rotation: [f32; 3],
    rise: f32,
    fall: f32,
    camera_up: f32,
    camera_side: f32,
}

// A mira: onde o centro da arma termina com a mira cheia, `position` em blocos medido a partir do centro da tela
// ([direita, cima, perto de voce]; [0, 0, 0] poe a arma exatamente no centro), a rotacao nesse ponto, os ticks que
// ela leva para chegar (`enter`) e para sair (`exit`) e quantos blocos o item da outra mao desce enquanto se mira
// (`offhand_drop`; 0 deixa a outra mao como esta, para as armas que o personagem segura com as duas maos), e o
// quanto o campo de visao fecha ao mirar (`zoom`; 1 nao muda nada, menos que isso aproxima a imagem). `hold` e a pose
// de repouso: quanto a arma fica deslocada da posicao padrao da mao do jogo quando nao se mira ([direita, cima, perto
// de voce], em blocos); some aos poucos enquanto se mira, porque a mira ja termina onde foi calibrada.
#[derive(Clone, Copy)]
struct Aim {
    position: [f32; 3],
    offhand_drop: f32,
    zoom: f32,
    rotation: [f32; 3],
    enter: f32,
    exit: f32,
    hold: [f32; 3],
}

// As animacoes de uma arma sem arquivo.
const DEFAULT_SHOT: Shot = Shot {
    translation: [0.0, 0.0, 0.1],
    rotation: [8.0, 0.0, 0.0],
    rise: 1.0,
    fall: 5.0,
    camera_up: 5.0,
    camera_side: 0.7,
};

const DEFAULT_AIM: Aim = Aim {
    position: [0.0, -0.2, 0.0],
    offhand_drop: 0.0,
    zoom: 0.85,
    rotation: [0.0, 0.0, 0.0],
    enter: 4.0,
    exit: 3.0,
    hold: [-0.29, 0.25, 0.14],
};

// O modelo de uma arma para desenhar a mao com caixas: ossos (em hierarquia) com as caixas, que sao os elementos de um
// JSON de modelo de item (cada uma com a sua rotacao e as suas faces, o UV se tem), mais a escala que o jogo da ao item
// na mao e o sprite da textura.
#[derive(Clone)]
struct Cube {
    from: [f32; 3],
    to: [f32; 3],
    turn: Option<CubeTurn>,
    // As seis faces na ordem de `native_draw_cube` (baixo, cima, norte, sul, oeste, leste): `None` sem a face,
    // `Some(None)` com o UV da propria caixa e `Some(Some(uv))` com o UV do arquivo (0 a 16 por lado).
    faces: [Option<Option<[f32; 4]>>; 6],
}

#[derive(Clone, Copy)]
struct CubeTurn {
    axis: [f32; 3],
    angle: f32,
    origin: [f32; 3],
}

// Um osso: as caixas que ele leva, o pivo em que ele gira (no espaco do modelo, 0 a 16 por lado) e os ossos filhos
// (indices em `Model::bones`), que acompanham o movimento dele.
#[derive(Clone)]
struct Bone {
    name: String,
    cubes: Vec<Cube>,
    pivot: [f32; 3],
    children: Vec<usize>,
}

#[derive(Clone)]
struct Model {
    bones: Vec<Bone>,
    // Os ossos sem pai (por onde o desenho comeca).
    roots: Vec<usize>,
    scale: f32,
    sprite: String,
    // Quantas unidades do modelo vale uma unidade da geometria original (o modelo de item e a geometria escalada);
    // converte as posicoes dos clipes, que vem na unidade da geometria original.
    geo_scale: f32,
    // Os sinais que levam as rotacoes dos clipes (X, Y, Z) aos graus que o desenho usa: o original usa X e Y invertidos
    // e Z igual, entao o padrao e [-1, -1, 1]. Se uma rotacao sair ao contrario, troca-se o sinal dela no modelo.
    rotation_signs: [f32; 3],
    // O clarao do cano, desenhado junto com a arma (o bloco `flash` do modelo).
    flash: Option<Flash>,
    // Os ossos onde os bracos do jogador sao desenhados (o bloco `arms` do modelo), cada um com o pivo na unidade da
    // geometria original.
    arms: Vec<(String, [f32; 3])>,
    // Se em terceira pessoa o braco fica esticado, apontando (`"pose": "point"`).
    points: bool,
}

// O clarao do cano: o osso que ele acompanha, o centro (no espaco do modelo, 0 a 16 por lado), o lado do quadrado
// (na unidade do original: 1.0 = 16 unidades da geometria) e o sprite.
#[derive(Clone)]
struct Flash {
    bone: String,
    position: [f32; 3],
    size: f32,
    sprite: String,
}

// O clarao que esta aceso agora: de qual arma, ha quantos ticks, e o giro sorteado.
struct LiveFlash {
    gun: String,
    age: u32,
    angle: f32,
    mirrored: bool,
}

const FLASH_TICKS: u32 = 2;
// Luz maxima (bloco 15, ceu 15).
const FULL_LIGHT: u32 = 0x00F0_00F0;

static LIVE_FLASH: Mutex<Option<LiveFlash>> = Mutex::new(None);
// Se um clarao ja apareceu de verdade (o sprite existe): so entao a particula de clarao do atirador e escondida.
static FLASH_WORKS: AtomicBool = AtomicBool::new(false);

// Acende o clarao da arma; `roll` e `mirrored` sao sorteados por quem chama.
pub fn flash(gun: &str, roll: f32, mirrored: bool) {
    *LIVE_FLASH.guard() = Some(LiveFlash {
        gun: gun.to_string(),
        age: 0,
        angle: roll * 360.0,
        mirrored,
    });
}

fn tick_flash() {
    let mut live = LIVE_FLASH.guard();
    if let Some(flash) = live.as_mut() {
        flash.age += 1;
        if flash.age >= FLASH_TICKS {
            *live = None;
        }
    }
}

pub fn points_arm(gun: &str) -> bool {
    MODELS.read_guard().get(gun).is_some_and(|model| model.points)
}

// Se o clarao desta arma sai desenhado na mao (o modelo tem `flash` e o desenho ja funcionou).
pub fn draws_flash(gun: &str) -> bool {
    FLASH_WORKS.load(AtomicOrdering::Relaxed)
        && MODELS.read_guard().get(gun).is_some_and(|model| model.flash.is_some())
}

// Os quatro cantos (cima-esquerda, baixo-esquerda, baixo-direita, cima-direita) de um quadrado de meio lado `half`
// em torno de `center`, de frente para +z e girado de `angle` graus.
fn flash_corners(center: [f32; 3], half: f32, angle: f32) -> [[f32; 3]; 4] {
    let (sin, cos) = angle.to_radians().sin_cos();
    [[-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [1.0, 1.0]].map(|[x, y]: [f32; 2]| {
        [
            center[0] + half * (x * cos - y * sin),
            center[1] + half * (x * sin + y * cos),
            center[2],
        ]
    })
}

fn read_flash(json: &Value) -> Option<Flash> {
    let flash = json.get("flash")?;
    Some(Flash {
        bone: flash.get("bone")?.as_str()?.to_string(),
        position: read_triple(flash, "position", [8.0, 8.0, 0.0]),
        size: flash.get("size").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.0, 8.0) as f32,
        sprite: flash
            .get("sprite")
            .and_then(Value::as_str)
            .unwrap_or("scguns:item/muzzle_flash")
            .to_string(),
    })
}

// Um quadro-chave de um clipe: o instante (em segundos do clipe), o valor e se a curva ate ele e suave (catmull-rom)
// ou reta.
#[derive(Clone, Copy)]
struct Key {
    time: f32,
    value: [f32; 3],
    smooth: bool,
}

// Os quadros-chave de um osso: a rotacao (graus), a posicao e a escala.
#[derive(Clone, Default)]
struct Tracks {
    rotation: Vec<Key>,
    position: Vec<Key>,
    scale: Vec<Key>,
}

// Um clipe de animacao: a duracao (segundos) e os quadros-chave de cada osso, com os valores do original.
#[derive(Clone)]
struct Clip {
    length: f32,
    bones: BTreeMap<String, Tracks>,
}

// O clipe em curso: de qual arma, qual, quando comecou (em ticks do cliente) e a velocidade (1 = como no original).
#[derive(Clone)]
struct ClipPlay {
    gun: String,
    name: String,
    start: f32,
    speed: f32,
}

// A pose de um osso num instante do clipe.
#[derive(Clone, Copy)]
struct BonePose {
    rotation: [f32; 3],
    position: [f32; 3],
    scale: [f32; 3],
}

// As animacoes lidas, pela id da arma (`scguns:musket`).
static SHOTS: RwLock<BTreeMap<String, Shot>> = RwLock::new(BTreeMap::new());
static AIMS: RwLock<BTreeMap<String, Aim>> = RwLock::new(BTreeMap::new());
static MODELS: RwLock<BTreeMap<String, Model>> = RwLock::new(BTreeMap::new());
// Os clipes de cada arma, pela id da arma e depois pelo nome do clipe (`shoot`, `aim_shoot`, `draw`, `reload`).
static CLIPS: RwLock<BTreeMap<String, BTreeMap<String, Clip>>> = RwLock::new(BTreeMap::new());
static CLIP_PLAY: Mutex<Option<ClipPlay>> = Mutex::new(None);

// O coice que esta tocando: qual, quando comecou (em ticks do cliente) e a escala da pose.
#[derive(Clone, Copy)]
struct Playing {
    shot: Shot,
    start: u32,
    scale: f32,
}

static PLAYING: Mutex<Option<Playing>> = Mutex::new(None);

// O quanto da mira ja esta feita (0 a 1) e o instante (em ticks) do ultimo quadro que a conferiu.
struct AimState {
    amount: f32,
    at: f32,
}

static AIM_STATE: Mutex<AimState> = Mutex::new(AimState {
    amount: 0.0,
    at: -1000.0,
});

// Os ticks do cliente, para contar o tempo das animacoes.
static TICKS: AtomicU32 = AtomicU32::new(0);

pub fn tick() {
    TICKS.fetch_add(1, AtomicOrdering::Relaxed);
    tick_flash();
}

// Onde o jogo poe o item na mao principal em primeira pessoa, em relacao ao centro da tela: 0,56 bloco para o lado
// da mao (a direita; a esquerda para quem joga canhoto) e 0,52 para baixo. A mira desfaz isso para a arma terminar
// onde `position` diz.
const HAND_SIDE: f32 = 0.56;
const HAND_DOWN: f32 = 0.52;

// Que parte do balanco do andar a mira desfaz (0,75 = a arma balanca 75% menos na tela).
const BOB_CANCEL: f32 = 0.75;

// O instante atual em ticks, com a fracao do tick que ja passou.
fn now(partial: f32) -> f32 {
    TICKS.load(AtomicOrdering::Relaxed) as f32 + partial
}

// A id da primeira arma que as animacoes conhecem e para a qual `matches` diz que sim (a arma e conhecida no cliente
// pelos arquivos de animacao: `aim/` ou `shot/`).
pub fn find_gun(matches: impl Fn(&str) -> bool) -> Option<String> {
    let aims = AIMS.read_guard();
    let shots = SHOTS.read_guard();
    let found = aims
        .keys()
        .chain(shots.keys())
        .find(|id| matches(id.as_str()))
        .cloned();
    found
}

// O quanto o campo de visao fecha ao mirar com a arma.
pub fn zoom(gun: &str) -> f32 {
    AIMS.read_guard()
        .get(gun)
        .map_or(DEFAULT_AIM.zoom, |aim| aim.zoom)
}

// O recuo da camera da arma a cada tiro: (quanto sobe, desvio maximo para o lado), em graus.
pub fn camera_kick(gun: &str) -> (f32, f32) {
    let shot = SHOTS
        .read_guard()
        .get(gun)
        .copied()
        .unwrap_or(DEFAULT_SHOT);
    (shot.camera_up, shot.camera_side)
}

// Comeca o coice da arma (o tiro saiu). `scale` reduz a pose (mirando, por exemplo). Se o modelo da arma tem o clipe
// de tiro, ele anima o coice e o coice generico nao entra.
pub fn play_shot(gun: &str, scale: f32, aiming: bool) {
    let name = if aiming { "aim_shoot" } else { "shoot" };
    if play_clip(gun, name, None) || play_clip(gun, "shoot", None) {
        return;
    }
    let shot = SHOTS
        .read_guard()
        .get(gun)
        .copied()
        .unwrap_or(DEFAULT_SHOT);
    *PLAYING.guard() = Some(Playing {
        shot,
        start: TICKS.load(AtomicOrdering::Relaxed),
        scale,
    });
}

// A forma do coice (0 a 1) `ticks` depois do inicio: sobe ao pico rapido e volta devagar.
fn shot_curve(ticks: f32, rise: f32, fall: f32) -> f32 {
    let (rise, fall) = (rise.max(0.01), fall.max(0.01));
    if ticks <= 0.0 {
        0.0
    } else if ticks < rise {
        let u = ticks / rise;
        1.0 - (1.0 - u) * (1.0 - u)
    } else if ticks < rise + fall {
        let u = (ticks - rise) / fall;
        (1.0 - u) * (1.0 - u)
    } else {
        0.0
    }
}

// Quanto da mira vale agora (0 a 1, com o comeco e o fim amaciados). Avanca pelo tempo que passou desde o ultimo
// quadro: `enter` ticks para ir a 1 enquanto se mira, `exit` ticks para voltar a 0 depois. Um intervalo longo sem
// quadros (a arma saiu da mao) recomeca do zero.
fn aim_amount(aim: &Aim, aiming: bool, at: f32) -> f32 {
    let mut state = AIM_STATE.guard();
    let mut elapsed = at - state.at;
    if elapsed > 20.0 {
        state.amount = 0.0;
        elapsed = 0.0;
    }
    let elapsed = elapsed.max(0.0);
    let rate = if aiming {
        1.0 / aim.enter.max(0.01)
    } else {
        -1.0 / aim.exit.max(0.01)
    };
    state.amount = (state.amount + rate * elapsed).clamp(0.0, 1.0);
    state.at = state.at.max(at);
    state.amount * state.amount * (3.0 - 2.0 * state.amount)
}

// O item da outra mao desce da tela enquanto se mira e sobe ao sair da mira, junto com a arma (o mesmo progresso).
// Chamado a cada quadro para a mao secundaria quando a mao principal tem a arma.
pub fn offhand(gun: &str, translation: &mut [f32; 3]) {
    let aim = AIMS.read_guard().get(gun).copied().unwrap_or(DEFAULT_AIM);
    if aim.offhand_drop <= 0.0 {
        return;
    }
    let amount = AIM_STATE.guard().amount;
    translation[1] -= aim.offhand_drop * amount * amount * (3.0 - 2.0 * amount);
}

// A pose de repouso da arma com modelo em ossos: o quanto ela fica deslocada da posicao padrao da mao (`hold` do
// `aim/<arma>.json`; sem o campo vale o padrao, medido no original). O deslocamento some junto com o progresso da
// mira, e com a mira cheia a arma termina onde a mira foi calibrada. Chamado a cada quadro depois do `apply`, que
// e quem avanca a mira. Com a mao esquerda o lado vira.
pub fn hold(gun: &str, left_handed: bool) -> [f32; 3] {
    let aim = AIMS.read_guard().get(gun).copied().unwrap_or(DEFAULT_AIM);
    let amount = AIM_STATE.guard().amount;
    let free = 1.0 - amount * amount * (3.0 - 2.0 * amount);
    let side = if left_handed { -1.0 } else { 1.0 };
    [
        aim.hold[0] * side * free,
        aim.hold[1] * free,
        aim.hold[2] * free,
    ]
}

// Soma a mira e o coice a pose da mao neste quadro. `partial` e a fracao do tick ja passada.
pub fn apply(
    gun: &str,
    aiming: bool,
    left_handed: bool,
    bob: [f32; 2],
    partial: f32,
    translation: &mut [f32; 3],
    rotation: &mut [f32; 3],
) {
    let at = now(partial);
    let aim = AIMS.read_guard().get(gun).copied().unwrap_or(DEFAULT_AIM);
    let held = aim_amount(&aim, aiming, at);
    if held > 0.0 {
        let side = if left_handed { HAND_SIDE } else { -HAND_SIDE };
        let offset = [
            aim.position[0] + side,
            aim.position[1] + HAND_DOWN,
            aim.position[2],
        ];
        for axis in 0..3 {
            translation[axis] += offset[axis] * held;
            rotation[axis] += aim.rotation[axis] * held;
        }
        // O balanco do andar sacode a arma centrada na tela: desfaz uma parte dele enquanto se mira.
        translation[0] -= BOB_CANCEL * bob[0] * held;
        translation[1] -= BOB_CANCEL * bob[1] * held;
    }
    let Some(playing) = *PLAYING.guard() else {
        return;
    };
    let ticks = TICKS
        .load(AtomicOrdering::Relaxed)
        .saturating_sub(playing.start) as f32
        + partial;
    let amount = shot_curve(ticks, playing.shot.rise, playing.shot.fall) * playing.scale;
    if amount > 0.0 {
        for axis in 0..3 {
            translation[axis] += playing.shot.translation[axis] * amount;
            rotation[axis] += playing.shot.rotation[axis] * amount;
        }
    }
}

// Uma lista de tres numeros do arquivo; um campo que falta usa o padrao.
fn read_triple(json: &Value, key: &str, default: [f32; 3]) -> [f32; 3] {
    let Some(list) = json.get(key).and_then(Value::as_array) else {
        return default;
    };
    let mut out = default;
    for (slot, value) in out.iter_mut().zip(list) {
        if let Some(number) = value.as_f64() {
            *slot = number as f32;
        }
    }
    out
}

fn read_number(json: &Value, key: &str, default: f32) -> f32 {
    json.get(key)
        .and_then(Value::as_f64)
        .map_or(default, |value| value as f32)
}

fn read_shot(json: &Value) -> Shot {
    Shot {
        translation: read_triple(json, "translation", DEFAULT_SHOT.translation),
        rotation: read_triple(json, "rotation", DEFAULT_SHOT.rotation),
        rise: read_number(json, "rise", DEFAULT_SHOT.rise),
        fall: read_number(json, "fall", DEFAULT_SHOT.fall),
        camera_up: read_number(json, "camera_up", DEFAULT_SHOT.camera_up),
        camera_side: read_number(json, "camera_side", DEFAULT_SHOT.camera_side),
    }
}

fn read_aim(json: &Value) -> Aim {
    Aim {
        position: read_triple(json, "position", DEFAULT_AIM.position),
        rotation: read_triple(json, "rotation", DEFAULT_AIM.rotation),
        offhand_drop: read_number(json, "offhand_drop", DEFAULT_AIM.offhand_drop),
        zoom: read_number(json, "zoom", DEFAULT_AIM.zoom),
        enter: read_number(json, "enter", DEFAULT_AIM.enter),
        exit: read_number(json, "exit", DEFAULT_AIM.exit),
        hold: read_triple(json, "hold", DEFAULT_AIM.hold),
    }
}

// Comeca um clipe da arma. `ticks` e a duracao que ele deve ter (a recarga, por exemplo, dura o que a arma leva para
// recarregar); sem ele toca na velocidade do original. Devolve se a arma tem o clipe.
pub fn play_clip(gun: &str, name: &str, ticks: Option<f32>) -> bool {
    let clips = CLIPS.read_guard();
    let Some(clip) = clips.get(gun).and_then(|clips| clips.get(name)) else {
        return false;
    };
    let speed = match ticks {
        Some(ticks) if ticks > 0.0 => clip.length / (ticks / 20.0),
        _ => 1.0,
    };
    *CLIP_PLAY.guard() = Some(ClipPlay {
        gun: gun.to_string(),
        name: name.to_string(),
        start: TICKS.load(AtomicOrdering::Relaxed) as f32,
        speed,
    });
    true
}

// Interpolacao catmull-rom entre o quadro `i` e o seguinte.
fn catmull(keys: &[Key], i: usize, u: f32) -> [f32; 3] {
    let p0 = keys[i.saturating_sub(1)].value;
    let p1 = keys[i].value;
    let p2 = keys[i + 1].value;
    let p3 = keys[(i + 2).min(keys.len() - 1)].value;
    let mut out = [0.0; 3];
    for axis in 0..3 {
        out[axis] = 0.5
            * (2.0 * p1[axis]
                + (-p0[axis] + p2[axis]) * u
                + (2.0 * p0[axis] - 5.0 * p1[axis] + 4.0 * p2[axis] - p3[axis]) * u * u
                + (-p0[axis] + 3.0 * p1[axis] - 3.0 * p2[axis] + p3[axis]) * u * u * u);
    }
    out
}

// O valor de uma lista de quadros-chave no instante `time`: antes do primeiro e depois do ultimo fica parado.
fn sample(keys: &[Key], time: f32, default: [f32; 3]) -> [f32; 3] {
    let (Some(first), Some(last)) = (keys.first(), keys.last()) else {
        return default;
    };
    if time <= first.time {
        return first.value;
    }
    if time >= last.time {
        return last.value;
    }
    let Some(i) = keys.iter().rposition(|key| key.time <= time) else {
        return first.value;
    };
    let (from, to) = (keys[i], keys[i + 1]);
    let u = ((time - from.time) / (to.time - from.time).max(1e-6)).clamp(0.0, 1.0);
    if to.smooth {
        catmull(keys, i, u)
    } else {
        [
            from.value[0] + (to.value[0] - from.value[0]) * u,
            from.value[1] + (to.value[1] - from.value[1]) * u,
            from.value[2] + (to.value[2] - from.value[2]) * u,
        ]
    }
}

// As poses dos ossos no clipe em curso, por nome do osso (vazio se nao ha clipe desta arma tocando).
fn current_poses(gun: &str, partial: f32) -> BTreeMap<String, BonePose> {
    let mut poses = BTreeMap::new();
    let clips = CLIPS.read_guard();
    let Some(clips) = clips.get(gun) else {
        return poses;
    };
    // O clipe `idle` e o repouso (os bracos); o clipe que estiver tocando passa por cima.
    if let Some(idle) = clips.get("idle") {
        add_poses(&mut poses, idle, 0.0);
    }
    let play = match CLIP_PLAY.guard().as_ref() {
        Some(play) if play.gun == gun => play.clone(),
        _ => return poses,
    };
    let seconds = (now(partial) - play.start).max(0.0) / 20.0 * play.speed;
    let Some(clip) = clips.get(&play.name) else {
        return poses;
    };
    if seconds >= clip.length {
        // O clipe acabou: o osso volta ao repouso.
        *CLIP_PLAY.guard() = None;
        return poses;
    }
    add_poses(&mut poses, clip, seconds);
    poses
}

fn add_poses(poses: &mut BTreeMap<String, BonePose>, clip: &Clip, seconds: f32) {
    for (bone, tracks) in &clip.bones {
        poses.insert(
            bone.clone(),
            BonePose {
                rotation: sample(&tracks.rotation, seconds, [0.0, 0.0, 0.0]),
                position: sample(&tracks.position, seconds, [0.0, 0.0, 0.0]),
                scale: sample(&tracks.scale, seconds, [1.0, 1.0, 1.0]),
            },
        );
    }
}

// Le uma lista de quadros-chave: cada um e `[tempo, x, y, z, 1 se a curva e suave]`.
fn read_keys(value: Option<&Value>) -> Vec<Key> {
    let Some(list) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|key| {
            let key = key.as_array()?;
            if key.len() < 4 {
                return None;
            }
            Some(Key {
                time: key[0].as_f64()? as f32,
                value: [
                    key[1].as_f64()? as f32,
                    key[2].as_f64()? as f32,
                    key[3].as_f64()? as f32,
                ],
                smooth: key.get(4).and_then(Value::as_f64).unwrap_or(0.0) > 0.5,
            })
        })
        .collect()
}

// Le os clipes de uma arma (`clips`: nome, `length` e `bones` com `rotation`, `position` e `scale`).
fn read_clips(json: &Value) -> BTreeMap<String, Clip> {
    let mut clips = BTreeMap::new();
    let Some(object) = json.get("clips").and_then(Value::as_object) else {
        return clips;
    };
    for (name, clip) in object {
        let length = clip
            .get("length")
            .and_then(Value::as_f64)
            .unwrap_or(1.0)
            .max(0.01) as f32;
        let mut bones = BTreeMap::new();
        if let Some(list) = clip.get("bones").and_then(Value::as_object) {
            for (bone, tracks) in list {
                bones.insert(
                    bone.clone(),
                    Tracks {
                        rotation: read_keys(tracks.get("rotation")),
                        position: read_keys(tracks.get("position")),
                        scale: read_keys(tracks.get("scale")),
                    },
                );
            }
        }
        clips.insert(name.clone(), Clip { length, bones });
    }
    clips
}

// Le uma caixa (um elemento de modelo de item).
fn read_cube(element: &Value) -> Cube {
    let turn = element.get("rotation").and_then(|turn| {
        let axis = match turn.get("axis")?.as_str()? {
            "x" => [1.0, 0.0, 0.0],
            "y" => [0.0, 1.0, 0.0],
            "z" => [0.0, 0.0, 1.0],
            _ => return None,
        };
        Some(CubeTurn {
            axis,
            angle: turn.get("angle")?.as_f64()? as f32,
            origin: read_triple(turn, "origin", [8.0, 8.0, 8.0]),
        })
    });
    let mut faces: [Option<Option<[f32; 4]>>; 6] = [None; 6];
    for (slot, key) in ["down", "up", "north", "south", "west", "east"]
        .iter()
        .enumerate()
    {
        let Some(face) = element.get("faces").and_then(|faces| faces.get(*key)) else {
            continue;
        };
        let uv = face
            .get("uv")
            .and_then(Value::as_array)
            .filter(|uv| uv.len() == 4)
            .and_then(|uv| {
                Some([
                    uv[0].as_f64()? as f32,
                    uv[1].as_f64()? as f32,
                    uv[2].as_f64()? as f32,
                    uv[3].as_f64()? as f32,
                ])
            });
        faces[slot] = Some(uv);
    }
    Cube {
        from: read_triple(element, "from", [0.0; 3]),
        to: read_triple(element, "to", [0.0; 3]),
        turn,
        faces,
    }
}

// Le o modelo de uma arma: a escala na mao direita em primeira pessoa, a textura e os ossos (`bones`, cada um com
// `name`, `parent`, `pivot` e `cubes`). Um JSON de modelo de item comum (`elements`) vira um osso so.
fn read_model(json: &Value) -> Option<Model> {
    let scale = json
        .get("display")
        .and_then(|display| display.get("firstperson_righthand"))
        .and_then(|hand| hand.get("scale"))
        .and_then(Value::as_array)
        .and_then(|scale| scale.first())
        .and_then(Value::as_f64)
        .unwrap_or(1.0) as f32;
    let textures = json.get("textures")?.as_object()?;
    let sprite = textures
        .get("0")
        .or_else(|| textures.values().next())?
        .as_str()?
        .to_string();
    let mut bones: Vec<Bone> = Vec::new();
    let mut roots = Vec::new();
    if let Some(list) = json.get("bones").and_then(Value::as_array) {
        let mut index: BTreeMap<String, usize> = BTreeMap::new();
        for bone in list {
            let at = bones.len();
            bones.push(Bone {
                name: bone
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                cubes: bone
                    .get("cubes")
                    .and_then(Value::as_array)
                    .map(|cubes| cubes.iter().map(read_cube).collect())
                    .unwrap_or_default(),
                pivot: read_triple(bone, "pivot", [8.0, 8.0, 8.0]),
                children: Vec::new(),
            });
            let parent = bone
                .get("parent")
                .and_then(Value::as_str)
                .and_then(|parent| index.get(parent).copied());
            match parent {
                Some(parent) => bones[parent].children.push(at),
                None => roots.push(at),
            }
            if let Some(name) = bone.get("name").and_then(Value::as_str) {
                index.insert(name.to_string(), at);
            }
        }
    } else {
        bones.push(Bone {
            name: String::new(),
            cubes: json
                .get("elements")?
                .as_array()?
                .iter()
                .map(read_cube)
                .collect(),
            pivot: [8.0, 8.0, 8.0],
            children: Vec::new(),
        });
        roots.push(0);
    }
    Some(Model {
        bones,
        roots,
        scale,
        sprite,
        geo_scale: json
            .get("geo_scale")
            .and_then(Value::as_f64)
            .unwrap_or(1.0) as f32,
        rotation_signs: read_triple(json, "rotation_signs", [-1.0, -1.0, 1.0]),
        flash: read_flash(json),
        points: json.get("pose").and_then(Value::as_str) == Some("point"),
        arms: json
            .get("arms")
            .and_then(Value::as_object)
            .map(|arms| {
                arms.keys()
                    .map(|name| {
                        let pivot = read_triple(&json["arms"], name, [0.0; 3]);
                        (name.clone(), pivot)
                    })
                    .collect()
            })
            .unwrap_or_default(),
    })
}

// Se a arma tem um modelo para desenhar a mao com caixas (um arquivo em `model/`).
pub fn has_model(gun: &str) -> bool {
    MODELS.read_guard().contains_key(gun)
}

// Desenha a arma em primeira pessoa com caixas, no lugar do desenho do jogo. `translation` e `rotation` sao a pose da
// mira e do coice (de `apply`), `side` e 1 para a mao principal direita e -1 para a esquerda e `equip` e o quanto o
// item esta descendo na troca. A pilha de pose de `draw` comeca no espaco da mao, sem a pose do jogo nem o lugar dele
// para o item, entao refazemos aqui o que o jogo faz: a pose, o lugar da mao (0,56 de lado, 0,52 para baixo, 0,72 a
// frente), a escala da exibicao e o centro do modelo. Devolve se alguma caixa foi desenhada.
pub fn draw_model(
    draw: &mut dyn BlockEntityDrawContext,
    gun: &str,
    translation: [f32; 3],
    rotation: [f32; 3],
    side: f32,
    equip: f32,
    partial: f32,
    skin: Option<(&str, bool)>,
) -> bool {
    let models = MODELS.read_guard();
    let Some(model) = models.get(gun) else {
        return false;
    };
    draw.push();
    draw.translate(translation);
    draw.rotate_about([1.0, 0.0, 0.0], rotation[0], [0.0, 0.0, 0.0]);
    draw.rotate_about([0.0, 1.0, 0.0], rotation[1], [0.0, 0.0, 0.0]);
    draw.rotate_about([0.0, 0.0, 1.0], rotation[2], [0.0, 0.0, 0.0]);
    draw.translate([HAND_SIDE * side, -HAND_DOWN - 0.6 * equip, -0.72]);
    draw.scale([model.scale, model.scale, model.scale]);
    draw.translate([-0.5, -0.5, -0.5]);
    let poses = current_poses(gun, partial);
    let mut drew = false;
    for &root in &model.roots {
        drew |= draw_bone(draw, model, &poses, root);
    }
    if let Some((sprite, slim)) = skin {
        for (name, pivot) in &model.arms {
            for &root in &model.roots {
                at_bone(draw, model, &poses, root, name, &mut |draw, bone| {
                    draw_arm(draw, model, bone, *pivot, name.starts_with("left"), sprite, slim)
                });
            }
        }
    }
    // O clarao vai por ultimo: a luz maxima dele vale para tudo que for desenhado depois.
    if let Some(flash) = &model.flash {
        if let Some(live) = LIVE_FLASH.guard().as_ref().filter(|live| live.gun == gun) {
            // Cresce de metade ate o tamanho inteiro enquanto dura.
            let grow = 0.5 + 0.5 * ((live.age as f32 + partial) / FLASH_TICKS as f32).clamp(0.0, 1.0);
            for &root in &model.roots {
                at_bone(draw, model, &poses, root, &flash.bone, &mut |draw, _| {
                    draw_flash(draw, model, flash, live, grow)
                });
            }
        }
    }
    draw.pop();
    drew
}

// Empilha a pose de um osso (o deslocamento e o giro do clipe em torno do pivo); quem chama desempilha.
fn push_bone(
    draw: &mut dyn BlockEntityDrawContext,
    model: &Model,
    poses: &BTreeMap<String, BonePose>,
    index: usize,
) {
    let bone = &model.bones[index];
    let pose = poses.get(&bone.name).copied();
    let pivot = [
        bone.pivot[0] / 16.0,
        bone.pivot[1] / 16.0,
        bone.pivot[2] / 16.0,
    ];
    draw.push();
    if let Some(pose) = pose {
        let unit = model.geo_scale / 16.0;
        draw.translate([
            -pose.position[0] * unit,
            pose.position[1] * unit,
            pose.position[2] * unit,
        ]);
    }
    draw.translate(pivot);
    if let Some(pose) = pose {
        let signs = model.rotation_signs;
        draw.rotate_about([0.0, 0.0, 1.0], signs[2] * pose.rotation[2], [0.0, 0.0, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], signs[1] * pose.rotation[1], [0.0, 0.0, 0.0]);
        draw.rotate_about([1.0, 0.0, 0.0], signs[0] * pose.rotation[0], [0.0, 0.0, 0.0]);
        if pose.scale != [1.0, 1.0, 1.0] {
            draw.scale(pose.scale);
        }
    }
    draw.translate([-pivot[0], -pivot[1], -pivot[2]]);
}

// Desce pela arvore ate o osso `name`, empilhando as mesmas poses do desenho, e chama `action` nele.
fn at_bone(
    draw: &mut dyn BlockEntityDrawContext,
    model: &Model,
    poses: &BTreeMap<String, BonePose>,
    index: usize,
    name: &str,
    action: &mut dyn FnMut(&mut dyn BlockEntityDrawContext, &Bone),
) {
    let bone = &model.bones[index];
    push_bone(draw, model, poses, index);
    if bone.name == name {
        action(draw, bone);
    }
    for &child in &bone.children {
        at_bone(draw, model, poses, child, name, action);
    }
    draw.pop();
}

fn draw_flash(
    draw: &mut dyn BlockEntityDrawContext,
    model: &Model,
    flash: &Flash,
    live: &LiveFlash,
    grow: f32,
) {
    let center = flash.position.map(|value| value / 16.0);
    let half = flash.size * model.geo_scale * grow / 2.0;
    let uv = if live.mirrored {
        [16.0, 0.0, 0.0, 16.0]
    } else {
        [0.0, 0.0, 16.0, 16.0]
    };
    draw.set_light(FULL_LIGHT);
    if draw.quad(&flash.sprite, flash_corners(center, half, live.angle), uv, 0xFFFFFF) {
        FLASH_WORKS.store(true, AtomicOrdering::Relaxed);
    }
}

// Os numeros do original para cada braco do jogador: a escala e o deslocamento (em blocos) aplicados antes dele.
const RIGHT_ARM: ([f32; 3], [f32; 3]) = ([0.66, 0.78, 0.66], [0.25, -0.1, 0.1625]);
const LEFT_ARM: ([f32; 3], [f32; 3]) = ([0.66, 0.79, 0.66], [-0.25, -0.1, 0.1625]);

// O braco e a manga do jogador no osso `bone`, cujo pivo na geometria original e `pivot` (em unidades dela).
fn draw_arm(
    draw: &mut dyn BlockEntityDrawContext,
    model: &Model,
    bone: &Bone,
    pivot: [f32; 3],
    left: bool,
    sprite: &str,
    slim: bool,
) {
    let (scale, shift) = if left { LEFT_ARM } else { RIGHT_ARM };
    let pivot = pivot.map(|value| value / 16.0);
    draw.push();
    draw.translate(bone.pivot.map(|value| value / 16.0));
    draw.scale([model.geo_scale; 3]);
    draw.translate(std::array::from_fn(|axis| {
        scale[axis] * (pivot[axis] + shift[axis]) - pivot[axis]
    }));
    draw.scale(scale);
    // A caixa do braco do jogador, em texels, como no modelo do jogo.
    let width = if slim { 3.0 } else { 4.0 };
    let x = if left {
        -1.0
    } else if slim {
        -2.0
    } else {
        -3.0
    };
    let (skin, sleeve) = if left {
        ([32.0, 48.0], [48.0, 48.0])
    } else {
        ([40.0, 16.0], [40.0, 32.0])
    };
    for (texture, inflate) in [(skin, 0.0), (sleeve, 0.25)] {
        for (corners, uv) in arm_faces([x, -2.0, -2.0], [width, 12.0, 4.0], texture, inflate) {
            draw.quad(sprite, corners, uv, 0xFFFFFF);
        }
    }
    draw.pop();
}

// As seis faces de uma caixa de entidade (posicao e tamanho em texels, `texture` o canto dela na skin de 64x64): os
// cantos em blocos, na ordem de `quad`, e o UV (16 por lado), como o `ModelPart.Cube` do jogo monta.
pub fn arm_faces(
    from: [f32; 3],
    size: [f32; 3],
    texture: [f32; 2],
    inflate: f32,
) -> [([[f32; 3]; 4], [f32; 4]); 6] {
    let [x0, y0, z0] = from.map(|value| (value - inflate) / 16.0);
    let [x1, y1, z1]: [f32; 3] =
        std::array::from_fn(|axis| (from[axis] + size[axis] + inflate) / 16.0);
    let [w, h, d] = size;
    let [u, v] = texture;
    let (u0, u1, u2) = (u, u + d, u + d + w);
    let (u3, u4, u5) = (u2 + w, u2 + d, u2 + d + w);
    let (v0, v1, v2) = (v, v + d, v + d + h);
    let a = [x0, y0, z0];
    let b = [x1, y0, z0];
    let c = [x1, y1, z0];
    let e = [x0, y1, z0];
    let f = [x0, y0, z1];
    let g = [x1, y0, z1];
    let i = [x1, y1, z1];
    let j = [x0, y1, z1];
    [
        ([g, f, a, b], [u1, v0, u2, v1]),
        ([c, e, j, i], [u2, v1, u3, v0]),
        ([a, f, j, e], [u0, v1, u1, v2]),
        ([b, a, e, c], [u1, v1, u2, v2]),
        ([g, b, c, i], [u2, v1, u4, v2]),
        ([f, g, i, j], [u4, v1, u5, v2]),
    ]
    // O jogo da o canto de cima a direita ao primeiro vertice; `quad` comeca no de cima a esquerda.
    .map(|([p, q, r, s], uv)| ([q, r, s, p], uv.map(|value| value / 4.0)))
}

// Desenha um osso e os filhos dele. Com a pose de um clipe, o osso se desloca e gira em torno do pivo dele (e escala),
// e leva os filhos junto. Os valores do clipe estao na convencao do original: a posicao fica na unidade da geometria
// e com o eixo X espelhado em relacao ao modelo, e a rotacao usa os sinais `rotation_signs` do modelo (o original
// inverte X e Y); a ordem e Z, Y, X.
fn draw_bone(
    draw: &mut dyn BlockEntityDrawContext,
    model: &Model,
    poses: &BTreeMap<String, BonePose>,
    index: usize,
) -> bool {
    let bone = &model.bones[index];
    push_bone(draw, model, poses, index);
    let mut drew = false;
    for cube in &bone.cubes {
        let faces: [Option<CubeFace<'_>>; 6] = std::array::from_fn(|slot| {
            cube.faces[slot].map(|uv| match uv {
                Some(uv) => CubeFace::new(&model.sprite).with_uv(uv),
                None => CubeFace::new(&model.sprite),
            })
        });
        draw.push();
        if let Some(turn) = cube.turn {
            let pivot = [
                turn.origin[0] / 16.0,
                turn.origin[1] / 16.0,
                turn.origin[2] / 16.0,
            ];
            draw.rotate_about(turn.axis, turn.angle, pivot);
        }
        drew |= draw.cube(cube.from, cube.to, faces, 0xFFFFFF);
        draw.pop();
    }
    for &child in &bone.children {
        drew |= draw_bone(draw, model, poses, child);
    }
    draw.pop();
    drew
}

// O leitor da pasta, registrado no lib.rs: le as animacoes a cada recarga dos recursos.
struct Listener;

impl ClientReloadListener for Listener {
    fn prepare(
        &self,
        context: &ClientReloadContext,
    ) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        let mut shots = BTreeMap::new();
        let mut aims = BTreeMap::new();
        let mut models = BTreeMap::new();
        let mut clips = BTreeMap::new();
        let clip_prefix = format!("{CLIP}/");
        let shot_prefix = format!("{SHOT}/");
        let aim_prefix = format!("{AIM}/");
        let model_prefix = format!("{MODEL}/");
        for id in context.list() {
            let path = id.path();
            let (kind, name) = if let Some(name) = path.strip_prefix(shot_prefix.as_str()) {
                (0, name)
            } else if let Some(name) = path.strip_prefix(aim_prefix.as_str()) {
                (1, name)
            } else if let Some(name) = path.strip_prefix(model_prefix.as_str()) {
                (2, name)
            } else if let Some(name) = path.strip_prefix(clip_prefix.as_str()) {
                (3, name)
            } else {
                continue;
            };
            // Um arquivo que nao le fica de fora, e o resto segue.
            let Some(json) = context
                .read(id)
                .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
            else {
                continue;
            };
            let key = format!("{}:{}", id.namespace(), name);
            match kind {
                0 => {
                    shots.insert(key, read_shot(&json));
                }
                1 => {
                    aims.insert(key, read_aim(&json));
                }
                2 => {
                    if let Some(model) = read_model(&json) {
                        models.insert(key, model);
                    }
                }
                _ => {
                    clips.insert(key, read_clips(&json));
                }
            }
        }
        Ok(<dyn ReloadApply>::new(move || {
            *SHOTS.write_guard() = shots;
            *AIMS.write_guard() = aims;
            *MODELS.write_guard() = models;
            *CLIPS.write_guard() = clips;
        }))
    }
}

pub fn register(event: &mut AddClientReloadListenersEvent<'_>) {
    if let (Ok(id), Ok(converter)) = (
        Identifier::parse("scguns:gun_animations"),
        FileToIdConverter::json(DIRECTORY),
    ) {
        let _ = event.listeners.add_listener(id, converter, Arc::new(Listener));
    }
}
