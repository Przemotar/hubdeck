// Frost Pane — Winter ("zima") living-deck preset (Pass 3)
// Fifteen frost-rimmed windowpanes looking into a blue-hour alpine winter twilight.
// A key press radiates warm touch across the glass, melting frost into glistening amber-rimmed clarity.

// --- kit helpers (WGSL-strict, unique names) ---

fn hex_c(v: u32) -> vec3<f32> {
    return vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}

fn luma_c(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

fn soft_knee_c(c: vec3<f32>, knee: f32, slope: f32) -> vec3<f32> {
    let lv = luma_c(c);
    if (lv <= knee) {
        return c;
    }
    return c * (knee + (lv - knee) * slope) / lv;
}

fn fbm_n(p: vec2<f32>, oct: i32) -> f32 {
    var acc = 0.0;
    var amp = 0.5;
    var q = p;
    let rot = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    for (var i = 0; i < 4; i++) {
        if (i >= oct) {
            break;
        }
        acc += amp * vnoise(q);
        q = rot * q * 2.02 + vec2<f32>(17.3, 9.1);
        amp *= 0.5;
    }
    return acc;
}

fn ridged_n(p: vec2<f32>, oct: i32) -> f32 {
    var acc = 0.0;
    var amp = 0.5;
    var q = p;
    let rot = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    for (var i = 0; i < 4; i++) {
        if (i >= oct) {
            break;
        }
        let rn = 1.0 - abs(vnoise(q) * 2.0 - 1.0);
        acc += amp * rn * rn;
        q = rot * q * 2.03 + vec2<f32>(5.7, 13.9);
        amp *= 0.5;
    }
    return acc;
}

// Fast single-cell jittered point field (no 3x3 loop; points safely inside [0.24..0.76])
fn fast_dot(p: vec2<f32>, seed_v: vec2<f32>) -> vec2<f32> {
    let gi = floor(p);
    let gf = fract(p);
    let ox = 0.24 + 0.52 * hash(gi + seed_v);
    let oy = 0.24 + 0.52 * hash(gi + seed_v + vec2<f32>(31.7, 19.3));
    let dd = length(gf - vec2<f32>(ox, oy));
    let fid = hash(gi + seed_v + vec2<f32>(71.1, 13.9));
    return vec2<f32>(dd, fid);
}

// --- fast analytical alpine terrain & conifer forest ---

// Sweeping far alpine peaks with graceful glacial pass around x=260 (fast: 1 vnoise + sharp harmonics)
fn far_peak_y(x: f32) -> f32 {
    let nx = (x - 255.0) / 235.0;
    let valley = 232.0 - 34.0 * nx * nx;
    let crag_a = 19.0 * (1.0 - abs(sin(x * 0.0115 + 0.65)));
    let crag_b = 10.5 * (1.0 - abs(cos(x * 0.024 - 0.35)));
    let crag_c = 5.0 * sin(x * 0.043 + 1.2) + 8.0 * (vnoise(vec2<f32>(x * 0.022, 1.9)) - 0.5);
    return valley - crag_a - crag_b + crag_c;
}

// Closer rolling snow-draped foothills (fast: 1 vnoise + smooth harmonics)
fn near_ridge_y(x: f32) -> f32 {
    let nx = (x - 245.0) / 240.0;
    let bowl = 256.0 - 16.0 * nx * nx;
    let swell = 10.0 * sin(x * 0.013 + 0.8) + 5.5 * cos(x * 0.029 - 0.5);
    let soft_n = 11.0 * (vnoise(vec2<f32>(x * 0.016, 4.3)) - 0.5);
    return bowl - swell - soft_n;
}

// Snowbank shoreline with a gentle hillside knoll under the cabin around x=158
fn snow_bank_y(x: f32) -> f32 {
    let kn_d = (x - 158.0) / 48.0;
    let knoll = 27.5 * exp(-kn_d * kn_d);
    let undul = 6.0 * sin(x * 0.014 + 0.5) + 4.0 * (vnoise(vec2<f32>(x * 0.022, 1.5)) - 0.5);
    return 296.0 - knoll + undul;
}

// Organic snow-laden Nordic spruce treeline with drooping boughs & cabin clearing
// returns vec2(silhouette_cov, snow_dusting)
fn spruce_layer(
    w: vec2<f32>,
    base_y: f32,
    spacing: f32,
    min_h: f32,
    max_h: f32,
    seed_off: f32,
    t_sway: f32,
    clear_cabin: f32
) -> vec2<f32> {
    let col_f = floor(w.x / spacing);
    var sil = 0.0;
    var snow = 0.0;

    for (var di = -1; di <= 1; di++) {
        let ci = col_f + f32(di);
        let h1 = hash(vec2<f32>(ci * 1.17 + seed_off, seed_off * 2.3 + 4.1));
        let h2 = hash(vec2<f32>(ci * 2.41 + seed_off, seed_off * 1.1 + 9.7));
        let h3 = hash(vec2<f32>(ci * 3.83 + seed_off, seed_off * 0.7 + 15.3));

        let tx = (ci + 0.16 + 0.68 * h1) * spacing;

        // Keep a narrow snowy glade directly in front of the cabin so no tree pokes beneath it
        if (clear_cabin > 0.5 && abs(tx - 162.0) < 15.0) {
            continue;
        }

        // Gentle valley opening near center so peaks & moonlit mist breathe through
        let ctr_d = (tx - 252.0) / 95.0;
        let ctr_dip = exp(-ctr_d * ctr_d);
        let th = mix(min_h, max_h, h2) * (1.0 - ctr_dip * 0.34);
        let kn_lift = 16.0 * exp(-((tx - 158.0) / 56.0) * ((tx - 158.0) / 56.0));
        let ty_base = base_y - kn_lift * clear_cabin + (h3 - 0.5) * 10.0;
        let rel_y = (ty_base - w.y) / th;

        if (rel_y < -0.04 || rel_y > 1.04) {
            continue;
        }

        let sway = sin(t_sway * 0.55 + ci * 1.9) * 1.0 * max(rel_y, 0.0) * max(rel_y, 0.0);
        let dx = w.x - tx - sway;
        let adx = abs(dx);

        // Drooping conifer boughs: tier phase bends downward as distance from trunk grows
        let tiers = 5.5 + floor(h1 * 3.0);
        let droop_coord = rel_y * tiers + adx * 0.085;
        let tier_ph = fract(droop_coord);
        let bough_wave = 0.62 + 0.44 * (1.0 - tier_ph);

        let taper = pow(max(1.0 - rel_y, 0.0001), 0.85);
        let max_rad = th * (0.24 + 0.07 * h3) * taper * bough_wave;

        let needle_n = (vnoise(vec2<f32>(w.x * 0.32 + seed_off, w.y * 0.28 + ci * 3.1)) - 0.5) * 3.2;
        let d_tree = adx - (max_rad + needle_n);
        let t_cov = clamp(0.5 - d_tree * 0.72, 0.0, 1.0)
                  * smoothstep(-0.02, 0.05, rel_y)
                  * (1.0 - smoothstep(0.95, 1.02, rel_y));

        // Delicate broken snow dusting along upper rim of drooping boughs (biased toward moon on right)
        let bough_top = smoothstep(0.62, 0.90, tier_ph) * (1.0 - smoothstep(0.92, 1.0, tier_ph));
        let edge_rim = smoothstep(max_rad * 0.35, max_rad * 0.95, adx) * 0.45;
        let tip_snow = smoothstep(0.86, 0.98, rel_y) * 0.55;
        let snow_break = smoothstep(0.32, 0.78, vnoise(vec2<f32>(w.x * 0.24, w.y * 0.24 + seed_off)));
        let moon_side = smoothstep(-max_rad * 0.85, max_rad * 0.55, dx);
        let cap_amt = t_cov * snow_break * clamp((bough_top + edge_rim * bough_top) * (0.42 + 0.58 * moon_side) + tip_snow, 0.0, 1.0);

        sil = max(sil, t_cov);
        snow = max(snow, cap_amt);
    }

    return vec2<f32>(sil, snow);
}

// Fast 1-cell falling snow layer (flake stays safely inside cell margin)
fn snow_layer_fast(
    w: vec2<f32>,
    t: f32,
    cell_sz: f32,
    fall_spd: f32,
    drift_x: f32,
    flake_rad: f32,
    density_cut: f32,
    seed_z: f32
) -> f32 {
    let sway_x = sin(t * 0.38 + w.y * 0.014 + seed_z) * 12.0 + t * drift_x;
    let p_move = vec2<f32>(w.x - sway_x, w.y - t * fall_spd);
    let g_pos = p_move / cell_sz;
    let g_idx = floor(g_pos);
    let g_frc = fract(g_pos);

    let rnd_keep = hash(g_idx + vec2<f32>(seed_z * 11.3, 3.7));
    if (rnd_keep > density_cut) {
        return 0.0;
    }

    let rx = hash(g_idx + vec2<f32>(17.1, seed_z * 5.3));
    let ry = hash(g_idx + vec2<f32>(seed_z * 9.1, 41.7));
    let wig = vec2<f32>(
        sin(t * (0.85 + rx * 0.65) + ry * 6.2831) * 0.08,
        cos(t * (0.55 + ry * 0.45) + rx * 6.2831) * 0.04
    );
    let f_ctr = vec2<f32>(0.26 + 0.48 * rx, 0.26 + 0.48 * ry) + wig;
    let dd = length((g_frc - f_ctr) * cell_sz);
    let rad_v = flake_rad * (0.68 + 0.48 * hash(g_idx + vec2<f32>(53.2, seed_z)));
    let f_alpha = 1.0 - smoothstep(rad_v * 0.18, rad_v, dd);
    let twinkle = 0.72 + 0.28 * sin(t * 1.6 + rx * 19.0);
    return f_alpha * twinkle;
}

// Evaluate one press slot:
// returns vec4(thaw_mask, melt_rim, warm_core, crisp_spark_and_wave)
fn eval_press_slot(
    a: vec4<f32>,
    w: vec2<f32>,
    n_macro: f32,
    n_fern: f32,
    t_raw: f32
) -> vec4<f32> {
    if (a.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let age = t_raw - a.z;
    if (age < 0.0 || age > 4.2) {
        return vec4<f32>(0.0);
    }

    let pc = world(a.xy);
    let dp = w - pc;
    let dist = length(dp);
    if (dist > 210.0) {
        return vec4<f32>(0.0);
    }

    // Organic wavy thaw front (warmth melts faster through thin frost than thick crystal veins)
    let d_wavy = dist - (n_macro - 0.5) * 18.0 - (n_fern - 0.5) * 9.0;

    // Fast warm melt across pressed pane & into neighbor corners, graceful re-crystallization
    let expand = 1.0 - exp(-age * 5.0);
    let refreeze = smoothstep(1.35, 4.0, age);
    let r_melt = mix(22.0, 112.0, expand) * (1.0 - refreeze * 0.96);
    let thaw_life = smoothstep(0.0, 0.04, age) * (1.0 - smoothstep(3.2, 4.2, age));

    let thaw = (1.0 - smoothstep(r_melt - 15.0, r_melt + 13.0, d_wavy)) * thaw_life;

    // Glistening golden-amber thaw rim peaks vividly during active melt (0.05..1.4s),
    // then settles cleanly so resting frames stay serene
    let rim_d = (d_wavy - r_melt) / 10.5;
    let rim_env = smoothstep(0.0, 0.05, age) * exp(-age * 0.95) * (1.0 - smoothstep(1.85, 2.45, age));
    let rim_glow = exp(-rim_d * rim_d) * rim_env;

    // Crisp warmth wave sweeping across into neighboring panes across press-0..3
    let wave_r = 26.0 + age * 118.0;
    let wave_d = (dist - wave_r) / 14.0;
    let wave_ring = exp(-wave_d * wave_d) * exp(-age * 1.05) * smoothstep(0.0, 0.04, age) * (1.0 - smoothstep(1.9, 2.5, age));

    // Rich cozy hearth warmth inside the pressed pane (deep amber, fades smoothly)
    let heat_env = smoothstep(0.0, 0.06, age) * exp(-max(age - 0.14, 0.0) * 1.05) * (1.0 - smoothstep(2.1, 2.8, age));
    let warm_core = exp(-dist / 44.0) * heat_env;

    // Clean pinpoint diamond sparkles drifting gently outward & upward (no radial stretching)
    let dir_out = dp / max(dist, 0.001);
    let drift_p = w - dir_out * (age * 24.0) + vec2<f32>(sin(age * 2.2 + w.y * 0.05) * 4.5, age * 14.0);
    let sp_a = fast_dot(drift_p * 0.095, vec2<f32>(11.4, 27.2));
    let sp_b = fast_dot(drift_p * 0.145 + vec2<f32>(4.2, -3.1), vec2<f32>(39.1, 8.7));
    let pt_a = (1.0 - smoothstep(0.025, 0.12, sp_a.x)) * step(0.40, sp_a.y);
    let pt_b = (1.0 - smoothstep(0.025, 0.11, sp_b.x)) * step(0.52, sp_b.y);
    let sp_ring_d = (dist - (26.0 + age * 72.0)) / 32.0;
    let sp_env = smoothstep(8.0, 22.0, dist) * exp(-sp_ring_d * sp_ring_d) * exp(-age * 0.85) * (1.0 - smoothstep(1.9, 2.5, age));
    let spark_val = (pt_a + pt_b * 0.85) * sp_env + wave_ring * 0.72;

    return vec4<f32>(thaw, rim_glow, warm_core, spark_val);
}

// Nearest key window metrics in panel coordinates:
// returns vec4(norm_x, norm_y, signed_dist_px, key_index_f)
fn nearest_pane(p_panel: vec2<f32>) -> vec4<f32> {
    var best_d = 1e9;
    var best_nx = 0.0;
    var best_ny = 0.0;
    var best_k = 0.0;

    for (var k = 0; k < 15; k++) {
        let rk = keys[k];
        let half_s = max(rk.zw * 0.5, vec2<f32>(1.0));
        let ctr = rk.xy + half_s;
        let rel = p_panel - ctr;
        let q_box = abs(rel) - half_s;
        let d_box = length(max(q_box, vec2<f32>(0.0))) + min(max(q_box.x, q_box.y), 0.0);
        if (d_box < best_d) {
            best_d = d_box;
            best_nx = rel.x / half_s.x;
            best_ny = rel.y / half_s.y;
            best_k = f32(k);
        }
    }
    return vec4<f32>(best_nx, best_ny, best_d, best_k);
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) {
        return;
    }

    let p_panel = vec2<f32>(f32(id.x) + 0.5, f32(id.y) + 0.5);
    let w = world(p_panel);
    let vs = view_size();
    let vp = to_view(p_panel);
    let vuv = vp / max(vs, vec2<f32>(1.0));

    let spd = select(1.0, f.speed, f.speed > 0.05);
    let t = f.time * spd;
    let t_raw = f.time;

    // --- 1. WINTER BLUE-HOUR TWILIGHT SKY ---
    let sky_t = clamp(w.y / 278.0, 0.0, 1.0);
    let c_zenith = hex_c(0x050b18);
    let c_upper  = hex_c(0x09162b);
    let c_mid    = hex_c(0x132b4a);
    let c_horiz  = hex_c(0x284d70);
    let c_dusk   = hex_c(0x664656);

    var sky_col = mix(c_zenith, c_upper, smoothstep(0.0, 0.40, sky_t));
    sky_col = mix(sky_col, c_mid, smoothstep(0.35, 0.76, sky_t));
    sky_col = mix(sky_col, c_horiz, smoothstep(0.70, 0.98, sky_t));

    // Delicate winter dusk rose-amber ribbon hugging the low valley horizon
    let dusk_d = (w.y - 244.0) / 34.0;
    let dusk_band = exp(-dusk_d * dusk_d);
    let dusk_x = 0.62 + 0.38 * sin(w.x * 0.009 + 0.4);
    sky_col = mix(sky_col, c_dusk, dusk_band * dusk_x * 0.42);

    // Sweeping high winter ice-clouds / moonlit cirrus veil (2 octaves: clean & fast)
    var cirrus_mask = 0.0;
    if (w.y < 268.0) {
        let cirrus_p = vec2<f32>(w.x * 0.0075 - t * 0.014, w.y * 0.024 + w.x * 0.004);
        let cirrus_n = fbm_n(cirrus_p, 2);
        cirrus_mask = smoothstep(0.45, 0.80, cirrus_n)
                    * (1.0 - smoothstep(105.0, 265.0, w.y))
                    * smoothstep(4.0, 62.0, w.y);
        sky_col += hex_c(0x3f6b99) * cirrus_mask * 0.28;
    }

    // Crisp winter constellations in upper twilight sky
    if (w.y < 224.0) {
        let star_vis = 1.0 - smoothstep(58.0, 222.0, w.y);
        let st1 = fast_dot(w * 0.068, vec2<f32>(3.1, 7.9));
        let st2 = fast_dot(w * 0.105, vec2<f32>(29.3, 14.1));
        let sp1 = (1.0 - smoothstep(0.02, 0.095, st1.x)) * step(0.56, st1.y);
        let sp2 = (1.0 - smoothstep(0.02, 0.085, st2.x)) * step(0.68, st2.y);
        let twk1 = 0.58 + 0.42 * sin(t * 1.35 + st1.y * 41.0);
        let twk2 = 0.62 + 0.38 * sin(t * 1.95 + st2.y * 53.0);
        sky_col += hex_c(0xd4e8ff) * (sp1 * twk1 * 0.52 + sp2 * twk2 * 0.34) * star_vis;
    }

    // --- 2. VEILED WINTER MOON & 22-DEGREE ICE HALO ---
    let moon_pos = vec2<f32>(362.0, 120.0);
    let m_vec = w - moon_pos;
    let m_dist = length(m_vec);

    let m_glow_wide = exp(-m_dist / 132.0);
    let m_glow_near = exp(-m_dist / 30.0);
    sky_col += hex_c(0x4676a6) * m_glow_wide * 0.25;
    sky_col += hex_c(0x9ec8eb) * m_glow_near * 0.30;

    // Subtle 22-degree winter ice halo with moon dogs arching into neighboring windows
    if (w.y < 258.0) {
        let halo_r = 92.0;
        let halo_d = (m_dist - halo_r) / 10.5;
        let halo_ring = exp(-halo_d * halo_d);
        let m_dir = m_vec / max(m_dist, 0.001);
        let m_ax = abs(m_dir.x);
        let moon_dog = 0.52 + 0.48 * m_ax * m_ax * m_ax;
        let halo_above = 1.0 - smoothstep(195.0, 255.0, w.y);
        sky_col += hex_c(0x88bae3) * halo_ring * moon_dog * halo_above * 0.14;
    }

    // Soft moon disc with subtle lunar maria
    let m_rad = 10.0;
    let m_disc = 1.0 - smoothstep(m_rad - 1.2, m_rad + 1.4, m_dist);
    if (m_disc > 0.001) {
        let maria = fbm_n(m_vec * 0.15 + vec2<f32>(3.2, 1.7), 2);
        let moon_col = mix(hex_c(0xa8cbe8), hex_c(0xe2f2ff), 0.52 + 0.48 * maria) * (0.92 - cirrus_mask * 0.14);
        sky_col = mix(sky_col, moon_col, m_disc * 0.90);
    }

    var scene_col = sky_col;

    // --- 3. SWEEPING ALPINE SNOW PEAKS (fast analytical ridges + diagonal 2D arête shading) ---
    if (w.y > 165.0 && w.y < 318.0) {
        let pk1_y = far_peak_y(w.x);
        let pk1_cov = smoothstep(pk1_y - 1.2, pk1_y + 1.5, w.y);
        if (pk1_cov > 0.001) {
            let pk1_dy = max(w.y - pk1_y, 0.0);
            let gully_n = fbm_n(vec2<f32>(w.x * 0.022 - pk1_dy * 0.016, pk1_dy * 0.032 + 2.1), 2);
            // Diagonal spur coordinate angles shadow/light faces naturally down-slope (no vertical pleats!)
            let spur_x = w.x + pk1_dy * 0.68 + (gully_n - 0.5) * 16.0;
            let pk1_grad = far_peak_y(spur_x + 4.0) - far_peak_y(spur_x - 4.0);
            let face_lit = smoothstep(-5.2, 5.2, pk1_grad);
            let snow_face = clamp(face_lit * 0.62 + smoothstep(0.40, 0.78, gully_n) * 0.40, 0.0, 1.0);
            let crest_rim = exp(-pk1_dy / 5.5);
            let depth_haze = smoothstep(0.0, 54.0, pk1_dy);

            var pk1_col = mix(hex_c(0x11233c), hex_c(0x3a6188), snow_face * 0.68);
            pk1_col += hex_c(0x6391bd) * crest_rim * (0.18 + 0.34 * face_lit);
            pk1_col = mix(pk1_col, hex_c(0x1b3452), depth_haze * 0.58);
            scene_col = mix(scene_col, pk1_col, pk1_cov);
        }

        let pk2_y = near_ridge_y(w.x);
        let pk2_cov = smoothstep(pk2_y - 1.2, pk2_y + 1.5, w.y);
        if (pk2_cov > 0.001) {
            let pk2_dy = max(w.y - pk2_y, 0.0);
            let pk2_tex = fbm_n(vec2<f32>(w.x * 0.028 + pk2_dy * 0.015, pk2_dy * 0.042 + 5.7), 2);
            let spur2_x = w.x + pk2_dy * 0.55 + (pk2_tex - 0.5) * 12.0;
            let pk2_grad = near_ridge_y(spur2_x + 4.0) - near_ridge_y(spur2_x - 4.0);
            let pk2_lit = smoothstep(-3.8, 3.8, pk2_grad);
            let pk2_rim = exp(-pk2_dy / 6.5);
            var pk2_col = mix(hex_c(0x0c1b30), hex_c(0x284769), clamp(pk2_lit * 0.52 + pk2_tex * 0.34, 0.0, 1.0));
            pk2_col += hex_c(0x4c78a3) * pk2_rim * 0.24;
            scene_col = mix(scene_col, pk2_col, pk2_cov);
        }

        // Soft luminous valley mist separating mountains from forest
        let vm_d = (w.y - 256.0) / 18.0;
        let valley_mist = exp(-vm_d * vm_d) * (0.55 + 0.45 * vnoise(vec2<f32>(w.x * 0.015 + t * 0.010, 8.2)));
        scene_col = mix(scene_col, hex_c(0x30557a), valley_mist * 0.34);
    }

    // --- 4. LUSH SNOW-LADEN SPRUCE FOREST ---
    if (w.y > 198.0 && w.y < 328.0) {
        let far_trees = spruce_layer(w, 282.0, 15.5, 24.0, 48.0, 3.1, t, 0.0);
        let far_tree_col = mix(hex_c(0x0a1628), hex_c(0x487299), far_trees.y * 0.62);
        scene_col = mix(scene_col, far_tree_col, far_trees.x * 0.90);

        let mm_d = (w.y - 280.0) / 14.0;
        let mid_mist = exp(-mm_d * mm_d);
        scene_col = mix(scene_col, hex_c(0x234263), mid_mist * 0.20);

        // Near spruce forest leaves a cozy snowy glade around the cabin at x=162
        let near_trees = spruce_layer(w, 304.0, 21.0, 32.0, 60.0, 11.7, t, 1.0);
        let near_tree_col = mix(hex_c(0x06101e), hex_c(0x5580a8), near_trees.y * 0.68);
        scene_col = mix(scene_col, near_tree_col, near_trees.x);
    }

    // --- 5. SNOW-DRIFTED SHORE, CABIN KNOLL & FROZEN BLACK-ICE TARN ---
    let bank_y = snow_bank_y(w.x);
    if (w.y > bank_y - 3.0) {
        let bank_cov = smoothstep(bank_y - 1.5, bank_y + 2.0, w.y);
        let drift_n = fbm_n(vec2<f32>(w.x * 0.020, w.y * 0.052), 2);
        let bank_depth = clamp((w.y - bank_y) / 120.0, 0.0, 1.0);
        let bank_moon = smoothstep(60.0, 420.0, w.x) * 0.44 + 0.34;
        var ground_col = mix(hex_c(0x112239), hex_c(0x3a5f85), clamp(drift_n * 0.60 + bank_moon * 0.44 - bank_depth * 0.36, 0.0, 1.0));
        let bank_crest = exp(-max(w.y - bank_y, 0.0) / 6.5);
        ground_col += hex_c(0x5b89b5) * bank_crest * 0.26;

        // Warm golden window-light spilling onto the snow knoll right in front of the cabin
        let spill_dx = (w.x - 162.0) / 20.0;
        let spill_dy = (w.y - 274.0) / 11.0;
        let snow_spill = exp(-(spill_dx * spill_dx + spill_dy * spill_dy));
        ground_col += hex_c(0xd97d2b) * snow_spill * 0.32;

        // Frozen woodland tarn (smooth glassy black ice + hairline cracks + spindrift snow)
        let tarn_top = 324.0 + 8.5 * sin(w.x * 0.016 - 0.7) + 5.0 * (vnoise(vec2<f32>(w.x * 0.022, 6.1)) - 0.5);
        let tarn_bot = 446.0 + 11.0 * cos(w.x * 0.014 + 0.4) + 6.5 * (vnoise(vec2<f32>(w.x * 0.019, 12.4)) - 0.5);
        let tarn_mask = smoothstep(tarn_top - 2.0, tarn_top + 4.0, w.y) * (1.0 - smoothstep(tarn_bot - 4.0, tarn_bot + 5.0, w.y));

        if (tarn_mask > 0.001) {
            let ice_base = mix(hex_c(0x071324), hex_c(0x122944), 1.0 - smoothstep(324.0, 448.0, w.y));

            // Smooth vertical specular moon sheen on dark black ice
            let sheen_jit = (fbm_n(vec2<f32>(w.x * 0.032, w.y * 0.024), 2) - 0.5) * 16.0;
            let moon_col_d = abs(w.x - moon_pos.x + sheen_jit);
            let moon_sheen = exp(-moon_col_d / (28.0 + max(w.y - tarn_top, 0.0) * 0.22))
                           * (1.0 - smoothstep(tarn_top + 10.0, tarn_bot, w.y));

            // Crisp hairline pressure cracks & subtle diagonal wind-swept snow streaks
            let crack_n = ridged_n(vec2<f32>(w.x * 0.026 + 1.3, w.y * 0.038 + 4.1), 2);
            let ice_crack = smoothstep(0.72, 0.91, crack_n);
            let spindrift = smoothstep(0.54, 0.83, fbm_n(vec2<f32>(w.x * 0.020 - w.y * 0.012, w.y * 0.072), 2)) * 0.36;

            // Broad subtle twilight skylight reflection across the middle of the tarn (enriches portrait lower rows)
            let sky_gl_d = (w.x - 245.0 + sheen_jit * 0.5) / 88.0;
            let sky_glaze = exp(-sky_gl_d * sky_gl_d) * (1.0 - smoothstep(tarn_top + 12.0, tarn_bot, w.y));

            var ice_col = ice_base;
            ice_col += hex_c(0x3a648f) * sky_glaze * 0.18;
            ice_col += hex_c(0x6da1cf) * moon_sheen * 0.30;
            ice_col += hex_c(0x98ccf5) * ice_crack * (0.20 + 0.28 * moon_sheen + 0.16 * sky_glaze);
            ice_col = mix(ice_col, hex_c(0x2e5076), spindrift);

            // Subtle warm reflection from the distant woodland cabin across the black ice
            let cab_rx = abs(w.x - 162.0 + sheen_jit * 0.35);
            let cab_refl = exp(-cab_rx / 18.0) * exp(-max(w.y - tarn_top, 0.0) / 56.0);
            ice_col += hex_c(0xd98034) * cab_refl * 0.20;

            // Frosty shoreline lip
            let shore_lip = exp(-abs(w.y - tarn_top) / 3.2) + exp(-abs(w.y - tarn_bot) / 4.2);
            ice_col += hex_c(0x527ca6) * shore_lip * 0.24;

            ground_col = mix(ground_col, ice_col, tarn_mask);
        }

        scene_col = mix(scene_col, ground_col, bank_cov);
    }

    // --- 6. COZY DISTANT WOODLAND CABIN (seated solidly on the snowy knoll at (162, 266)) ---
    let cab_pos = vec2<f32>(162.0, 266.0);
    let cab_d = length(w - cab_pos);
    if (cab_d < 64.0) {
        let cab_flk = 0.90 + 0.10 * sin(t * 2.0) * cos(t * 1.31);
        let cab_halo = exp(-cab_d / 24.0) * cab_flk;

        let cdx = w.x - cab_pos.x;
        let cdy = w.y - cab_pos.y;
        let body_m = (1.0 - smoothstep(4.4, 5.4, abs(cdx))) * smoothstep(-2.0, -1.0, cdy) * (1.0 - smoothstep(3.2, 4.2, cdy));
        let roof_y = -5.8 + abs(cdx) * 0.66;
        let roof_m = (1.0 - smoothstep(5.8, 6.8, abs(cdx))) * smoothstep(roof_y - 0.8, roof_y + 0.6, cdy) * (1.0 - smoothstep(-1.6, -0.8, cdy));
        let roof_snow = roof_m * (1.0 - smoothstep(roof_y + 0.6, roof_y + 2.1, cdy));

        // Twin glowing amber windowpanes
        let win_l = 1.0 - smoothstep(0.8, 1.6, max(abs(cdx + 1.7), abs(cdy - 0.6)));
        let win_r = 1.0 - smoothstep(0.8, 1.6, max(abs(cdx - 1.7), abs(cdy - 0.6)));
        let cab_win = max(win_l, win_r);

        // Soft drifting wisp of chimney smoke rising into the blue twilight
        let smk_dy = -(cdy + 5.2);
        if (smk_dy > 0.0 && smk_dy < 32.0) {
            let smk_x = cdx - 2.2 - smk_dy * 0.22 - sin(smk_dy * 0.18 - t * 1.1) * 1.7;
            let smk_w = 1.3 + smk_dy * 0.16;
            let smk_m = exp(-(smk_x * smk_x) / (smk_w * smk_w)) * smoothstep(0.0, 4.0, smk_dy) * (1.0 - smoothstep(14.0, 32.0, smk_dy));
            scene_col = mix(scene_col, hex_c(0x4d6b8a), smk_m * 0.22);
        }

        scene_col = mix(scene_col, hex_c(0x0b1220), max(body_m, roof_m) * 0.92);
        scene_col = mix(scene_col, hex_c(0x78a3c9), roof_snow * 0.78);
        scene_col += hex_c(0xe68432) * cab_halo * 0.28;
        scene_col = mix(scene_col, hex_c(0xffcf82) * cab_flk, cab_win * 0.94);
    }

    // --- 7. LAYERED FALLING SNOW (3 fast single-cell parallax depths) ---
    let snow_far  = snow_layer_fast(w, t, 20.0, 12.0,  3.2, 1.05, 0.56, 1.3);
    let snow_mid  = snow_layer_fast(w, t, 31.0, 21.0,  6.2, 1.75, 0.48, 5.7);
    let snow_near = snow_layer_fast(w, t, 54.0, 33.0, 10.5, 3.00, 0.28, 12.1);

    let snow_tint = mix(hex_c(0xa4c8e8), hex_c(0xdcedff), 0.45 + 0.55 * m_glow_wide);
    scene_col += snow_tint * snow_far * 0.22;
    scene_col += snow_tint * snow_mid * 0.32;
    scene_col += snow_tint * snow_near * 0.18;

    // --- 8. PANE-AWARE FEATHERY FROST FERNS (crisp in visible corners, calm in gaps) ---
    let pane = nearest_pane(p_panel);
    let n_rel = pane.xy;
    let d_box = pane.z; // negative inside key window, positive in hidden grille gap

    // Orientation-aware bottom-center relief so white labels read crisply in both orientations
    let v_right = vec2<f32>(f.down.y, -f.down.x);
    let pane_vx = dot(n_rel, v_right);
    let pane_vy = dot(n_rel, f.down);
    let lbl_relief = (1.0 - smoothstep(0.0, 0.64, abs(pane_vx))) * smoothstep(0.36, 0.92, pane_vy);
    let r_ell = length(vec2<f32>(pane_vx, pane_vy * 0.94));

    let inside_ramp = smoothstep(0.66, 1.32, min(r_ell, 1.38)) * (1.0 - lbl_relief * 0.48);
    let edge_v = max(abs(vuv.x * 2.0 - 1.0), abs(vuv.y * 2.0 - 1.0));
    let deck_cold = smoothstep(0.62, 1.02, edge_v) * 0.30;

    let any_press = f.aux[0].w > 0.5 || f.aux[1].w > 0.5 || f.aux[2].w > 0.5 || f.aux[3].w > 0.5;
    // Softly pre-gate gap region before computing full crystal octaves
    let gap_rough = 1.0 - smoothstep(-2.0, 12.0, d_box);
    let frost_reach = (inside_ramp * 0.95 + deck_cold) * (0.08 + 0.92 * gap_rough);

    // Only compute expensive crystal noise where frost or an active press can appear
    var n_macro = 0.5;
    var n_fern = 0.5;
    var n_fine = 0.5;
    var gap_calm = gap_rough;
    var frost_raw = 0.0;

    if (frost_reach > 0.02 || any_press) {
        n_macro = fbm_n(w * 0.032 + vec2<f32>(4.7, 2.3), 2);
        // Organic feathered gap transition eliminates straight rectangular frost cuts in bare-* views
        let d_gap_soft = d_box + (n_macro - 0.5) * 6.5;
        gap_calm = 1.0 - smoothstep(-1.0, 9.5, d_gap_soft);

        let dir_in = normalize(n_rel + vec2<f32>(0.0001, 0.0001));
        let fern_uv = w * 0.088 + dir_in * (n_macro * 2.8);
        n_fern = ridged_n(fern_uv, 3);
        n_fine = ridged_n(w * 0.21 + vec2<f32>(n_fern * 1.5, -n_macro * 1.3), 2);

        let frost_drive = (inside_ramp * 0.96 + deck_cold) * (0.50 + 0.82 * n_macro)
                        + n_fern * inside_ramp * 0.42 - 0.34;
        frost_raw = clamp(frost_drive, 0.0, 1.0) * (0.08 + 0.92 * gap_calm);
    }

    // --- 9. PRESS INTERACTION: WARM TOUCH MELTS THE FROST ---
    var thaw_tot = 0.0;
    var rim_tot = 0.0;
    var warm_tot = 0.0;
    var spark_tot = 0.0;

    if (any_press) {
        let pr0 = eval_press_slot(f.aux[0], w, n_macro, n_fern, t_raw);
        let pr1 = eval_press_slot(f.aux[1], w, n_macro, n_fern, t_raw);
        let pr2 = eval_press_slot(f.aux[2], w, n_macro, n_fern, t_raw);
        let pr3 = eval_press_slot(f.aux[3], w, n_macro, n_fern, t_raw);

        thaw_tot  = clamp(max(max(pr0.x, pr1.x), max(pr2.x, pr3.x)), 0.0, 1.0);
        rim_tot   = clamp(pr0.y + pr1.y + pr2.y + pr3.y, 0.0, 1.25);
        warm_tot  = clamp(pr0.z + pr1.z + pr2.z + pr3.z, 0.0, 1.0);
        spark_tot = clamp(pr0.w + pr1.w + pr2.w + pr3.w, 0.0, 1.3);
    }

    var col = scene_col;

    // Composite crisp feathery frost ferns where present
    let frost_alive = frost_raw * (1.0 - thaw_tot * 0.96);
    if (frost_alive > 0.02) {
        let fern_sharp = n_fern * n_fern;
        let frost_ice = smoothstep(0.08, 0.56, frost_alive * (0.52 + 0.82 * n_fern)) * (0.20 + 0.80 * gap_calm);
        let frost_vein = smoothstep(0.32, 0.78, fern_sharp * 0.72 + n_fine * 0.54)
                       * smoothstep(0.02, 0.24, frost_alive)
                       * (0.15 + 0.85 * gap_calm);

        let sc_luma = luma_c(scene_col);
        col = mix(scene_col, vec3<f32>(sc_luma) * hex_c(0x96c2e8), frost_ice * 0.40);

        let frost_cool = mix(hex_c(0x6b9ac4), hex_c(0xa2cef2), m_glow_wide * 0.55 + 0.25);
        col = mix(col, frost_cool, frost_ice * 0.28);
        col += hex_c(0xdaf0ff) * frost_vein * 0.36;

        // Subtle warm indoor hearth-amber kissing the inner crystal needles
        let inner_rim = frost_vein * (1.0 - frost_ice * 0.52);
        col += hex_c(0xe69f58) * inner_rim * 0.14;

        // Guarded pinpoint crystal facet glints
        if (frost_vein > 0.06) {
            let facet = fast_dot(w * 0.34, vec2<f32>(5.3, 19.7));
            let g_base = max(1.0 - facet.x * 4.2, 0.0);
            let g_sq = g_base * g_base;
            let g_sin = max(sin(t * 0.92 + facet.y * 37.0), 0.0);
            let glint_twk = 0.30 + 0.70 * g_sin * g_sin * g_sin;
            col += hex_c(0xf0f8ff) * g_sq * g_sq * glint_twk * frost_vein * 0.46;
        }
    }

    // Apply rich amber warm-touch press effects (deep amber warmth keeps labels razor-sharp)
    if (any_press) {
        // 1) Translucent rich amber glow on cleared wet glass (keeps white text razor-crisp)
        col = mix(col, col * vec3<f32>(1.24, 0.92, 0.58) + hex_c(0x3b1702), warm_tot * 0.56);
        col += hex_c(0xd9701c) * warm_tot * 0.08;
        // 2) Crisp glistening golden-amber thaw rim along melting crystal frontier
        let wet_bead = 0.55 + 0.45 * n_fine;
        let melt_strength = 0.36 + 0.64 * smoothstep(0.02, 0.30, frost_raw);
        col += mix(hex_c(0xe88022), hex_c(0xffcf78), wet_bead) * rim_tot * melt_strength * 0.48;
        // 3) Crisp warm-lit frost sparkles & warmth wave spilling into adjacent panes
        col += mix(hex_c(0xc2e6ff), hex_c(0xffc66e), 0.60) * spark_tot * 0.42;
    }

    // Soft luminance ceiling so icons & labels stay razor-legible everywhere
    col = soft_knee_c(col, 0.56, 0.32);

    // Respect user keys with their own lighter custom backgrounds
    let base = px(i32(id.x), i32(id.y)).rgb;
    let out_col = mix(col, base, keep_bg(base));
    put(id.xy, out_col);
}

// Lightweight top pass: fast early-out when idle; adds subtle glassy press shimmer
// strongly attenuated over opaque icon/label pixels via cover().
@compute @workgroup_size(16, 16)
fn over(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) {
        return;
    }

    let ix = i32(id.x);
    let iy = i32(id.y);
    let cur = px(ix, iy).rgb;

    if (f.aux[0].w < 0.5 && f.aux[1].w < 0.5 && f.aux[2].w < 0.5 && f.aux[3].w < 0.5) {
        put(id.xy, cur);
        return;
    }

    let cov = cover(ix, iy);
    let safe_alpha = 1.0 - cov * 0.94;
    let p_panel = vec2<f32>(f32(id.x) + 0.5, f32(id.y) + 0.5);
    let w = world(p_panel);
    let t_raw = f.time;

    let n_m = vnoise(w * 0.036);
    let n_f = vnoise(w * 0.12);
    let p0 = eval_press_slot(f.aux[0], w, n_m, n_f, t_raw);
    let p1 = eval_press_slot(f.aux[1], w, n_m, n_f, t_raw);
    let p2 = eval_press_slot(f.aux[2], w, n_m, n_f, t_raw);
    let p3 = eval_press_slot(f.aux[3], w, n_m, n_f, t_raw);

    let rim_s   = clamp(p0.y + p1.y + p2.y + p3.y, 0.0, 1.0);
    let spark_s = clamp(p0.w + p1.w + p2.w + p3.w, 0.0, 1.0);

    var final_c = cur;
    final_c += hex_c(0xffc068) * rim_s * 0.07 * safe_alpha;
    final_c += hex_c(0xe2f3ff) * spark_s * 0.11 * safe_alpha;

    put(id.xy, final_c);
}
