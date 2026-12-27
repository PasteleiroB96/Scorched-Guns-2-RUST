// Entry point of the mod. Registers blocks, menus, payloads, particles, poses and settings, and forwards every game hook
// to the module that handles it. Linked to: all modules below. Start here to find who reacts to an event.

mod animation;
mod bench;
mod blueprint;
mod blueprint_screen;
mod bullets;
mod effects;
mod feel;
mod loot;
mod gun_types;
mod guns;
mod locks;
mod particles;
mod poses;
mod sounds;

use mod_api::*;

pub const BENCH: &str = "scguns:gun_bench";
pub const MENU: &str = "scguns:gun_bench";
pub const BLUEPRINT: &str = "scguns:antique_blueprint";

#[derive(Default)]
struct ScGuns {
    recipes: std::sync::Arc<bench::BenchRecipes>,
}

#[mod_api::horizon_mod]
impl Hooks for ScGuns {
    fn server_about_to_start(&self, _: &mut dyn ServerHost, _: &mut ServerAboutToStartEvent) {
        self.recipes.clear();
    }

    fn datapack_sync(&self, host: &mut dyn ServerHost, _: &mut DatapackSyncEvent<'_>) {
        self.recipes.publish(host);
    }

    fn server_stopped(&self, _: &mut dyn ServerHost, _: &mut ServerStoppedEvent) {
        self.recipes.clear();
    }

