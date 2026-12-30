use super::super::house;

/// What goes over the network on the dial: the number with its unit, both ways, and no alarm at the most of the last minutes.
#[test]
fn a_rate_on_the_dial() {
    use super::super::monitor::Metric;
    let dial = |v: f32| monitor_dial_ways_svg(&Look::default(), Metric::Net, Some(v), None, Some("↓ 80  ↑ 4.2"), &[1.0, 40.0, v], false, 0);
    let svg = dial(84.2);
    assert!([">84<", ">Mb/s<", "↓ 80", "↑ 4.2"].iter().all(|w| svg.contains(w)), "{svg}");
    assert!(dial(2400.0).contains(">2.4<") && dial(2400.0).contains(">Gb/s<"));
    // a processor at 95 % turns red, a network at its most does not
    let red = faces::hsl(8.0, 90.0, 80.0);
    assert!(monitor_dial_svg(&Look::default(), Metric::Cpu, Some(95.0), None, &[95.0], false, 0).contains(&red) && !svg.contains(&red));
}

/// Everything HubDeck draws on the deck, as SVG files, for a look at all of it at once:
/// Every weather sky on the dial in one picture: `HUBDECK_OUT=<png> cargo test -p hubdeck weather_skies -- --ignored`.
#[test]
#[ignore]
fn weather_skies() {
    let mut out = String::from(r##"<svg xmlns="http://www.w3.org/2000/svg" width="1040" height="540"><rect width="100%" height="100%" fill="#101016"/>"##);
    let skies = [(0, true), (0, false), (2, true), (3, true), (61, true), (71, true), (95, true), (45, true)];
    for (i, (code, day)) in skies.iter().enumerate() {
        let fc = super::super::live::Forecast {
            place: "Kraków".into(),
            code: *code,
            day: *day,
            hours: vec![("15:00".into(), 13.0, *code)],
            days: vec![("2026-10-14".into(), 9.0, 15.0, *code), ("2026-10-15".into(), 7.0, 12.0, 3), ("2026-10-16".into(), 5.0, 11.0, 71)],
            ..Default::default()
        };
        let view = WeatherView { hour: 0, mode: if i == 7 { 3 } else { 0 } };
        let svg = weather_dial_svg(&Look::default(), Some(&fc), Some(12.4), view, 0.6, true, 0);
        let (x, y) = (20.0 + (i % 4) as f32 * 255.0, 20.0 + (i / 4) as f32 * 260.0);
        out += &format!(
            r#"<svg x="{x}" y="{y}" width="240" height="240">{}</svg>"#,
            svg.replace(r#"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="240" viewBox="0 0 240 240">"#, "").trim_end_matches("</svg>")
        );
    }
    out += "</svg>";
    let mut opt = usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(&out, &opt).unwrap();
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    pixmap.save_png(std::env::var("HUBDECK_OUT").expect("HUBDECK_OUT")).unwrap();
}

#[test]
fn a_two_device_key_draws_both_icons_in_the_house_green() {
    assert_eq!(PAIR_ON, super::super::house::icon_color(130.0));
    let look = Look { bg: Some("#1b1a20".into()), icon_color: Some("#79d9ec".into()), pair: Some(("headphones".into(), "volume-2".into(), true)), ..Look::default() };
    let svg = key_svg(&look, 0);
    assert_eq!(svg.matches(r##"stroke="#79ec8c""##).count(), 1, "the device in use, in green");
    assert!(svg.contains(r#"<g opacity="0.45">"#), "the other one dimmed");
    assert!(!svg.contains("#79d9ec"), "not the key's own icon color");
}

/// The owner's Key 13 as the deck draws it, both states, 3x and 1x:
/// `HUBDECK_OUT=<png> cargo test -p hubdeck owners_key_13 -- --ignored`.
#[test]
#[ignore]
fn owners_key_13() {
    let s = KEY_PX as f32;
    let mut out = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}"><rect width="100%" height="100%" fill="#0e0d12"/>"##, s * 2.0 + 30.0, s + 20.0);
    for (i, on) in [true, false].iter().enumerate() {
        let look = Look {
            bg: Some("#1b1a20".into()),
            fg: Some("#e6e4ee".into()),
            icon_color: Some("#79d9ec".into()),
            icon: Some("headphones".into()),
            pair: Some(("headphones".into(), "volume-2".into(), *on)),
            ..Look::default()
        };
        out += &format!(r#"<svg x="{}" y="10" width="{s}" height="{s}">{}</svg>"#, 10.0 + i as f32 * (s + 10.0), key_body(&look, 0));
    }
    out += "</svg>";
    let tree = usvg::Tree::from_str(&out, &usvg::Options::default()).unwrap();
    let size = tree.size().to_int_size();
    let path = std::env::var("HUBDECK_OUT").expect("HUBDECK_OUT");
    for k in [3u32, 1] {
        let mut pixmap = tiny_skia::Pixmap::new(size.width() * k, size.height() * k).unwrap();
        resvg::render(&tree, tiny_skia::Transform::from_scale(k as f32, k as f32), &mut pixmap.as_mut());
        pixmap.save_png(path.replace(".png", &format!("-{k}x.png"))).unwrap();
    }
}

/// Two-icon audio keys in three color variants, both states, on the owner's key color and a
/// light one: `HUBDECK_OUT=<png> cargo test -p hubdeck audio_pair_variants -- --ignored`.
#[test]
#[ignore]
fn audio_pair_variants() {
    let s = KEY_PX as f32;
    let variants = [("#79ec8c", "#e6e4ee", 0.45, true), ("#3ddc5a", "#e6e4ee", 0.45, true), ("#3ddc5a", "#ff453a", 0.9, false)];
    let bgs = ["#1b1a20", "#3b2a4a"];
    let (gap, pad) = (14.0, 14.0);
    let cols = variants.len() * 2;
    let w = pad * 2.0 + cols as f32 * (s + gap) - gap + (variants.len() - 1) as f32 * 20.0;
    let h = pad * 2.0 + bgs.len() as f32 * (s + gap) - gap;
    let mut out = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><rect width="100%" height="100%" fill="#0e0d12"/>"##);
    for (v, (on, off, op, glow)) in variants.iter().enumerate() {
        for (r, bg) in bgs.iter().enumerate() {
            for (k, first_on) in [true, false].iter().enumerate() {
                let x = pad + (v * 2 + k) as f32 * (s + gap) + v as f32 * 20.0;
                let y = pad + r as f32 * (s + gap);
                let look = Look { bg: Some((*bg).into()), ..Look::default() };
                let (under, _, _, over) = key_parts_plain(&look);
                out += &format!(r#"<svg x="{x}" y="{y}" width="{s}" height="{s}">{under}{}{over}</svg>"#, icon_pair("headphones", "volume-2", *first_on, on, off, *op, *glow));
            }
        }
    }
    out += "</svg>";
    let tree = usvg::Tree::from_str(&out, &usvg::Options::default()).unwrap();
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width() * 3, size.height() * 3).unwrap();
    resvg::render(&tree, tiny_skia::Transform::from_scale(3.0, 3.0), &mut pixmap.as_mut());
    let out_path = std::env::var("HUBDECK_OUT").expect("HUBDECK_OUT");
    pixmap.save_png(&out_path).unwrap();
    // and at the deck's own size (a key is 72 px on the module)
    let mut real = tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
    resvg::render(&tree, tiny_skia::Transform::default(), &mut real.as_mut());
    real.save_png(out_path.replace(".png", "-1x.png")).unwrap();
}

/// App icons over the whole key, as they were (with the icon's own margin) and trimmed:
/// `HUBDECK_ICONS=<data dir> HUBDECK_OUT=<png> cargo test -p hubdeck app_icons_before_after -- --ignored`
/// with the images named in `HUBDECK_IMAGES` (comma-separated "file:label").
#[test]
#[ignore]
fn app_icons_before_after() {
    let data = std::path::PathBuf::from(std::env::var("HUBDECK_ICONS").expect("HUBDECK_ICONS"));
    super::super::images::init(&data);
    set_app_icons("fillLabel");
    let keys: Vec<(String, String)> = std::env::var("HUBDECK_IMAGES").expect("HUBDECK_IMAGES").split(',').filter_map(|p| p.split_once(':')).map(|(a, b)| (a.into(), b.into())).collect();
    let s = KEY_PX as f32;
    let (gap, pad) = (16.0, 12.0);
    let w = pad * 2.0 + keys.len() as f32 * (s + gap) - gap;
    let mut out = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{}"><rect width="100%" height="100%" fill="#16141c"/>"##, pad * 3.0 + s * 2.0);
    for (i, (image, label)) in keys.iter().enumerate() {
        let x = pad + i as f32 * (s + gap);
        let before = picture(&super::super::images::uri(image).unwrap(), s, label, DEFAULT_FG, 11.5, false);
        let look = Look { image: Some(image.clone()), label: Some(label.clone()), ..Look::default() };
        out += &format!(r#"<svg x="{x}" y="{pad}" width="{s}" height="{s}">{before}</svg><svg x="{x}" y="{}" width="{s}" height="{s}">{}</svg>"#, pad * 2.0 + s, key_body(&look, 0));
    }
    out += "</svg>";
    let tree = usvg::Tree::from_str(&out, &usvg::Options::default()).unwrap();
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width() * 3, size.height() * 3).unwrap();
    resvg::render(&tree, tiny_skia::Transform::from_scale(3.0, 3.0), &mut pixmap.as_mut());
    pixmap.save_png(std::env::var("HUBDECK_OUT").expect("HUBDECK_OUT")).unwrap();
}

/// Every place a label can take, every icon size, in each material and with an app's logo, to look for cut text and
/// overlaps: `HUBDECK_SHEET=<dir> cargo test -p hubdeck dump_layouts -- --ignored`.
#[test]
#[ignore]
fn dump_layouts() {
    let dir = std::path::PathBuf::from(std::env::var("HUBDECK_SHEET").expect("HUBDECK_SHEET"));
    std::fs::create_dir_all(&dir).unwrap();
    let some = |v: &str| Some(v.to_string());
    let mut rows = Vec::new();
    for (material, icon) in [("enamel", "camera"), ("glass", "mic"), ("clay", "folder"), ("enamel", "game:alarm-clock"), ("line", "camera")] {
        for place in [None, some("top"), some("middle"), some("bottom")] {
            let mut row = Vec::new();
            for size in [some("small"), None, some("large")] {
                for label in ["", "Mic", "Visual Studio Code", "Bildschirmaufnahme"] {
                    let look = Look {
                        icon: some(icon),
                        icon_color: some("#79c6ec"),
                        label: Some(label.into()),
                        label_pos: place.clone(),
                        icon_size: size.clone(),
                        bg: some(super::super::house::BG),
                        ..Look::default()
                    };
                    set_icon_material(material);
                    row.push(key_svg(&look, 0));
                }
            }
            rows.push(row);
        }
    }
    let mut out = String::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, svg) in row.iter().enumerate() {
            let body = &svg[svg.find('>').unwrap() + 1..svg.rfind("</svg>").unwrap()];
            out += &format!(r#"<svg x="{}" y="{}" width="72" height="72" viewBox="0 0 72 72">{body}</svg>"#, 6 + x * 78, 6 + y * 78);
        }
    }
    let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}"><rect width="100%" height="100%" fill="#000"/>{out}</svg>"##, 6 + 78 * 12, 6 + 78 * rows.len());
    Renderer::default().pixmap(&svg).unwrap().save_png(dir.join("layouts.png")).unwrap();
    set_icon_material("line");
}

/// The deck's own icons as pictures with alpha, for sketches of a new face: `HUBDECK_MARKS="volume-2=#79d9ec,sun=#ecc079"
/// HUBDECK_SHEET=<dir> cargo test -p hubdeck dump_marks -- --ignored`.
#[test]
#[ignore]
fn dump_marks() {
    set_icon_material(&std::env::var("HUBDECK_MATERIAL").unwrap_or_else(|_| "enamel".into()));
    let dir = std::path::PathBuf::from(std::env::var("HUBDECK_SHEET").expect("HUBDECK_SHEET"));
    std::fs::create_dir_all(&dir).unwrap();
    let r = Renderer::default();
    for (icon, tone) in std::env::var("HUBDECK_MARKS").expect("HUBDECK_MARKS").split(',').filter_map(|m| m.split_once('=')) {
        let mark = dial_mark(&Look { icon: Some(icon.into()), icon_color: Some(tone.into()), ..Look::default() });
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="336" height="336" viewBox="0 0 168 168">{mark}</svg>"#);
        r.pixmap(&svg).unwrap().save_png(dir.join(format!("{icon}.png"))).unwrap();
    }
}

/// `HUBDECK_SHEET=<dir> cargo test -p hubdeck dump_render_sheet -- --ignored`.
#[test]
#[ignore]
fn dump_render_sheet() {
    set_icon_material(&std::env::var("HUBDECK_MATERIAL").unwrap_or_else(|_| "enamel".into()));
    let dir = std::path::PathBuf::from(std::env::var("HUBDECK_SHEET").expect("HUBDECK_SHEET"));
    std::fs::create_dir_all(&dir).unwrap();
    let house_look = |action: &str, label: &str, icon: &str| {
        let mut l = Look { label: Some(label.into()), icon: Some(icon.into()), ..Look::default() };
        house::apply_look(&mut l, action, &serde_json::Value::Null);
        l
    };
    let mut n = 0;
    let mut put = |name: &str, svg: String| {
        n += 1;
        std::fs::write(dir.join(format!("{n:02}-{name}.svg")), svg).unwrap();
    };
    // the dial
    let vol = house_look("core.volume", "System", "volume-2");
    put("dial-volume-turned", dial_svg(&vol, Some((Some(0.72), "System")), 0));
    put("dial-volume-muted", dial_svg(&vol, Some((Some(0.0), "Music: muted")), 0));
    put("dial-label-only", dial_svg(&house_look("core.volume", "Volume", "volume-2"), None, 0));
    let clock = house_look("core.clock", "", "clock");
    put("dial-clock", clock_dial_svg(&clock, "23:58", Some("Tue 13 Oct"), 38.0, true, 0));
    put("dial-clock-12", clock_dial_svg(&clock, "9:05 PM", Some("New York · Tue 13"), 12.0, false, 0));
    put("dial-hands", hands_dial_svg(&clock, chrono::NaiveDate::from_ymd_opt(2026, 12, 21).unwrap().and_hms_opt(10, 8, 37).unwrap(), 0));
    put("dial-monitor-cpu", monitor_dial_svg(&Look::default(), super::super::monitor::Metric::Cpu, Some(37.0), Some(58.0), &sample_load(), true, 0));
    put("dial-monitor-temp", monitor_dial_svg(&Look::default(), super::super::monitor::Metric::GpuTemp, Some(71.0), None, &[], true, 0));
    let pomo = super::super::timer::pomodoro_of(&serde_json::Value::Null);
    put("dial-pomodoro", pomodoro_dial_svg(&Look::default(), &pomo, std::time::Instant::now(), "Focus", 0));
    put("dial-timer", time_dial_svg(&house_look("core.timer", "Focus", "timer"), "18:42", Some("Focus 25"), Some(0.74), 0));
    put("dial-cpu", dial_svg(&house_look("core.monitor", "CPU", "cpu"), Some((Some(0.37), "CPU")), 0));
    put("dial-gpu-temp", dial_svg(&house_look("core.monitor", "GPU", "thermometer"), Some((Some(0.61), "GPU temp")), 0));
    let np = house_look("core.nowPlaying", "Now playing", "music");
    put("dial-now-playing-no-cover", now_playing_dial_svg(&np, Some(("Na błysk", "Dawid Podsiadło", true, None)), Some(0.42), 0));
    put("dial-now-playing-paused", now_playing_dial_svg(&np, Some(("Tear", "Red Hot Chili Peppers", false, None)), Some(0.1), 0));
    put("dial-now-playing-nothing", now_playing_dial_svg(&np, None, None, 0));
    put("dial-status", time_dial_svg(&Look { bg: Some(house::BG.into()), fg: Some(house::LABEL.into()), ..Look::default() }, "2/3", Some("Discord · v2"), None, 0));
    put("dial-question", question_dial_svg("Keep this deck?", 0));
    put("dial-call", super::super::faces::moment("mic", "Mic is on", "Discord", Some("press to mute"), None, 1.0, (0, 1), "#79ecc2", 0));
    put("dial-download", super::super::faces::moment("download", "Download done", "holiday-photos.zip", Some("press to open"), None, 0.7, (0, 2), "#79b6ec", 0));
    put("dial-trouble", super::super::faces::trouble("circle-alert", "Did not open", "The program is not on this computer", 0.7, "#ec7993", 0));
    put("dial-profile", dial_svg(&house_look("core.profile", "Photoshop", "layers"), None, 0));
    put("dial-tour-highlight", with_ring(&dial_svg(&vol, None, 0), "#ffffff"));
    put("dial-gallery-caption", with_caption(&time_dial_svg(&clock, "23:58", Some("Tue 13 Oct"), None, 0), "Clock", 0));
    // keys
    for (name, action, label, icon) in [
        ("key-app", "core.launch", "Spotify", "app-window"),
        ("key-hotkey", "core.hotkey", "Copy", "copy"),
        ("key-mic", "core.mic", "Mic", "mic"),
        ("key-media", "core.media", "Next", "skip-forward"),
        ("key-long-label", "core.launch", "Visual Studio Code", "app-window"),
        ("key-page", "core.page", "Games", "folder"),
        ("key-obs", "obs.record", "Record", "circle"),
    ] {
        put(name, key_svg(&house_look(action, label, icon), 0));
    }
    put("key-cpu-value", key_svg(&Look { label: Some("37%\nCPU".into()), icon: None, face: true, ..house_look("core.monitor", "", "cpu") }, 0));
    put("key-clock-face", key_svg(&Look { label: Some("23:58\nTue 13".into()), icon: None, face: true, ..house_look("core.clock", "", "clock") }, 0));
    put("key-muted-on", key_svg(&Look { bg: Some("#7a1f24".into()), ..house_look("core.mic", "Mic", "mic-off") }, 0));
    put("key-prompt-option", key_svg(&Look { label: Some("Yes, keep".into()), bg: Some("#2b2540".into()), fg: Some("#ffffff".into()), ..Look::default() }, 0));
    put("key-tour-highlight", key_svg(&Look { bg: Some("#ffffff".into()), fg: Some("#111018".into()), ..house_look("core.mic", "Mic", "mic") }, 0));
    put("key-empty", key_svg(&Look { bg: Some("#000000".into()), ..Look::default() }, 0));
    put("key-no-icon", key_svg(&house_look("core.text", "Hello", ""), 0));
    // the window's demo has no engine: these are its pictures of the materials (app/src/demo/materials.json)
    std::fs::write(dir.join("materials.json"), serde_json::to_string(&material_samples()).unwrap()).unwrap();
    println!("wrote {n} drawings to {}", dir.display());
}

use super::*;

#[test]
fn a_solid_icon_stands_where_the_line_stood_and_a_styled_key_keeps_its_line() {
    let look = Look { icon: Some("heart".into()), icon_color: Some("#79ecc6".into()), label: Some("Like".into()), ..Look::default() };
    assert!(!key_svg(&look, 0).contains("<image"), "the plain line in tests");
    set_icon_material("enamel");
    let svg = key_svg(&look, 0);
    assert!(svg.contains("<image") && !svg.contains("stroke-linecap"), "a picture instead of the line");
    assert_eq!(key_svg(&Look { icon: Some("nope".into()), ..look.clone() }, 0).matches("<image").count(), 0);
    for styled in [Look { skin: Some("neon".into()), ..look.clone() }, Look { style: Some("outline".into()), ..look.clone() }] {
        assert!(!key_svg(&styled, 0).contains("<image"));
    }
    // green where the heart is, dark in the corners
    let pm = Renderer::default().pixmap(&svg).unwrap();
    let px = |x: u32, y: u32| pm.pixel(x, y).unwrap();
    assert!(px(36, 26).green() > 90 && px(36, 26).green() > px(36, 26).red(), "{:?}", px(36, 26));
    assert!(px(3, 40).green() < 50);
    set_icon_material("line");
}

/// A detailed picture on the whole panel (every pixel its own), as a scene's is.
fn busy_panel() -> tiny_skia::Pixmap {
    let mut pm = tiny_skia::Pixmap::new(PANEL_W, PANEL_H).unwrap();
    let mut seed = 7u32;
    for p in pm.data_mut().as_chunks_mut::<4>().0 {
        for v in &mut p[..3] {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *v = (seed >> 24) as u8;
        }
        p[3] = 255;
    }
    pm
}

#[test]
fn what_the_frames_hide_costs_nothing_and_no_visible_pixel_changes() {
    let pm = busy_panel();
    // the owner's calibration, and one far off it: the windows are where the geometry says
    for g in [PanelGeometry::default(), PanelGeometry { x0: 4.0, y0: 3.0, dx: 98.5, dy: 97.0, w: 70.0, h: 66.0 }] {
        let (whole, light) = (encode_jpeg(&pm, KEY_QUALITY).unwrap(), encode_panel(&pm, &g, KEY_QUALITY).unwrap());
        assert!(light.len() * 100 < whole.len() * 90, "{} of {} bytes", light.len(), whole.len());
        let (a, b) = (image::load_from_memory(&whole).unwrap().to_rgb8(), image::load_from_memory(&light).unwrap().to_rgb8());
        let mut hidden = 0;
        for y in 0..PANEL_H {
            for x in 0..PANEL_W {
                let on_key = (0..15).any(|i| {
                    let (kx, ky, kw, kh) = g.key_rect(i);
                    let (sx, sy) = key_slot(i);
                    let (px, py) = (x as f32, y as f32);
                    (px >= kx && px < kx + kw && py >= ky && py < ky + kh) || (x as usize >= sx && (x as usize) < sx + SLOT && y as usize >= sy && (y as usize) < sy + SLOT)
                });
                if on_key {
                    assert_eq!(a.get_pixel(x, y), b.get_pixel(x, y), "a visible pixel at {x}, {y}");
                } else if a.get_pixel(x, y) != b.get_pixel(x, y) {
                    hidden += 1;
                }
            }
        }
        assert!(hidden > 10_000, "only {hidden} hidden pixels made plain");
    }
}

#[test]
fn renders_keys_and_dial_to_jpeg() {
    let r = Renderer::default();
    let look = Look { label: Some("Mic & <cam>".into()), icon: Some("mic".into()), bg: Some("#203040".into()), fg: None, ..Look::default() };
    let svg = key_svg(&look, 90);
    assert!(svg.contains("&amp; &lt;cam&gt;"), "label is escaped");
    let jpeg = r.jpeg(&svg).unwrap();
    assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
    let img = image::load_from_memory(&jpeg).unwrap();
    assert_eq!((img.width(), img.height()), (72, 72));
    let dial = r.jpeg(&dial_svg(&Look::default(), Some((Some(0.42), "Volume")), 0)).unwrap();
    assert_eq!(image::load_from_memory(&dial).unwrap().width(), 240);
}

/// Japanese on a key: HubDeck's font has no such letters, a system font draws them
/// (Discussions #3, 2026-10-18). Windows has Yu Gothic and Meiryo, macOS Hiragino.
#[test]
fn letters_our_font_lacks_come_from_a_system_font() {
    let r = Renderer::default();
    let lit = |label: &str| {
        let look = Look { label: Some(label.into()), bg: Some("#000000".into()), fg: Some("#ffffff".into()), ..Look::default() };
        let img = image::load_from_memory(&r.jpeg(&key_svg(&look, 0)).unwrap()).unwrap().to_luma8();
        img.pixels().filter(|p| p[0] > 128).count()
    };
    let (none, latin, japanese) = (lit(" "), lit("Mute"), lit("日本語"));
    assert!(latin > none + 20, "{latin} vs {none}");
    assert!(japanese > none + 20, "Japanese drawn: {japanese} lit pixels, {none} with no label");
}

/// Before and after for Discussions #3: the same Japanese keys drawn with HubDeck's font only
/// (0.1.3) and with the computer's fonts, side by side, into `HUBDECK_OUT` (a PNG).
#[test]
#[ignore]
fn japanese_before_after() {
    let keys: String = ["ミュート", "配信開始", "日本語", "Mute"]
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let look = Look { label: Some((*label).into()), icon: Some(["mic-off", "radio", "globe", "volume-x"][i].into()), ..Look::default() };
            let svg = key_svg(&look, 0);
            let body = svg[svg.find('>').unwrap() + 1..svg.rfind("</svg>").unwrap()].to_string();
            format!(r#"<svg x="{}" y="0" width="72" height="72" viewBox="0 0 72 72">{body}</svg>"#, i * 80)
        })
        .collect();
    let sheet = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="312" height="72">{keys}</svg>"#);
    let draw = |opt: &usvg::Options| {
        let tree = usvg::Tree::from_str(&sheet, opt).unwrap();
        let mut pixmap = tiny_skia::Pixmap::new(312, 72).unwrap();
        resvg::render(&tree, tiny_skia::Transform::from_scale(1.0, 1.0), &mut pixmap.as_mut());
        pixmap
    };
    let mut before = usvg::Options::default();
    before.fontdb_mut().load_font_data(FONTS_OWN[0].to_vec());
    let after = Renderer::default().options;
    let (b, a) = (draw(&before), draw(&after));
    let mut out = tiny_skia::Pixmap::new(312, 160).unwrap();
    out.fill(tiny_skia::Color::from_rgba8(20, 20, 26, 255));
    out.draw_pixmap(0, 0, b.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    out.draw_pixmap(0, 88, a.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    out.save_png(std::env::var("HUBDECK_OUT").expect("HUBDECK_OUT")).unwrap();
}

#[test]
fn a_chosen_font_draws_the_text() {
    let fonts = deck_fonts();
    assert!(fonts.iter().any(|f| f == FONT_FAMILY), "HubDeck's own font is on the list");
    let Some(other) = fonts.iter().find(|f| ["Arial", "Segoe UI", "Helvetica"].contains(&f.as_str())).cloned() else { return };
    let look = Look { label: Some("Mute".into()), ..Look::default() };
    set_deck_font(Some(&other));
    let svg = key_svg(&look, 0);
    set_deck_font(Some("No Such Font Anywhere"));
    let unknown = key_svg(&look, 0);
    set_deck_font(None);
    assert!(svg.contains(&format!(r#"font-family="{other}""#)), "the chosen font in the image");
    assert!(unknown.contains(r#"font-family="Outfit""#), "a font this computer lacks: our own");
    assert!(key_svg(&look, 0).contains(r#"font-family="Outfit""#));
}

#[test]
fn game_icons_are_filled_in_the_text_color() {
    assert!(GAME_ICONS.len() > 250);
    for (name, svg) in GAME_ICONS {
        assert!(svg.contains(r#"viewBox="0 0 512 512""#) && !svg.contains("M0 0h512v512H0z"), "{name}");
    }
    let look = Look { label: Some("Sword".into()), icon: Some("game:crossed-swords".into()), fg: Some("#ff0000".into()), ..Look::default() };
    let svg = key_svg(&look, 0);
    assert!(svg.contains(r##"fill="#ff0000""##) && svg.contains("scale(0.058"));
    let img = image::load_from_memory(&Renderer::default().jpeg(&svg).unwrap()).unwrap().to_rgb8();
    assert!(img.pixels().filter(|p| p[0] > 180 && p[1] < 80).count() > 60, "red drawing");
    assert!(icon_svg("game:no-such-icon").is_none() && icon_svg("crossed-swords").is_none());
}

#[test]
fn key_styles_render() {
    let r = Renderer::default();
    let pixel = |svg: &str, x: u32, y: u32| {
        let img = image::load_from_memory(&r.jpeg(svg).unwrap()).unwrap().to_rgb8();
        *img.get_pixel(x, y)
    };
    for style in [None, Some("flat"), Some("gradient"), Some("glass"), Some("outline"), Some("bogus")] {
        let look = Look { label: Some("Go".into()), icon: Some("play".into()), bg: Some("#3060c0".into()), style: style.map(str::to_string), ..Look::default() };
        assert!(r.jpeg(&key_svg(&look, 0)).is_ok(), "{style:?}");
        assert!(r.jpeg(&panel_svg(&[look.clone(), look], 0, &PanelGeometry::default())).is_ok());
    }
    let look = |style: &str| Look { bg: Some("#3060c0".into()), style: Some(style.into()), ..Look::default() };
    // gradient: lighter at the top than at the bottom; outline: black inside a colored frame
    let g = key_svg(&look("gradient"), 0);
    assert!(pixel(&g, 36, 3)[2] > pixel(&g, 36, 68)[2] + 40);
    let o = key_svg(&look("outline"), 0);
    assert!(pixel(&o, 36, 36)[2] < 40 && pixel(&o, 36, 3)[2] > 120);
    assert_eq!(mix("#000000", "#ffffff", 0.5), "#808080");
    assert_eq!(mix("#abc", "#abc", 0.3), "#aabbcc");
}

#[test]
fn icon_editor_looks_render() {
    let r = Renderer::default();
    let px = |svg: &str, x: u32, y: u32| *image::load_from_memory(&r.jpeg(svg).unwrap()).unwrap().to_rgb8().get_pixel(x, y);
    let base = Look { bg: Some("#000000".into()), style: Some("gradient".into()), bg2: Some("#ff0000".into()), ..Look::default() };
    // 180 (default): black at the top, red at the bottom; 90: black at the left, red at the right
    let down = key_svg(&base, 0);
    assert!(px(&down, 36, 2)[0] < 40 && px(&down, 36, 69)[0] > 200);
    let right = key_svg(&Look { angle: Some(90), ..base.clone() }, 0);
    assert!(px(&right, 2, 36)[0] < 40 && px(&right, 69, 36)[0] > 200);
    // matte darkens the corners, not the middle
    let flat = Look { bg: Some("#808080".into()), ..Look::default() };
    let matte = key_svg(&Look { gloss: Some("matte".into()), ..flat.clone() }, 0);
    assert!(px(&matte, 2, 70)[0] + 30 < px(&matte, 36, 30)[0]);
    // a ring at the edge, a badge at the top right in its color
    let ringed = key_svg(&Look { ring: Some("#00ff00".into()), ..flat.clone() }, 0);
    assert!(px(&ringed, 36, 2)[1] > 200 && px(&ringed, 36, 36)[1] < 150);
    let badged = key_svg(&Look { badge: Some("3".into()), badge_color: Some("#0000ff".into()), ..flat.clone() }, 0);
    assert!(px(&badged, 60, 6)[2] > 200 && px(&badged, 10, 6)[2] < 150);
    // effects: a shadow and an outline put dark pixels around light text
    for effect in ["shadow", "outline", "plain"] {
        let l = Look { label: Some("Go".into()), label_effect: Some(effect.into()), fg: Some("#ffffff".into()), ..flat.clone() };
        assert!(key_svg(&l, 0).contains("Go"), "{effect}");
    }
    let shadow = key_svg(&Look { label: Some("Go".into()), label_effect: Some("shadow".into()), ..flat.clone() }, 0);
    assert_eq!(shadow.matches(">Go<").count(), 2);
    // a pattern draws in the label color over the background; an unknown one draws nothing
    for pattern in PATTERNS {
        let with = key_svg(&Look { pattern: Some(pattern.to_string()), pattern_opacity: Some(60), fg: Some("#ffffff".into()), bg: Some("#000000".into()), ..Look::default() }, 0);
        // it fades behind the icon: counted in the outer 12 px, where it is strongest
        let img = image::load_from_memory(&r.jpeg(&with).unwrap()).unwrap().to_luma8();
        let outer = |x: u32, y: u32| x < 12 || y < 12 || x >= 60 || y >= 60;
        let lit = img.enumerate_pixels().filter(|(x, y, p)| outer(*x, *y) && p[0] > 45).count();
        assert!(lit > 150, "{pattern}: {lit} light pixels at the edges");
        let middle = img.enumerate_pixels().filter(|(x, y, p)| (28..44).contains(x) && (26..40).contains(y) && p[0] > 45).count();
        assert!(middle < lit / 4, "{pattern}: {middle} light pixels behind the icon");
    }
    assert_eq!(key_svg(&Look { pattern: Some("<x".into()), ..flat.clone() }, 0), key_svg(&flat, 0));
    // bad colors fall back, never reach the SVG
    let bad = key_svg(&Look { bg2: Some("red\"/><x".into()), ring: Some("url(#x)".into()), badge_color: Some("<".into()), badge: Some("<b>".into()), style: Some("gradient".into()), ..flat }, 0);
    assert!(!bad.contains("<x") && !bad.contains("url(#x)") && !bad.contains("<b>"));
}

#[test]
fn key_motion_repeats_its_cycle_and_rests_between_shines() {
    let r = Renderer::default();
    let base = Look { bg: Some("#404040".into()), label: Some("Go".into()), ..Look::default() };
    let at = |motion: &str, t: f32, pattern: Option<&str>| key_svg(&Look { motion: Some(motion.into()), pattern: pattern.map(str::to_string), t, ..base.clone() }, 0);
    // whole cycles draw the very same picture (the tile cache keeps it): pulse 4 s, shine 4 s, slide 4.5 s
    assert_eq!(at("pulse", 1.0, None), at("pulse", 5.0, None));
    assert_eq!(at("shine", 0.25, None), at("shine", 4.25, None));
    assert_eq!(at("slide", 0.5, Some("stripes")), at("slide", 5.0, Some("stripes")));
    // the pulse at its top is lighter than at its start; the slide moves the stripes
    let px = |svg: &str| image::load_from_memory(&r.jpeg(svg).unwrap()).unwrap().to_rgb8().get_pixel(36, 20)[0];
    assert!(px(&at("pulse", 2.0, None)) > px(&at("pulse", 0.0625, None)) + 15);
    assert_ne!(at("slide", 0.5, Some("stripes")), at("slide", 1.0, Some("stripes")));
    // the shine crosses in the first second of 4 and the key rests after it (the same picture
    // as a still key: nothing is drawn or sent then)
    assert!(at("shine", 0.5, None).contains("kshine"));
    let still = key_svg(&base, 0);
    assert_eq!(at("shine", 2.0, None).replace("<svg", "").len(), still.replace("<svg", "").len());
    // a slide without a pattern and a motion at rest (t = 0, the window's preview) draw nothing more
    assert_eq!(at("slide", 1.0, None), still);
    assert_eq!(key_svg(&Look { motion: Some("pulse".into()), ..base.clone() }, 0), still);
}

/// Every frame of one cycle of each built-in motion at 3x, as PNGs for an animation to show:
/// `HUBDECK_SHEET=<dir> cargo test -p hubdeck dump_motion_frames -- --ignored`.
#[test]
#[ignore]
fn dump_motion_frames() {
    let dir = std::path::PathBuf::from(std::env::var("HUBDECK_SHEET").expect("HUBDECK_SHEET")).join("frames");
    std::fs::create_dir_all(&dir).unwrap();
    let s = |v: &str| Some(v.to_string());
    let heart = Look { label: s("Lubię to"), icon: s("heart"), style: s("gradient"), bg: s("#6a3fd8"), bg2: s("#e0457b"), angle: Some(135), fg: s("#ffffff"), ..Look::default() };
    let r = Renderer::default();
    let night = Look { label: s("Lubię to"), icon: s("heart"), bg: s(house::BG), fg: s(house::LABEL), icon_color: s("#ec798c"), ..Look::default() };
    for (name, look, steps) in [
        ("pulse", Look { motion: s("pulse"), ..heart.clone() }, 40),
        ("shine", Look { motion: s("shine"), gloss: s("glass"), ..heart.clone() }, 48),
        ("slide", Look { motion: s("slide"), pattern: s("stripes"), pattern_opacity: Some(30), ..heart.clone() }, 32),
        ("glow", Look { motion: s("glow"), ..night.clone() }, 48),
        ("sweep", Look { motion: s("sweep"), ..night.clone() }, 48),
        ("sparkle", Look { motion: s("sparkle"), ..heart.clone() }, 32),
        ("flow", Look { motion: s("flow"), ..heart.clone() }, 96),
        ("pulse-night", Look { motion: s("pulse"), ..night.clone() }, 40),
        ("waves", Look { motion: s("slide"), pattern: s("waves"), pattern_opacity: Some(35), ..heart.clone() }, 72),
        ("hex", Look { motion: s("slide"), pattern: s("hex"), pattern_opacity: Some(35), ..night.clone() }, 60),
    ] {
        for step in 0..steps {
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="216" height="216" viewBox="0 0 72 72">{}</svg>"#, key_body(&Look { t: step as f32 / 16.0 + 0.001, ..look.clone() }, 0));
            std::fs::write(dir.join(format!("{name}-{step:03}.png")), r.png(&svg).unwrap()).unwrap();
        }
    }
}

/// What each built-in motion costs on a page of 15 moving keys: a cycle of frames drawn and
/// encoded by a fresh renderer (no tiles kept), against still keys.
/// `cargo test --release -p hubdeck motion_cost -- --ignored --nocapture`
#[test]
#[ignore]
fn motion_cost() {
    let s = |v: &str| Some(v.to_string());
    let kinds: [(&str, Look); 5] = [
        ("still", Look::default()),
        ("pulse", Look { motion: s("pulse"), style: s("gradient"), bg: s("#6a3fd8"), bg2: s("#e0457b"), ..Look::default() }),
        ("shine", Look { motion: s("shine"), gloss: s("glass"), bg: s("#1e3a8a"), ..Look::default() }),
        ("slide stripes", Look { motion: s("slide"), pattern: s("stripes"), bg: s("#c2410c"), ..Look::default() }),
        ("slide noise", Look { motion: s("slide"), pattern: s("noise"), pattern_opacity: Some(30), bg: s("#c2410c"), ..Look::default() }),
    ];
    for (name, base) in kinds {
        let r = Renderer::default();
        // two cycles of the slowest repeat (pulse 40 steps): the first with an empty tile cache, the second warm
        let (mut ms, mut bytes, n) = (0.0, 0usize, 48);
        let mut cold = 0.0;
        for step in 0..2 * n {
            if step == n {
                cold = ms;
                ms = 0.0;
                bytes = 0;
            }
            let looks: Vec<Look> = (0..15)
                .map(|i| Look { label: Some(format!("Key {i}")), icon: s("heart"), fg: s("#ffffff"), t: if base.motion.is_some() { step as f32 / 16.0 + 0.001 } else { 0.0 }, ..base.clone() })
                .collect();
            let start = std::time::Instant::now();
            let jpeg = r.panel_jpeg(&panel_tiles(&looks, 0, &PanelGeometry::default()), Some(80)).unwrap();
            ms += start.elapsed().as_secs_f64() * 1000.0;
            bytes += jpeg.len();
        }
        println!("{name:14} cold {:6.2} ms, warm {:6.2} ms a frame, {:6.1} KB", cold / n as f64, ms / n as f64, bytes as f64 / n as f64 / 1024.0);
    }
}

#[test]
fn a_key_can_be_moved_by_hand_and_have_its_own_font() {
    let base = Look { label: Some("Go".into()), icon: Some("play".into()), ..Look::default() };
    let plain = key_svg(&base, 0);
    let moved = key_svg(&Look { icon_dx: 6, icon_dy: -4, label_dx: -3, label_dy: 2, ..base.clone() }, 0);
    assert_ne!(plain, moved);
    assert!(moved.contains(r#"translate(-3 2)"#));
    // mirrored around the icon's own centre (issue #10): an icon of 30 at x 21 maps 21..51 to 51..21
    let flipped = key_svg(&Look { icon_flip: true, ..base.clone() }, 0);
    assert!(flipped.contains(r#"<g transform="matrix(-1 0 0 1 72 0)">"#), "{flipped}");
    assert!(!key_svg(&Look { icon_flip: true, icon: None, ..base.clone() }, 0).contains("matrix(-1"), "nothing to mirror without an icon");
    // a font the computer has is used for this key only; one it lacks is the deck's
    let font = deck_fonts().into_iter().find(|f| f != FONT_FAMILY).expect("a system font");
    let own = key_svg(&Look { font: Some(font.clone()), ..base.clone() }, 0);
    assert!(own.contains(&format!(r#"font-family="{}""#, escape(&font))));
    assert!(!key_svg(&base, 0).contains(&format!(r#"font-family="{}""#, escape(&font))));
    let missing = key_svg(&Look { font: Some("No Such Font 123".into()), ..base }, 0);
    assert!(!missing.contains("No Such Font"));
}

/// Where a placed label really stands: drawn alone (white on black, no icon) in every position,
/// size, line count and with or without a frame, its lit rows measured. Prints the margins;
/// the test with the limits is `placed_labels_keep_clear_of_the_edges`.
/// `cargo test -p hubdeck label_margins -- --ignored --nocapture`
#[test]
#[ignore]
fn label_margins() {
    for (name, look) in label_cases() {
        let (top, bottom) = lit_rows(&look);
        println!("{name:40} top {top:>3}  bottom {bottom:>3}");
    }
}

/// A label at the top or the bottom keeps the same clear edge from the key's edge (7 px, 9 with
/// a frame): owner, 2026-10-25, Bottom sat on the frame (1-6 px) and Top was too high (4 px).
#[test]
fn placed_labels_keep_clear_of_the_edges() {
    for (name, look) in label_cases() {
        let edge = if look.ring.is_some() { 9 } else { 7 };
        let (top, bottom) = lit_rows(&look);
        match look.label_pos.as_deref() {
            Some("top") => assert!((edge - 1..=edge + 1).contains(&top), "{name}: {top} px from the top"),
            // "Play" has a tail (y): its lowest pixel is the edge; "to bardzo" has none and sits higher
            Some("bottom") if look.label.as_deref() == Some("Play") => assert!((edge - 1..=edge + 2).contains(&bottom), "{name}: {bottom} px from the bottom"),
            Some("bottom") => assert!(bottom >= edge - 1, "{name}: {bottom} px from the bottom"),
            // the middle: as far from the top as from the bottom, give or take a tail
            _ => assert!(top.abs_diff(bottom) <= 8, "{name}: {top} / {bottom}"),
        }
    }
}

/// Only the keys whose square changed go out alone; a change in a window outside its square
/// sends the whole panel.
#[test]
fn changed_keys_are_found_by_their_squares() {
    let g = PanelGeometry::default();
    let old = vec![0u8; (PANEL_W * PANEL_H * 4) as usize];
    assert_eq!(changed_keys(&old, &old, &g), Some(vec![]));
    let mut new = old.clone();
    let (sx, sy) = key_slot(8);
    new[((sy + 30) * PANEL_W as usize + sx + 30) * 4] = 200;
    assert_eq!(changed_keys(&old, &new, &g), Some(vec![8]));
    // key 0's window starts at x 0, its square at x 5: a change at x 1 is outside the square
    let mut edge = old.clone();
    edge[(30 * PANEL_W as usize + 1) * 4] = 200;
    assert_eq!(changed_keys(&old, &edge, &g), None);
    // a few levels there count as none
    edge[(30 * PANEL_W as usize + 1) * 4] = 5;
    assert_eq!(changed_keys(&old, &edge, &g), Some(vec![]));
}

/// Every skin keeps the icon and the label whole on the key, and neon keeps them inside its
/// tube (the tube's inner edge is at 3.75 px): measured on the drawn content in every label
/// case and on keys with an icon, an emoji and a long label.
#[test]
fn skins_keep_the_content_on_the_key() {
    let s = |v: &str| Some(v.to_string());
    let mut cases = label_cases();
    for (label, icon) in
        [("Lubię to", Some("heart")), ("Song sorter", Some("music")), ("Lubię to bardzo", Some("heart")), ("Focus 25", None), ("Mikrofon", Some("mic-off")), ("Play", Some("emoji:🎨"))]
    {
        cases.push((format!("{label} {icon:?}"), Look { label: s(label), icon: icon.map(str::to_string), bg: s("#1b1a20"), fg: s("#ffffff"), ..Look::default() }));
    }
    for skin in SKINS {
        for (name, look) in &cases {
            let look = Look { skin: Some(skin.to_string()), ..look.clone() };
            // a glow (neon, pumpkin) may reach the edge; the letters and the icon may not
            let body = if matches!(*skin, "neon" | "pumpkin") {
                let (_, icon, label, _) = key_parts_plain(&skinned(&look, skin, "#ffffff"));
                icon + &label
            } else {
                key_parts(&look).1
            };
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72" viewBox="0 0 72 72">{body}</svg>"#);
            let img = Renderer::default().rgba(&svg, None).unwrap();
            let solid = |x: u32, y: u32| img.get_pixel(x, y)[3] > 160;
            let rows: Vec<u32> = (0..72).filter(|y| (0..72).any(|x| solid(x, *y))).collect();
            let cols: Vec<u32> = (0..72).filter(|x| (0..72).any(|y| solid(*x, y))).collect();
            let (Some(top), Some(bottom), Some(left), Some(right)) = (rows.first(), rows.last(), cols.first(), cols.last()) else { panic!("{skin} {name}: nothing drawn") };
            let margin = [*top, 71 - bottom, *left, 71 - right].into_iter().min().unwrap();
            let need = if *skin == "neon" { 5 } else { 2 };
            assert!(margin >= need, "{skin} {name}: the content is {margin} px from the edge (needs {need})");
        }
    }
}

/// What a skin costs to draw, a still key and a moving one's top layer, ms (release build):
/// `cargo test --release -p hubdeck skin_draw_cost -- --ignored --nocapture`.
#[test]
#[ignore]
fn skin_draw_cost() {
    let s = |v: &str| Some(v.to_string());
    let key = Look { label: s("Lubię to"), icon: s("heart"), bg: s("#1b1a20"), fg: s("#e6e4ee"), icon_color: s("#79ecc6"), ..Look::default() };
    let r = Renderer::default();
    let ms = |svg: &str, n: u32| {
        let start = std::time::Instant::now();
        for _ in 0..n {
            r.rgba(svg, None).unwrap();
        }
        start.elapsed().as_secs_f64() * 1000.0 / n as f64
    };
    println!("plain key: {:.2} ms", ms(&key_svg(&key, 0), 50));
    for (skin, motion) in [("film", "film"), ("glitch", "glitch"), ("neon", "flicker"), ("neon", "sparks"), ("glass", "shine")] {
        let look = Look { skin: s(skin), motion: s(motion), t: 0.0625, ..key.clone() };
        let [_, _, over] = key_layers(&look, 0);
        let over = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72" viewBox="0 0 72 72">{over}</svg>"#);
        println!("{skin} {motion}: whole key {:.2} ms, moving layer {:.2} ms", ms(&key_svg(&look, 0), 50), ms(&over, 50));
    }
}

/// The label cases: top, middle, bottom x auto and every size x one and two lines x frame.
fn label_cases() -> Vec<(String, Look)> {
    let mut out = Vec::new();
    for pos in ["top", "middle", "bottom"] {
        for size in [None, Some(8u8), Some(12), Some(16), Some(20), Some(24)] {
            for (lines, label) in [(1, "Play"), (2, "Lubię to bardzo")] {
                for ring in [false, true] {
                    let look = Look {
                        label: Some(label.into()),
                        label_pos: Some(pos.into()),
                        label_size: size,
                        bg: Some("#000000".into()),
                        fg: Some("#ffffff".into()),
                        ring: ring.then(|| "#000001".into()),
                        ..Look::default()
                    };
                    out.push((format!("{pos} size {} {lines} line(s){}", size.map_or("auto".into(), |z| z.to_string()), if ring { " frame" } else { "" }), look));
                }
            }
        }
    }
    out
}

/// The first and the last row of the key with light text in it, from the top and from the bottom
/// (key pixels; the key is 72).
fn lit_rows(look: &Look) -> (u32, u32) {
    let img = Renderer::default().rgba(&key_svg(look, 0), None).unwrap();
    let lit = |y: u32| (0..img.width()).any(|x| img.get_pixel(x, y)[0] > 90);
    let first = (0..img.height()).find(|y| lit(*y)).unwrap_or(0);
    let last = (0..img.height()).rev().find(|y| lit(*y)).unwrap_or(0);
    (first, img.height() - 1 - last)
}

/// Built-in motion frame by frame at 3x:
/// `HUBDECK_SHEET=<dir> cargo test -p hubdeck dump_motion_sheet -- --ignored`.
#[test]
#[ignore]
fn dump_motion_sheet() {
    let dir = std::path::PathBuf::from(std::env::var("HUBDECK_SHEET").expect("HUBDECK_SHEET"));
    std::fs::create_dir_all(&dir).unwrap();
    let s = |v: &str| Some(v.to_string());
    let heart = Look { label: s("Lubię to"), icon: s("heart"), style: s("gradient"), bg: s("#6a3fd8"), bg2: s("#e0457b"), angle: Some(135), fg: s("#ffffff"), ..Look::default() };
    let rows = [
        ("pulse", Look { motion: s("pulse"), ..heart.clone() }, [0.0625, 0.625, 1.25, 1.875, 2.4375]),
        ("shine", Look { motion: s("shine"), gloss: s("glass"), ..heart.clone() }, [0.0625, 0.3125, 0.5625, 0.8125, 1.0625]),
        ("slide", Look { motion: s("slide"), pattern: s("stripes"), pattern_opacity: Some(30), ..heart.clone() }, [0.0625, 0.5, 1.0, 1.5, 1.9375]),
    ];
    let cell = 240.0;
    let (w, h) = (cell * 5.0, (cell + 28.0) * rows.len() as f32);
    let mut svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="#1a1a1f"/>"##);
    for (r, (name, look, times)) in rows.iter().enumerate() {
        for (c, t) in times.iter().enumerate() {
            let (x, y) = (c as f32 * cell + 12.0, r as f32 * (cell + 28.0) + 12.0);
            svg += &format!(r#"<svg x="{x}" y="{y}" width="216" height="216" viewBox="0 0 72 72">{}</svg>"#, key_body(&Look { t: *t, ..look.clone() }, 0));
            svg += &text(x + 108.0, y + 240.0, 16.0, "#cccccc", &format!("{name} {t:.2} s"));
        }
    }
    svg += "</svg>";
    std::fs::write(dir.join("motion.png"), Renderer::default().png(&svg).unwrap()).unwrap();
}

/// A panel as the deck shows it for every pattern, motion and skin the window offers, three moments of each:
/// `HUBDECK_SHEET=<dir> cargo test -p hubdeck dump_style_panels -- --ignored`, then `scripts/review-sheets.py --panels <dir>`.
#[test]
#[ignore]
fn dump_style_panels() {
    use serde_json::json;
    let dir = std::path::PathBuf::from(std::env::var("HUBDECK_SHEET").expect("HUBDECK_SHEET"));
    std::fs::create_dir_all(&dir).unwrap();
    let s = |v: &str| Some(v.to_string());
    let demo = [
        ("folder", "Files"),
        ("globe", "Web"),
        ("message-square", "Chat"),
        ("mic", "Mic"),
        ("play", "Play"),
        ("heart", "Like"),
        ("volume-2", ""),
        ("camera", ""),
        ("lightbulb", ""),
        ("skip-forward", "Next"),
        ("monitor", "Screen"),
        ("cpu", "CPU"),
        ("headphones", ""),
        ("music", "Music"),
        ("sparkles", "Fun"),
    ];
    // the first two columns bright keys, the others HubDeck's own dark ones
    let keys: Vec<Look> = demo
        .iter()
        .enumerate()
        .map(|(i, (icon, label))| {
            let plain = Look { icon: s(icon), label: s(label), ..Look::default() };
            let tone = ["#5b8cff", "#ff8a4c", "#37d67a", "#ff5d73", "#b06bff"][i % 5];
            if i % 5 < 2 { Look { bg: s(tone), fg: s("#ffffff"), ..plain } } else { Look { bg: s(house::BG), fg: s(house::LABEL), icon_color: s(tone), ..plain } }
        })
        .collect();
    let r = Renderer::default();
    type Wear = Box<dyn Fn(&Look) -> Look>;
    let mut sheets: Vec<(String, Wear)> = vec![("plain".into(), Box::new(Look::clone))];
    for p in PATTERNS {
        sheets.push((format!("pattern-{p}"), Box::new(move |l| Look { pattern: s(p), ..l.clone() })));
    }
    for m in ["pulse", "shine", "sparks", "sparkle", "sweep"] {
        sheets.push((format!("motion-{m}"), Box::new(move |l| Look { motion: s(m), ..l.clone() })));
    }
    for (k, m) in [("film", "film"), ("glitch", "glitch"), ("neon", "flicker"), ("glass", "shine"), ("pumpkin", "")] {
        sheets.push((format!("skin-{k}"), Box::new(move |l| Look { skin: s(k), motion: s(m).filter(|m| !m.is_empty()), ..l.clone() })));
    }
    // a joystick's keys say which button, axis and direction they are
    let joystick: Vec<Look> = [("button", json!(1)), ("button", json!(12)), ("button", json!(128)), ("axis", json!("x")), ("axis", json!("slider"))]
        .into_iter()
        .chain(super::super::vjoy::HAT_DIRECTIONS.iter().map(|d| ("direction", json!(d.0))))
        .chain([("axis", json!("rz")), ("button", json!(7))])
        .enumerate()
        .map(|(i, (what, v))| {
            let action = match what {
                "button" => "vjoy.button",
                "axis" => "vjoy.axis",
                _ => "vjoy.hat",
            };
            let label = if i % 2 == 0 { "" } else { "Gear" };
            Look {
                icon: s("move"),
                label: s(label),
                bg: s(house::BG),
                fg: s(house::LABEL),
                icon_color: s("#ffb178"),
                art: super::super::vjoy::drawing(action, &json!({ what: v }), "#ffb178", Some([0.5, 0.2, 0.86][i % 3])),
                ..Look::default()
            }
        })
        .collect();
    std::fs::write(dir.join("joystick-0.jpg"), r.panel_jpeg(&panel_tiles(&joystick, 0, &PanelGeometry::default()), Some(95)).unwrap()).unwrap();
    for (name, wear) in &sheets {
        let moves = wear(&keys[0]).motion.is_some();
        for (n, step) in [2, 14, 30].into_iter().enumerate().take(if moves { 3 } else { 1 }) {
            let looks: Vec<Look> =
                keys.iter().map(&wear).enumerate().map(|(i, l)| Look { t: if moves { step as f32 / 16.0 + 0.001 + motion_delay(l.motion.as_deref(), i) } else { 0.0 }, ..l }).collect();
            std::fs::write(dir.join(format!("{name}-{n}.jpg")), r.panel_jpeg(&panel_tiles(&looks, 0, &PanelGeometry::default()), Some(95)).unwrap()).unwrap();
        }
    }
}

/// The skins on six keys (rows: none and each skin) at 3x, and each skin's motion frame by
/// frame: `HUBDECK_SHEET=<dir> cargo test -p hubdeck dump_skin_sheet -- --ignored`
/// (`skins.png`, `skins-real.png` at the deck's own 72 px, `skin-motion.png`).
#[test]
#[ignore]
fn dump_skin_sheet() {
    let dir = std::path::PathBuf::from(std::env::var("HUBDECK_SHEET").expect("HUBDECK_SHEET"));
    std::fs::create_dir_all(&dir).unwrap();
    let s = |v: &str| Some(v.to_string());
    let keys = [
        Look { label: s("Lubię to"), icon: s("heart"), style: s("gradient"), bg: s("#6a3fd8"), bg2: s("#e0457b"), angle: Some(135), fg: s("#ffffff"), ..Look::default() },
        Look { label: s("Lubię to"), icon: s("heart"), bg: s("#1b1a20"), fg: s("#e6e4ee"), icon_color: s("#79ecc6"), ..Look::default() },
        Look { label: s("Play"), icon: s("emoji:🎨"), bg: s("#16a36a"), fg: s("#ffffff"), icon_color: s("#79ecc6"), ..Look::default() },
        Look { label: s("Mikrofon"), icon: s("mic-off"), bg: s("#c2410c"), fg: s("#ffffff"), icon_color: s("#ffb38a"), ..Look::default() },
        Look { label: s("Discord"), icon: s("message-square"), bg: s("#1e3a8a"), fg: s("#e6ebff"), icon_color: s("#7aa2ff"), ..Look::default() },
        Look { label: s("Focus 25"), bg: s("#0f766e"), fg: s("#ffffff"), icon_color: s("#5eead4"), ..Look::default() },
    ];
    let rows: Vec<Option<&str>> = std::iter::once(None).chain(SKINS.iter().copied().map(Some)).collect();
    let sheet = |cell: f32, scale: f32, name: &str| {
        let (w, h) = (cell * keys.len() as f32 + 130.0, cell * rows.len() as f32);
        let mut svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="#141318"/>"##);
        for (r, skin) in rows.iter().enumerate() {
            svg += &text(60.0, r as f32 * cell + cell / 2.0, 16.0, "#cccccc", skin.unwrap_or("now"));
            for (c, key) in keys.iter().enumerate() {
                let (x, y) = (130.0 + c as f32 * cell, r as f32 * cell + (cell - 72.0 * scale) / 2.0);
                svg += &format!(r#"<g transform="translate({x} {y}) scale({scale})">{}</g>"#, key_body(&Look { skin: skin.map(str::to_string), ..key.clone() }, 0));
            }
        }
        svg += "</svg>";
        std::fs::write(dir.join(name), Renderer::default().png(&svg).unwrap()).unwrap();
    };
    sheet(232.0, 3.0, "skins.png");
    sheet(84.0, 1.0, "skins-real.png");
    let moving = [("film", "film", 0usize), ("glitch", "glitch", 4), ("neon", "flicker", 1), ("neon", "sparks", 3), ("glass", "shine", 2)];
    let times = [0.0625, 0.125, 0.1875, 0.375, 0.5625, 1.0];
    let cell = 232.0;
    let (w, h) = (cell * times.len() as f32 + 130.0, cell * moving.len() as f32);
    let mut svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="#141318"/>"##);
    for (r, (skin, motion, k)) in moving.iter().enumerate() {
        svg += &text(60.0, r as f32 * cell + cell / 2.0, 15.0, "#cccccc", &format!("{skin} {motion}"));
        for (c, t) in times.iter().enumerate() {
            let look = Look { skin: s(skin), motion: s(motion), t: *t, ..keys[*k].clone() };
            svg += &format!(r#"<g transform="translate({} {}) scale(3)">{}</g>"#, 130.0 + c as f32 * cell, r as f32 * cell + 8.0, key_body(&look, 0));
        }
    }
    svg += "</svg>";
    std::fs::write(dir.join("skin-motion.png"), Renderer::default().png(&svg).unwrap()).unwrap();
    // every frame of each motion's loop at 2x, for the page that plays them
    for (skin, motion, k) in moving {
        for n in 0..64u32 {
            let look = Look { skin: s(skin), motion: s(motion), t: n as f32 / 16.0 + 0.0001, ..keys[k].clone() };
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 72 72">{}</svg>"#, key_body(&look, 0));
            std::fs::write(dir.join(format!("frame-{skin}-{motion}-{n:02}.png")), Renderer::default().png(&svg).unwrap()).unwrap();
        }
    }
    // the owner's own page, every key in each skin: HUBDECK_PROFILE=<profile .json>
    if let Ok(path) = std::env::var("HUBDECK_PROFILE") {
        // its pictures from the same app data (read only)
        if let Some(data) = std::path::Path::new(&path).parent().and_then(|p| p.parent()) {
            super::super::images::init(data);
        }
        let profile: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let looks: Vec<Look> = (0..15).map(|i| profile["controls"].get(format!("keys.{i}")).and_then(|c| serde_json::from_value(c["look"].clone()).ok()).unwrap_or_default()).collect();
        for skin in rows.iter() {
            let mut svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="808" height="484" viewBox="0 0 808 484"><rect width="808" height="484" fill="#0b0b0e"/>"##.to_string();
            for (i, look) in looks.iter().enumerate() {
                let (x, y) = (8.0 + (i % 5) as f32 * 160.0, 8.0 + (i / 5) as f32 * 158.0);
                // an empty key stays as it is, as it would on the deck
                let empty = look.label.as_deref().is_none_or(|l| l.trim().is_empty()) && look.icon.is_none() && look.image.is_none();
                svg += &format!(r#"<g transform="translate({x} {y}) scale(2)">{}</g>"#, key_body(&Look { skin: skin.filter(|_| !empty).map(str::to_string), ..look.clone() }, 0));
            }
            svg += "</svg>";
            std::fs::write(dir.join(format!("deck-{}.png", skin.unwrap_or("now"))), Renderer::default().png(&svg).unwrap()).unwrap();
        }
    }
}

/// The icon editor's templates and options at 3x, one sheet to look at:
/// `HUBDECK_SHEET=<dir> cargo test -p hubdeck dump_icon_editor_sheet -- --ignored`.
#[test]
#[ignore]
fn dump_icon_editor_sheet() {
    let dir = std::path::PathBuf::from(std::env::var("HUBDECK_SHEET").expect("HUBDECK_SHEET"));
    std::fs::create_dir_all(&dir).unwrap();
    let heart = |l: Look| Look { label: Some("Lubię to".into()), icon: Some("heart".into()), ..l };
    let s = |v: &str| Some(v.to_string());
    let grad = |a: &str, b: &str, angle: u16| Look { style: s("gradient"), bg: s(a), bg2: s(b), angle: Some(angle), fg: s("#ffffff"), ..Look::default() };
    let looks = [
        ("Neon", heart(Look { gloss: s("glass"), ..grad("#6a3fd8", "#e0457b", 135) })),
        ("Forest", heart(grad("#0f766e", "#22c55e", 160))),
        ("Ember", heart(grad("#f59e0b", "#c2410c", 200))),
        ("Night", heart(Look { gloss: s("glass"), fg: s("#e6ebff"), ..grad("#1e3a8a", "#0b1020", 180) })),
        ("Frame", heart(Look { bg: s(house::BG), fg: s(house::LABEL), ring: s("#f5c542"), ..Look::default() })),
        ("Counter", heart(Look { bg: s(house::BG), fg: s(house::LABEL), label_pos: s("top"), badge: s("3"), ..Look::default() })),
        ("matte", heart(Look { bg: s("#3060c0"), gloss: s("matte"), ..Look::default() })),
        ("shadow", heart(Look { bg: s("#f2d24b"), fg: s("#ffffff"), label_effect: s("shadow"), ..Look::default() })),
        ("outline", heart(Look { bg: s("#f2d24b"), fg: s("#ffffff"), label_effect: s("outline"), ..Look::default() })),
        ("badge NEW", heart(Look { bg: s(house::BG), fg: s(house::LABEL), badge: s("NEW"), badge_color: s("#2f9e44"), ..Look::default() })),
        ("emoji+badge", Look { label: s("Oceń"), icon: s("emoji:🔥"), badge: s("12"), ..grad("#3a1c71", "#d76d77", 135) }),
        ("label only", Look { label: s("Focus 25"), label_effect: s("outline"), ..grad("#0f766e", "#22c55e", 90) }),
        ("stripes", heart(Look { pattern: s("stripes"), ..grad("#6a3fd8", "#e0457b", 135) })),
        ("dots", heart(Look { bg: s(house::BG), fg: s(house::LABEL), pattern: s("dots"), ..Look::default() })),
        ("grid", heart(Look { bg: s("#0f766e"), fg: s("#ffffff"), pattern: s("grid"), ..Look::default() })),
        ("noise", heart(Look { pattern: s("noise"), pattern_opacity: Some(30), ..grad("#1e3a8a", "#0b1020", 180) })),
        ("noise 18%", heart(Look { bg: s("#c2410c"), fg: s("#ffffff"), pattern: s("noise"), ..Look::default() })),
        ("stripes 40%", heart(Look { bg: s(house::BG), fg: s(house::LABEL), pattern: s("stripes"), pattern_opacity: Some(40), ..Look::default() })),
    ];
    let (cell, cols) = (240.0, 6usize);
    let rows = looks.len().div_ceil(cols);
    let (w, h) = (cell * cols as f32, (cell + 28.0) * rows as f32);
    let mut svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="#1a1a1f"/>"##);
    for (i, (name, look)) in looks.iter().enumerate() {
        let (x, y) = ((i % cols) as f32 * cell + 12.0, (i / cols) as f32 * (cell + 28.0) + 12.0);
        svg += &format!(r#"<g transform="translate({x} {y}) scale(3)">{}</g>"#, key_body(look, 0));
        svg += &text(x + 108.0, y + 240.0, 16.0, "#cccccc", name);
    }
    svg += "</svg>";
    std::fs::write(dir.join("icon-editor.png"), Renderer::default().png(&svg).unwrap()).unwrap();
}

#[test]
fn game_screens_render() {
    use super::super::games::{Arena, Game, Snake};
    let r = Renderer::default();
    let now = std::time::Instant::now();
    let snake = Snake::new(1, now).screen(now);
    let panel = r.jpeg(&panel_body_svg(snake.panel.as_deref().unwrap(), 0)).unwrap();
    assert_eq!(image::load_from_memory(&panel).unwrap().width(), PANEL_W);
    let pong = super::super::games::Pong::new(1, now).screen(now);
    assert!(r.jpeg(&panel_body_svg(pong.panel.as_deref().unwrap(), 180)).is_ok());
    let wheel = super::super::games::Wheel::new(1, now).screen(now);
    assert!(r.jpeg(&dial_body_svg(&wheel.dial, 0)).is_ok());
    let arena = Arena::new(1, now).screen(now);
    let dial = r.jpeg(&dial_body_svg(&arena.dial, 90)).unwrap();
    assert_eq!(image::load_from_memory(&dial).unwrap().width(), DIAL_PX);
}

#[test]
fn panel_clock_and_mode_name_render() {
    let r = Renderer::default();
    for rotation in [0, 90, 180, 270] {
        let jpeg = r.jpeg(&panel_content_svg(&super::super::profile::PanelContent::Clock, rotation, "12:34", &[])).unwrap();
        let graph = super::super::profile::PanelContent::Graph { metric: super::super::monitor::Metric::Cpu };
        assert!(r.jpeg(&panel_content_svg(&graph, rotation, "", &[10.0, 80.0, 35.5])).is_ok());
        assert_eq!(image::load_from_memory(&jpeg).unwrap().width(), PANEL_W);
    }
    // a missing picture draws an empty panel instead of failing
    let missing = super::super::profile::PanelContent::Picture { image: "0000000000000000.png".into() };
    assert!(r.jpeg(&panel_content_svg(&missing, 0, "", &[])).is_ok());
    assert!(dial_svg(&Look::default(), Some((None, "Scroll")), 0).contains("Scroll"));
}

#[test]
fn clock_and_timer_faces_render() {
    let r = Renderer::default();
    let face = Look { label: Some("21:05\nSun 11 Oct".into()), face: true, ..Look::default() };
    let svg = key_svg(&face, 0);
    assert!(svg.contains(">21:05<") && svg.contains(">Sun 11 Oct<"), "two lines");
    r.jpeg(&svg).unwrap();
    for ring in [None, Some(0.0), Some(0.4), Some(1.0)] {
        let svg = time_dial_svg(&Look::default(), "4:59", Some("Tea"), ring, 90);
        assert_eq!(svg.contains("<path"), ring.is_some(), "the groove and the bead at 0 too");
        r.jpeg(&svg).unwrap();
    }
}

#[test]
fn images_stay_small_enough_for_usb() {
    let r = Renderer::default();
    let dial = r.jpeg(&dial_svg(&Look::default(), Some((Some(0.42), "Volume")), 0)).unwrap();
    let key = r.jpeg(&key_svg(&Look { label: Some("Screenshot".into()), icon: Some("camera".into()), ..Look::default() }, 0)).unwrap();
    eprintln!("dial {} B, key {} B", dial.len(), key.len());
    assert!(dial.len() < 20_000, "dial frame {} B", dial.len());
    assert!(key.len() < 6_000, "key image {} B", key.len());
}

#[test]
fn panel_places_keys_on_the_measured_grid() {
    let looks: Vec<Look> = (0..15).map(|i| Look { bg: Some(if i == 14 { "#ffffff".into() } else { "#000000".into() }), ..Look::default() }).collect();
    let photo = PanelGeometry { x0: 0.0, y0: 0.0, dx: 102.0, dy: 100.0, w: 72.0, h: 72.0 };
    let img = image::load_from_memory(&Renderer::default().jpeg(&panel_svg(&looks, 0, &photo)).unwrap()).unwrap().to_rgb8();
    assert_eq!((img.width(), img.height()), (480, 272));
    // key 15 (index 14) is the bottom-right square 408..480 x 200..272
    assert!(img.get_pixel(444, 236)[0] > 200, "inside key 15");
    assert!(img.get_pixel(400, 236)[0] > 200, "background bleeds into the hidden gap");
    assert!(img.get_pixel(385, 236)[0] < 60, "but not into the next key's half");
    assert!(img.get_pixel(444, 180)[0] < 60, "nor past half the vertical gap");
    assert_eq!(key_origin(6), (100.0, 99.0));
    let d = PanelGeometry::default();
    assert!(d.key_rect(14).0 + d.w <= 480.0 && d.key_rect(14).1 + d.h <= 273.0, "default keys fit the panel");
}

#[test]
fn calibration_moves_the_double_border() {
    let mut g = PanelGeometry::default();
    g.adjust(0, 3.0); // left edge
    g.adjust(4, -2.0); // key width
    assert_eq!(g.key_rect(1), (103.0, 0.0, 77.0, 75.0));
    let img = image::load_from_memory(&Renderer::default().jpeg(&calibration_svg(&g)).unwrap()).unwrap().to_rgb8();
    let red = |p: &image::Rgb<u8>| p[0] > 180 && p[1] < 90;
    let green = |p: &image::Rgb<u8>| p[1] > 180 && p[0] < 120;
    assert!(red(img.get_pixel(1, 30)), "red just outside key 1's left edge (x0 = 3)");
    assert!(green(img.get_pixel(4, 30)), "green just inside it");
    assert_eq!(GEOMETRY_PARAMS.len(), 6);
}

#[test]
fn rejects_color_injection_and_unknown_icons() {
    let look = Look { label: None, icon: Some("does-not-exist".into()), bg: Some("red\"/><script".into()), fg: None, ..Look::default() };
    let svg = key_svg(&look, 0);
    assert!(svg.contains(DEFAULT_BG));
    assert!(!svg.contains("script"));
}

#[test]
fn long_labels_fit_their_screen() {
    // measured widths grow with the text and the size
    assert!(text_width("Diablo II Resurrected", 10.0) > text_width("Diablo", 10.0));
    assert!((text_width("Copy", 20.0) - 2.0 * text_width("Copy", 10.0)).abs() < 0.01);
    // under an icon on a key: two lines, each inside the key
    let (rows, px) = fit("Diablo II Resurrected", 11.5, 9.5, 66.0, true);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|r| text_width(r, px) <= 66.0), "{rows:?} at {px}");
    // a short label stays as it is
    assert_eq!(fit("Copy", 11.5, 9.5, 66.0, true), (vec!["Copy".to_string()], 11.5));
    // one word too long for any size: cut with an ellipsis
    let (rows, px) = fit("Supercalifragilisticexpialidocious", 11.5, 9.5, 66.0, true);
    assert!(rows[0].ends_with('\u{2026}') && text_width(&rows[0], px) <= 66.0, "{rows:?}");
    // the dial's round screen is narrower near the bottom
    assert!(dial_chord(200.0) < dial_chord(120.0));
    assert!(dial_svg(&Look { label: Some("Diablo II Resurrected".into()), icon: Some("volume-2".into()), ..Look::default() }, None, 0).contains("Resurrected"));
}

#[test]
fn text_is_actually_drawn() {
    // a white label on black must put light pixels in the middle of the key
    let r = Renderer::default();
    let look = Look { label: Some("88".into()), icon: None, bg: Some("#000000".into()), fg: Some("#ffffff".into()), ..Look::default() };
    let img = image::load_from_memory(&r.jpeg(&key_svg(&look, 0)).unwrap()).unwrap().to_rgb8();
    let bright = img.pixels().filter(|p| p[0] > 200).count();
    assert!(bright > 50, "font loaded and text rendered ({bright} bright pixels)");
}

/// Kept tiles are the ones that would be made now: after a changed key, a turn, another panel, a new cover.
#[test]
fn kept_tiles_are_the_ones_made_anew() {
    let mut looks: Vec<Look> = (0..15).map(|i| Look { label: Some(format!("Key {i}")), icon: Some("heart".into()), t: if i % 2 == 0 { 0.0001 } else { 0.0 }, ..Look::default() }).collect();
    let mut kept = Tiles::default();
    let marks = |t: &Tile| (t.x, t.y, t.svg.mark, t.layers.iter().map(|l| l.svg.clone()).collect::<Vec<_>>(), t.icons.as_ref().map(|i| i.svg.clone()));
    let mut same = |looks: &[Look], rotation: i32, g: &PanelGeometry| {
        let now = kept.of(looks, rotation, g);
        assert!(now.iter().map(|t| marks(t)).eq(panel_tiles(looks, rotation, g).iter().map(marks)));
        now
    };
    let g = PanelGeometry::default();
    let first = same(&looks, 0, &g);
    looks[4].label = Some("Other".into());
    let second = same(&looks, 0, &g);
    let made: Vec<usize> = (0..15).filter(|i| !std::sync::Arc::ptr_eq(&first[*i], &second[*i])).collect();
    assert!(made == [4] || made.len() == 15, "only the changed one, unless a second has passed: {made:?}");
    assert_ne!(first[4].svg.mark, second[4].svg.mark);
    assert_ne!(first[5].svg.mark, second[7].svg.mark);
    same(&looks, 90, &g);
    same(&looks, 90, &PanelGeometry { x0: 3.0, ..g });
    looks.truncate(3);
    assert_eq!(same(&looks, 90, &g).len(), 3);
}

/// A black icon stays black on a white key and is a body on a dark one (2026-12-23).
#[test]
fn a_black_icon_on_a_light_key_is_the_black_line() {
    set_icon_material("enamel");
    let on = |bg: &str, color: &str| key_material(&Look { bg: Some(bg.into()), icon_color: Some(color.into()), ..Look::default() });
    assert!(on("#ffffff", "#000000") == Material::Line);
    assert!(on("#1b1a20", "#000000") == Material::Enamel && on("#ffffff", "#e0457b") == Material::Enamel);
}

#[test]
fn a_hub_with_a_look_of_its_own_is_drawn_in_it_and_the_next_one_is_not() {
    use super::super::hubs::TextStyle;
    let key = Look { icon: Some("heart".into()), label: Some("Like".into()), ..Look::default() };
    let plain = key_svg(&key, 0);
    let own = TextStyle { app_icons: "fill".into(), icon_material: "enamel".into(), dial_face: "plain".into(), deck_font: Some("no such font here".into()) };
    own_text(Some(&own));
    let worn = key_svg(&key, 0);
    // another thread (the window's samples) has nothing of it
    let beside = std::thread::spawn({
        let key = key.clone();
        move || key_svg(&key, 0)
    });
    assert_eq!(beside.join().unwrap(), plain);
    own_text(None);
    assert!(worn != plain && worn.contains("<image") && worn.contains(FONT_FAMILY), "its icons, and a font that is not there is HubDeck's own");
    assert_eq!(key_svg(&key, 0), plain);
}
