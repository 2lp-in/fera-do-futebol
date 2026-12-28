use fera_core::{IntentState, Level, World};

fn main() {
    // Plano + rampa longa de ~26 graus subindo para a direita.
    let text = "spawn 100 560\nsegment 0 560 700 560 ground\nsegment 700 560 1900 0 ground\nsegment 1900 0 2600 0 ground\n";
    let level = Level::parse(text).expect("level");
    let mut world = World::new(level);
    let intent = IntentState {
        move_x: 1.0,
        ..Default::default()
    };
    let mut toggles = 0;
    let mut prev_grounded = true;
    let mut air_ticks_on_slope = 0;
    for i in 0..900 {
        world.step(intent);
        let p = world.player();
        if p.pos.x > 720.0 && p.pos.x < 1880.0 {
            if p.grounded != prev_grounded {
                toggles += 1;
            }
            if !p.grounded {
                air_ticks_on_slope += 1;
            }
            if i % 30 == 0 {
                println!(
                    "t={} x={:.0} y={:.1} vel=({:.0},{:.0}) grounded={}",
                    i, p.pos.x, p.pos.y, p.vel.x, p.vel.y, p.grounded
                );
            }
        }
        prev_grounded = p.grounded;
    }
    println!(
        "toggles_na_rampa={} ticks_no_ar_na_rampa={}",
        toggles, air_ticks_on_slope
    );
}
