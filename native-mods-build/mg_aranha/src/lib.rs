//! MG Aranha 0.1.0 — mod nativo para o Horizon 26.3 (Starling iOS / desktop).
//!
//! Vista o conjunto completo da Armadura Aranha (capacete, peitoral, calca e
//! botas, na aba criativa "MG Aranha", por receita ou `/give`) e os poderes
//! ligam:
//!
//! * **Teia + balanco (pendulo de verdade):** no ar, toque duas vezes no pulo
//!   (toque/controle) ou segure `R` (teclado). A teia procura um bloco solido
//!   a frente e acima, fixa a ancora e o corpo balanca preso pelo comprimento
//!   da corda: a gravidade do jogo acelera na descida, o momento e mantido e
//!   so a parte da velocidade que esticaria a corda e removida (restricao
//!   radial). Segurar para frente bombeia o balanco, correr (sprint) bombeia
//!   mais e recolhe a corda aos poucos, agachar solta corda. Soltar o botao
//!   solta a teia mantendo a velocidade, com um empurraozinho para cima.
//! * **Puxar-se (zip):** segure `Z` (teclado) ou toque em agachar no ar
//!   (toque/controle) para ser puxado ate o ponto mirado.
//! * **Escalar / andar na parede:** encoste numa parede e segure para frente:
//!   sobe, desce com para tras, anda de lado com esquerda/direita, agachar
//!   segura parado na parede e pular pula para fora da parede. Ao passar do
//!   topo, um impulso ajuda a subir no telhado.
//! * **Queda:** com a armadura, a distancia de queda e zerada a cada tick e a
//!   velocidade de queda tem um teto, para pousar sem se machucar depois do
//!   balanco (no seu mundo; veja os limites no README).
//!
//! A linha da teia no mundo 3D nao e desenhada nesta v1: a API publica nao
//! confirmou um desenho de linha no mundo para mods, entao o HUD mostra um
//! indicador (pontinho vermelho = armadura ativa, barra branca + risquinho =
//! balancando/puxando, barra azul = na parede).
//!
//! Use no seu mundo (singleplayer / mundo seu). Num servidor de outra pessoa
//! a movimentacao e so previsao do cliente: o servidor pode corrigir a
//! posicao ou expulsar por voo, igual a outros mods de movimento.
//!
//! Mod de fa, feito do zero: nao usa arte, logo nem codigo de ninguem e nao
//! tem ligacao com a Marvel.

use std::sync::Mutex;

use mod_api::{ClientHost, ClientTickPreEvent, GuiLayerPostEvent, Hooks};

type V3 = [f64; 3];

const GRAVITY_HINT: f64 = 0.08; // gravidade do jogador por tick (so referencia)
const MAX_SWING_SPEED: f64 = 2.3; // blocos por tick (~46 blocos/s)
const MAX_FALL_SPEED: f64 = 1.15; // teto de queda com a armadura
const ZIP_SPEED: f64 = 1.15;
const CLIMB_UP: f64 = 0.24;
const CLIMB_DOWN: f64 = 0.2;
const CLIMB_SIDE: f64 = 0.2;

#[derive(Default)]
struct State {
    tick: u64,
    air_ticks: u64,
    swinging: bool,
    swing_hold: u8, // 1 = segurar R, 2 = segurar pulo
    anchor: V3,
    rope: f64,
    zip_until: u64,
    zip_target: V3,
    climbing: bool,
    wall_dir: V3, // direcao horizontal do jogador para dentro da parede
    climb_cooldown_until: u64,
    prev_jump: bool,
    last_jump_press: u64,
    hud: u8, // 0 nada, 1 armadura, 2 teia, 3 parede
}

#[derive(Default)]
struct Mod {
    state: Mutex<State>,
}

// ---------- vetores ----------

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}
fn norm(a: V3) -> V3 {
    let l = len(a);
    if l < 1e-9 {
        [0.0, 0.0, 0.0]
    } else {
        scale(a, 1.0 / l)
    }
}
fn clamp_len(a: V3, max: f64) -> V3 {
    let l = len(a);
    if l > max {
        scale(a, max / l)
    } else {
        a
    }
}
fn rotate_y(a: V3, ang: f64) -> V3 {
    let (s, c) = ang.sin_cos();
    [a[0] * c + a[2] * s, a[1], -a[0] * s + a[2] * c]
}

// ---------- leitura do jogo ----------

/// Botao vanilla (pulo, agachar, correr, andar): funciona no toque, no
/// controle e no teclado, porque le o mapeamento do jogo, nao a tecla fisica.
fn button(host: &dyn ClientHost, name: &str) -> bool {
    match host.vanilla_key_mapping(name) {
        Ok(mapping) => mapping.is_down(host).unwrap_or(false),
        Err(_) => false,
    }
}

