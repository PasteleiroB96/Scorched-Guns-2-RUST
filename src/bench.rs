// The Gun Bench: its slots, recipes and menu. Linked to: blueprint (the bench only makes the recipe stored in the
// blueprint), blueprint_screen (same slot positions), lib (registration).

use mod_api::*;
use std::sync::RwLock;
use crate::locks::RwLockExt;

const BENCH_SLOTS: usize = 12;
const INPUTS: usize = 10;
const OUTPUT: usize = 10;
const BLUEPRINT: usize = 11;

pub(crate) const SLOT_POS: [[f32; 2]; BENCH_SLOTS] = [
    [26.0, 17.0],
    [44.0, 17.0],
    [62.0, 17.0],
    [80.0, 17.0],
    [26.0, 35.0],
    [44.0, 35.0],
    [62.0, 35.0],
    [80.0, 35.0],
    [26.0, 53.0],
    [62.0, 53.0],
    [140.0, 44.0],
    [116.0, 17.0],
];

pub fn container() -> ModContainer {
    ModContainer {
        slots: BENCH_SLOTS,
        faces: std::array::from_fn(|_| Vec::new()),
        inputs: Vec::new(),
        outputs: Vec::new(),
        menu: Some(crate::MENU.into()),
    }
}

pub(crate) struct Def {
    pub(crate) result: &'static str,
    pub(crate) count: u32,
    pub(crate) blueprint: &'static str,
    pub(crate) needs: [Option<&'static str>; INPUTS],
}

// Gerado das receitas do mod original (scguns:gun_bench): cada espaco pede exatamente o que a receita diz.
static DEFS: &[Def] = &[
    Def { result: "scguns:musket", count: 1, blueprint: "scguns:antique_blueprint", needs: [None, None, None, None, Some("minecraft:flint"), Some("minecraft:cobblestone"), Some("scguns:stone_gun_barrel"), Some("scguns:stone_gun_barrel"), Some("#minecraft:planks"), Some("#minecraft:planks")] },
    Def { result: "scguns:flintlock_pistol", count: 1, blueprint: "scguns:antique_blueprint", needs: [None, None, None, None, Some("minecraft:flint"), Some("minecraft:cobblestone"), Some("scguns:stone_gun_barrel"), None, Some("#minecraft:planks"), Some("#minecraft:planks")] },
    Def { result: "scguns:handcannon", count: 1, blueprint: "scguns:antique_blueprint", needs: [None, None, Some("minecraft:stone"), None, Some("minecraft:flint"), Some("minecraft:cobblestone"), Some("scguns:stone_gun_barrel"), None, Some("#minecraft:planks"), Some("#minecraft:planks")] },
    Def { result: "scguns:blunderbuss", count: 1, blueprint: "scguns:antique_blueprint", needs: [None, None, Some("minecraft:stone"), None, Some("minecraft:flint"), Some("minecraft:cobblestone"), Some("scguns:stone_gun_barrel"), Some("scguns:stone_gun_barrel"), Some("#minecraft:planks"), Some("#minecraft:planks")] },
    Def { result: "scguns:doublet", count: 1, blueprint: "scguns:antique_blueprint", needs: [None, None, Some("minecraft:stone"), Some("scguns:stone_gun_barrel"), Some("minecraft:flint"), Some("minecraft:cobblestone"), Some("minecraft:stone"), Some("scguns:stone_gun_barrel"), Some("#minecraft:planks"), Some("#minecraft:planks")] },
];

// As receitas que a bancada conhece, para o Projeto Antigo mostrar.
pub(crate) fn defs() -> &'static [Def] {
    DEFS
}

struct Recipe {
    // O id do resultado (scguns:musket), para comparar com a receita gravada no projeto.
    id: &'static str,
    blueprint: Ingredient,
    slots: Vec<Option<Ingredient>>,
    result: ItemStack,
}

#[derive(Default)]
pub struct BenchRecipes {
    published: RwLock<Vec<Recipe>>,
}

fn ingredient(host: &dyn Host, id: &str) -> Option<Ingredient> {
    host.recipe_ingredient(&format!("\"{id}\"")).ok().flatten()
}

fn compile(host: &dyn Host, def: &Def) -> Option<Recipe> {
    let blueprint = ingredient(host, def.blueprint)?;
    let mut slots = Vec::with_capacity(INPUTS);
    for need in def.needs {
        slots.push(match need {
            None => None,
            Some(id) => Some(ingredient(host, id)?),
        });
    }
    let result = host
        .recipe_result(&format!(
            "{{\"id\":\"{}\",\"count\":{}}}",
            def.result, def.count
        ))
        .ok()
        .flatten()?;
    Some(Recipe {
        id: def.result,
        blueprint,
        slots,
        result,
    })
}

impl BenchRecipes {
    pub fn clear(&self) {
        self.published.write_guard().clear();
    }

