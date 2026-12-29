//! Mundo: um tick determinístico de 120 Hz sobre polilinhas.

use crate::ball::{
    Ball, BallState, BALL_GRAVITY, BALL_RADIUS, BALL_RESTITUTION, KICK_SPEED, KICK_TICKS,
    PASS_SPEED,
};
use crate::intent::{ActiveDevice, IntentState};
use crate::level::{Cone, Defender, Level, Segment, Surface};
use crate::player::{Player, PLAYER_HEIGHT, PLAYER_RADIUS, PLAYER_SLIDE_HEIGHT};
use crate::vec2::Vec2;
use crate::TICK_DT;

pub const GRAVITY: f32 = 1800.0;
pub const V_BASE: f32 = 360.0;
pub const V_MAX: f32 = 650.0;
pub const RUN_ACCEL: f32 = 1750.0;
pub const BRAKE_ACCEL: f32 = 3200.0;
pub const GROUND_FRICTION: f32 = 520.0;
pub const AIR_ACCEL: f32 = 1400.0;
pub const MAX_FALL: f32 = 1150.0;
pub const SNAP_DISTANCE: f32 = 20.0;
/// Normal com `y` abaixo disto é chão (ângulo ≤ 60° da horizontal).
pub const GROUND_NORMAL_Y: f32 = -0.5;
pub const JUMP_IMPULSE: f32 = 680.0;
pub const DOUBLE_JUMP_IMPULSE: f32 = 600.0;
pub const WALL_JUMP_X: f32 = 265.0;
pub const WALL_JUMP_Y: f32 = 700.0;
pub const WALL_SLIDE_MAX_FALL: f32 = 140.0;
/// Escalada de parede segurando o pulo (Fancy Pants Adventures):
/// folego em ticks e velocidade inicial de subida, que decai.
pub const WALL_CLIMB_TICKS: u32 = 132;
pub const WALL_CLIMB_SPEED: f32 = 430.0;
pub const SLIDE_FRICTION: f32 = 110.0;
pub const COYOTE_TICKS: u32 = 12;
pub const COYOTE_TICKS_TOUCH: u32 = 17;
pub const JUMP_BUFFER_TICKS: u32 = 14;
pub const WALL_LOCKOUT_TICKS: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Landed { fall_speed: f32 },
    Jumped,
    DoubleJumped,
    WallJumped,
    SlideStarted,
    Respawned,
    Kicked,
    BallLost,
    BallCollected,
    BallSpawned,
    Hurt { hearts_left: u8 },
    CheckpointReached,
    Continued,
    ConeKnocked,
    BallTouched,
    BallPulled,
    Headed,
    BicycleKick,
    TrophyCollected { count: u32 },
    Finished,
    DefenderDown,
    GateOpened,
}

#[allow(clippy::struct_excessive_bools)]
pub struct World {
    level: Level,
    player: Player,
    ball: Ball,
    tick: u64,
    events: Vec<Event>,
    coyote_ticks: u32,
    double_jump_available: bool,
    wall_normal: Option<Vec2>,
    wall_lockout_ticks: u32,
    wall_climb_ticks: u32,
    jump_buffer_ticks: u32,
    jump_cut_applied: bool,
    hearts: u8,
    invulnerable_ticks: u32,
    checkpoint_pos: Vec2,
    checkpoint_reached: bool,
    cones: Vec<Cone>,
    defender: Defender,
    gate_open: bool,
    touch_cooldown_ticks: u32,
    kick_charge_ticks: u32,
    kick_charging: bool,
    flip_ticks: u32,
    header_cooldown_ticks: u32,
    trophies_taken: Vec<bool>,
    finished: bool,
}

impl World {
    #[must_use]
    pub fn new(level: Level) -> Self {
        let player = Player::new(level.spawn);
        let ball = Ball::at_feet(level.spawn, 1.0);
        let spawn = level.spawn;
        let cones: Vec<Cone> = level
            .cones
            .iter()
            .map(|pos| Cone {
                pos: *pos,
                knocked: false,
            })
            .collect();
        let defender = level.defender.map_or(
            Defender {
                pos: Vec2::ZERO,
                origin_x: 0.0,
                patrol_width: 0.0,
                dir: 1.0,
                alive: false,
            },
            |(pos, patrol_width)| Defender {
                pos,
                origin_x: pos.x,
                patrol_width,
                dir: 1.0,
                alive: true,
            },
        );
        let gate_open = level.gate.is_none();
        let trophies_taken = vec![false; level.trophies.len()];
        Self {
            level,
            player,
            ball,
            tick: 0,
            events: Vec::new(),
            coyote_ticks: 0,
            double_jump_available: true,
            wall_normal: None,
            wall_lockout_ticks: 0,
            wall_climb_ticks: WALL_CLIMB_TICKS,
            jump_buffer_ticks: 0,
            jump_cut_applied: false,
            hearts: 3,
            invulnerable_ticks: 0,
            checkpoint_pos: spawn,
            checkpoint_reached: false,
            cones,
            defender,
            gate_open,
            touch_cooldown_ticks: 0,
            kick_charge_ticks: 0,
            kick_charging: false,
            flip_ticks: 0,
            header_cooldown_ticks: 0,
            trophies_taken,
            finished: false,
        }
    }

    #[must_use]
    pub fn player(&self) -> &Player {
        &self.player
    }

    #[must_use]
    pub fn ball(&self) -> &Ball {
        &self.ball
    }

    #[must_use]
    pub fn cones(&self) -> &[Cone] {
        &self.cones
    }

    #[must_use]
    pub fn defender(&self) -> &Defender {
        &self.defender
    }

    #[must_use]
    pub fn gate_open(&self) -> bool {
        self.gate_open
    }