    // A tela propria do Projeto Antigo: desenho, cliques e o fechamento do "Concluido".
    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        blueprint_screen::draw(host, event);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        blueprint_screen::pressed(host, event)
    }

    // O clique esquerdo: com uma arma na mao nao ataca, e pede o tiro.
    fn interaction_key_mapping_triggered(
        &self,
        host: &mut dyn ClientHost,
        event: &mut InteractionKeyMappingTriggeredEvent,
    ) -> Flow {
        guns::attack_key(host, event)
    }

    // Le os dados das armas (data/*/guns) a cada recarga dos dados do mundo.
    fn add_server_reload_listeners(
        &self,
        _: &dyn Host,
        event: &mut AddServerReloadListenersEvent<'_>,
    ) {
        guns::register(event);
    }

    // Le as animacoes das armas (assets/*/gun_animations) a cada recarga dos recursos.
    fn add_client_reload_listeners(
        &self,
        _: &dyn ClientHost,
        event: &mut AddClientReloadListenersEvent<'_>,
    ) {
        animation::register(event);
    }

    // A arma na mao em primeira pessoa: o coice do tiro.
    fn render_hand(&self, host: &dyn ClientHost, event: &mut RenderHandEvent<'_, '_>) -> Flow {
        // The gun tips while jumping or falling (feel.rs); the pose is restored afterwards.
        let sway = feel::gun_sway(event.render.partial);
        event.draw.push();
        if guns::holds_gun(host) && sway.abs() > 0.01 {
            event.draw.rotate_about([1.0, 0.0, 0.0], sway, [0.4, -0.4, -0.7]);
        }
        let flow = guns::render_hand(host, event);
        event.draw.pop();
        flow
    }

    // Em primeira pessoa o clarao do atirador e desenhado na arma; a particula dele some.
    fn client_particle_added(
        &self,
        _: &dyn LoopContext,
        event: &mut ClientParticleAddedEvent<'_>,
    ) -> Flow {
        guns::particle_added(event)
    }

    // A mira (botao direito segurado com uma arma): fecha o campo de visao.
    fn compute_fov_modifier(&self, host: &dyn ClientHost, event: &mut ComputeFovModifierEvent<'_>) {
        guns::compute_fov_modifier(host, event);
    }

    // As balas voam no tick do servidor.
    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        guns::server_tick(host, event);
    }

    // O clique no Manequim, para testar as armas.
    fn entity_interact_specific(
        &self,
        host: &mut dyn ServerHost,
        event: &mut EntityInteractSpecificEvent<'_>,
    ) -> Flow {
        guns::mannequin::click(host, event)
    }

    // Os mobs que pegam armas do chao e atiram com elas.
    // Sem isto o jogo nao avisa o tick de nenhuma entidade.
    fn entity_tick_listened(&self, _: &mut dyn ServerHost, event: &mut EntityTickListenedEvent) {
        event.listened = true;
    }

    fn entity_tick_post(&self, host: &mut dyn ServerHost, event: &mut EntityTickPostEvent<'_>) {
        guns::mobs::entity_tick(host, event);
    }

    fn living_death(&self, host: &mut dyn ServerHost, event: &mut LivingDeathEvent<'_>) -> Flow {
        guns::mobs::death(host, event)
    }

    // A pose de apontar das armas curtas.
    fn get_arm_pose(&self, host: &dyn ClientHost, event: &mut GetArmPoseEvent<'_>) -> Option<ArmPose> {
        poses::choose(host, event)
    }

    fn arm_pose_transform(&self, _: &dyn ClientHost, event: &mut ArmPoseTransformEvent<'_>) {
        poses::apply(event);
    }

    // Headshots for every projectile (guns/headshot.rs).
    fn hears_projectile_impacts(&self, _: &dyn Host, event: &mut HearsProjectileImpactsEvent) {
        event.hears = true;
    }

    fn projectile_impact(
        &self,
        host: &mut dyn ServerHost,
        event: &mut ProjectileImpactEvent<'_>,
    ) -> Flow {
        guns::headshot::impact(host, event);
        Flow::Continue
    }

    fn living_incoming_damage(
        &self,
        _: &mut dyn LevelRandomHost,
        event: &mut LivingIncomingDamageEvent<'_>,
    ) -> Flow {
        guns::headshot::damage(event);
        Flow::Continue
    }

    // Gun information in the tooltip (guns/tooltip.rs).
    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        guns::tooltip::add(host, event);
    }

    // Camera tilt (feel.rs).
    fn camera_roll(&self, _: &dyn ClientHost, event: &mut CameraRollEvent) {
        feel::camera_roll(event);
    }

    // A starter gun in the bonus chest (loot.rs).
    fn loot_table_load(&self, _: &dyn DataLoadContext, event: &mut LootTableLoadEvent<'_>) {
        loot::add_to_bonus_chest(event);
    }

    // Ammo HUD in the bottom right corner (guns/hud.rs).
    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        guns::hud::render(host, event);
    }

    // O rastro das balas e as marcas de tiro.
    fn render_level_stage(&self, _: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        bullets::render(event);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        blueprint_screen::tick(host);
        guns::client_tick(host);
        feel::client_tick(host);
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        // As chaves das particulas do tiro: o jogo so as resolve aqui, no registro.
        guns::register_particles(registrar);
        poses::register(registrar);
        let _ = registrar.register_setting(SettingSpec::choice(
            feel::TILT_SETTING,
            "Camera tilt when strafing",
            ["Only with guns", "Always"],
            0,
        ));
        let _ = registrar.register_setting(
            SettingSpec::toggle(guns::DELAY_METER, "Delay meter", false)
                .tooltip("Shows, after each shot, how long the server took to answer"),
        );
        // A mensagem do botao "Definir receita" da tela do Projeto Antigo (cliente para servidor).
        // E a do clique esquerdo com uma arma, que pede o tiro ao servidor.
        {
            let mut payloads = registrar.payload_handlers();
            let mut view = payloads.registrar("1");
            let set_recipe = view.play_to_server_typed::<VarInt>(
                PayloadId("scguns:set_recipe".into()),
                |value: VarInt, cx: &mut dyn IPayloadContext| blueprint::received(value.0, cx),
            );
            blueprint_screen::keep(set_recipe);
            let fire = view.play_to_server_typed::<VarInt>(
                PayloadId("scguns:fire".into()),
                |value: VarInt, cx: &mut dyn IPayloadContext| guns::fire(value.0, cx),
            );
            guns::keep(fire);
            let recoil = view.play_to_client_typed::<VarInt>(
                PayloadId("scguns:recoil".into()),
                |value: VarInt, _: &mut dyn IPayloadContext| guns::recoiled(value.0),
            );
            guns::keep_recoil(recoil);
            let tracer = view.play_to_client_typed::<bullets::Tracers>(
                PayloadId("scguns:tracer".into()),
                |value: bullets::Tracers, _: &mut dyn IPayloadContext| {
                    bullets::received_all(value)
                },
            );
            bullets::keep(tracer);
            let cue = view.play_to_client_typed::<effects::Cue>(
                PayloadId("scguns:cue".into()),
                |value: effects::Cue, _: &mut dyn IPayloadContext| effects::received_cue(value),
            );
            let ring = view.play_to_client_typed::<effects::Ring>(
                PayloadId("scguns:ring".into()),
                |value: effects::Ring, _: &mut dyn IPayloadContext| effects::received_ring(value),
            );
            effects::keep(cue, ring);
            let reload = view.play_to_server_typed::<VarInt>(
                PayloadId("scguns:reload".into()),
                |_: VarInt, cx: &mut dyn IPayloadContext| guns::reload(cx),
            );
            guns::keep_reload(reload);
            let reload_start = view.play_to_client_typed::<VarInt>(
                PayloadId("scguns:reload_start".into()),
                |value: VarInt, _: &mut dyn IPayloadContext| guns::reloading(value.0),
            );
            guns::keep_reload_start(reload_start);
            let hud_ask = view.play_to_server_typed::<VarInt>(
                PayloadId("scguns:hud_ask".into()),
                |_: VarInt, cx: &mut dyn IPayloadContext| guns::hud::asked(cx),
            );
            let hud = view.play_to_client_typed::<guns::hud::HudInfo>(
                PayloadId("scguns:hud".into()),
                |value: guns::hud::HudInfo, _: &mut dyn IPayloadContext| guns::hud::received(value),
            );
            guns::hud::keep(hud_ask, hud);
        }
        // A tecla de recarregar (R), que o jogador troca em Controles.
        registrar.register_key_mapping(
            KeyRegistration::new("reload", "key.keyboard.r").label("key.scguns.reload"),
        );
        let block = registrar.block_key(BENCH);
        registrar.block_container(&block, bench::container());
        let bench_type = registrar
            .block_entity_type("gun_bench")
            .blocks(&[BENCH])
            .build();
        registrar
            .block_entity_part(
                &bench_type,
                bench::GunBench {
                    recipes: self.recipes.clone(),
                },
            )
            .expect("native block entity type");
        let _ = registrar.menu_part(MENU, bench::BenchMenu);
        let blueprint_item = registrar.item_key(BLUEPRINT);
        registrar.item_part(blueprint_item, blueprint::Blueprint);
    }
}
