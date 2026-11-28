//! slot_ui::sticker_without_maker (the PS Vita): the About sticker names the
//! model alone. The switch is process-wide, so it has its own binary.

fn face(model: &str) -> slot_ui::UndoFace {
    slot_ui::sticker_face(&slot_ui::StickerFields {
        battery: Some(80),
        serial: "0000",
        version: "1.0.0",
        baseos: None,
        model,
    })
}

#[test]
fn the_sticker_drops_the_maker_on_request() {
    let with_maker = face("PS Vita");
    slot_ui::sticker_without_maker();
    let alone = face("PS Vita");
    assert_eq!((alone.w, alone.h), (with_maker.w, with_maker.h));
    assert_ne!(alone.rgba, with_maker.rgba);
    if let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") {
        let file = std::fs::File::create(format!("{dir}/sticker-ps-vita.png")).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), alone.w, alone.h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header()
            .unwrap()
            .write_image_data(&alone.rgba)
            .unwrap();
    }
}
