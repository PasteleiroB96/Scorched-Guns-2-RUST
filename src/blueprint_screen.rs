// A tela do Projeto Antigo: uma tela propria do mod (mod_screen), desenhada toda no cliente com a folha azul
// do mod original (textures/gui/blueprint.png). As posicoes dos espacos sao as da bancada, que usa as mesmas
// coordenadas da imagem. "Definir receita" manda a pagina escolhida ao servidor (uma mensagem de um numero),
// que grava a receita no Projeto da mao principal; a folha ganha um visto verde (blueprint_check.png).

use crate::bench;
use mod_api::*;
use std::sync::Mutex;

const MOD_ID: &str = "scguns";
const PAPER: &str = "scguns:gui/blueprint";
const CHECK: &str = "scguns:gui/blueprint_check";
// A parte da imagem que tem a folha (o resto e transparente).
const PAPER_SRC: [f32; 4] = [16.0, 3.0, 155.0, 177.0];
// O visto na imagem blueprint_check.png (que e o recorte da folha, com a origem em (16, 3) do blueprint.png).
const CHECK_SRC: [f32; 4] = [13.0, 144.0, 34.0, 26.0];
const WINDOW_WIDTH: f32 = 192.0;
// Do topo da folha ao fim do ultimo botao.
const ASSEMBLY_HEIGHT: f32 = 235.0;
const RESULT_AT: usize = 10;
const BLUEPRINT_AT: usize = 11;
const TEXT_COLOR: u32 = 0xFF1A2760;
const DESCRIPTION_WIDTH: f32 = 139.0;
// A descricao para acima do visto e dos botoes: 6 linhas de 9 pixels.
const DESCRIPTION_LINES: usize = 6;

#[derive(Clone, Copy)]
struct Layout {
    origin: [f32; 2],
    prev: [f32; 4],
    next: [f32; 4],
    done: [f32; 4],
    set: [f32; 4],
}

impl Layout {
    // Folha e botoes centralizados na tela.
    fn new(width: f32, height: f32) -> Self {
        let ox = ((width - WINDOW_WIDTH) / 2.0).floor();
        let oy = (((height - ASSEMBLY_HEIGHT) / 2.0).floor() - 3.0).max(0.0);
        let wide_x = ((width - 200.0) / 2.0).floor();
        Self {
            origin: [ox, oy],
            prev: [ox + 117.0, oy + 151.0, 20.0, 20.0],
            next: [ox + 142.0, oy + 151.0, 20.0, 20.0],
            done: [wide_x, oy + 194.0, 200.0, 20.0],
            set: [wide_x, oy + 218.0, 200.0, 20.0],
        }
    }
}

struct State {
    // A pagina (receita) que a tela mostra.
    page: usize,
    // A pagina da receita que o Projeto guarda, se houver.
    set: Option<usize>,
    // Pedidos que o relogio do cliente cumpre, porque os hooks de tela nao podem escrever.
    send: Option<usize>,
    close: bool,
    layout: Option<Layout>,
}

static STATE: Mutex<State> = Mutex::new(State {
    page: 0,
    set: None,
    send: None,
    close: false,
    layout: None,
});

// A mensagem que leva ao servidor a receita escolhida.
static SET_RECIPE: Mutex<Option<ToServer<VarInt>>> = Mutex::new(None);

pub fn keep(token: ToServer<VarInt>) {
    *SET_RECIPE.lock().unwrap() = Some(token);
}

fn inside(point: [f32; 2], rect: [f32; 4]) -> bool {
    point[0] >= rect[0]
        && point[0] < rect[0] + rect[2]
        && point[1] >= rect[1]
        && point[1] < rect[1] + rect[3]
}

// Nome e descricao de cada arma.
fn info(id: &str) -> (&'static str, &'static str) {
    match id {
        "scguns:musket" => (
            "Mosquete",
            "A arma que ampliou a fronteira. Precisa para ca\u{00e7}ar, confi\u{00e1}vel para sobreviver na natureza selvagem.",
        ),
        "scguns:flintlock_pistol" => (
            "Pistola de Pederneira",
            "Um dos primeiros projetos de arma de fogo, movido pelo ent\u{00e3}o chamado P\u{00f3} de Creeper. O pedregulho mostra o come\u{00e7}o humilde.",
        ),
        "scguns:handcannon" => (
            "Canh\u{00e3}o de M\u{00e3}o",
            "A espingarda de dilig\u{00ea}ncia da fronteira. Curta, port\u{00e1}til e devastadora \u{00e0} queima-roupa. Ideal para proteger carro\u{00e7}\u{00f5}es.",
        ),
        "scguns:blunderbuss" => (
            "Bacamarte",
            "Uma das primeiras escopetas de cano longo, a arma preferida dos guardas de postos comerciais da fronteira.",
        ),
        "scguns:doublet" => (
            "Duplete",
            "Quando um cano n\u{00e3}o bastava. Dois canos eram a diferen\u{00e7}a entre jantar e virar o jantar.",
        ),
        _ => ("", ""),
    }
}

// O som de virar a pagina do livro do Minecraft, so para este jogador (som de interface do cliente).
fn page_turn(host: &dyn ClientHost) {
    let _ = host.play_local_sound(&SoundPlay::ui("minecraft:item.book.page_turn"), 0);
}

// Abre a tela na pagina da receita que o Projeto ja guarda (ou na primeira).
pub fn open(host: &mut dyn ClientHost, page: usize, set: Option<usize>) {
    {
        let mut state = STATE.lock().unwrap();
        state.page = page;
        state.set = set;
        state.send = None;
        state.close = false;
    }
    let _ = host.mod_screen_open(MOD_ID);
}

