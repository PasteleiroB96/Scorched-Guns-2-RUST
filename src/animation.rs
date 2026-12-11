// O motor das animacoes das armas na mao (primeira pessoa): so o essencial para elas acontecerem.
// Cada animacao e um arquivo JSON em `assets/<namespace>/gun_animations/<tipo>/<arma>.json`, lido na recarga dos
// recursos (resource packs podem trocar ou acrescentar). Uma arma sem arquivo usa a animacao padrao do tipo.
// Tipos hoje: `shot` (o coice do tiro e o recuo da camera), `aim` (onde a arma termina ao mirar e o zoom) e `model`
// (o modelo da arma para desenhar a mao com caixas, so para as armas que ja tem). Os hooks que o jogo chama ficam no lib.rs e so
// repassam para ca. Translacoes em blocos e rotacoes em graus, no espaco da mao: +x direita, +y cima, +z vem para o
// jogador, e um giro positivo no eixo x levanta o cano.

use mod_api::serde_json::{self, Value};
use mod_api::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex, RwLock};

// A pasta de assets lida, e as subpastas de cada tipo.
const DIRECTORY: &str = "gun_animations";
const SHOT: &str = "shot";
const AIM: &str = "aim";
const MODEL: &str = "model";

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
// quanto o campo de visao fecha ao mirar (`zoom`; 1 nao muda nada, menos que isso aproxima a imagem).
#[derive(Clone, Copy)]
struct Aim {
    position: [f32; 3],
    offhand_drop: f32,
    zoom: f32,
    rotation: [f32; 3],
    enter: f32,
    exit: f32,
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
}

// As animacoes lidas, pela id da arma (`scguns:musket`).
static SHOTS: RwLock<BTreeMap<String, Shot>> = RwLock::new(BTreeMap::new());
static AIMS: RwLock<BTreeMap<String, Aim>> = RwLock::new(BTreeMap::new());
static MODELS: RwLock<BTreeMap<String, Model>> = RwLock::new(BTreeMap::new());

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
    let aims = AIMS.read().unwrap();
    let shots = SHOTS.read().unwrap();
    let found = aims
        .keys()
        .chain(shots.keys())
        .find(|id| matches(id.as_str()))
        .cloned();
    found
}

// O quanto o campo de visao fecha ao mirar com a arma.
pub fn zoom(gun: &str) -> f32 {
    AIMS.read()
        .unwrap()
        .get(gun)
        .map_or(DEFAULT_AIM.zoom, |aim| aim.zoom)
}

// O recuo da camera da arma a cada tiro: (quanto sobe, desvio maximo para o lado), em graus.
pub fn camera_kick(gun: &str) -> (f32, f32) {
    let shot = SHOTS
        .read()
        .unwrap()
        .get(gun)
        .copied()
        .unwrap_or(DEFAULT_SHOT);
    (shot.camera_up, shot.camera_side)
}

// Comeca o coice da arma (o tiro saiu). `scale` reduz a pose (mirando, por exemplo).
pub fn play_shot(gun: &str, scale: f32) {
    let shot = SHOTS
        .read()
        .unwrap()
        .get(gun)
        .copied()
        .unwrap_or(DEFAULT_SHOT);
    *PLAYING.lock().unwrap() = Some(Playing {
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
    let mut state = AIM_STATE.lock().unwrap();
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
    let aim = AIMS.read().unwrap().get(gun).copied().unwrap_or(DEFAULT_AIM);
    if aim.offhand_drop <= 0.0 {
        return;
    }
    let amount = AIM_STATE.lock().unwrap().amount;
    translation[1] -= aim.offhand_drop * amount * amount * (3.0 - 2.0 * amount);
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
    let aim = AIMS.read().unwrap().get(gun).copied().unwrap_or(DEFAULT_AIM);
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
    let Some(playing) = *PLAYING.lock().unwrap() else {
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
    }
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
    })
}

// Se a arma tem um modelo para desenhar a mao com caixas (um arquivo em `model/`).
pub fn has_model(gun: &str) -> bool {
    MODELS.read().unwrap().contains_key(gun)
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
) -> bool {
    let models = MODELS.read().unwrap();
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
    let mut drew = false;
    for &root in &model.roots {
        drew |= draw_bone(draw, model, root);
    }
    draw.pop();
    drew
}

// Desenha um osso e os filhos dele. O osso gira em torno do pivo dele (a animacao entra entre as duas translacoes, nas
// proximas versoes) e leva os filhos junto.
fn draw_bone(draw: &mut dyn BlockEntityDrawContext, model: &Model, index: usize) -> bool {
    let bone = &model.bones[index];
    let pivot = [
        bone.pivot[0] / 16.0,
        bone.pivot[1] / 16.0,
        bone.pivot[2] / 16.0,
    ];
    draw.push();
    draw.translate(pivot);
    draw.translate([-pivot[0], -pivot[1], -pivot[2]]);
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
        drew |= draw_bone(draw, model, child);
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
                _ => {
                    if let Some(model) = read_model(&json) {
                        models.insert(key, model);
                    }
                }
            }
        }
        Ok(<dyn ReloadApply>::new(move || {
            *SHOTS.write().unwrap() = shots;
            *AIMS.write().unwrap() = aims;
            *MODELS.write().unwrap() = models;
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
