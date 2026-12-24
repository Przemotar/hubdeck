use super::*;

/// The look editor's new fields drawn as the deck draws them, a sheet of keys at 3x in
/// logs/look-editor.jpg to be looked at (issue #10, owner's 1a; session 29).
#[test]
fn the_look_editor_keys_are_drawn() {
    let base = |label: &str| Look { label: Some(label.into()), icon: Some("music".into()), ..Look::default() };
    let looks = [
        ("auto", base("Song sorter")),
        ("top", Look { label_pos: Some("top".into()), ..base("Like") }),
        ("middle", Look { label_pos: Some("middle".into()), ..base("Like") }),
        ("bottom", Look { label_pos: Some("bottom".into()), ..base("Like") }),
        ("size 16", Look { label_size: Some(16), ..base("Next") }),
        ("size 8", Look { label_size: Some(8), ..base("Do wywalenia") }),
        ("icon small", Look { icon_size: Some("small".into()), ..base("Focus 25") }),
        ("icon large", Look { icon_size: Some("large".into()), ..base("CPU") }),
        ("emoji", Look { icon: Some("emoji:🔥".into()), ..base("Oceń") }),
        ("emoji alone", Look { icon: Some("emoji:🗑️".into()), label: None, ..Look::default() }),
        ("emoji top", Look { icon: Some("emoji:❤️".into()), label_pos: Some("top".into()), icon_size: Some("large".into()), ..base("Lubię to") }),
        ("text 24", Look { label: Some("OBS".into()), label_size: Some(24), ..Look::default() }),
    ];
    let mut sheet = String::from(r##"<svg xmlns="http://www.w3.org/2000/svg" width="1296" height="648" viewBox="0 0 432 216"><rect width="432" height="216" fill="#111"/>"##);
    for (i, (_, look)) in looks.iter().enumerate() {
        let (x, y) = ((i % 6) as f32 * 72.0, (i / 6) as f32 * 108.0);
        sheet += &format!(r#"<g transform="translate({x} {y})">{}</g>"#, key_body(look, 0));
        assert!(key_svg(look, 0).contains("<g"), "{} draws", looks[i].0);
    }
    sheet += "</svg>";
    let jpeg = Renderer::default().jpeg(&sheet).unwrap();
    // logs/ is not in the public repository (its CI failed on 0.1.12's first sync)
    let logs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join("look-editor.jpg"), jpeg).unwrap();
    // the emoji is drawn as text in the emoji font, escaped
    assert!(key_svg(&looks[8].1, 0).contains("Segoe UI Emoji"));
    assert!(!key_svg(&Look { icon: Some("emoji:<x>".into()), ..Look::default() }, 0).contains("<x>"));
}