fn icon(
    host: &dyn ClientHost,
    event: &mut ScreenRenderPostEvent<'_>,
    origin: [f32; 2],
    at: [f32; 2],
    id: &str,
    count: u32,
) {
    let Ok(identifier) = Identifier::parse(id) else {
        return;
    };
    let Some(key) = host.item_key(&identifier) else {
        return;
    };
    let Some(stack) = ItemStack::new(key, count) else {
        return;
    };
    let _ = event
        .draw
        .item_stack(&stack, [origin[0] + at[0], origin[1] + at[1]], 16.0);
}

pub fn draw(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    if host.mod_screen() != Some(MOD_ID) {
        return;
    }
    let [width, height] = event.draw.size();
    let layout = Layout::new(width, height);
    let (page, set) = {
        let mut state = STATE.lock().unwrap();
        state.layout = Some(layout);
        (state.page.min(bench::defs().len() - 1), state.set)
    };
    let selected = set == Some(page);
    let [ox, oy] = layout.origin;
    let mouse = event.screen.mouse;
    let def = &bench::defs()[page];

    event.draw.fill([0.0, 0.0, width, height], 0x40000000);
    if !event
        .draw
        .sprite(PAPER, PAPER_SRC, [ox + 16.0, oy + 3.0, 155.0, 177.0], None)
    {
        event.draw.fill([ox + 16.0, oy + 3.0, 155.0, 177.0], 0xFFB2DFFF);
    }

    // A grade de ingredientes, o blueprint e o resultado.
    for (i, need) in def.needs.iter().enumerate() {
        if let Some(id) = need {
            icon(
                host,
                event,
                layout.origin,
                bench::SLOT_POS[i],
                crate::blueprint::display_id(id),
                1,
            );
        }
    }
    icon(
        host,
        event,
        layout.origin,
        bench::SLOT_POS[BLUEPRINT_AT],
        def.blueprint,
        1,
    );
    icon(
        host,
        event,
        layout.origin,
        bench::SLOT_POS[RESULT_AT],
        def.result,
        def.count,
    );

    // O nome da arma (acima da linha da folha) e a descricao, quebrada em linhas.
    let (name, description) = info(def.result);
    event
        .draw
        .text(name, [ox + 28.0, oy + 77.0], TEXT_COLOR, false);
    let mut line = String::new();
    let mut y = oy + 92.0;
    let mut drawn = 0;
    for word in description.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && event.draw.text_width(&candidate) > DESCRIPTION_WIDTH {
            event.draw.text(&line, [ox + 21.0, y], TEXT_COLOR, false);
            drawn += 1;
            if drawn == DESCRIPTION_LINES {
                line.clear();
                break;
            }
            y += 9.0;
            line = word.to_string();
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        event.draw.text(&line, [ox + 21.0, y], TEXT_COLOR, false);
    }

    // O visto verde, quando a receita desta pagina e a que o Projeto guarda.
    if selected {
        let _ = event.draw.sprite(
            CHECK,
            CHECK_SRC,
            [
                ox + 16.0 + CHECK_SRC[0],
                oy + 3.0 + CHECK_SRC[1],
                CHECK_SRC[2],
                CHECK_SRC[3],
            ],
            None,
        );
    }

    // Os botoes. Com a receita ja definida, o botao de baixo fica apagado.
    let set_label = if selected {
        "Receita definida"
    } else {
        "Definir receita"
    };
    let buttons = [
        (layout.prev, "<", true),
        (layout.next, ">", true),
        (layout.done, "Conclu\u{00ed}do", true),
        (layout.set, set_label, !selected),
    ];
    for (rect, label, active) in buttons {
        let highlighted = active && inside(mouse, rect);
        let _ = event
            .draw
            .widget_button(rect, &Text::literal(label), active, highlighted);
    }
}

// Um clique na tela: pagina anterior, proxima, Definir receita ou Concluido. Todo clique e consumido.
pub fn pressed(host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
    if host.mod_screen() != Some(MOD_ID) {
        return Flow::Continue;
    }
    if event.button == 0 {
        let mouse = event.screen.mouse;
        let count = bench::defs().len();
        let mut state = STATE.lock().unwrap();
        if let Some(layout) = state.layout {
            if inside(mouse, layout.prev) {
                state.page = (state.page + count - 1) % count;
                page_turn(host);
            } else if inside(mouse, layout.next) {
                state.page = (state.page + 1) % count;
                page_turn(host);
            } else if inside(mouse, layout.set) {
                let page = state.page.min(count - 1);
                if state.set != Some(page) {
                    state.set = Some(page);
                    state.send = Some(page);
                }
            } else if inside(mouse, layout.done) {
                state.close = true;
            }
        }
    }
    Flow::Cancel
}

// Os hooks de tela so recebem o cliente sem permissao de escrita, entao o envio ao servidor e o
// "Concluido" acontecem aqui, no relogio do cliente.
pub fn tick(host: &mut dyn ClientHost) {
    let (close, send) = {
        let mut state = STATE.lock().unwrap();
        (std::mem::take(&mut state.close), state.send.take())
    };
    if let Some(page) = send {
        if let Some(token) = SET_RECIPE.lock().unwrap().as_ref() {
            let _ = token.send(host, &VarInt(page as i32));
        }
    }
    if close {
        host.mod_screen_close(MOD_ID);
    }
}
