use super::*;

/// `cargo test -p hubdeck dump_key_styles -- --ignored`: the four key styles as JPEGs in the temp folder
#[test]
#[ignore]
fn dump_key_styles() {
    let r = Renderer::default();
    let mut looks = Vec::new();
    for (i, style) in ["flat", "gradient", "glass", "outline"].into_iter().enumerate() {
        for (j, bg) in ["#7c5cff", "#1d2b3a", "#e5484d"].into_iter().enumerate() {
            let look = Look { label: Some(style.into()), icon: Some(["play", "mic", "camera"][j].into()), bg: Some(bg.into()), style: Some(style.into()), ..Look::default() };
            looks.push(look.clone());
            let _ = i;
        }
    }
    let panel = panel_svg(&looks, 0, &PanelGeometry::default());
    let path = std::env::temp_dir().join("hubdeck-key-styles.jpg");
    std::fs::write(&path, r.jpeg_with(&panel, Some(95)).unwrap()).unwrap();
    eprintln!("{}", path.display());
}

/// `cargo test -p hubdeck render_timing -- --ignored --nocapture` (debug vs --release)
#[test]
#[ignore]
fn panel_with_gifs_memory() {
    // the "fun" page's animations drawn many times: does the process keep growing?
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/demo");
    // every frame of every GIF, as the engine has them (their sizes differ from frame to frame)
    let mut frames = Vec::new();
    for name in ["aurora.gif", "bars.gif", "dots.gif", "fire.gif", "heartbeat.gif", "lava.gif", "orbit.gif"] {
        let bytes = std::fs::read(dir.join(name)).unwrap();
        frames.extend(super::super::images::gif_frame_uris(&bytes));
    }
    eprintln!("{} frames", frames.len());
    let rss = || {
        let mut sys = sysinfo::System::new();
        let pid = sysinfo::Pid::from_u32(std::process::id());
        sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
        sys.process(pid).map(|p| p.memory() / 1_048_576).unwrap_or(0)
    };
    let r = Renderer::default();
    let geometry = PanelGeometry::default();
    for round in 0..6 {
        for i in 0..100 {
            let looks: Vec<Look> = (0..15).map(|k| Look { image: Some(frames[(k * 7 + i + round * 100) % frames.len()].clone()), label: Some("Fun".into()), ..Look::default() }).collect();
            r.jpeg(&panel_svg(&looks, 0, &geometry)).unwrap();
        }
        eprintln!("after {} frames: {} MB", (round + 1) * 100, rss());
    }
}

#[test]
fn a_pressed_key_gets_a_frame_and_a_failed_one_a_red_corner() {
    let plain = Look { label: Some("Mic".into()), icon: Some("mic".into()), ..Look::default() };
    let svg = |l: &Look| key_svg(l, 0);
    assert!(!svg(&plain).contains("#f0506e") && !svg(&plain).contains("stroke-width=\"3\""));
    assert!(svg(&Look { pressed: true, ..plain.clone() }).contains("stroke-width=\"3\""));
    assert!(svg(&Look { failed: true, ..plain.clone() }).contains("#f0506e"));
    // the marks turn with the content, so the corner is top right as the user reads the key (each
    // of the three layers turns: under, content, over with the marks)
    assert!(svg(&Look { failed: true, ..plain.clone() }).matches("rotate(90").count() == 0);
    assert!(key_svg(&Look { failed: true, ..plain }, 90).matches("rotate(90").count() == 3);
}

/// Writes the press frame and the red corner on a few keys to `target/key-marks.jpg` to look at.
#[test]
#[ignore]
fn key_marks_picture() {
    let r = Renderer::default();
    let looks: Vec<Look> = (0..15)
        .map(|i| Look {
            label: Some(["Mic", "Open", "Spotify", "Clock", "OBS"][i % 5].into()),
            icon: Some(["mic", "app-window", "music", "clock", "video"][i % 5].into()),
            pressed: i == 1 || i == 7 || i == 12,
            failed: i == 2 || i == 7,
            bg: (i == 12).then(|| "#f2f2f2".into()),
            fg: (i == 12).then(|| "#111111".into()),
            ..Look::default()
        })
        .collect();
    let jpeg = r.panel_jpeg(&panel_tiles(&looks, 0, &PanelGeometry::default()), Some(92)).unwrap();
    std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/key-marks.jpg"), jpeg).unwrap();
}

#[test]
fn the_still_part_of_a_picture_is_kept_until_a_key_changes() {
    let geometry = PanelGeometry::default();
    let tiles = |label: &str| {
        let mut l = vec![Look { icon: Some("music".into()), label: Some("Same".into()), t: 0.0001, ..Look::default() }; 15];
        l[7].label = Some(label.into());
        panel_tiles(&l, 0, &geometry)
    };
    let of = |r: &Renderer, label: &str, layer: usize| {
        let t = tiles(label);
        r.together(layer == 0, t.iter().filter_map(|t| t.layers.get(layer).map(|l| (t, l)))).unwrap()
    };
    let r = Renderer::default();
    let first = of(&r, "a", 1);
    assert!(std::sync::Arc::ptr_eq(&first, &of(&r, "a", 1)), "the same keys are not put together again");
    let other = of(&r, "b", 1);
    assert_ne!(first.data(), other.data(), "a changed label shows at once");
    assert_eq!(other.data(), of(&Renderer::default(), "b", 1).data(), "as drawn anew");
    assert_ne!(of(&r, "a", 0).data()[3], first.data()[3], "the backgrounds lie on black, the content on nothing");
    for i in 0..20 {
        of(&r, &format!("{i}"), 1);
    }
    assert!(r.panels.lock().unwrap().len() <= PANELS_KEPT);
}

