// Christmas Eve seen from inside a lit cottage through its 15-pane window (the deck's grille).
// Composed in the 480x480 world square so it stands in both turns; the garland, the warm glass and
// the snow on the sills follow the key windows themselves.

fn aa(d: f32) -> f32 {
    return clamp(0.5 - d, 0.0, 1.0);
}
fn fbm_n(p: vec2<f32>, oct: i32) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    let rot = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    for (var i = 0; i < 7; i++) {
        if (i >= oct) { break; }
        v += a * vnoise(q);
        q = rot * q * 2.02 + vec2<f32>(17.3, 9.1);
        a *= 0.5;
    }
    return v;
}
fn glow(d: f32, r: f32) -> f32 {
    return exp(-max(d, 0.0) / max(r, 0.0001));
}
fn hex(v: u32) -> vec3<f32> {
    return vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}
// a five-pointed star, point up (p in y-up coordinates), outer radius r, inner ratio rf
fn sd_star5(p: vec2<f32>, r: f32, rf: f32) -> f32 {
    let k1 = vec2<f32>(0.809016994, -0.587785252);
    let k2 = vec2<f32>(-k1.x, k1.y);
    var q = vec2<f32>(abs(p.x), p.y);
    q -= 2.0 * max(dot(k1, q), 0.0) * k1;
    q -= 2.0 * max(dot(k2, q), 0.0) * k2;
    q.x = abs(q.x);
    q.y -= r;
    let ba = rf * vec2<f32>(-k1.y, k1.x) - vec2<f32>(0.0, 1.0);
    let hh = clamp(dot(q, ba) / dot(ba, ba), 0.0, r);
    return length(q - ba * hh) * sign(q.y * ba.x - q.x * ba.y);
}

// the far hill's crest and the near slope's crest (world y at world x)
fn far_hill(x: f32) -> f32 {
    return 242.0 - 16.0 * fbm_n(vec2<f32>(x * 0.0065, 3.1), 3) + 6.0 * sin(x * 0.013 + 1.0);
}
fn near_slope(x: f32) -> f32 {
    return 306.0 + 12.0 * sin(x * 0.0105 + 0.4) + 10.0 * fbm_n(vec2<f32>(x * 0.012, 7.7), 3);
}

// a spruce's silhouette: p relative to its foot, h its height, wd its half width at the foot.
// Tiers jittered in width, their tips drooping, a needle-ragged edge.
fn spruce_d(p: vec2<f32>, h: f32, wd: f32, seed: f32) -> f32 {
    let ax = abs(p.x);
    let dr = ax / wd;
    let yy = -p.y + 0.06 * h * dr * dr;
    let up = 1.0 - clamp(yy / h, 0.0, 1.0);
    let tf = up * 6.0 + 0.15;
    let ti = floor(tf);
    let s = fract(tf);
    let jit = 1.0 + 0.12 * (hash(vec2<f32>(ti, seed)) * 2.0 - 1.0);
    let rag = 0.93 + 0.07 * vnoise(vec2<f32>(p.y * 0.9, seed * 7.0 + ax * 0.5));
    let hw = wd * (0.06 + 0.94 * up) * (0.36 + 0.64 * s) * jit * rag;
    var d = ax - hw;
    d = max(d, -p.y - h);
    d = max(d, p.y - 1.0);
    let trunk = max(ax - wd * 0.07, max(p.y - 1.0, -p.y - h * 0.12));
    return min(d, trunk);
}

// the snow lying on a spruce's tiers (0..1 inside the silhouette): on the upper surface of each
// tier's lower boughs, heavier toward the tips, broken into soft horizontal clumps
fn spruce_snow(p: vec2<f32>, h: f32, wd: f32, seed: f32) -> f32 {
    let ax = abs(p.x);
    let dr = ax / wd;
    let yy = -p.y + 0.06 * h * dr * dr;
    let up = 1.0 - clamp(yy / h, 0.0, 1.0);
    let tf = up * 6.0 + 0.15;
    let s = fract(tf);
    let hw = wd * (0.06 + 0.94 * up) * (0.36 + 0.64 * s);
    let band = smoothstep(0.34, 0.6, s) * (1.0 - smoothstep(0.86, 0.97, s));
    let tips = 0.45 + 0.55 * smoothstep(0.2, 0.9, ax / max(hw, 0.5));
    let clump = smoothstep(0.22, 0.62, vnoise(vec2<f32>(p.x * 0.2 + seed * 5.0, p.y * 0.45 + floor(tf) * 3.3)));
    let fine = 0.85 + 0.15 * vnoise(vec2<f32>(p.x * 0.8, p.y * 1.2 + seed));
    // lit on its upper side: brightest where the band begins, toward the tier's dark underside less
    let lit = 1.0 - 0.45 * smoothstep(0.45, 0.9, s);
    return clamp(band * tips * clump * fine * 1.15, 0.0, 1.0) * lit * step(h * 0.06, yy);
}

