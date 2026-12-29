//! Cones, zagueiro, switch e portao (ticket #16).

use fera_core::{IntentState, Level, Segment, Surface, Vec2, World};

fn seg(ax: f32, ay: f32, bx: f32, by: f32) -> Segment {
    Segment {
        a: Vec2::new(ax, ay),
        b: Vec2::new(bx, by),
        surface: Surface::Ground,
    }
}

fn level() -> Level {
    Level {
        segments: vec![seg(-200.0, 300.0, 3000.0, 300.0)],
        spawn: Vec2::new(100.0, 300.0),
        ball_spawner: None,
        checkpoint: None,
        cones: vec![Vec2::new(500.0, 300.0)],
        defender: Some((Vec2::new(900.0, 300.0), 120.0)),
        kick_switch: Some(Vec2::new(1400.0, 280.0)),
        gate: Some(seg(1700.0, 300.0, 1700.0, 100.0)),
        trophies: Vec::new(),
        goal: None,
    }
}

#[test]
fn tropecar_no_cone_tomba_e_freia_uma_unica_vez() {
    // Fase 7 (mutacao do diff, 2026-12-28): 3 mutantes, 1 morto, 1
    // inviavel, 1 sobrevivente (&& por || na condicao vizinha de
    // derrubada por carrinho/bola, fora das linhas alteradas).
    // Decisao dela (2026-12-28, modelo Canabalt): tropecou correndo,
    // o cone tomba e o freio de 0.35 acontece uma unica vez. Antes o
    // cone ficava de pe e o freio reaplicava a cada tick dentro do
    // raio: micro-tropecos continuos para atravessar um cone.
    let mut world = World::new(level());
    for _ in 0..120 * 2 {
        world.step(IntentState {
            move_x: 1.0,
            ..Default::default()
        });
    }
    assert!(world.cones()[0].knocked, "tropeco tomba o cone");
    assert!(
        world.player().pos.x > 700.0,
        "pedro atravessa o cone sem micro-tropecos: x={}",
        world.player().pos.x
    );
    assert_eq!(world.hearts(), 3, "cone nao tira coracao");
}

#[test]
fn bola_chutada_desmonta_zagueiro_e_abre_portao() {
    let mut world = World::new(level());
    for _ in 0..10 {
        world.step(IntentState::default());
    }
    // Chuta de longe: a bola derruba o cone, desmonta o zagueiro e
    // acerta o switch abrindo o portao.
    world.step(IntentState {
        kick_pressed: true,
        ..Default::default()
    });
    for _ in 0..120 * 4 {
        world.step(IntentState::default());
    }
    assert!(world.cones()[0].knocked, "bola derruba cone");
    assert!(!world.defender().alive, "bola desmonta zagueiro");
    assert!(world.gate_open(), "switch abre o portao");
}

#[test]
fn tropeco_tem_recuperacao_antes_da_velocidade_maxima() {
    // Fase 7 (mutacao do diff, 2026-12-29): sobreviventes de fronteira
    // registrados no laudo do ticket.
    // Playtest do build 13 (2026-12-29): 1s depois do tropeco o Pedro
    // ja estava em velocidade maxima — penalidade nenhuma. Com a
    // recuperacao, ele leva bem mais tempo para voltar a velocidade de corrida (350 px/s; no plano o teto de corrida e V_BASE=360, o resto e embalo de rampa).
    // Nivel so com o cone: o zagueiro do nivel padrao atrapalharia a
    // medicao.
    let mut world = World::new(Level {
        defender: None,
        kick_switch: None,
        gate: None,
        ..level()
    });
    let mut tripped_at = None;
    let mut back_at = None;
    for i in 0..120 * 4 {
        world.step(IntentState {
            move_x: 1.0,
            ..Default::default()
        });
        if tripped_at.is_none() && world.cones()[0].knocked {
            tripped_at = Some(i);
            assert!(
                world.player().stumble_ticks > 0,
                "tropeco liga a recuperacao"
            );
        }
        if let Some(t) = tripped_at {
            if back_at.is_none() && world.player().vel.x >= 350.0 {
                back_at = Some(i - t);
            }
        }
    }
    let recovery = back_at.expect("ele volta a acelerar depois do tropeco");
    assert!(
        recovery >= 150,
        "recuperacao curta demais: {recovery} ticks ate 350 px/s"
    );
}