#[test]
#[ignore]
fn panel_breakdown_timing() {
    // where a cached panel's 7 ms go (2026-10-15, the release gate's CPU over 15 %)
    use base64::Engine as _;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/demo");
    let mut frames = Vec::new();
    for name in ["aurora.gif", "bars.gif", "dots.gif", "fire.gif", "heartbeat.gif", "lava.gif", "orbit.gif"] {
        let bytes = std::fs::read(dir.join(name)).unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        let mut png = std::io::Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png).unwrap();
        frames.push(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png.get_ref())));
    }
    let looks: Vec<Look> = (0..15).map(|i| Look { image: Some(frames[i % frames.len()].clone()), label: Some("Fun".into()), ..Look::default() }).collect();
    let r = Renderer::default();
    let geometry = PanelGeometry::default();
    r.panel_jpeg(&panel_tiles(&looks, 0, &geometry), Some(80)).unwrap();
    let n = 20;
    let t = std::time::Instant::now();
    for _ in 0..n {
        std::hint::black_box(panel_tiles(&looks, 0, &geometry));
    }
    let build = t.elapsed() / n;
    let tiles = panel_tiles(&looks, 0, &geometry);
    let t = std::time::Instant::now();
    for _ in 0..n {
        for tile in &tiles {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            tile.svg.svg.hash(&mut h);
            std::hint::black_box(h.finish());
        }
    }
    let hash = t.elapsed() / n;
    let bytes: usize = tiles.iter().map(|t| t.svg.svg.len()).sum();
    let mut panel = tiny_skia::Pixmap::new(PANEL_W, PANEL_H).unwrap();
    let t = std::time::Instant::now();
    for _ in 0..n {
        std::hint::black_box(image::RgbImage::from_fn(PANEL_W, PANEL_H, |x, y| {
            let p = panel.pixel(x, y).unwrap().demultiply();
            image::Rgb([p.red(), p.green(), p.blue()])
        }));
    }
    let convert = t.elapsed() / n;
    panel.fill(tiny_skia::Color::from_rgba8(40, 30, 60, 255));
    let rgb = image::RgbImage::from_pixel(PANEL_W, PANEL_H, image::Rgb([40, 30, 60]));
    let t = std::time::Instant::now();
    for _ in 0..n {
        let mut out = std::io::Cursor::new(Vec::new());
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80).encode_image(&rgb).unwrap();
    }
    let encode = t.elapsed() / n;
    let t = std::time::Instant::now();
    for _ in 0..n {
        r.panel_jpeg(&tiles, Some(80)).unwrap();
    }
    let whole = t.elapsed() / n;
    eprintln!("build tiles {build:?} ({} KB of SVG), hash {hash:?}, to RGB {convert:?}, JPEG {encode:?}; panel_jpeg {whole:?}", bytes / 1024);
}

#[test]
#[ignore]
fn panel_with_gifs_timing() {
    // a "fun" page: every key a frame of an animated GIF, as the engine draws it (one panel picture)
    use base64::Engine as _;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/demo");
    let mut frames = Vec::new();
    for name in ["aurora.gif", "bars.gif", "dots.gif", "fire.gif", "heartbeat.gif", "lava.gif", "orbit.gif"] {
        let bytes = std::fs::read(dir.join(name)).unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        let mut png = std::io::Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png).unwrap();
        frames.push(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png.get_ref())));
    }
    let looks: Vec<Look> = (0..15).map(|i| Look { image: Some(frames[i % frames.len()].clone()), label: Some("Fun".into()), ..Look::default() }).collect();
    let r = Renderer::default();
    let geometry = PanelGeometry::default();
    let t = std::time::Instant::now();
    let mut size = 0;
    for _ in 0..10 {
        size = r.jpeg(&panel_svg(&looks, 0, &geometry)).unwrap().len();
    }
    eprintln!("panel with 15 GIF frames: {:?} a frame, {} KB", t.elapsed() / 10, size / 1024);
    // the same panel from tiles: the first time each tile is drawn, then taken from memory
    let tiles = panel_tiles(&looks, 0, &geometry);
    let t = std::time::Instant::now();
    r.panel_jpeg(&tiles, Some(80)).unwrap();
    eprintln!("from tiles, first: {:?}", t.elapsed());
    let t = std::time::Instant::now();
    for _ in 0..10 {
        r.panel_jpeg(&panel_tiles(&looks, 0, &geometry), Some(80)).unwrap();
    }
    eprintln!("from tiles, again: {:?} a frame", t.elapsed() / 10);
    // how much lighter a moving panel is sent (the engine's MOVING_QUALITY)
    for q in [98, 90, 80, 70] {
        eprintln!("  at quality {q}: {} KB", r.jpeg_with(&panel_svg(&looks, 0, &geometry), Some(q)).unwrap().len() / 1024);
    }
}

