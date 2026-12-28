use fera_core::{IntentState, Level, World};

fn main() {
    let level = Level::parse(
        "spawn 430 600\nsegment -200 600 600 600 ground\nsegment 600 600 600 220 ground\nsegment 600 220 1400 220 ground\n",
    )
    .expect("fase");
    let mut world = World::new(level);
    for _ in 0..25 {
        world.step(IntentState {
            move_x: 1.0,
            ..Default::default()
        });
    }
    world.step(IntentState {
        jump_pressed: true,
        jump_held: true,
        ..Default::default()
    });
    let mut min_x = 9999.0f32;
    for _ in 0..130 {
        world.step(IntentState::default());
        min_x = min_x.min(world.ball().pos.x);
    }
    println!(
        "bola_final=({:.0},{:.0}) min_x={:.0} pedro=({:.0},{:.0})",
        world.ball().pos.x,
        world.ball().pos.y,
        min_x,
        world.player().pos.x,
        world.player().pos.y
    );
}
