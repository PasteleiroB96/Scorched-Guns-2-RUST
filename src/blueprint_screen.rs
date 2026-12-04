// A tela do Projeto Antigo: uma tela propria do mod (mod_screen), desenhada toda no cliente com a folha azul
// do mod original (textures/gui/blueprint.png). As posicoes dos espacos sao as da bancada, que usa as mesmas
// coordenadas da imagem. Por enquanto a tela mostra as receitas e troca de pagina; gravar a receita no item
// ainda e feito pelo menu antigo (com o Projeto na mao secundaria).

use crate::bench;
use mod_api::*;
use std::sync::Mutex;

const MOD_ID: &str = "scguns";
const PAPER: &str = "scguns:gui/blueprint";
// A parte da imagem que tem a folha (o resto e transparente).
const PAPER_SRC: [f32; 4] = [16.0, 3.0, 155.0, 177.0];
const WINDOW_WIDTH: f32 = 192.0;
const RESULT_AT: usize = 10;
const BLUEPRINT_AT: usize = 11;
const TEXT_COLOR: u32 = 0xFF1A2760;
const DESCRIPTION_WIDTH: f32 = 139.0;

#[derive(Clone, Copy)]
struct Layout {
    origin: [f32; 2],
    prev: [f32; 4],
    next: [f32; 4],
    done: [f32; 4],
    set: [f32; 4],
}

impl Layout {
    fn new(width: f32, height: f32) -> Self {
        let ox = ((width - WINDOW_WIDTH) / 2.0).floor();
        let oy = ((height - 236.0) / 2.0 - 3.0).clamp(0.0, 3.0).floor();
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
    page: usize,
    close: bool,
    layout: Option<Layout>,
}

static STATE: Mutex<State> = Mutex::new(State {
    page: 0,
    close: false,
    layout: None,
});

fn inside(point: [f32; 2], rect: [f32; 4]) -> bool {
    point[0] >= rect[0]
        && point[0] < rect[0] + rect[2]
        && point[1] >= rect[1]
        && point[1] < rect[1] + rect[3]
}

fn info(id: &str) -> (&'static str, &'static str) {
    match id {
        "scguns:musket" => (
            "Musket",
            "The weapon that widened the frontier. Accurate enough for hunting, reliable enough for survival in the wilderness.",
        ),
        "scguns:flintlock_pistol" => (
            "Flintlock Pistol",
            "One of the first successful firearms design using, at the time named, Creeper Dust. Cobblestone construction speaks to the humble beginnings of firearms.",
        ),
        "scguns:handcannon" => (
            "Handcannon",
            "The coach gun for the frontier. Short, portable, and devastating at close range. Perfect for protecting wagon trains from hostile encounters.",
        ),
        "scguns:blunderbuss" => (
            "Blunderbuss",
            "An early long barrel Shotgun, The preferred weapon of frontier trading post guards.",
        ),
        "scguns:doublet" => (
            "Doublet",
            "When one barrel wasn't enough. Twin barrels meant the difference between dinner and becoming it.",
        ),
        _ => ("", ""),
    }
}

// Abre a tela na pagina da receita que o Projeto ja guarda (ou na primeira).
pub fn open(host: &mut dyn ClientHost, page: usize) {
    {
        let mut state = STATE.lock().unwrap();
        state.page = page;
        state.close = false;
    }
    let _ = host.mod_screen_open(MOD_ID);
}

fn current_page() -> usize {
    let last = bench::defs().len().saturating_sub(1);
    STATE.lock().unwrap().page.min(last)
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
    STATE.lock().unwrap().layout = Some(layout);
    let [ox, oy] = layout.origin;
    let mouse = event.screen.mouse;
    let def = &bench::defs()[current_page()];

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
    for word in description.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && event.draw.text_width(&candidate) > DESCRIPTION_WIDTH {
            event.draw.text(&line, [ox + 21.0, y], TEXT_COLOR, false);
            y += 9.0;
            line = word.to_string();
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        event.draw.text(&line, [ox + 21.0, y], TEXT_COLOR, false);
    }

    // Os botoes. "Set Recipe" ainda nao grava: fica apagado ate a proxima versao.
    let buttons = [
        (layout.prev, "<", true),
        (layout.next, ">", true),
        (layout.done, "Conclu\u{00ed}do", true),
        (layout.set, "Set Recipe", false),
    ];
    for (rect, label, active) in buttons {
        let highlighted = active && inside(mouse, rect);
        let _ = event
            .draw
            .widget_button(rect, &Text::literal(label), active, highlighted);
    }
}

// Um clique na tela: pagina anterior, proxima ou Concluido. Todo clique e consumido, a tela e so do mod.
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
            } else if inside(mouse, layout.next) {
                state.page = (state.page + 1) % count;
            } else if inside(mouse, layout.done) {
                state.close = true;
            }
        }
    }
    Flow::Cancel
}

// Os hooks de tela so recebem o cliente sem permissao de escrita, entao o "Concluido" fecha aqui.
pub fn tick(host: &mut dyn ClientHost) {
    let close = std::mem::take(&mut STATE.lock().unwrap().close);
    if close {
        host.mod_screen_close(MOD_ID);
    }
}
