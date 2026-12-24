// The First Star on the round dial: the little round window in the cottage's gable. A wreath of spruce
// hangs round it with the garland's lamps in it; frost has grown in from the frame; behind the glass the
// first star makes its slow way over the same mountains, and the village lies small at the bottom.
// A circle of radius 120 round pixel (240,136), always upright; the middle is kept for the content.
const TAU: f32 = 6.2831853;

fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn soft(d: f32, w: f32) -> f32 { return 1.0 - smoothstep(-w, w, d); }
fn sq(x: f32) -> f32 { return x * x; }
fn upto(n: i32) -> i32 { return min(n, i32(f.size.x)); }
fn hex(v: u32) -> vec3<f32> {
    return vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}
// a slow sine of period `per` seconds; the phase is wrapped before it is multiplied
fn osc(per: f32, ph: f32) -> f32 { return sin(TAU * (fract(f.time / per) + ph)); }
// the shortest way round from angle b to angle a
fn turn(a: f32, b: f32) -> f32 { return (fract((a - b) / TAU + 0.5) - 0.5) * TAU; }

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let q = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    let r = length(q);
    if (r > 122.0) { put(id.xy, vec3<f32>(0.0)); return; }
    let n = q / max(r, 0.01);
    let ang = atan2(q.x, -q.y);                 // 0 at the top, clockwise

    // a press on the keys: a warm wave up both sides of the wreath from below, the star flares, snow falls
    var wave = 0.0;
    var flare = 0.0;
    var fall = 0.0;
    var fallen = 0.0;
    for (var k = 0; k < upto(4); k++) {
        let a = f.aux[k];
        let t = f.time - a.z - 0.15;
        if (a.w < 0.5 || t < 0.0 || t > 5.0) { continue; }
        let way = 3.14159 - abs(ang);           // from the bottom, round either side
        wave = max(wave, exp(-sq((way - t * 2.5) / 0.42)) * (1.0 - smoothstep(1.3, 1.8, t)) + 0.35 * smoothstep(0.0, 0.3, t * 2.5 - way) * exp(-max(t - way / 2.5, 0.0) * 1.3));
        flare = max(flare, smoothstep(0.9, 1.4, t) * (1.0 - smoothstep(1.6, 3.8, t)));
        fall = max(fall, smoothstep(0.1, 0.5, t) * (1.0 - smoothstep(1.4, 3.2, t)));
        fallen = t;
    }

    // --- the night behind the glass
    let y = q.y;
    var col = mix(hex(0x050918), hex(0x0c1738), smoothstep(-90.0, 20.0, y));
    col = mix(col, hex(0x26305f), smoothstep(8.0, 66.0, y));
    let dusk = exp(-sq((q.x + 6.0) / 62.0));
    col = mix(col, hex(0x7c4c66), smoothstep(26.0, 70.0, y) * 0.38 * dusk);
    let band = exp(-sq((q.x * 0.55 + q.y * 0.83 + 14.0) / 30.0));
    let dust = vnoise(vec2<f32>(q.x * 0.83 - q.y * 0.55, q.x * 0.55 + q.y * 0.83) * vec2<f32>(0.022, 0.060) + 5.0) * 0.6 + vnoise(vec2<f32>(q.x * 0.83 - q.y * 0.55, q.x * 0.55 + q.y * 0.83) * vec2<f32>(0.055, 0.13) + 9.0) * 0.4;
    col += (hex(0x24386e) * band * smoothstep(0.22, 0.90, dust) * 0.50 + hex(0x3a2a55) * 0.20 * band * dust) * (1.0 - smoothstep(20.0, 56.0, y));
    let sg = q / 12.0;
    let sc = floor(sg);
    let sh = hash(sc + 40.0);
    if (sh > 0.62) {
        let o = vec2<f32>(0.2 + 0.6 * hash(sc + 5.0), 0.2 + 0.6 * hash(sc + 9.0));
        let d = length((sg - sc - o) * 12.0);
        let m = hash(sc + 17.0);
        col += vec3<f32>(0.80, 0.88, 1.0) * clamp(1.1 - d, 0.0, 1.0) * (0.16 + 0.62 * m * m) * (0.70 + 0.30 * osc(2.6 + 4.0 * m, sh * 9.0)) * (1.0 - smoothstep(20.0, 50.0, y));
    }

    // --- the star: from the left to the right over the upper arc and back, twenty minutes a way
    let sa = 0.72 * osc(2400.0, 0.06) + 0.012 * osc(31.0, 0.0);
    let sp = vec2<f32>(sin(sa) * 70.0, -cos(sa) * 69.0);
    let sv = q - sp;
    let sr = length(sv);
    if (sr < 74.0) {
        let br = 0.92 + 0.08 * osc(7.3, 0.0) + 0.35 * flare;
        let a = atan2(sv.y, sv.x);
        let lv = select(16.0, 25.0, sv.y > 0.0) * (1.0 + 0.10 * osc(5.1, 0.2) + 0.30 * flare);
        let lh = 17.0 * (1.0 + 0.12 * osc(6.3, 0.6) + 0.35 * flare);
        let rv = sq(clamp(1.0 - abs(sv.y) / lv, 0.0, 1.0));
        let rh = sq(clamp(1.0 - abs(sv.x) / lh, 0.0, 1.0));
        var ray = exp(-abs(sv.x) / (0.35 + 1.2 * rv)) * rv + exp(-abs(sv.y) / (0.35 + 1.1 * rh)) * rh;
        let dq = abs(vec2<f32>(sv.x + sv.y, sv.x - sv.y)) * 0.7071;
        ray += 0.5 * (exp(-dq.y / 0.9) * sq(clamp(1.0 - dq.x / 9.0, 0.0, 1.0)) + exp(-dq.x / 0.9) * sq(clamp(1.0 - dq.y / 9.0, 0.0, 1.0)));
        let fan = 0.5 + 0.28 * sin(a * 7.0 + TAU * fract(f.time / 97.0)) + 0.22 * sin(a * 11.0 - TAU * fract(f.time / 71.0));
        let halo = exp(-sr / 9.0) * (0.36 + 0.40 * fan) + exp(-sr / 22.0) * 0.10 * (0.6 + 0.8 * fan);
        let ring = exp(-sq((sr - 20.0 - 1.2 * osc(9.7, 0.3) - 12.0 * flare) / 2.2)) * (0.05 + 0.12 * flare) * (0.55 + 0.9 * fan);
        let edge = 1.0 - smoothstep(46.0, 74.0, sr);
        col += (hex(0xffc774) * halo * br * 0.66 + hex(0xdfd0bf) * ring * 0.7) * edge;
        col += hex(0xfff0cf) * min(ray * 1.1 * br + 1.5 * exp(-sq(sr / 2.4)), 1.4);
    }

    // --- mountains and the village at the bottom of the window
    if (y > 34.0) {
        let jag = 5.0 * (vnoise(vec2<f32>(q.x * 0.11, 2.0)) - 0.5) + 2.6 * (vnoise(vec2<f32>(q.x * 0.31, 8.0)) - 0.5);
        let m1 = min(53.0 + abs(q.x + 50.0) * 0.66, 50.0 + abs(q.x - 57.0) * 0.72) + jag;
        let m2 = min(61.0 + abs(q.x + 22.0) * 0.52, 62.0 + abs(q.x - 27.0) * 0.50) + jag * 0.8;
        let front = y > m2;
        let crest = select(m1, m2, front);
        let px0 = select(select(57.0, -50.0, q.x < 4.0), select(27.0, -22.0, q.x < 3.0), front);
        let dn = y - crest;
        let zig = q.x - px0 - 3.5 * (vnoise(vec2<f32>(y * 0.2, px0)) - 0.5) - 0.2 * dn;
        let rib = vnoise(vec2<f32>((q.x - sign(zig) * 0.6 * y) * 0.20, y * 0.04));
        let lit = clamp(smoothstep(1.6, -1.6, zig) * 0.60 + 0.5 * (rib - 0.4), 0.0, 1.0);
        var mc = mix(hex(0x1a2550), hex(0x5a679f), lit);
        mc = mix(mc, hex(0xb98088), 0.35 * dusk * lit * exp(-max(dn, 0.0) / 12.0));
        mc = mix(mc, hex(0x2e3870), smoothstep(2.0, 30.0, dn) * 0.8);
        col = mix(col, mc * 0.88, aa(min(m1, m2) - y));
        // the hill
        let hl = 76.0 + 2.5 * sin(q.x * 0.045 + 0.5) + 0.0009 * q.x * q.x;
        var hc = mix(hex(0x5b69a4), hex(0x26346a), smoothstep(-1.0, 20.0, y - hl + 7.0 * (vnoise(q * vec2<f32>(0.05, 0.18)) - 0.5)));
        let cv = q - vec2<f32>(-6.0, 82.0);
        hc += hex(0xff9444) * 0.42 * exp(-sq(cv.x / 34.0) - sq((cv.y - 2.0) / 5.0)) * (1.0 + 0.5 * wave);
        // small firs on its edge
        let gi = floor(q.x / 3.6);
        let ht = (3.5 + 5.5 * hash(vec2<f32>(gi, 3.0))) * step(17.0, abs(q.x + 5.0)) * step(0.3, hash(vec2<f32>(gi, 8.0)));
        let gu = abs(fract(q.x / 3.6) - 0.5) * 3.6;
        let fy = (hl + 1.5 - y) / max(ht, 0.1);
        col = mix(col, hex(0x101a38), aa(gu - 1.8 * (1.0 - fy) * (0.75 + 0.35 * fract(fy * 3.0))) * step(-0.1, fy) * step(0.5, ht));
        col = mix(col, hc * 0.86, aa(hl - y));
        // houses: a gable and a long roof under snow, windows lit
        var hs = array<vec4<f32>, 5>(vec4<f32>(-30.0, 84.0, 8.0, 1.0), vec4<f32>(-16.0, 81.5, 7.5, -1.0), vec4<f32>(26.0, 84.0, 8.5, -1.0), vec4<f32>(12.0, 86.5, 9.5, 1.0), vec4<f32>(-8.0, 88.0, 9.5, -1.0));
        for (var i = 0; i < upto(5); i++) {
            if (i == 2) {
                // the church
                let c = vec2<f32>(q.x - 1.0, 84.0 - y);
                let tower = max(abs(c.x) - 2.9, max(-c.y, c.y - 14.0));
                col = mix(col, mix(hex(0x4c4668), hex(0xc4946a), 0.15 + 0.6 * exp(-max(c.y, 0.0) / 8.0)) * (0.85 - 0.12 * c.x), aa(tower));
                col = mix(col, hex(0xffc268), aa(max(abs(c.x) - 0.85, abs(c.y - 9.6) - 1.9)));
                let s = clamp((c.y - 13.6) / 11.0, 0.0, 1.0);
                let sw = 3.6 * pow(1.0 - s, 1.2) + 0.25;
                col = mix(col, mix(hex(0xa3b3e2), hex(0x222c58), smoothstep(-0.6, 0.6, c.x + 0.2)), aa(max(abs(c.x) - sw, max(13.6 - c.y, c.y - 25.0))));
                col = mix(col, hex(0xe8c078), aa(min(max(abs(c.x) - 0.4, abs(c.y - 26.4) - 1.6), max(abs(c.x) - 1.2, abs(c.y - 26.8) - 0.4))));
            }
            let h = hs[i];
            let p = vec2<f32>((q.x - h.x) * h.w, h.y - y) / h.z;
            if (p.x < -1.9 || p.x > 0.8 || p.y < -0.2 || p.y > 1.6) { continue; }
            let e = 1.0 / h.z;
            let u = (-0.5 - p.x) / 1.1;
            let wall = max(max(-u, u - 1.0) * 1.1, max(-p.y, p.y - 0.62)) / e;
            let on = (0.95 + 0.05 * osc(9.0 + f32(i), f32(i) * 0.37)) * (1.0 + 0.5 * wave);
            let lamp = hex(0xffb653) * on;
            var wc = mix(hex(0x1b1424), hex(0x4a2c24), clamp(p.y * 1.4, 0.0, 1.0));
            wc = mix(wc, lamp, aa(max(abs((fract(u * 2.0) - 0.5) * 0.55) - 0.10, abs(p.y - 0.30) - 0.13) / e));
            col = mix(col, wc, aa(wall));
            let gy = 1.28 - abs(p.x) * 1.26;
            var gc = mix(hex(0x221620), hex(0x523026), clamp(p.y, 0.0, 1.0));
            gc = mix(gc, lamp, aa(min(max(abs(abs(p.x) - 0.24) - 0.10, abs(p.y - 0.30) - 0.13), max(abs(p.x) - 0.08, abs(p.y - 0.80) - 0.09)) / e));
            col = mix(col, gc, aa(max(max(abs(p.x) - 0.5, -p.y), (p.y - gy) * 0.62) / e));
            // the roof's long side leans from the ridge to the eaves
            let v = (1.32 - p.y) / 0.80;
            let rx = p.x + 0.60 * v;
            let roof = max(max(-v, v - 1.0) * 0.8, max(rx, -rx - 1.16) * 0.8) / e;
            col = mix(col, mix(hex(0x7d8ec4), hex(0x4b5a92), v) * (1.0 + 0.25 * smoothstep(0.8, 1.0, v)), aa(roof));
            col = mix(col, hex(0xb9c5ea), aa((abs(p.y - gy - 0.05) * 0.62 - 0.055) / e) * step(abs(p.x), 0.66));
        }
    }
    // the middle belongs to the digits: a little darker there, never empty
    let mid = soft(length(max(abs(q - vec2<f32>(0.0, 4.0)) - vec2<f32>(46.0, 16.0), vec2<f32>(0.0))) - 34.0, 18.0);
    col *= 1.0 - 0.45 * mid;

    // --- snow outside, two depths, rows wrapped every 64
    for (var l = 0; l < upto(2); l++) {
        let fl = f32(l);
        let cell = 11.0 + 11.0 * fl;
        let g = vec2<f32>(q.x / cell + 0.2 * sin(TAU * (fract(f.time / 11.0) + y * 0.006) + fl), y / cell - fract(f.time * (7.0 + 7.0 * fl) / (cell * 64.0)) * 64.0);
        let c = floor(g);
        let ic = vec2<f32>(c.x, c.y - 64.0 * floor(c.y / 64.0)) + 31.0 * fl;
        if (hash(ic) < 0.20) {
            let o = vec2<f32>(0.25 + 0.5 * hash(ic + 3.1), 0.25 + 0.5 * hash(ic + 7.3));
            col = mix(col, hex(0xc3cff0), clamp(1.0 + 0.5 * fl - length((g - c - o) * cell), 0.0, 1.0) * 0.42 * (1.0 - 0.55 * mid));
        }
    }

    // --- frost on the glass: feathers that grow inwards from the frame, thick in the lower corners
    let grow = 90.0 - r;
    if (grow < 40.0) {
        let bn = 13.0;
        let ba = ang / TAU * bn;
        var fr = 0.0;
        for (var k = 0; k < upto(2); k++) {
            let o = f32(k) * 0.5;
            let bi = floor(ba + o);
            let wi = bi - bn * floor(bi / bn);
            let h1 = hash(vec2<f32>(wi, 3.0 + o));
            let len = (9.0 + 17.0 * h1) * (0.72 + 0.42 * smoothstep(-0.2, 0.9, n.y));
            // along the feather's spine and across it, the spine a little curved
            let s = grow / len;
            let ac = turn(ang, (bi + 0.5 - o) / bn * TAU) * r + (h1 - 0.5) * 15.0 * s * s;
            let side = abs(ac);
            // barbs leave the spine at a slant, shorter to the tip
            let barb = fract((grow - side * 0.95) / 3.3 + h1 * 5.0);
            let wide = (1.0 - s) * (5.5 + 5.0 * h1);
            let b = exp(-sq((barb - 0.5) * 3.3 / 0.72)) * soft(side - wide, 0.9) * step(s, 1.0);
            let spine = exp(-sq(ac / 0.75)) * step(s, 1.0);
            fr = max(fr, max(spine * 0.95, b * 0.72) * (1.0 - 0.55 * s));
        }
        let rime = smoothstep(11.0, -2.0, grow - 7.0 * vnoise(vec2<f32>(n * 9.0 + 20.0))) * (0.45 + 0.55 * vnoise(q * 0.55));
        let ice = clamp(fr * 0.62 + rime * 0.50, 0.0, 0.85);
        let gem = hash(floor(q * 0.5) + 12.0);
        let spark = step(0.965, gem) * pow(max(osc(3.0 + 4.0 * gem, gem * 77.0), 0.0), 8.0) * step(0.12, ice);
        let warm = 0.16 + 0.30 * smoothstep(20.0, 0.0, grow) + 0.35 * wave;
        col = mix(col, mix(hex(0x9fb2e4), hex(0xffc58a), clamp(warm, 0.0, 0.7)), ice * 0.74);
        col += vec3<f32>(0.9, 0.95, 1.0) * spark * 0.7;
    }

    // --- the wreath: three rows of sprigs, each a stem with needles, lying the way it was bound
    let inner = 88.0;
    col *= 1.0 - 0.55 * smoothstep(inner - 9.0, inner + 4.0, r);
    var cover_w = 0.0;
    var wc = vec3<f32>(0.0);
    for (var k = 0; k < upto(6); k++) {
        let row = f32(k / 2);
        let odd = f32(k % 2) * 0.5;
        let cnt = 30.0;
        let rc = 114.0 - 8.0 * row;
        let a0 = ang / TAU * cnt + odd + row * 0.31;
        let i = floor(a0);
        let wi = i - cnt * floor(i / cnt) + 40.0 * f32(k);
        let h1 = hash(vec2<f32>(wi, 1.0));
        let h2 = hash(vec2<f32>(wi, 6.0));
        let ac = (i + 0.5 - odd - row * 0.31) / cnt * TAU;
        // the sprig's own frame: s along it (clockwise, leaning in or out), d across
        let ca = vec2<f32>(sin(ac), -cos(ac));
        let ta = vec2<f32>(cos(ac), sin(ac));
        let lean = (h2 - 0.5) * 1.1 + (row - 1.0) * -0.42 + 0.02 * osc(5.0 + 3.0 * h1, h2);
        let ax = ta * cos(lean) + ca * sin(lean);
        let rel = q - ca * (rc + 5.0 * (h1 - 0.5));
        let s = dot(rel, ax);
        let d = dot(rel, vec2<f32>(-ax.y, ax.x));
        let half_l = 14.0;
        let t = clamp((s + half_l) / (2.0 * half_l), 0.0, 1.0);
        let wide = 6.8 * sqrt(max(1.0 - t, 0.0)) * smoothstep(0.0, 0.12, t) + 0.5;
        let phase = (s - abs(d) * 1.05) / 3.3 + h1 * 7.0;
        let nd = abs(fract(phase) - 0.5) * 3.3 * 0.70;
        let nl = wide * (0.72 + 0.45 * hash(vec2<f32>(floor(phase), wi)));
        let needle = soft(nd - 0.55, 0.75) * aa(abs(d) - nl) * step(abs(s), half_l);
        let stem = aa(abs(d) - 0.7) * step(abs(s), half_l - 1.0);
        let body = max(max(needle, stem), 0.80 * soft(abs(d) - nl * 0.62, 1.0) * step(abs(s), half_l - 2.0));
        if (body <= 0.0) { continue; }
        // light from the lamps inside the wreath and from the sky above
        let face = 0.5 - 0.5 * dot(vec2<f32>(-ax.y, ax.x) * sign(d), vec2<f32>(0.35, 0.94));
        var gc = mix(hex(0x061611), hex(0x2c6b47), (0.18 + 0.52 * needle * (0.4 + 0.6 * t)) * (0.55 + 0.65 * face) * (0.70 + 0.15 * row));
        gc = mix(gc, hex(0x4a3524), stem * 0.6 * (1.0 - t));
        // snow stays on what looks up
        let load = vnoise(ca * 6.0 + 30.0 + row) + 0.45 * vnoise(q * 0.42);
        let snow = smoothstep(0.74, 1.02, load - 0.20 * n.y) * smoothstep(0.25, 0.75, face) * (0.55 + 0.45 * needle) * (1.0 - 0.75 * fall);
        gc = mix(gc, hex(0x9fafdc), snow * 0.80);
        wc = mix(wc * (1.0 - 0.30 * body), gc, body);
        cover_w = max(cover_w, body);
    }
    // --- the lamps in the wreath, glowing in turn; berries between them
    let lamps = 12.0;
    let lf = ang / TAU * lamps;
    let li = floor(lf);
    let lw = li - lamps * floor(li / lamps);
    let hh = hash(vec2<f32>(lw, 9.0));
    let la = (li + 0.5) / lamps * TAU;
    let ldir = vec2<f32>(sin(la), -cos(la));
    let rel = q - ldir * (101.5 + 3.0 * (hh - 0.5));
    // each hangs down a little, wherever it is on the wreath
    let tilt = 0.35 * ldir.x + 0.10 * osc(4.0 + 2.0 * hh, hh) + 0.35 * wave * sin(fallen * 7.0);
    let lq = vec2<f32>(rel.x * cos(tilt) + rel.y * sin(tilt), rel.y * cos(tilt) - rel.x * sin(tilt));
    var lc = hex(0xffb545);
    let wh = i32(lw) % 4;
    if (wh == 1) { lc = hex(0xff3b2c); }
    if (wh == 2) { lc = hex(0x35c46c); }
    if (wh == 3) { lc = hex(0xffdf9c); }
    // the light walks round the wreath once in 26 s, each lamp swells as it passes
    let walk = turn(la, TAU * fract(f.time / 26.0));
    let lvl = 0.78 + 0.22 * osc(3.4 + 3.0 * hh, hh * 7.0) + 0.55 * exp(-sq(walk / 0.55)) + 1.25 * wave;
    let by = lq.y + 5.0;
    let bt = clamp(by / 13.0, 0.0, 1.0);
    let bw = 5.0 * pow(max(sin(3.14159 * pow(bt, 0.70)), 0.0), 0.62) * (1.0 - 0.16 * bt);
    let bd = max((abs(lq.x) - bw) * 0.92, max(-by, by - 13.0));
    let shine = exp(-max(bd, 0.0) / 5.0) * (1.0 - smoothstep(9.0, 19.0, max(bd, 0.0))) * (1.0 - smoothstep(0.36, 0.5, abs(fract(lf) - 0.5)));
    wc += lc * min(wc, vec3<f32>(0.32)) * shine * lvl * 3.6 + lc * shine * lvl * 0.20;
    col = mix(col, wc, cover_w);
    col += lc * shine * lvl * 0.26 * (1.0 - cover_w);
    // berries: threes, wet and round
    for (var k = 0; k < upto(3); k++) {
        let fk = f32(k);
        let bf = ang / TAU * lamps + 0.5;
        let bi = floor(bf);
        let bw2 = bi - lamps * floor(bi / lamps);
        let hb = hash(vec2<f32>(bw2, 12.0));
        let ba = bi / lamps * TAU + (fk - 1.0) * (0.046 + 0.016 * hash(vec2<f32>(bw2, fk + 4.0))) + (hb - 0.5) * 0.12;
        let bc = vec2<f32>(sin(ba), -cos(ba)) * (103.0 + 3.4 * select(-1.0, 1.0, (k == 1) == (hb > 0.45)) + 9.0 * (hash(vec2<f32>(bw2, 2.0)) - 0.5) + 2.0 * (hash(vec2<f32>(bw2 + 30.0, fk)) - 0.5));
        let br = (q - bc) / (0.86 + 0.26 * hash(vec2<f32>(bw2 + 60.0, fk)));
        if (hash(vec2<f32>(bw2, 21.0)) < 0.34 || hash(vec2<f32>(bw2 + 9.0, fk)) < 0.16) { continue; }
        let bl = length(br);
        col *= 1.0 - 0.45 * soft(length(br - vec2<f32>(0.8, 1.6)) - 3.4, 1.4) * step(3.2, bl);
        let hi = exp(-dot(br - vec2<f32>(-1.1, -1.2), br - vec2<f32>(-1.1, -1.2)) / 0.8);
        let bs = clamp(0.62 - 0.12 * (br.x + br.y), 0.15, 1.0);
        col = mix(col, mix(hex(0x3c0610), hex(0xd6262c), bs) * (1.0 + 0.5 * wave) + vec3<f32>(1.0, 0.85, 0.8) * hi * 0.65, aa(bl - 3.2));
    }
    // the lamps themselves, over needles and berries
    let sock = max(abs(lq.x) - 2.2, max(-by - 4.0, by - 1.2));
    col = mix(col, mix(hex(0x161a1c), hex(0xa58550), exp(-sq((lq.x + 0.8) / 0.8)) * 0.8 + 0.2 * step(0.5, fract(by * 0.5))), aa(sock));
    let gx = lq.x / 5.0;
    var glass = lc * (0.48 + 0.40 * lvl) * (1.0 - 0.45 * gx * gx);
    glass += mix(lc, vec3<f32>(1.0, 0.94, 0.80), 0.62) * lvl * 0.72 * exp(-sq(lq.x / 2.4) - sq((by - 6.0) / 4.2));
    glass += vec3<f32>(1.0) * 0.60 * exp(-sq((lq.x + 2.3) / 0.85) - sq((by - 3.9) / 1.8));
    glass += lc * 0.30 * exp(-sq((lq.x - 2.7) / 0.9) - sq((by - 7.6) / 2.3));
    col = mix(col, glass, aa(bd));

    // --- snow shaken from the wreath by a press: a veil that slides down inside its upper edge
    if (fall > 0.0) {
        let sy = y - fallen * 24.0;
        let veil = smoothstep(0.50, 0.80, vnoise(vec2<f32>(q.x * 0.16, sy * 0.07)) * 0.6 + vnoise(vec2<f32>(q.x * 0.42, sy * 0.21 + 9.0)) * 0.4);
        col = mix(col, hex(0xdbe4fb), veil * fall * 0.16 * smoothstep(66.0, 100.0, r));
        let fg = vec2<f32>(q.x / 7.0, (y - fallen * 34.0) / 7.0);
        let fc = floor(fg);
        if (hash(fc + 3.0) < 0.22) {
            let o = vec2<f32>(0.3 + 0.4 * hash(fc + 1.0), 0.3 + 0.4 * hash(fc + 2.0));
            col = mix(col, hex(0xeef3ff), clamp(1.4 - length((fg - fc - o) * 7.0), 0.0, 1.0) * fall * 0.62 * smoothstep(56.0, 90.0, r));
        }
    }

    // the glass curves away at the very rim
    col *= 1.0 - 0.45 * smoothstep(108.0, 121.0, r);
    put(id.xy, col * aa(r - 120.0));
}