    pub fn publish(&self, host: &dyn Host) {
        let next = DEFS.iter().filter_map(|def| compile(host, def)).collect();
        *self.published.write_guard() = next;
    }

    // A receita que bate com os espacos agora: o resultado e quais espacos gastam um item.
    fn find(&self, host: &dyn Host, items: &[Option<ItemStack>]) -> Option<(ItemStack, Vec<usize>)> {
        if items.len() < BENCH_SLOTS {
            return None;
        }
        let blueprint = items[BLUEPRINT].as_ref()?;
        // So se fabrica a arma da receita gravada no projeto; sem receita definida, nada se fabrica.
        let chosen = crate::blueprint::active(blueprint)?;
        let table = self.published.read_guard();
        let recipe = table.iter().find(|r| {
            r.id == chosen
                && r.blueprint.test(host, blueprint)
                && (0..INPUTS).all(|i| match (&r.slots[i], &items[i]) {
                    (None, None) => true,
                    (Some(ingredient), Some(stack)) => ingredient.test(host, stack),
                    _ => false,
                })
        })?;
        let used = (0..INPUTS).filter(|&i| recipe.slots[i].is_some()).collect();
        Some((recipe.result.clone(), used))
    }
}

pub struct GunBench {
    pub recipes: std::sync::Arc<BenchRecipes>,
}

#[mod_api::horizon_part]
impl BlockPart for GunBench {
    // A bancada vira de frente para quem a coloca: a direcao sai do yaw do jogador (0 = ele olha para o
    // sul, entao a frente do bloco aponta para o norte).
    fn state_for_placement(
        &self,
        host: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        let quarter = ((event.context.yaw / 90.0 + 0.5).floor() as i32).rem_euclid(4) as usize;
        let facing = ["north", "east", "south", "west"][quarter];
        host.state_with_property(event.state, "facing", facing)
            .map(Some)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for GunBench {
    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    // A cada tick: se os espacos batem com uma receita, poe a arma no resultado; quando o jogador a retira,
    // gasta um de cada ingrediente (o blueprint fica).
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let entity = &mut event.entity;
        if entity.items.len() < BENCH_SLOTS {
            return;
        }
        let armed = matches!(entity.nbt.get(&"armed".into()), Some(Tag::Byte(1)));
        let found = self.recipes.find(host, &entity.items);
        if entity.items[OUTPUT].is_some() {
            let valid = match (&found, &entity.items[OUTPUT]) {
                (Some((result, _)), Some(output)) => result.item() == output.item(),
                _ => false,
            };
            if valid {
                if !armed {
                    entity.nbt.insert("armed".into(), Tag::Byte(1));
                }
            } else {
                entity.items[OUTPUT] = None;
                entity.nbt.insert("armed".into(), Tag::Byte(0));
            }
            return;
        }
        let found = if armed {
            if let Some((_, used)) = &found {
                for &i in used {
                    entity.items[i] = entity.items[i].take().and_then(|stack| stack.shrink(1));
                }
            }
            entity.nbt.insert("armed".into(), Tag::Byte(0));
            self.recipes.find(host, &entity.items)
        } else {
            found
        };
        if let Some((result, _)) = found {
            entity.items[OUTPUT] = Some(result);
            entity.nbt.insert("armed".into(), Tag::Byte(1));
        }
    }

    fn screen(&self, _: &dyn Host, _: &mut ScreenEvent<'_>) -> Option<Screen> {
        Some(Screen {
            width: 176.0,
            height: 166.0,
            slots: SLOT_POS.iter().map(|p| Some(*p)).collect(),
            inventory_x: 8.0,
            inventory_y: 84.0,
            own_labels: false,
            own_background: true,
            ..Screen::default()
        })
    }

    fn screen_draw(&self, _: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        let [x, y] = event.origin;
        let _ = event.draw.sprite(
            "scguns:gui/gun_bench_gui",
            [0.0, 0.0, 176.0, 166.0],
            [x, y, 176.0, 166.0],
            None,
        );
    }
}

// O espaco do blueprint so aceita o blueprint Antique (por enquanto o unico), e os espacos de ingredientes
// nao o aceitam. Assim o Shift+clique manda o blueprint para o espaco dele, e nao para o primeiro livre.
pub struct BenchMenu;

#[mod_api::horizon_part]
impl MenuPart for BenchMenu {
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container != MenuContainer::Main || event.slot > BLUEPRINT {
            return;
        }
        let blueprint = Identifier::parse(crate::BLUEPRINT)
            .ok()
            .and_then(|id| host.item_key(&id));
        let is_blueprint = blueprint == Some(event.stack.item());
        if event.slot == BLUEPRINT {
            event.may_place &= is_blueprint;
        } else if event.slot < INPUTS {
            event.may_place &= !is_blueprint;
        }
    }
}
