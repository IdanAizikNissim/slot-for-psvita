//! The PS Vita's 960x544 panel has its own placement rows.

const VITA: (u32, u32) = (960, 544);
const GBA: (u32, u32) = (240, 160);
const GB: (u32, u32) = (160, 144);
const ALL: [slot_gfx::Sizing; 4] = [
    slot_gfx::Sizing::Band,
    slot_gfx::Sizing::Integer,
    slot_gfx::Sizing::Fit,
    slot_gfx::Sizing::Panel,
];

fn row(canvas: (u32, u32), picture: (u32, u32)) -> Vec<Option<[f32; 4]>> {
    ALL.iter()
        .map(|s| slot_gfx::table_placement(canvas, picture, *s))
        .collect()
}

#[test]
fn gba_on_the_vita_fills_the_height_or_sits_at_3x() {
    assert_eq!(
        row(VITA, GBA),
        vec![
            Some([72.0, 0.0, 816.0, 544.0]),
            Some([120.0, 32.0, 720.0, 480.0]),
            Some([72.0, 0.0, 816.0, 544.0]),
            Some([0.0, 0.0, 960.0, 544.0]),
        ]
    );
}

#[test]
fn game_boy_on_the_vita_keeps_its_shape() {
    let r = row(VITA, GB);
    let [_, _, w, h] = r[0].unwrap();
    assert!((w / h - 1.5).abs() < 0.01, "the band is not 3:2");
    assert_eq!(r[1], Some([240.0, 56.0, 480.0, 432.0]), "Integer is not 3x");
    let [_, _, w, h] = r[2].unwrap();
    assert!((w / h - 160.0 / 144.0).abs() < 0.01, "Fit is not 10:9");
    assert_eq!(h, 544.0);
}

#[test]
fn the_vita_rows_leave_other_panels_alone() {
    for canvas in [(720, 480), (640, 480)] {
        assert_eq!(row(canvas, GBA), vec![None; 4]);
        assert_eq!(row(canvas, GB), vec![None; 4]);
    }
}