    #[must_use]
    pub fn trophies_collected(&self) -> u32 {
        u32::try_from(self.trophies_taken.iter().filter(|taken| **taken).count()).unwrap_or(0)
    }

    #[must_use]
    pub fn trophies_taken(&self) -> &[bool] {
        &self.trophies_taken
    }

    #[must_use]
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// Carga do chute carregado, de 0 a 1, para o HUD.
    #[must_use]
    pub fn kick_charge(&self) -> f32 {
        if self.kick_charging {
            #[allow(clippy::cast_precision_loss)]
            let charge = self.kick_charge_ticks as f32 / 72.0;
            charge.min(1.0)
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn hearts(&self) -> u8 {
        self.hearts
    }

    #[must_use]
    pub fn invulnerable(&self) -> bool {
        self.invulnerable_ticks > 0
    }

    #[must_use]
    pub fn has_ball(&self) -> bool {
        self.ball.state == BallState::Dribbling
    }

    #[must_use]
    pub fn level(&self) -> &Level {
        &self.level
    }

    pub fn level_mut(&mut self) -> &mut Level {
        &mut self.level
    }

    #[must_use]
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Avança um tick fixo e devolve os eventos gerados nele.
    pub fn step(&mut self, intent: IntentState) -> &[Event] {
        self.events.clear();
        self.tick += 1;
        let was_grounded = self.player.grounded;
        let prev_pos = self.player.pos;

        if intent.move_x.abs() > 0.1 {
            self.player.facing = intent.move_x.signum();
        }

        self.invulnerable_ticks = self.invulnerable_ticks.saturating_sub(1);
        self.player.stumble_ticks = self.player.stumble_ticks.saturating_sub(1);
        self.flip_ticks = self.flip_ticks.saturating_sub(1);
        self.header_cooldown_ticks = self.header_cooldown_ticks.saturating_sub(1);
        if let Some(checkpoint) = self.level.checkpoint {
            if !self.checkpoint_reached && (self.player.pos - checkpoint).length() < 60.0 {
                self.checkpoint_reached = true;
                self.checkpoint_pos = checkpoint;
                self.events.push(Event::CheckpointReached);
            }
        }
        if self.player.grounded {
            self.wall_climb_ticks = WALL_CLIMB_TICKS;
        }
        self.update_slide(intent);
        if intent.jump_pressed {
            self.jump_buffer_ticks = JUMP_BUFFER_TICKS;
        }
        let jumped = self.try_jump(intent);
        if self.jump_buffer_ticks > 0 && !intent.jump_pressed {
            self.jump_buffer_ticks -= 1;
        }
        if !jumped {
            if self.player.grounded {
                self.ground_move(intent);
            } else {
                self.air_move(intent);
            }
        }
        // Corte de altura: soltar o botao subindo encurta o salto, uma vez.
        if !intent.jump_held
            && !self.player.grounded
            && self.player.vel.y < -240.0
            && !self.jump_cut_applied
        {
            self.player.vel.y *= 0.5;
            self.jump_cut_applied = true;
        }

        self.player.pos = self.player.pos + self.player.vel * TICK_DT;
        self.collide(prev_pos, was_grounded);
        self.update_entities();
        self.update_ball(intent);
        // Cair para fora da pista respawna no spawn, sem cair para sempre.
        let floor_y = self
            .level
            .segments
            .iter()
            .map(|segment| segment.a.y.max(segment.b.y))
            .fold(f32::MIN, f32::max);
        if self.player.pos.y > floor_y + 300.0 {
            self.hearts = self.hearts.saturating_sub(1);
            self.events.push(Event::Hurt {
                hearts_left: self.hearts,
            });
            if self.hearts == 0 {
                self.hearts = 3;
                self.events.push(Event::Continued);
            }
            self.player = Player::new(self.checkpoint_pos);
            self.ball = Ball::at_feet(self.checkpoint_pos, 1.0);
            self.double_jump_available = true;
            self.wall_normal = None;
            self.invulnerable_ticks = 180;
            self.events.push(Event::Respawned);
        }
        &self.events
    }

    fn hurt(&mut self, knockback: Vec2) {
        if self.invulnerable_ticks > 0 {
            return;
        }
        self.hearts = self.hearts.saturating_sub(1);
        self.invulnerable_ticks = 180;
        self.player.vel = knockback;
        self.player.grounded = false;
        self.events.push(Event::Hurt {
            hearts_left: self.hearts,
        });
        if self.hearts == 0 {
            self.hearts = 3;
            self.player = Player::new(self.checkpoint_pos);
            self.ball = Ball::at_feet(self.checkpoint_pos, 1.0);
            self.events.push(Event::Continued);
            self.events.push(Event::Respawned);
        }
    }

    fn update_entities(&mut self) {
        let player = self.player;
        let ball = self.ball;
        // Cones: correndo freia, carrinho ou bola derruba sem frear.
        for cone in &mut self.cones {
            if cone.knocked {
                continue;
            }
            let player_hit = (player.pos - cone.pos).length() < 40.0;
            let ball_hit = ball.state == BallState::Kicked && (ball.pos - cone.pos).length() < 44.0;
            if ball_hit || (player_hit && player.sliding) {
                cone.knocked = true;
                self.events.push(Event::ConeKnocked);
            } else if player_hit && !ball_hit {
                // Tropeco (modelo Canabalt, decisao dela de 2026-12-28):
                // freia uma unica vez e o cone tomba — penalidade nao
                // pode ser permanente nem reaplicar a cada tick. A
                // penalidade de verdade e o tempo de recuperacao
                // (build 13: em 1s ele ja estava em vmax de novo).
                self.player.vel = self.player.vel * 0.35;
                self.player.stumble_ticks = 180;
                cone.knocked = true;
                self.events.push(Event::ConeKnocked);
            }
        }
        // Zagueiro de papelao patrulha; encostar tira coracao, bola desmonta.
        if self.defender.alive {
            self.defender.pos.x += self.defender.dir * 90.0 * TICK_DT;
            if (self.defender.pos.x - self.defender.origin_x).abs() > self.defender.patrol_width {
                self.defender.dir *= -1.0;
                self.defender.pos.x =
                    self.defender.origin_x + self.defender.patrol_width * -self.defender.dir;
            }
            if ball.vel.length() > 300.0 && (ball.pos - self.defender.pos).length() < 56.0 {
                self.defender.alive = false;
                self.events.push(Event::DefenderDown);
            } else if (player.pos - self.defender.pos).length() < 44.0 {
                let away = (player.pos.x - self.defender.pos.x).signum();
                self.hurt(Vec2::new(away * 320.0, -380.0));
            }
        }
        // Trofeus e linha de chegada.
        for (index, trophy) in self.level.trophies.iter().enumerate() {
            if !self.trophies_taken[index] && (player.pos - *trophy).length() < 56.0 {
                self.trophies_taken[index] = true;
                let count = self.trophies_collected();
                self.events.push(Event::TrophyCollected { count });
            }
        }
        if !self.finished {
            if let Some(goal) = self.level.goal {
                if (player.pos - goal).length() < 60.0 {
                    self.finished = true;
                    self.events.push(Event::Finished);
                }
            }
        }
        // KickSwitch abre o portao.
        if !self.gate_open {
            if let Some(switch) = self.level.kick_switch {
                if ball.vel.length() > 300.0 && (ball.pos - switch).length() < 52.0 {
                    self.gate_open = true;
                    self.events.push(Event::GateOpened);
                }
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn update_ball(&mut self, intent: IntentState) {
        let player = self.player;
        if self.ball.state == BallState::Despawned {
            if let Some(spawner) = self.level.ball_spawner {
                self.ball = Ball {
                    pos: spawner + Vec2::new(0.0, -BALL_RADIUS),
                    vel: Vec2::ZERO,
                    state: BallState::Free,
                    kick_ticks_left: 0,
                };
                self.events.push(Event::BallSpawned);
            }
            return;
        }
        let feet = player.pos;
        let near = (self.ball.pos - feet).length() < 96.0;
        // Perto de parede, o chapeu automatico rebate a bola nela e ela
        // volta (sabatina 2026-12-28): automacao cede ao controle, e
        // quem leva a bola e o chute de escalada.
        if near
            && self.events.contains(&Event::Jumped)
            && !self.wall_within(feet, player.facing, 150.0)
        {
            self.ball.vel = Vec2::new(player.vel.x + player.facing * 130.0, -650.0);
            self.ball.state = BallState::Free;
            self.header_cooldown_ticks = 36;
        }
        // Subir a parede levando a bola: no quique e durante a escalada,
        // Pedro chuta a bola para cima colada na parede, como quem sobe
        // driblando com a sola.
        let climbing = self.wall_normal.is_some() && player.vel.y < -180.0;
        if (self.ball.pos - feet).length() < 150.0
            && self.ball.state != BallState::Kicked
            && (climbing || self.events.contains(&Event::WallJumped))
        {
            self.ball.vel = Vec2::new(player.facing * 40.0, -840.0);
            self.ball.state = BallState::Free;
            self.header_cooldown_ticks = 36;
        }
        // Cabecada: bola caindo na cabeca no ar sai para a frente.
        let head = feet + Vec2::new(0.0, -64.0);
        if !player.grounded
            && self.wall_normal.is_none()
            && !intent.kick_pressed
            && !intent.kick_held
            && self.header_cooldown_ticks == 0
            && self.ball.state != BallState::Kicked
            && self.ball.vel.y > -120.0
            && (self.ball.pos - head).length() < 46.0
        {
            self.ball.vel = Vec2::new(player.facing * 640.0, -110.0);
            self.ball.state = BallState::Free;
            self.header_cooldown_ticks = 48;
            self.events.push(Event::Headed);
        }
        // Bicicleta: chute durante a cambalhota do pulo duplo.
        if self.flip_ticks > 0 && intent.kick_pressed && (self.ball.pos - feet).length() < 130.0 {
            self.ball.vel = Vec2::new(player.facing * 1280.0, -160.0);
            self.ball.state = BallState::Kicked;
            self.ball.kick_ticks_left = KICK_TICKS;
            self.kick_charging = false;
            self.events.push(Event::BicycleKick);
        }
        // Puxada: bola atras dos pes e toque no chute puxa ela para a
        // frente do novo sentido, controlada, sem disparar como chute.
        let ball_behind = (self.ball.pos.x - feet.x) * player.facing < -10.0;
        if player.grounded
            && ball_behind
            && (self.ball.pos - feet).length() < 190.0
            && intent.kick_pressed
        {
            self.ball.vel = Vec2::new(player.facing * 560.0, -60.0);
            self.ball.state = BallState::Free;
            self.kick_charging = false;
            self.events.push(Event::BallPulled);
        }
        // Chute carregado: apertar J perto da bola comeca a carregar,
        // soltar dispara. Toque rapido e o chute normal; segurar ate
        // 0,6s leva a forca de 920 a 1520 px/s.
        if near
            && intent.kick_pressed
            && intent.kick_held
            && !self.events.contains(&Event::BallPulled)
        {
            self.kick_charging = true;
            self.kick_charge_ticks = 0;
        }
        if self.kick_charging && intent.kick_held {
            self.kick_charge_ticks = (self.kick_charge_ticks + 1).min(72);
        }
        // Na escalada, o chute explicito alcanca a bola na janela da
        // assistencia (150 px), nao so na de conducao (96 px): no topo
        // da parede a bola sobe colada e ficava fora do chute, e quem
        // vencia era o automatico (sabatina 2026-12-28).
        let near_wall_air = !player.grounded && self.wall_within(feet, player.facing, 170.0);
        let kick_range = if climbing || near_wall_air || self.events.contains(&Event::WallJumped) {
            150.0
        } else {
            96.0
        };
        let kick_near = (self.ball.pos - feet).length() < kick_range;
        let release = self.kick_charging && !intent.kick_held;
        let instant = kick_near
            && intent.kick_pressed
            && !intent.kick_held
            && !self.events.contains(&Event::BallPulled)
            && !self.events.contains(&Event::BicycleKick);
        if release || instant {
            let charge = if release { self.kick_charge() } else { 0.0 };
            self.kick_charging = false;
            self.kick_charge_ticks = 0;
            if kick_near || (release && near) {
                // Bola colada na parede que ele escala: chutar reto e
                // jogar a bola na parede (ela volta). O chute do topo
                // vai por cima do canto, para o plato (sabatina
                // 2026-12-28).
                if self.wall_within(self.ball.pos, player.facing, 26.0) {
                    // Lobo por cima do canto: sobe bastante e avanca o
                    // suficiente para limpar o canto e pousar no plato.
                    self.ball.vel = Vec2::new(player.facing * 300.0, -860.0);
                } else {
                    // Com direcao segurada, o voleio sai rasante para a
                    // frente; sem direcao, sobe como antes.
                    let volley = if player.grounded {
                        0.0
                    } else if intent.move_x.abs() > 0.3 {
                        -60.0
                    } else {
                        -260.0
                    };
                    let speed = KICK_SPEED + charge * 600.0;
                    self.ball.vel = Vec2::new(player.facing * speed, intent.aim_y * 460.0 + volley);
                }
                self.ball.state = BallState::Kicked;
                self.ball.kick_ticks_left = KICK_TICKS;
                self.events.push(Event::Kicked);
            }
        } else if near && self.events.contains(&Event::SlideStarted) {
            self.ball.vel = Vec2::new(player.facing * PASS_SPEED, 0.0);
            self.ball.state = BallState::Kicked;
            self.ball.kick_ticks_left = KICK_TICKS;
            self.events.push(Event::Kicked);
        }
        // Conducao por toquinhos, como num jogo: correndo e com a bola
        // perto, Pedro toca ela para a frente; ela rola solta com a
        // inercia, ele alcanca e toca de novo. Virar de direcao ou
        // pular deixa a bola rolando ate parar; nada de bola grudada.
        self.touch_cooldown_ticks = self.touch_cooldown_ticks.saturating_sub(1);
        // A janela atras dos pes cobre a bola no calcanhar (saida de
        // rampa, onde ela chega um passo atras), mas nao a bola alta
        // ou longe — essa continua sendo caso da puxada manual.
        let behind = (self.ball.pos.x - feet.x) * player.facing;
        let ball_ahead = behind > -16.0
            || (behind > -70.0
                && self.ball.pos.y > feet.y - 50.0
                && player.vel.x * player.facing > 400.0);
        if player.grounded
            && self.ball.state != BallState::Kicked
            && self.touch_cooldown_ticks == 0
            && player.vel.x * player.facing > 90.0
            && (self.ball.pos - feet).length() < 74.0
            && ball_ahead
        {
            // Na descida, o toque acompanha a velocidade inteira do
            // Pedro (que ja esta alinhada a rampa): zerar o y, como no
            // plano, lancava a bola reta enquanto a rampa caia — ela
            // voltava quicando e a posse se perdia (build 13). No
            // plano/subida vale o pulinho de -40.
            self.ball.vel = if player.vel.y > 100.0 {
                Vec2::new(
                    player.vel.x * 0.96 + player.facing * 42.0,
                    player.vel.y * 0.96,
                )
            } else {
                Vec2::new(
                    player.vel.x * 0.96 + player.facing * 42.0,
                    player.vel.y.min(0.0) - 40.0,
                )
            };
            self.touch_cooldown_ticks = 18;
            self.events.push(Event::BallTouched);
        }
        // Controle de conducao: perto dos pes e sem ter sido chutada, a
        // bola perde o excesso de velocidade em relacao ao Pedro. Nao
        // gruda nem puxa de volta; so nao foge sozinha.
        let ball_ahead_now = (self.ball.pos.x - feet.x) * player.facing > -8.0;
        if player.grounded
            && self.ball.state != BallState::Kicked
            && ball_ahead_now
            && self.ball.vel.x * player.facing > player.vel.x * player.facing
            && (self.ball.pos - feet).length() < 132.0
        {
            let target = player.vel.x * 1.02;
            self.ball.vel.x += (target - self.ball.vel.x) * 0.05;
        }
        self.ball.vel.y += BALL_GRAVITY * TICK_DT;
        self.ball.pos = self.ball.pos + self.ball.vel * TICK_DT;
        self.collide_ball();
        self.ball_slope_carry();
        if self.ball.state == BallState::Kicked {
            self.ball.kick_ticks_left = self.ball.kick_ticks_left.saturating_sub(1);
            if self.ball.kick_ticks_left == 0 {
                self.ball.state = BallState::Free;
            }
        }
        // Posse e estado derivado: no chao e perto dos pes.
        if self.ball.state != BallState::Kicked {
            let controlled = player.grounded && (self.ball.pos - feet).length() < 84.0;
            let was = self.ball.state;
            self.ball.state = if controlled {
                BallState::Dribbling
            } else {
                BallState::Free
            };
            if controlled && was == BallState::Free {
                self.events.push(Event::BallCollected);
            }
            if !controlled && was == BallState::Dribbling {
                self.events.push(Event::BallLost);
            }
        }
        // Bola perdida no abismo some; spawner repoe.
        let floor_y = self
            .level
            .segments
            .iter()
            .map(|segment| segment.a.y.max(segment.b.y))
            .fold(f32::MIN, f32::max);
        if self.ball.pos.y > floor_y + 300.0 {
            self.ball.state = BallState::Despawned;
        }
    }

    /// Conducao em rampa: o Pedro desce colado na rampa, mas a bola
    /// balistica ficava ~100 px flutuando acima dela, fora do toque
    /// e da posse (playtest do build 13). Conduzindo perto e acima do
    /// chao do Pedro, a velocidade da bola e projetada na tangente
    /// desse chao a cada tick, com a gravidade tangencial dela: ela
    /// desce paralela a rampa, pousa macio e rola junto. Sem mexer
    /// na posicao — so a velocidade e carregada.
    fn ball_slope_carry(&mut self) {
        if self.ball.state == BallState::Kicked || !self.player.grounded {
            return;
        }
        let normal = self.player.ground_normal;
        if normal.y >= -0.985 {
            // Chao quase plano (menos de ~10 graus) nao precisa de
            // carrego: a conducao normal (com o pulinho do toque) ja
            // resolve. Rampas de verdade tem normal.y bem menor.
            return;
        }
        let rel = self.ball.pos - self.player.pos;
        let height = rel.dot(normal);
        if !(0.0..110.0).contains(&height) || rel.x.abs() > 150.0 || self.ball.vel.y < -50.0 {
            return;
        }
        let tangent = Vec2::new(-normal.y, normal.x);
        let speed = self.ball.vel.dot(tangent);
        let tangential_gravity = Vec2::new(0.0, BALL_GRAVITY).dot(tangent);
        self.ball.vel = tangent * (speed + tangential_gravity * TICK_DT);
    }

    fn collide_ball(&mut self) {
        let gate = if self.gate_open {
            None
        } else {
            self.level.gate
        };
        for segment in self.level.segments.iter().copied().chain(gate) {
            if segment.surface == Surface::OneWay && self.ball.vel.y < 0.0 {
                continue;
            }
            let closest = segment.closest_point(self.ball.pos);
            let delta = self.ball.pos - closest;
            let dist = delta.length();
            if dist < BALL_RADIUS && dist > f32::EPSILON {
                let normal = delta * (1.0 / dist);
                self.ball.pos = closest + normal * BALL_RADIUS;
                let vn = self.ball.vel.dot(normal);
                if vn < 0.0 {
                    let tangent = self.ball.vel - normal * vn;
                    // Pe de parede com o Pedro vindo atras (sabatina
                    // 2026-12-28): o quique morre na base em vez de
                    // devolver a bola longe, pra escalada comecar.
                    let approaching = ball_wall_damped(self.player, self.ball.pos, normal);
                    // Recem-chutada colada na parede (o chute do topo):
                    // a bola comeca dentro do raio de colisao e a
                    // resposta normal a jogaria de volta ou zeraria o
                    // avanco. Na janela curta pos-chute, a parede nao
                    // responde na velocidade: a bola penetra poucos
                    // pixels, sobe e sai por cima do canto com o chute
                    // intacto.
                    let just_kicked = self.ball.state == BallState::Kicked
                        && self.ball.kick_ticks_left > KICK_TICKS - 12
                        && normal.x.abs() > 0.7;
                    // Conduzindo perto do Pedro, a bola rola — nao
                    // quica. Na descida, o quique de 0.72 a cada pouso
                    // jogava a bola para o alto e para tras e a posse
                    // se perdia (playtest do build 13, 2026-12-29).
                    let dribbling_near = self.ball.state != BallState::Kicked
                        && self.player.grounded
                        && (self.ball.pos - self.player.pos).length() < 132.0;
                    let restitution = if dribbling_near {
                        BALL_RESTITUTION * 0.15
                    } else if approaching {
                        BALL_RESTITUTION * 0.25
                    } else {
                        BALL_RESTITUTION
                    };
                    let bounce = if vn.abs() > 90.0 {
                        -vn * restitution
                    } else {
                        0.0
                    };
                    // Atrito de rolamento: desaceleracao linear no chao.
                    let tangent = if normal.y < -0.5 {
                        let speed = tangent.length();
                        let friction = if self.ball.state == BallState::Kicked {
                            150.0
                        } else {
                            380.0
                        };
                        let slowed = (speed - friction * TICK_DT).max(0.0);
                        if speed > f32::EPSILON {
                            tangent * (slowed / speed)
                        } else {
                            tangent
                        }
                    } else {
                        tangent
                    };
                    if !just_kicked {
                        self.ball.vel = tangent + normal * bounce;
                    }
                    if self.ball.state == BallState::Kicked && normal.y > -0.5 && !just_kicked {
                        self.ball.state = BallState::Free;
                    }
                }
            }
        }
    }

    fn ground_move(&mut self, intent: IntentState) {
        let normal = self.player.ground_normal;
        let tangent = Vec2::new(-normal.y, normal.x);
        let mut speed = self.player.vel.dot(tangent);
        // Gravidade tangencial: é daqui que vem o embalo em descida.
        speed += Vec2::new(0.0, GRAVITY).dot(tangent) * TICK_DT;

        let dir = intent.move_x;
        // Recuperacao de tropeco: aceleracao fraca e teto baixo ate
        // passar — a penalidade e o tempo, nao so o freio instantaneo.
        let stumbling = self.player.stumble_ticks > 0;
        let accel = if stumbling {
            RUN_ACCEL * 0.3
        } else {
            RUN_ACCEL
        };
        let v_cap = if stumbling { 330.0 } else { V_BASE };
        if self.player.sliding {
            let friction = SLIDE_FRICTION * TICK_DT;
            if speed.abs() > friction {
                speed -= speed.signum() * friction;
            }
            if dir.abs() > 0.1 && speed * dir.signum() < v_cap {
                speed += dir.signum() * accel * 0.5 * TICK_DT;
            }
        } else if dir.abs() > 0.1 {
            let sign = dir.signum();
            if speed * sign < 0.0 {
                speed += sign * BRAKE_ACCEL * TICK_DT;
            } else if speed * sign < v_cap {
                speed = (speed + sign * accel * TICK_DT * dir.abs())
                    .clamp(-v_cap.max(speed.abs()), v_cap.max(speed.abs()));
                if speed * sign > v_cap && speed.abs() <= v_cap + accel * TICK_DT {
                    speed = sign * v_cap;
                }
            }
            // Acima de v_base com input a favor: embalo se mantém, sem somar.
        } else {
            let friction = GROUND_FRICTION * TICK_DT;
            if speed.abs() <= friction {
                // Em rampa, a gravidade tangencial volta a acelerar no
                // próximo tick; no plano, para de vez.
                if Vec2::new(0.0, GRAVITY).dot(tangent).abs() < 1.0 {
                    speed = 0.0;
                } else {
                    speed -= speed.signum() * friction;
                }
            } else {
                speed -= speed.signum() * friction;
            }
        }
        speed = speed.clamp(-V_MAX, V_MAX);
        self.player.vel = tangent * speed;
    }

    fn air_move(&mut self, intent: IntentState) {
        self.player.vel.y = (self.player.vel.y + GRAVITY * TICK_DT).min(MAX_FALL);
        if let Some(wall) = self.wall_normal {
            let toward_wall = intent.move_x * -wall.x > 0.1;
            if intent.jump_held && toward_wall && self.wall_climb_ticks > 0 {
                // Escala chutando a parede: sobe forte no comeco e o
                // folego acaba, ai a gravidade vence devagar.
                #[allow(clippy::cast_precision_loss)]
                let vigor = self.wall_climb_ticks as f32 / WALL_CLIMB_TICKS as f32;
                self.player.vel.y = -WALL_CLIMB_SPEED * (0.45 + 0.55 * vigor);
                self.wall_climb_ticks -= 1;
            } else if self.player.vel.y > WALL_SLIDE_MAX_FALL {
                self.player.vel.y = WALL_SLIDE_MAX_FALL;
            }
        }
        let dir = if self.wall_lockout_ticks > 0 {
            0.0
        } else {
            intent.move_x
        };
        if dir.abs() > 0.1 {
            let sign = dir.signum();
            if self.player.vel.x * sign < V_BASE {
                self.player.vel.x += sign * AIR_ACCEL * TICK_DT * dir.abs();
                if self.player.vel.x * sign > V_BASE {
                    self.player.vel.x = sign * V_BASE;
                }
            }
        }
    }

    fn update_slide(&mut self, intent: IntentState) {
        if self.player.grounded && intent.slide_held && !self.player.sliding {
            self.player.sliding = true;
            self.player.height = PLAYER_SLIDE_HEIGHT;
            self.events.push(Event::SlideStarted);
        } else if self.player.sliding && !intent.slide_held && self.headroom_clear() {
            self.player.sliding = false;
            self.player.height = PLAYER_HEIGHT;
        }
    }

    fn headroom_clear(&self) -> bool {
        let mut probe = self.player;
        probe.height = PLAYER_HEIGHT;
        let (top, bottom) = probe.capsule_axis();
        self.level.segments.iter().all(|seg| {
            let (on_capsule, on_seg) = closest_points_between_segments(top, bottom, seg.a, seg.b);
            (on_capsule - on_seg).length() >= PLAYER_RADIUS - 0.5
                || seg.normal().y < GROUND_NORMAL_Y
        })
    }

    fn ground_below_within(&self, distance: f32) -> bool {
        let feet = self.player.pos;
        self.level.segments.iter().any(|seg| {
            if seg.normal().y >= GROUND_NORMAL_Y {
                return false;
            }
            let closest = seg.closest_point(feet);
            (0.0..=distance).contains(&(closest.y - feet.y)) && (closest.x - feet.x).abs() <= 24.0
        })
    }

    /// Tenta consumir o jump buffer. Devolve se algum salto disparou.
    fn try_jump(&mut self, intent: IntentState) -> bool {
        if self.jump_buffer_ticks == 0 {
            return false;
        }
        let coyote_limit = if intent.active_device == ActiveDevice::Touch {
            COYOTE_TICKS_TOUCH
        } else {
            COYOTE_TICKS
        };
        if self.player.grounded || self.coyote_ticks <= coyote_limit {
            let normal = self.player.ground_normal;
            let tangent = Vec2::new(-normal.y, normal.x);
            let speed = self.player.vel.dot(tangent);
            self.player.vel = tangent * speed + normal * JUMP_IMPULSE;
            self.player.grounded = false;
            self.coyote_ticks = u32::MAX / 2;
            self.jump_buffer_ticks = 0;
            self.jump_cut_applied = false;
            self.events.push(Event::Jumped);
            return true;
        }
        if let Some(wall) = self.wall_normal {
            self.player.vel = Vec2::new(wall.x * WALL_JUMP_X, -WALL_JUMP_Y);
            self.player.facing = wall.x.signum();
            self.double_jump_available = true;
            self.wall_lockout_ticks = WALL_LOCKOUT_TICKS;
            self.jump_buffer_ticks = 0;
            // Quique na parede e impulso cheio: sem corte ao soltar.
            self.jump_cut_applied = true;
            self.events.push(Event::WallJumped);
            return true;
        }
        // Perto do chao, o buffer espera o pouso em vez de gastar o duplo.
        if intent.jump_pressed && self.double_jump_available && !self.ground_below_within(56.0) {
            self.player.vel.y = -DOUBLE_JUMP_IMPULSE;
            self.double_jump_available = false;
            self.jump_buffer_ticks = 0;
            self.jump_cut_applied = false;
            self.flip_ticks = 66;
            self.events.push(Event::DoubleJumped);
            return true;
        }
        false
    }

    fn collide(&mut self, prev_pos: Vec2, was_grounded: bool) {
        let fall_speed = self.player.vel.y;
        let prev_speed = self.player.vel.length();
        let mut grounded = false;
        let mut ground_normal = self.player.ground_normal;
        self.wall_normal = None;

        for _ in 0..3 {
            let mut pushed = false;
            let gate = if self.gate_open {
                None
            } else {
                self.level.gate
            };
            for seg in self.level.segments.iter().copied().chain(gate) {
                if let Some((normal, depth)) = self.capsule_penetration(seg, prev_pos) {
                    self.player.pos = self.player.pos + normal * depth;
                    pushed = true;
                    let into = self.player.vel.dot(normal);
                    if into < 0.0 {
                        self.player.vel = self.player.vel - normal * into;
                    }
                    if normal.y < GROUND_NORMAL_Y {
                        grounded = true;
                        ground_normal = seg.normal();
                        if seg.surface == Surface::NetBounce {
                            self.player.vel.y = -820.0;
                            grounded = false;
                        }
                    } else if normal.y > 0.5 {
                        // Teto: só bloqueia, sem estado próprio.
                    } else {
                        self.wall_normal = Some(normal);
                    }
                }
            }
            if !pushed {
                break;
            }
        }

        if !grounded && was_grounded && self.player.vel.y >= -50.0 {
            if let Some((pos, normal)) = self.snap_to_ground() {
                self.player.pos = pos;
                grounded = true;
                ground_normal = normal;
                let tangent = Vec2::new(-normal.y, normal.x);
                self.player.vel = tangent * self.player.vel.dot(tangent);
            }
        }

        // Histerese de contato (sabatina de 2026-12-28): sem forca
        // pressionando a capsula contra o chao, a penetracao em rampa
        // oscila no nivel numerico e o grounded piscava tick a tick —
        // o Pedro tremia subindo e a fisica alternava entre chao e ar.
        // Quem estava no chao e nao esta se afastando de verdade (salto
        // e wall-jump tem componente forte ao longo da normal) continua
        // no chao, sem teleportar posicao nem reprojetar velocidade:
        // so o estado se mantem, a colisao resolve o resto.
        if !grounded && was_grounded {
            let away = self.player.vel.dot(self.player.ground_normal);
            if away <= 80.0 && self.ground_probe().is_some() {
                grounded = true;
                ground_normal = self.player.ground_normal;
            }
        }

        // Vertice concavo no chao preserva o modulo da velocidade ao longo
        // da nova tangente: sem isto, o fundo da rampa comeria o embalo.
        if grounded && was_grounded && self.wall_normal.is_none() {
            let tangent = Vec2::new(-ground_normal.y, ground_normal.x);
            let sign = if self.player.vel.dot(tangent) < 0.0 {
                -1.0
            } else {
                1.0
            };
            self.player.vel = tangent * (sign * prev_speed.min(V_MAX));
        }

        if grounded && !was_grounded && fall_speed > 120.0 {
            self.events.push(Event::Landed { fall_speed });
        }
        self.player.grounded = grounded;
        if grounded {
            self.player.ground_normal = ground_normal;
            self.coyote_ticks = 0;
            self.double_jump_available = true;
        } else {
            self.coyote_ticks = self.coyote_ticks.saturating_add(1);
        }
        if self.wall_lockout_ticks > 0 {
            self.wall_lockout_ticks -= 1;
        }
    }

    /// Penetração da cápsula num segmento: normal de saída e profundidade.
    fn capsule_penetration(&self, seg: Segment, prev_pos: Vec2) -> Option<(Vec2, f32)> {
        if seg.surface == Surface::OneWay {
            // Só colide caindo, com os pés acima da superfície no tick anterior.
            if self.player.vel.y < 0.0 || prev_pos.y > seg.a.y.min(seg.b.y) + 1.0 {
                return None;
            }
        }
        let (top, bottom) = self.player.capsule_axis();
        let (on_capsule, on_seg) = closest_points_between_segments(top, bottom, seg.a, seg.b);
        let delta = on_capsule - on_seg;
        let dist = delta.length();
        if dist >= PLAYER_RADIUS {
            return None;
        }
        let normal = if dist > f32::EPSILON {
            delta * (1.0 / dist)
        } else {
            seg.normal()
        };
        if seg.surface == Surface::OneWay && normal.y >= GROUND_NORMAL_Y {
            return None;
        }
        Some((normal, PLAYER_RADIUS - dist))
    }

    /// Ha uma parede (segmento quase vertical) a menos de `dist` px
    /// na direcao do facing, na altura do corpo?
    fn wall_within(&self, from: Vec2, facing: f32, dist: f32) -> bool {
        wall_within_segments(&self.level.segments, from, facing, dist)
    }

    /// Sonda curta da histerese de contato: ha chao a poucos pixels
    /// sob os pes? Janela apertada de proposito — so cobre a oscilacao
    /// numerica da penetracao, sem segurar quem saiu da borda da pista.
    fn ground_probe(&self) -> Option<Vec2> {
        let feet = self.player.pos;
        for seg in &self.level.segments {
            if seg.surface == Surface::OneWay {
                continue;
            }
            let normal = seg.normal();
            if normal.y >= GROUND_NORMAL_Y {
                continue;
            }
            let closest = seg.closest_point(feet);
            let drop = closest.y - feet.y;
            if (-2.0..=8.0).contains(&drop) && (closest.x - feet.x).abs() <= 10.0 {
                return Some(normal);
            }
        }
        None
    }

    fn snap_to_ground(&self) -> Option<(Vec2, Vec2)> {
        let feet = self.player.pos;
        let mut best: Option<(f32, Vec2, Vec2)> = None;
        for seg in &self.level.segments {
            if seg.surface == Surface::OneWay {
                continue;
            }
            let normal = seg.normal();
            if normal.y >= GROUND_NORMAL_Y {
                continue;
            }
            let closest = seg.closest_point(feet);
            let drop = closest.y - feet.y;
            if (-2.0..=SNAP_DISTANCE).contains(&drop)
                && (closest.x - feet.x).abs() <= 24.0
                && best.is_none_or(|(d, _, _)| drop < d)
            {
                best = Some((drop, closest, normal));
            }
        }
        best.map(|(_, closest, normal)| (Vec2::new(feet.x, closest.y), normal))
    }
}

/// Par de pontos mais próximos entre dois segmentos (algoritmo classico
/// de Ericson, nomes curtos sao a notacao do algoritmo).
#[allow(clippy::many_single_char_names)]
fn closest_points_between_segments(p1: Vec2, q1: Vec2, p2: Vec2, q2: Vec2) -> (Vec2, Vec2) {
    let d1 = q1 - p1;
    let d2 = q2 - p2;
    let r = p1 - p2;
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);
    let (mut s, mut t);
    if a <= f32::EPSILON && e <= f32::EPSILON {
        return (p1, p2);
    } else if a <= f32::EPSILON {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= f32::EPSILON {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            s = if denom > f32::EPSILON {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
        }
    }
    (p1 + d1 * s, p2 + d2 * t)
}

/// Predicado puro de `wall_within`, separado para teste de fronteira.
fn wall_within_segments(segments: &[Segment], from: Vec2, facing: f32, dist: f32) -> bool {
    segments.iter().any(|seg| {
        if seg.tangent().y.abs() < 0.7 {
            return false;
        }
        let closest = seg.closest_point(from);
        let dx = (closest.x - from.x) * facing;
        dx > 0.0 && dx < dist && (closest.y - from.y).abs() < 120.0
    })
}

/// A bola bateu numa parede com o Pedro logo atras dela, vindo na
/// direcao da parede? Entao o quique e amortecido (pe de parede).
fn ball_wall_damped(player: Player, ball_pos: Vec2, normal: Vec2) -> bool {
    normal.x.abs() > 0.7
        && (ball_pos - player.pos).length() < 280.0
        && (ball_pos.x - player.pos.x) * player.facing > 0.0
        && player.vel.x * player.facing > -60.0
}

#[cfg(test)]
mod tests {
    use super::{ball_wall_damped, wall_within_segments};
    use crate::{Player, Segment, Surface, Vec2};

    fn wall_seg(x: f32) -> Segment {
        Segment {
            a: Vec2::new(x, 600.0),
            b: Vec2::new(x, 220.0),
            surface: Surface::Ground,
        }
    }

    #[test]
    fn parede_a_frente_dentro_e_fora_da_distancia() {
        let segs = [wall_seg(600.0)];
        let from = Vec2::new(470.0, 600.0);
        assert!(wall_within_segments(&segs, from, 1.0, 150.0));
        assert!(!wall_within_segments(&segs, from, 1.0, 120.0));
        // Atras do facing nao conta.
        assert!(!wall_within_segments(&segs, from, -1.0, 150.0));
        // Segmento de chao nao e parede.
        let flat = [Segment {
            a: Vec2::new(0.0, 600.0),
            b: Vec2::new(600.0, 600.0),
            surface: Surface::Ground,
        }];
        assert!(!wall_within_segments(&flat, from, 1.0, 150.0));
        // Parede longe na vertical nao conta.
        let high = [Segment {
            a: Vec2::new(600.0, 100.0),
            b: Vec2::new(600.0, 40.0),
            surface: Surface::Ground,
        }];
        assert!(!wall_within_segments(&high, from, 1.0, 150.0));
    }

    fn player_at(x: f32, vel_x: f32) -> Player {
        let mut p = Player::new(Vec2::new(x, 600.0));
        p.vel = Vec2::new(vel_x, 0.0);
        p.facing = 1.0;
        p
    }

    #[test]
    fn quique_amortecido_so_com_pedro_atras_vindo() {
        let ball = Vec2::new(588.0, 588.0);
        let normal = Vec2::new(-1.0, 0.0);
        // Pedro perto, atras da bola, parado ou vindo: amortece.
        assert!(ball_wall_damped(player_at(500.0, 0.0), ball, normal));
        assert!(ball_wall_damped(player_at(500.0, 300.0), ball, normal));
        // Recuando rapido: nao amortece.
        assert!(!ball_wall_damped(player_at(500.0, -200.0), ball, normal));
        // Longe demais: nao amortece.
        assert!(!ball_wall_damped(player_at(100.0, 300.0), ball, normal));
        // Bola atras dele: nao amortece.
        assert!(!ball_wall_damped(
            player_at(500.0, 300.0),
            Vec2::new(400.0, 588.0),
            normal
        ));
        // Chao (normal vertical) nao e parede: nao amortece.
        assert!(!ball_wall_damped(
            player_at(500.0, 300.0),
            ball,
            Vec2::new(0.0, -1.0)
        ));
    }
}
