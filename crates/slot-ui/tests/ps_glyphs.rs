//! PlayStation glyphs in hints and legends (slot_ui::use_button_glyphs, used
//! by the PS Vita). The choice is process-wide, so it has its own binary.

#[test]
fn playstation_glyphs_replace_the_letters_and_switch_back() {
    let letters = slot_ui::hint_face("A", "Load");
    let other = slot_ui::hint_face("Q", "Quit");
    let legends = slot_ui::quick_legend_faces([255, 255, 255]);

    slot_ui::use_button_glyphs(slot_ui::ButtonGlyphs::PlayStation);
    assert_eq!(slot_ui::button_glyphs(), slot_ui::ButtonGlyphs::PlayStation);
    let circle = slot_ui::hint_face("A", "Load");
    assert_eq!((circle.w, circle.h), (letters.w, letters.h));
    assert_ne!(circle.rgba, letters.rgba, "the cap still reads A");
    // Keys without a symbol keep their letters.
    assert_eq!(slot_ui::hint_face("Q", "Quit").rgba, other.rgba);
    if let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") {
        for key in ["A", "B", "X", "Y", "MENU"] {
            let f = slot_ui::hint_face(key, "Hint");
            let file = std::fs::File::create(format!("{dir}/ps-cap-{key}.png")).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), f.w, f.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&f.rgba).unwrap();
        }
    }
    let ps = slot_ui::quick_legend_faces([255, 255, 255]);
    assert_eq!(ps.len(), legends.len());
    assert!(
        ps.iter().zip(&legends).any(|(a, b)| a.rgba != b.rgba),
        "the badges still read A and B"
    );

    slot_ui::use_button_glyphs(slot_ui::ButtonGlyphs::Letters);
    assert_eq!(slot_ui::hint_face("A", "Load").rgba, letters.rgba);
}