/// The quick blit lays a picture as tiny-skia's draw_pixmap does, to a level (opaque, clear and
/// partly clear pixels, cut at every edge).
#[test]
fn blit_matches_draw_pixmap() {
    let mut seed = 0x1234_5678u32;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut src = tiny_skia::Pixmap::new(37, 29).unwrap();
    for p in src.data_mut().as_chunks_mut::<4>().0 {
        let a = match rnd() % 3 {
            0 => 0,
            1 => 255,
            _ => (rnd() % 256) as u8,
        };
        for c in &mut p[..3] {
            *c = (rnd() % (a as u32 + 1)) as u8;
        }
        p[3] = a;
    }
    let mut base = tiny_skia::Pixmap::new(64, 48).unwrap();
    for p in base.data_mut().as_chunks_mut::<4>().0 {
        p.copy_from_slice(&[(rnd() % 256) as u8, (rnd() % 256) as u8, (rnd() % 256) as u8, 255]);
    }
    for (x, y) in [(0, 0), (40, 30), (-10, -5), (13, 7)] {
        let (mut ours, mut theirs) = (base.clone(), base.clone());
        blit(&mut ours, &src, x, y);
        theirs.draw_pixmap(x, y, src.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        let worst = ours.data().iter().zip(theirs.data()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(worst <= 1, "at ({x}, {y}) off by {worst}");
    }
}

#[test]
fn a_panel_from_tiles_looks_like_the_panel_drawn_at_once() {
    let r = Renderer::default();
    let looks: Vec<Look> = (0..15)
        .map(|i| Look {
            label: Some(format!("Key {i}")),
            icon: Some(["play", "mic", "camera"][i % 3].into()),
            bg: Some(["#1d1b2b", "#2a1a3a", "#103020"][i % 3].into()),
            style: [None, Some("outline".to_string()), Some("glass".to_string())][i % 3].clone(),
            ..Look::default()
        })
        .collect();
    for (rotation, geometry) in [(0, PanelGeometry::default()), (90, PanelGeometry { x0: 1.5, y0: 0.5, dx: 99.5, dy: 98.7, w: 78.6, h: 74.4 })] {
        let whole = image::load_from_memory(&r.jpeg_with(&panel_svg(&looks, rotation, &geometry), Some(95)).unwrap()).unwrap().to_rgb8();
        let tiled = image::load_from_memory(&r.panel_jpeg(&panel_tiles(&looks, rotation, &geometry), Some(95)).unwrap()).unwrap().to_rgb8();
        let diff: u64 = whole.as_raw().iter().zip(tiled.as_raw()).map(|(a, b)| a.abs_diff(*b) as u64).sum();
        let mean = diff as f64 / whole.as_raw().len() as f64;
        assert!(mean < 1.5, "rotation {rotation}: mean difference {mean:.2}");
    }
}

/// What the computer's fonts cost a key with a label: the same keys drawn with HubDeck's font
/// only and with the system's fonts too (2026-10-18: the gate's CPU went from 8.6 % to 11.5 %).
#[test]
#[ignore]
fn font_database_cost() {
    let svgs: Vec<String> =
        ["Mute", "Screenshot", "Next track", "Discord", "OBS scene 2"].iter().map(|l| key_svg(&Look { label: Some((*l).into()), icon: Some("camera".into()), ..Look::default() }, 0)).collect();
    let mut own = usvg::Options::default();
    own.fontdb_mut().load_font_data(FONTS_OWN[0].to_vec());
    own.font_family = FONT_FAMILY.into();
    let all = Renderer::default().options;
    let time = |opt: &usvg::Options| {
        let n = 400;
        let t = std::time::Instant::now();
        for i in 0..n {
            std::hint::black_box(usvg::Tree::from_str(&svgs[i % svgs.len()], opt).unwrap());
        }
        t.elapsed().as_secs_f64() * 1e6 / n as f64
    };
    let _ = (time(&own), time(&all));
    eprintln!("parse+shape one key: own font {:.0} us, with the system's {:.0} us ({} faces)", time(&own), time(&all), all.fontdb.len());
}

#[test]
#[ignore]
fn render_timing() {
    let r = Renderer::default();
    let look = Look { label: Some("Screenshot".into()), icon: Some("camera".into()), ..Look::default() };
    let t = std::time::Instant::now();
    for i in 0..15 {
        r.jpeg(&key_svg(&look, (i % 4) * 90)).unwrap();
    }
    let keys = t.elapsed();
    let t = std::time::Instant::now();
    r.jpeg(&dial_svg(&Look::default(), Some((Some(0.5), "Volume")), 0)).unwrap();
    eprintln!("15 keys {:?}, dial {:?}", keys, t.elapsed());
}