/// Bloco com colisao na posicao dada (parede, chao, ancora da teia).
fn solid(host: &dyn ClientHost, pos: [i32; 3]) -> bool {
    !host.block_collision(pos).is_empty()
}

fn block_of(p: V3) -> [i32; 3] {
    [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32]
}

/// Procura onde a teia gruda: varre raios a frente e acima da mira ate achar
/// um bloco solido alto o bastante para balancar.
fn find_anchor(host: &dyn ClientHost, eye: V3, look_h: V3, feet_y: f64) -> Option<V3> {
    for yaw_off in [0.0, 0.35, -0.35, 0.7, -0.7, 1.05, -1.05] {
        for up in [0.65, 1.0, 0.35, 1.4] {
            let dir = norm(add(rotate_y(look_h, yaw_off), [0.0, up, 0.0]));
            let mut t = 2.0;
            while t <= 36.0 {
                let p = add(eye, scale(dir, t));
                if solid(host, block_of(p)) {
                    if p[1] > feet_y + 2.0 {
                        return Some(sub(p, scale(dir, 0.3)));
                    }
                    break; // bateu baixo demais neste raio; tenta o proximo
                }
                t += 0.5;
            }
        }
    }
    None
}

/// Ponto do zip: primeiro bloco solido na mira, ou um ponto no ar a frente.
fn find_zip_target(host: &dyn ClientHost, eye: V3, look: V3) -> V3 {
    let mut t = 1.5;
    while t <= 34.0 {
        let p = add(eye, scale(look, t));
        if solid(host, block_of(p)) {
            return sub(p, scale(look, 0.4));
        }
        t += 0.5;
    }
    add(eye, scale(look, 22.0))
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn client_tick_pre(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPreEvent) {
        let Some(player) = host.local_player() else {
            return;
        };
        let host_ref: &dyn ClientHost = &*host;

        // Armadura completa vestida? Slots 39 cabeca, 38 peito, 37 pernas,
        // 36 pes. Le a copia local do inventario.
        let armored = player
            .with_inventory(host_ref, |view| {
                let worn = |slot: usize, id: &str| {
                    view.get(slot)
                        .map(|stack| stack.item().id(host_ref) == Some(id))
                        .unwrap_or(false)
                };
                worn(39, "mg_aranha:aranha_helmet")
                    && worn(38, "mg_aranha:aranha_chestplate")
                    && worn(37, "mg_aranha:aranha_leggings")
                    && worn(36, "mg_aranha:aranha_boots")
            })
            .unwrap_or(false);

        if !armored {
            if let Ok(mut s) = self.state.lock() {
                s.swinging = false;
                s.climbing = false;
                s.zip_until = 0;
                s.hud = 0;
            }
            return;
        }

        // Com a armadura, nao acumula dano de queda (cliente; no seu mundo o
        // servidor integrado acompanha o movimento reportado).
        let _ = player.reset_fall_distance(host_ref);

        let entity = player.entity();
        let Some(pos) = entity.position(host_ref) else {
            return;
        };
        let eye = entity
            .eye_position(host_ref)
            .unwrap_or([pos[0], pos[1] + 1.62, pos[2]]);
        let vel = entity.velocity(host_ref).unwrap_or([0.0, 0.0, 0.0]);
        let [yaw_deg, pitch_deg] = entity.rotation(host_ref).unwrap_or([0.0, 0.0]);
        let yaw = (yaw_deg as f64).to_radians();
        let pitch = (pitch_deg as f64).to_radians();
        // Vetor da mira no padrao do Minecraft (yaw 0 = sul/+Z, pitch -90 = cima).
        let look = [
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        ];
        let look_h = norm([look[0], 0.0, look[2]]);
        let right_h = [-look_h[2], 0.0, look_h[0]];

        let jump = button(host_ref, "key.jump");
        let sneak = button(host_ref, "key.sneak");
        let sprint = button(host_ref, "key.sprint");
        let forward = button(host_ref, "key.forward");
        let back = button(host_ref, "key.back");
        let left = button(host_ref, "key.left");
        let right = button(host_ref, "key.right");
        let key_r = host_ref.is_key_down("key.keyboard.r");
        let key_z = host_ref.is_key_down("key.keyboard.z");

        // Chao: bloco solido logo abaixo dos pes e quase sem cair/subir.
        let below = [pos[0], pos[1] - 0.1, pos[2]];
        let grounded = vel[1].abs() < 0.08 && solid(host_ref, block_of(below));

        // Parede encostada: bloco solido ao lado, na altura dos pes ou do peito.
        let mut wall_dir: Option<V3> = None;
        let mut wall_score = -2.0;
        for dir in [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]] {
            let near_feet = add(pos, add(scale(dir, 0.45), [0.0, 0.4, 0.0]));
            let near_chest = add(pos, add(scale(dir, 0.45), [0.0, 1.4, 0.0]));
            if solid(host_ref, block_of(near_feet)) || solid(host_ref, block_of(near_chest)) {
                let score = dot(look_h, dir);
                if score > wall_score {
                    wall_score = score;
                    wall_dir = Some(dir);
                }
            }
        }

        // Decide a velocidade deste tick com o estado travado, aplica depois.
        let mut desired: Option<V3> = None;
        let mut correction: V3 = [0.0, 0.0, 0.0];
        let mut stick_to_wall = false;

        if let Ok(mut s) = self.state.lock() {
            s.tick += 1;
            let tick = s.tick;
            if grounded {
                s.air_ticks = 0;
                s.swinging = false;
                s.climbing = false;
            } else {
                s.air_ticks += 1;
            }
            let jump_pressed = jump && !s.prev_jump;
            s.prev_jump = jump;

            // ----- comecar a escalar: parede + segurar para frente -----
            if !s.climbing
                && !s.swinging
                && forward
                && tick >= s.climb_cooldown_until
                && wall_dir.is_some()
                && wall_score > 0.2
            {
                s.climbing = true;
                s.wall_dir = wall_dir.unwrap();
                s.zip_until = 0;
            }

            // ----- comecar o balanco -----
            if !s.swinging && !s.climbing && !grounded && s.air_ticks > 2 {
                let double_jump = jump_pressed
                    && s.last_jump_press > 0
                    && tick - s.last_jump_press <= 8;
                if key_r || double_jump {
                    if let Some(anchor) = find_anchor(host_ref, eye, look_h, pos[1]) {
                        s.swinging = true;
                        s.swing_hold = if key_r { 1 } else { 2 };
                        s.anchor = anchor;
                        let chest = add(pos, [0.0, 1.0, 0.0]);
                        s.rope = len(sub(chest, anchor)).clamp(3.5, 38.0);
                        s.zip_until = 0;
                        s.last_jump_press = 0;
                    }
                }
            }
            if jump_pressed && !s.swinging && !s.climbing {
                s.last_jump_press = tick;
            }

            // ----- comecar o zip -----
            if !s.swinging && !s.climbing && !grounded {
                if key_z {
                    s.zip_target = find_zip_target(host_ref, eye, look);
                    s.zip_until = tick + 2; // renova enquanto segurar Z
                } else if sneak && s.air_ticks > 4 && tick >= s.zip_until {
                    // Toque em agachar no ar: puxa ate a mira por ~0,9 s.
                    // (So dispara na borda porque zip_until fica no futuro.)
                    s.zip_target = find_zip_target(host_ref, eye, look);
                    s.zip_until = tick + 18;
                }
            }

            // ----- fisica -----
            if s.swinging {
                let holding = if s.swing_hold == 1 { key_r } else { jump };
                if !holding {
                    // Soltou: mantem o momento, com um empurrao para cima.
                    s.swinging = false;
                    desired = Some(add(scale(vel, 1.06), [0.0, 0.12, 0.0]));
                } else {
                    // Recolher/soltar corda.
                    if sprint {
                        s.rope = (s.rope - 0.05).max(3.5);
                    }
                    if sneak {
                        s.rope = (s.rope + 0.12).min(38.0);
                    }
                    let chest = add(pos, [0.0, 1.0, 0.0]);
                    let d = sub(chest, s.anchor);
                    let dist = len(d);
                    if dist > s.rope + 8.0 || dist < 0.5 {
                        s.swinging = false; // ancora invalida
                    } else {
                        let mut v = vel;
                        // A gravidade do jogo ja acelerou a queda neste tick;
                        // aqui so bombeamos e aplicamos a restricao da corda.
                        let _ = GRAVITY_HINT;
                        if forward {
                            v = add(v, scale(look_h, if sprint { 0.055 } else { 0.035 }));
                        }
                        if left {
                            v = add(v, scale(right_h, -0.02));
                        }
                        if right {
                            v = add(v, scale(right_h, 0.02));
                        }
                        if dist >= s.rope {
                            // Restricao radial: tira so a parte da velocidade
                            // que esticaria a corda; o resto vira pendulo.
                            let u = scale(d, 1.0 / dist);
                            let radial = dot(v, u);
                            if radial > 0.0 {
                                v = sub(v, scale(u, radial));
                            }
                            // Corrige a posicao de volta para a esfera da corda.
                            let excess = (dist - s.rope).min(0.35);
                            if excess > 0.01 {
                                correction = scale(u, -excess);
                            }
                        }
                        desired = Some(clamp_len(v, MAX_SWING_SPEED));
                        stick_to_wall = true; // nao conta como chao no balanco
                    }
                }
            } else if tick < s.zip_until {
                let chest = add(pos, [0.0, 1.0, 0.0]);
                let to = sub(s.zip_target, chest);
                if len(to) < 1.6 {
                    s.zip_until = 0;
                    desired = Some(scale(vel, 0.4));
                } else {
                    desired = Some(scale(norm(to), ZIP_SPEED));
                    stick_to_wall = true;
                }
            } else if s.climbing {
                match wall_dir {
                    None => {
                        // Passou do topo (ou a parede acabou): impulso para
                        // subir e cair em cima do telhado/chao.
                        s.climbing = false;
                        s.climb_cooldown_until = tick + 6;
                        if forward {
                            desired = Some(add(scale(s.wall_dir, 0.35), [0.0, 0.5, 0.0]));
                        }
                    }
                    Some(dir) => {
                        s.wall_dir = dir;
                        if jump_pressed {
                            // Pulo para fora da parede.
                            s.climbing = false;
                            s.climb_cooldown_until = tick + 8;
                            desired = Some(add(
                                add(scale(dir, -0.55), scale(look_h, 0.2)),
                                [0.0, 0.55, 0.0],
                            ));
                        } else if back && sneak {
                            // Soltar da parede.
                            s.climbing = false;
                            s.climb_cooldown_until = tick + 10;
                            desired = Some(scale(dir, -0.15));
                        } else {
                            let tangent = [-dir[2], 0.0, dir[0]];
                            let mut v = scale(dir, 0.06); // gruda na parede
                            if forward {
                                v[1] += CLIMB_UP;
                            }
                            if back {
                                v[1] -= CLIMB_DOWN;
                            }
                            if sneak && !forward && !back {
                                v[1] = 0.0; // parado, grudado
                            }
                            if left {
                                v = add(v, scale(tangent, CLIMB_SIDE));
                            }
                            if right {
                                v = add(v, scale(tangent, -CLIMB_SIDE));
                            }
                            desired = Some(v);
                            stick_to_wall = true;
                        }
                    }
                }
            } else if !grounded && vel[1] < -MAX_FALL_SPEED {
                // Teto de queda com a armadura: pouso suave depois do balanco.
                desired = Some([vel[0], -MAX_FALL_SPEED, vel[2]]);
            }

            s.hud = if s.climbing {
                3
            } else if s.swinging || tick < s.zip_until {
                2
            } else {
                1
            };
        }

        if len(correction) > 0.0 {
            let _ = host.move_local_player_by(correction);
        }
        if let Some(v) = desired {
            let _ = host.set_local_player_velocity(v);
        }
        if stick_to_wall {
            let _ = host.set_local_player_on_ground(false);
        }
    }

    /// Indicador no HUD: pontinho/barrinha embaixo da mira.
    fn gui_layer_post(&self, _host: &dyn ClientHost, event: &mut GuiLayerPostEvent<'_>) {
        if event.layer != "minecraft:crosshair" {
            return;
        }
        let hud = match self.state.lock() {
            Ok(s) => s.hud,
            Err(_) => 0,
        };
        if hud == 0 {
            return;
        }
        let [w, h] = event.draw.size();
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let cx = w / 2.0;
        let cy = h / 2.0;
        // Fundo discreto embaixo da mira.
        event.draw.fill([cx - 27.0, h - 30.0, 54.0, 10.0], 0x6600_0000);
        match hud {
            3 => {
                // Azul: grudado/escalando a parede.
                event.draw.fill([cx - 22.0, h - 27.0, 44.0, 4.0], 0xFF2B_4BD8);
            }
            2 => {
                // Branco: teia presa (balanco ou zip) + risquinho da teia
                // saindo da mira para cima.
                event.draw.fill([cx - 22.0, h - 27.0, 44.0, 4.0], 0xFFFF_FFFF);
                for i in 0..12 {
                    let t = i as f32;
                    event
                        .draw
                        .fill([cx + 2.0 + t * 3.0, cy - 2.0 - t * 2.0, 2.0, 2.0], 0xCCFF_FFFF);
                }
            }
            _ => {
                // Vermelho: armadura completa ativa.
                event.draw.fill([cx - 4.0, h - 28.0, 8.0, 6.0], 0xFFD8_2222);
            }
        }
    }
}

/// Horizon PE: this mod's entry for the app's program, which it is compiled into
/// (tools/ios_native_sdk.py; crates/horizon-ios-game/src/built_mods.rs).
#[doc(hidden)]
pub mod horizon_pe_entry {
    pub fn entry() -> mod_api::ModEntry {
        mod_api::ModEntry::new("mg_aranha", crate::hooks())
    }
}