// a village house: (x, half width, wall height, how far below the hill's crest it stands)
fn house_at(i: i32) -> vec4<f32> {
    var hs = vec4<f32>(197.0, 6.0, 5.0, 13.0);
    if (i == 1) { hs = vec4<f32>(211.0, 7.0, 6.0, 7.0); }
    if (i == 2) { hs = vec4<f32>(226.0, 5.5, 5.0, 15.0); }
    if (i == 3) { hs = vec4<f32>(241.0, 8.0, 6.0, 9.0); }
    if (i == 4) { hs = vec4<f32>(289.0, 7.0, 6.0, 8.0); }
    if (i == 5) { hs = vec4<f32>(304.0, 6.0, 5.0, 14.0); }
    if (i == 6) { hs = vec4<f32>(319.0, 7.5, 6.0, 6.0); }
    return hs;
}

// one layer of falling snow at world point w: cell size, fall speed, flake radius, softness
fn snow_layer(w: vec2<f32>, t: f32, cell: f32, fall: f32, rad: f32, soft: f32, prob: f32, seed: f32) -> f32 {
    let drift = t * fall * 0.22;
    var q = (w + vec2<f32>(-drift, -t * fall)) / cell;
    let col_id = floor(q.x);
    q.x += 0.16 * sin(t * 0.55 + hash(vec2<f32>(col_id, seed)) * 6.28 + q.y * 0.9);
    let c = floor(q);
    let hs = hash(c + seed);
    if (hs > prob) { return 0.0; }
    let o = vec2<f32>(0.25 + 0.5 * hash(c + seed + 3.1), 0.25 + 0.5 * hash(c + seed + 7.3));
    let d = length((q - c - o) * cell);
    let a = 0.55 + 0.45 * hash(c + seed + 11.0);
    return clamp((rad + soft * 0.5 - d) / soft, 0.0, 1.0) * a;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let p = vec2<f32>(id.xy) + 0.5;
    let w = world(p);
    let vw = to_view(p);
    let sp = select(1.0, f.speed, f.speed > 0.0);
    let t = f.time * sp;

    // --- sky: deep night blue, a breath of violet at the horizon
    let gy = clamp(w.y / 270.0, 0.0, 1.0);
    var col = mix(hex(0x060b1e), hex(0x10204a), smoothstep(0.0, 0.75, gy));
    col = mix(col, hex(0x2c3870), smoothstep(0.6, 1.0, gy));
    col += vec3<f32>(0.03, 0.01, 0.05) * smoothstep(0.75, 1.0, gy);

    // stars
    let sc = 13.0;
    let sq = w / sc;
    let sci = floor(sq);
    let sh = hash(sci + 41.0);
    if (sh > 0.78) {
        let so = vec2<f32>(0.2 + 0.6 * hash(sci + 5.0), 0.2 + 0.6 * hash(sci + 9.0));
        let sd = length((sq - sci - so) * sc);
        let tw = 0.65 + 0.35 * sin(t * (0.6 + hash(sci + 2.0) * 0.9) + sh * 40.0);
        let sb = (0.25 + 0.75 * hash(sci + 17.0)) * tw * (1.0 - smoothstep(170.0, 250.0, w.y));
        col += vec3<f32>(0.85, 0.9, 1.0) * clamp(1.1 - sd, 0.0, 1.0) * sb * 0.8;
    }

    // --- the first star (pierwsza gwiazdka): a warm-gold core, four long rays (the lower one the
    // longest), four short diagonals, a soft halo, and a faint beam down to the church's steeple
    let st = vec2<f32>(269.0, 125.0);
    let sv = w - st;
    let sr = length(sv);
    let breath = 0.88 + 0.12 * sin(t * 0.9);
    let sax = abs(sv.x);
    let say = abs(sv.y);
    let len_v = select(13.0, 36.0, sv.y > 0.0);
    let fv = clamp(1.0 - say / len_v, 0.0, 1.0);
    let fh_ray = clamp(1.0 - sax / 15.0, 0.0, 1.0);
    let rays = exp(-sax * 1.2) * fv * fv + exp(-say * 1.2) * fh_ray * fh_ray;
    let dg = vec2<f32>(sv.x + sv.y, sv.x - sv.y) * 0.7071;
    let fd1 = clamp(1.0 - abs(dg.y) / 8.5, 0.0, 1.0);
    let fd2 = clamp(1.0 - abs(dg.x) / 8.5, 0.0, 1.0);
    let rays_d = (exp(-abs(dg.x) * 1.8) * fd1 * fd1 + exp(-abs(dg.y) * 1.8) * fd2 * fd2) * 0.45;
    let core = aa(sr - 2.0);
    let halo = exp(-sr * sr / 300.0) * 0.36;
    let beam = exp(-sax * 0.7) * smoothstep(6.0, 30.0, sv.y) * (1.0 - smoothstep(60.0, 88.0, sv.y)) * 0.07;
    let star_l = (core + glow(sr - 1.0, 2.2) * 0.6 + halo + rays * 1.25 + rays_d) * breath + beam;
    col += mix(hex(0xffcf7a), hex(0xfff3d8), clamp(core + rays * 0.3, 0.0, 1.0)) * star_l;

    // --- the far hill with its forest line
    let fh = far_hill(w.x);
    let fx = w.x / 5.0;
    let fci = floor(fx);
    let ft = 4.0 + 7.0 * hash(vec2<f32>(fci, 2.0)) * smoothstep(0.25, 0.6, vnoise(vec2<f32>(w.x * 0.02, 1.0)));
    let fu = abs(fract(fx) - 0.5) * 5.0;
    let forest_top = fh + 2.0 - ft * (1.0 - fu / 2.6);
    let in_forest = aa(forest_top - w.y) * step(w.y, fh + 6.0);
    let hill_a = aa(fh - w.y);
    let hill_col = mix(hex(0x313f74), hex(0x1f2a50), smoothstep(fh, fh + 50.0, w.y)) + vec3<f32>(0.02) * (vnoise(w * vec2<f32>(0.06, 0.2)) - 0.5);
    col = mix(col, hill_col, hill_a);
    col = mix(col, hex(0x141b36), in_forest * 0.9);

    // --- the village on the far slope: gabled houses with snow on their roofs, a church whose
    // steeple points up at the star, a few small warm windows (no glare)
    let vill = smoothstep(150.0, 190.0, w.x) * (1.0 - smoothstep(320.0, 350.0, w.x));
    col += hex(0xff9a40) * vill * exp(-abs(w.y - fh - 8.0) / 16.0) * 0.05;
    if (w.x > 186.0 && w.x < 330.0 && w.y > fh - 40.0 && w.y < fh + 24.0) {
        var hd = 1e9;
        var hsnow = 0.0;
        var hwin = 0.0;
        for (var i = 0; i < 7; i++) {
            let hs = house_at(i);
            let hq = w - vec2<f32>(hs.x, 0.0);
            if (abs(hq.x) > hs.y + 2.5) { continue; }
            let base = far_hill(hs.x) + hs.w;
            let eave = base - hs.z;
            let rh = hs.y * 0.85;
            let apex = eave - rh;
            let slope_k = rh / (hs.y + 1.5);
            let nrm = sqrt(1.0 + slope_k * slope_k);
            let roof_top = (apex + abs(hq.x) * slope_k - w.y) / nrm;
            let roof = max(roof_top, max(w.y - eave, abs(hq.x) - hs.y - 1.5));
            let walls = max(abs(hq.x) - hs.y, max(eave - w.y, w.y - base - 3.0));
            let hdist = min(roof, walls);
            hd = min(hd, hdist);
            hsnow = max(hsnow, aa(roof) * clamp(roof_top + 1.8, 0.0, 1.0));
            let wy = eave + hs.z * 0.5;
            let wx = select(hs.y * 0.45, 0.0, hs.y < 6.5);
            let lit = step(0.3, hash(vec2<f32>(f32(i), floor(t / 53.0 + f32(i) * 0.37))));
            let win1 = aa(max(abs(hq.x - wx), abs(w.y - wy)) - 1.0);
            let win2 = aa(max(abs(hq.x + wx), abs(w.y - wy)) - 1.0) * step(6.5, hs.y);
            hwin = max(hwin, max(win1, win2 * hash(vec2<f32>(f32(i), 4.0)) ) * lit);
        }
        // the church: a nave, a square tower, a tall spire under the star
        let cb = far_hill(266.0) + 9.0;
        let cq = w - vec2<f32>(266.0, 0.0);
        let nave = max(abs(cq.x - 6.0) - 9.0, max(cb - 8.0 - w.y, w.y - cb - 3.0));
        let nroof_top = (cb - 14.0 + abs(cq.x - 6.0) * 0.6 - w.y) / 1.166;
        let nroof = max(nroof_top, max(w.y - cb + 8.0, abs(cq.x - 6.0) - 10.5));
        let tower = max(abs(cq.x) - 3.5, max(cb - 20.0 - w.y, w.y - cb - 3.0));
        let spire_top = (cb - 36.0 + abs(cq.x) * 3.6 - w.y) / 3.74;
        let spire = max(spire_top, max(w.y - cb + 19.0, abs(cq.x) - 4.5));
        let church = min(min(nave, nroof), min(tower, spire));
        hd = min(hd, church);
        hsnow = max(hsnow, aa(nroof) * clamp(nroof_top + 1.8, 0.0, 1.0));
        hsnow = max(hsnow, aa(spire) * clamp(spire_top + 1.2, 0.0, 1.0) * step(w.y, cb - 22.0) * 0.6);
        let cwin = aa(max(abs(cq.x) - 0.9, abs(w.y - cb + 13.0) - 2.0));
        let nwin = aa(max(abs(cq.x - 9.0) - 1.0, abs(w.y - cb + 3.5) - 1.0)) + aa(max(abs(cq.x - 13.5) - 1.0, abs(w.y - cb + 3.5) - 1.0));
        hwin = max(hwin, max(cwin, nwin));
        let ha = aa(hd);
        col = mix(col, hex(0x1a2142), ha);
        col = mix(col, mix(hex(0xb8c5e6), hex(0xdde6f7), 0.5) * 0.85, hsnow * ha);
        col = mix(col, hex(0xffb050) * 0.68, hwin * ha);
    }

    // --- the near slope: ink-blue night snow, our own window's light cast onto it
    let nh = near_slope(w.x);
    let slope_a = aa(nh - w.y);
    let depth = clamp((w.y - nh) / 170.0, 0.0, 1.0);
    var snow_col = mix(hex(0x2c3a6c), hex(0x1e2848), smoothstep(0.0, 0.7, depth));
    let rip = fbm_n(vec2<f32>(w.x * 0.03, w.y * 0.11), 3);
    snow_col *= 0.9 + 0.2 * rip;
    snow_col += hex(0x7f93cc) * clamp(1.0 - (w.y - nh) / 5.0, 0.0, 1.0) * 0.12;
    // three soft trapezoids of the window's light: wider and brighter nearer the house
    let zl = clamp((w.y - 322.0) / 158.0, 0.0, 1.0);
    let lhw = 11.0 + 25.0 * zl;
    let lsp = 50.0 + 86.0 * zl;
    let lsoft = 2.5 + 4.5 * zl;
    let lxc = w.x - 240.0;
    let lm = smoothstep(lsoft, -lsoft, abs(lxc) - lhw) + smoothstep(lsoft, -lsoft, abs(lxc + lsp) - lhw) * 0.85 + smoothstep(lsoft, -lsoft, abs(lxc - lsp) - lhw) * 0.85;
    let lfar = smoothstep(0.0, 0.22, zl);
    let lk = lm * lfar * (0.2 + 0.26 * zl) * (0.85 + 0.3 * rip);
    // the light lies on the snow as light (added, a little of the blue kept), not as a brown wash
    snow_col = snow_col * (1.0 - lk * 0.3) + hex(0xffb658) * lk * 0.74;
    let gq = floor(w / 3.0);
    let gh = hash(gq + 61.0);
    if (gh > 0.988) {
        let gt = pow(max(sin(t * (0.7 + gh * 3.0) + hash(gq) * 30.0), 0.0), 12.0);
        snow_col += vec3<f32>(0.75, 0.85, 1.0) * gt * 0.4 * (1.0 - depth * 0.5);
    }
    col = mix(col, snow_col, slope_a);

    // --- near spruces on the slope (x, height, half width); the one at x 116 is lit for Christmas
    var tree_a = 0.0;
    var tree_cap = 0.0;
    var tree_light = vec3<f32>(0.0);
    for (var i = 0; i < 7; i++) {
        var tp = vec3<f32>(40.0, 168.0, 38.0);
        if (i == 1) { tp = vec3<f32>(116.0, 118.0, 28.0); }
        if (i == 2) { tp = vec3<f32>(172.0, 70.0, 17.0); }
        if (i == 3) { tp = vec3<f32>(347.0, 92.0, 22.0); }
        if (i == 4) { tp = vec3<f32>(392.0, 140.0, 32.0); }
        if (i == 5) { tp = vec3<f32>(456.0, 178.0, 40.0); }
        if (i == 6) { tp = vec3<f32>(88.0, 64.0, 16.0); }
        let foot = vec2<f32>(tp.x, near_slope(tp.x) + 10.0 + tp.y * 0.03);
        let rel = w - foot;
        if (abs(rel.x) < tp.z + 6.0 && rel.y < 3.0 && rel.y > -tp.y - 9.0) {
            let seed = f32(i) * 3.7;
            let td = spruce_d(rel, tp.y, tp.z, seed);
            let ta = aa(td);
            let cap = ta * spruce_snow(rel, tp.y, tp.z, seed) * select(1.0, 0.7, i == 1);
            tree_cap = max(tree_cap * (1.0 - ta), cap);
            tree_a = max(tree_a, ta);
            if (i == 1) {
                // bulbs on three diagonal swags, each twinkling slowly
                for (var j = 0; j < 3; j++) {
                    let va = 0.17 + 0.22 * f32(j);
                    for (var b = 0; b < 4; b++) {
                        let sb = (f32(b) + 0.5) / 4.0;
                        let bv = va + 0.14 * sb;
                        let bhw = tp.z * (0.06 + 0.94 * (1.0 - bv)) * 0.72;
                        let bp = vec2<f32>((sb * 2.0 - 1.0) * bhw, -bv * tp.y + 2.0 * sin(sb * 3.14159));
                        let bd = length(rel - bp) - 1.5;
                        let bi = j * 4 + b;
                        var bc = hex(0xffc46a);
                        if (bi % 3 == 1) { bc = hex(0xff4a3a); }
                        if (bi % 3 == 2) { bc = hex(0xffe6c0); }
                        let fb = f32(bi);
                        let per = 2.4 + 2.2 * hash(vec2<f32>(fb, 3.0));
                        let lvl = 0.62 + 0.38 * sin(t * 6.2832 / per + hash(vec2<f32>(fb, 8.0)) * 6.28);
                        tree_light += bc * (aa(bd) * (0.65 + 0.35 * lvl) + glow(bd, 3.3) * 0.45 * lvl);
                    }
                }
                // a small gold star on the tip
                let tip = vec2<f32>(0.0, -tp.y - 2.5);
                let sd5 = sd_star5(vec2<f32>(rel.x - tip.x, tip.y - rel.y), 4.2, 0.45);
                tree_light += hex(0xffcf6a) * (aa(sd5) * 0.95 + glow(sd5, 2.5) * 0.25 * breath);
            }
        }
    }
    let tree_body = hex(0x0b1d1c) * (0.85 + 0.3 * vnoise(w * vec2<f32>(0.5, 0.25)));
    let tree_col = mix(tree_body, mix(hex(0x46527f), hex(0xa7b4dc), tree_cap), smoothstep(0.0, 0.85, tree_cap));
    col = mix(col, tree_col, tree_a);
    col += tree_light;

    // --- falling snow, three depths, all of it out in the yard: the deck's own snow layer is the
    // near snowfall, so the scene keeps only fine, sparse, distant flakes
    let s1 = snow_layer(w, t, 8.0, 8.0, 0.45, 1.0, 0.16, 1.0);
    let s2 = snow_layer(w, t, 16.0, 13.0, 0.7, 1.0, 0.16, 23.0);
    let s3 = snow_layer(w, t, 34.0, 20.0, 1.1, 1.4, 0.12, 57.0);
    col = mix(col, hex(0xa9b8e0), s1 * 0.35);
    col = mix(col, hex(0xc6d2f0), s2 * 0.5);
    col = mix(col, hex(0xdbe3f8), s3 * 0.5);

    // --- the press: a burst of gold and red tinsel from the pressed pane, drifting down with the snow
    let pr = f.aux[0];
    let age = (f.time - pr.z) * sp;
    var warm = 0.0;
    if (pr.z > 0.0 && age >= 0.0 && age < 5.0) {
        let o = world(pr.xy);
        var gl_g = 0.0;
        var gl_r = 0.0;
        for (var j = 0; j < 18; j++) {
            let fj = f32(j);
            let an = fj * 2.39996 + hash(vec2<f32>(fj, pr.z)) * 0.8;
            let v0 = 30.0 + 40.0 * hash(vec2<f32>(fj, 7.0 + pr.z));
            let dr = 2.4;
            let reach = v0 * (1.0 - exp(-age * dr)) / dr;
            let sway = sin(age * 1.6 + fj) * 4.0 * smoothstep(0.3, 1.5, age);
            let pos = o + vec2<f32>(cos(an), sin(an)) * reach + vec2<f32>(sway, 9.0 * age);
            let rel = w - pos;
            let dd = length(rel);
            let life = smoothstep(3.6, 1.6, age) * (0.7 + 0.3 * exp(-age * 1.5));
            let tw = 0.6 + 0.4 * sin(age * 7.0 + fj * 1.9);
            let cross_l = (exp(-abs(rel.x) * 1.6) * exp(-abs(rel.y) / 3.2) + exp(-abs(rel.y) * 1.6) * exp(-abs(rel.x) / 3.2)) * 0.4;
            let g = (clamp(1.6 - dd, 0.0, 1.0) + glow(dd - 1.0, 1.6) * 0.5 + cross_l * tw) * life * tw;
            if (j % 3 == 0) { gl_r += g; } else { gl_g += g; }
        }
        let burst = hex(0xffd88a) * gl_g + hex(0xff6a50) * gl_r;
        col += min(burst, vec3<f32>(0.6));
        let od = length(w - o);
        col += hex(0xffb35c) * glow(od, 26.0) * 0.26 * exp(-age * 1.8) * smoothstep(0.0, 0.08, age);
        warm = exp(-age * 0.6) * smoothstep(0.0, 0.12, age);
    }

    // --- the window: snow caught on the bottom of every pane, the room's light on the glass
    var bk = 0;
    var bd2 = -1e9;
    for (var k = 0; k < 15; k++) {
        let kd = key_inside(p, keys[k]);
        if (kd > bd2) { bd2 = kd; bk = k; }
    }
    let kr = keys[bk];
    let kh = hash(vec2<f32>(f32(bk), 5.0));
    let vr = view_rect(kr);
    let lv = vw - vr.xy;
    let pressed_here = select(0.0, 1.0, key_at(pr.xy) == bk) * warm;
    let side = max(min(lv.x, vr.z - lv.x), 0.0);
    let to_bot = max(vr.w - lv.y, 0.0);
    let on_pane = clamp(bd2 + 1.0, 0.0, 1.0);
    // the bank: snow heaped against the glass of the bottom panes only, one bank across the whole
    // window whose top dips in a soft curve in each pane and rises into mounds at the mullions
    let bottom_row = step(view_size().y - 14.0, vr.y + vr.w);
    let half_w = vr.z * 0.5;
    let sn = clamp(side / half_w, 0.0, 1.0);
    let cup = 1.0 - sn;
    let lump = vnoise(vec2<f32>(vw.x * 0.09, kh * 13.0));
    let bank_h = 5.0 + 8.0 * cup * cup * cup + 1.6 * (lump - 0.5) + 0.5 * sin(vw.x * 0.21 + kh * 9.0);
    let bank_d = bank_h - to_bot;
    let bank_a = clamp(bank_d * 0.6 + 0.5, 0.0, 1.0) * bottom_row;
    // lit along its crest, a cool blue body lower down, a little of the room's amber in it
    let crest = clamp(1.0 - bank_d / 3.2, 0.0, 1.0);
    let body = smoothstep(0.0, 12.0, bank_d);
    var bank_col = mix(hex(0xc3cfec), hex(0x8090c2), body * 0.75);
    bank_col = mix(bank_col, hex(0xe4eaf8), crest * crest * 0.6);
    bank_col += hex(0xffa850) * (0.05 + 0.05 * exp(-side / 10.0) + 0.18 * pressed_here) * (1.0 - body * 0.5);
    let bglint = hash(floor(vw * 0.5) + vec2<f32>(kh * 31.0, 3.0));
    if (bglint > 0.975) {
        bank_col += vec3<f32>(0.85, 0.9, 1.0) * pow(max(sin(t * (0.8 + bglint * 2.0) + bglint * 90.0), 0.0), 10.0) * 0.55;
    }
    // a faint blue shadow on the glass just above the crest
    let above = -bank_d;
    col *= 1.0 - 0.18 * exp(-max(above, 0.0) / 2.5) * step(0.0, above) * bottom_row * on_pane;
    col = mix(col, bank_col, bank_a * on_pane);
    // the warm reflection: thin along the pane's sides and bottom, strongest in the bottom corners
    let e = min(side, to_bot);
    let corner = exp(-length(vec2<f32>(side, to_bot)) / 12.0);
    let amber = exp(-e / 5.0) * 0.07 + corner * 0.1;
    col += mix(hex(0xffb060), hex(0xffc870), pressed_here) * amber * (1.0 + 2.2 * pressed_here) * on_pane;

    // --- the garland on the eaves: an evergreen bough with warm bulbs hanging into the top panes
    for (var k = 0; k < 15; k++) {
        let r = view_rect(keys[k]);
        if (r.y > 20.0) { continue; }
        let x0 = r.x - 11.0;
        let x1 = r.x + r.z + 11.0;
        if (vw.x < x0 || vw.x > x1 || vw.y > r.y + 40.0) { continue; }
        let u = (vw.x - x0) / (x1 - x0) * 2.0 - 1.0;
        let wire_y = r.y - 2.0 + 13.0 * (1.0 - u * u);
        let wd = vw.y - wire_y;
        let needle = abs(fract(vw.x * 0.55 + wd * 0.35) - 0.5);
        let thick = 2.1 + 0.9 * vnoise(vec2<f32>(vw.x * 0.35, f32(k) * 3.1)) + 0.7 * needle;
        let bough = aa(abs(wd) - thick);
        let tipl = smoothstep(0.55, 0.85, vnoise(vec2<f32>(vw.x * 0.6, wd * 0.6 + f32(k)))) * smoothstep(0.6, 1.0, abs(wd) / thick);
        col = mix(col, mix(hex(0x1f3a2a), hex(0x4a7a52), tipl), bough * 0.95);
        for (var b = 0; b < 5; b++) {
            let ub = -0.72 + f32(b) * 0.36;
            let bx = x0 + (ub + 1.0) * 0.5 * (x1 - x0);
            let by = r.y - 2.0 + 13.0 * (1.0 - ub * ub) + 5.2;
            let bq = (vw - vec2<f32>(bx, by)) / vec2<f32>(3.0, 4.0);
            let bdist = (length(bq) - 1.0) * 3.1;
            let bid = f32(k * 5 + b);
            let ci = (k + b) % 4;
            var bc = hex(0xffc46a);
            if (ci == 1) { bc = hex(0xff4a3a); }
            if (ci == 2) { bc = hex(0x3fd27a); }
            if (ci == 3) { bc = hex(0xffe9b8); }
            let ph = hash(vec2<f32>(bid, 9.0)) * 6.28;
            let lvl = 0.7 + 0.3 * sin(t * (0.45 + hash(vec2<f32>(bid, 1.0)) * 0.5) + ph);
            let cap = aa(max(abs(vw.x - bx) - 1.2, abs(vw.y - (by - 4.6)) - 1.2));
            col = mix(col, hex(0x2a2f38), cap);
            col = mix(col, bc * (0.5 + 0.6 * lvl), aa(bdist));
            // the halo dies out within a dozen pixels: an endless exp() tail summed over five bulbs
            // and cut by this box drew a pale band across the top panes (owner: "white strip")
            col += bc * glow(bdist, 3.5) * smoothstep(12.0, 2.0, bdist) * 0.5 * lvl;
            col += vec3<f32>(1.0) * aa(length(vw - vec2<f32>(bx - 0.9, by - 1.1)) - 0.8) * 0.35 * lvl;
        }
    }

    // keys with their own lighter colour stay keys
    let base = px(i32(id.x), i32(id.y)).rgb;
    col = mix(col, base, keep_bg(base));
    put(id.xy, col);
}
