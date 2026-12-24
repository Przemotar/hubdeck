const DEMO: bool = false;
// The glass organ from above: the pool of mercury with the tubes bent round its rim (see x-scene).
const PI16: f32 = 0.19634954;
const DEMO_AT: f32 = 0.0;
const BEAT: f32 = 0.508475;
const TAU: f32 = 6.283185;

// ---- the music -------------------------------------------------------------------------------
// how loud the pretended song is: 0 quiet, .55 a verse, 1 the chorus, round in 12 s
fn song() -> f32 {
    let s = fract((f.time + DEMO_AT) / 12.0) * 12.0;
    return 0.55 * smoothstep(3.7, 4.3, s) + 0.45 * smoothstep(7.8, 8.2, s) - smoothstep(11.6, 12.0, s);
}
// x: 1 while music is heard, y: seconds since the last beat
fn beat() -> vec2<f32> {
    if (DEMO) { return vec2<f32>(smoothstep(0.02, 0.3, song()), fract((f.time + DEMO_AT) / BEAT) * BEAT); }
    return vec2<f32>(f.aux[8].x, max(f.aux[8].y, 0.0));
}
fn band(i: i32) -> f32 {
    if (!DEMO) { return clamp(f.aux[4 + i / 4][i % 4], 0.0, 1.0); }
    let g = song();
    let n = fract((f.time + DEMO_AT) / (BEAT * 32.0)) * 64.0; // eighths, a phrase of eight bars
    let e = floor(n);
    let a = (n - e) * BEAT * 0.5;
    let x = f32(i);
    let since = fract(n * 0.5) * BEAT;
    let env = smoothstep(0.0, 0.03, a);
    let kick = exp(-since * 7.0) * exp(-x * x * 0.22);
    let bn = 1.5 + 2.0 * hash(vec2<f32>(floor(e * 0.5), 3.0));
    let bass = exp(-(x - bn) * (x - bn) * 0.45) * env * exp(-a * 3.0) * 0.8;
    let m1 = 5.0 + 5.5 * hash(vec2<f32>(e, 11.0));
    let m2 = 6.0 + 5.0 * hash(vec2<f32>(floor(e / 4.0), 17.0));
    let mel = exp(-(x - m1) * (x - m1) * 0.35) * env * exp(-a * 4.0) * 0.85 + exp(-(x - m2) * (x - m2) * 0.3) * 0.5;
    let hat = smoothstep(9.5, 13.0, x) * env * exp(-a * 11.0) * (0.5 + 0.5 * hash(vec2<f32>(e, x)));
    let bed = 0.32 - 0.012 * x + 0.1 * hash(vec2<f32>(x, e));
    return clamp(g * (bed * g * 1.4 + 0.75 * kick + 0.65 * bass + 0.72 * mel + 0.75 * hat), 0.0, 1.0);
}
// the same, eased from frame to frame: up fast, down slowly. The layer's own numbers stay in `next`
// from one frame to the next (`now` and `f.dt` are always 0 here), so they are kept there in two banks
// with the time of each: a frame reads the newer bank older than itself and writes the other, so no
// pixel reads what is just being written. Without a fresh bank the raw bands are used.
// In a bank: 0..15 the bands, 16 whether music is heard, 17 its time, 18 the mark.
const MARK: f32 = 53.75;
const HOME: i32 = 64;
var<private> bank: i32;     // the bank to read, -1: none
var<private> other: i32;    // the bank to write
fn age_of(b: i32) -> f32 {
    let age = f.time - next[b + 17];
    return select(99.0, age, next[b + 18] == MARK && age > 0.0 && age < 0.5);
}
fn find_bank() {
    let a0 = age_of(HOME);
    let a1 = age_of(HOME + 24);
    let first_newer = a0 <= a1;
    bank = select(HOME + 24, HOME, first_newer);
    other = select(HOME, HOME + 24, first_newer);
    if (min(a0, a1) > 1.0) { bank = -1; }
}
fn soft(i: i32) -> f32 {
    if (bank >= 0) { return clamp(next[bank + i], 0.0, 1.0); }
    return band(i);
}
fn hears(raw: f32) -> f32 {
    if (bank >= 0) { return clamp(next[bank + 16], 0.0, 1.0); }
    return raw;
}
// a beat's blow: quick, but no step
fn blow(since: f32, k: f32) -> f32 { return smoothstep(0.0, 0.05, since) * exp(-since * k); }
fn remember(id: vec2<u32>) {
    find_bank();
    if (id.y != 0u || id.x > 18u) { return; }
    let i = i32(id.x);
    if (i == 18) { next[other + 18] = MARK; return; }
    if (i == 17) { next[other + 17] = f.time; return; }
    var raw = 0.0;
    if (i == 16) { raw = clamp(beat().x, 0.0, 1.0); } else { raw = band(i); }
    var old = raw;
    var dt = 0.0;
    if (bank >= 0) { old = clamp(next[bank + i], 0.0, 1.0); dt = f.time - next[bank + 17]; }
    let k = select(select(4.0, 18.0, raw > old), 3.0, i == 16);
    next[other + i] = old + (raw - old) * (1.0 - exp(-clamp(dt, 0.0, 0.2) * k));
}

// ---- helpers ---------------------------------------------------------------------------------
fn ph(rate: f32) -> f32 { return TAU * fract(f.time * rate); }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn bell(x: f32) -> f32 { return exp(-x * x); }
fn gas(h: f32) -> vec3<f32> {
    let a = mix(vec3<f32>(0.08, 0.27, 1.0), vec3<f32>(0.80, 0.19, 0.46), smoothstep(0.16, 0.44, h));
    return mix(a, vec3<f32>(1.0, 0.285, 0.06), smoothstep(0.34, 0.62, h));
}
var<private> M: vec4<f32>; // bass, highs, kick, seconds since the beat
var<private> heard: f32;
var<private> press_t: f32;

// Looking down into the mercury: round it a ring of glass, and from the ring sixteen bulbs on each
// side reach in, the bass at the bottom, the highs at the top.
fn bulb(u: f32, wide: f32) -> f32 {
    let q = (u - 12.0) / 9.6;
    let n = 2.7 * (1.0 - smoothstep(3.0, 12.0, u));
    return sqrt(max(wide * wide * (1.0 - q * q), 0.0) + n * n + 0.01);
}
fn shade(v: vec2<f32>) -> vec3<f32> {
    let r0 = max(length(v), 0.01);
    let th = atan2(abs(v.x), v.y);            // 0 at the bottom .. pi at the top
    // the mercury's rings: a beat's, a press's, a slow one
    let shore = 82.0;
    var r = r0;
    var slope = 0.0;
    if (r0 < shore) {
        slope = 0.30 * sin(r0 * 0.16 - ph(0.23) + 0.6 * sin(th * 3.0 + ph(0.11)) * sat(r0 / 30.0)) + 0.18 * sin(v.x * 0.07 + v.y * 0.05 + ph(0.17));
        slope += 1.1 * M.z * sin((r0 - M.w * 150.0) * 0.30) * bell((r0 - M.w * 150.0) / 20.0);
        slope += 1.6 * press_wave(r0);
        r = shore + (shore - r0) * 1.35 + slope * 3.0;     // what it mirrors
    }
    let seg = PI16;
    let i = clamp(floor(th / seg), 0.0, 15.0);
    let da = th - (i + 0.5) * seg;
    let lat = sin(da) * r;                    // across the bulb
    let sx = select(-1.0, 1.0, v.x >= 0.0);
    let br = 0.24 + 0.07 * sin(ph(0.071) + i * 1.3 + sx * 0.4) + 0.05 * sin(ph(0.117) - i * 2.1 + sx);
    let sweep = press_rim(th, sx);
    let lev = sat(br * (1.0 - 0.5 * heard) + soft(i32(i)) * 1.02 + sweep * 0.6);

    var col = vec3<f32>(0.015, 0.014, 0.027);
    let u = 105.5 - r;                        // from the ring inward
    let len = 21.5;
    // the bulb: a neck at the ring, then blown round
    let e = u / len;
    let wide = min(r * seg * 0.5 - 0.8, 7.7);
    let R = bulb(u, wide);
    let dR = clamp(bulb(u + 0.5, wide) - bulb(u - 0.5, wide), -3.0, 3.0);
    let edge = (abs(lat) - R) / sqrt(1.0 + dR * dR);
    let w = 0.16;
    let on = 1.0 - smoothstep(lev - w, lev + w, e);
    let head = bell((e - lev + 0.06) / (w * 1.3));
    let flow = 0.5 + 0.3 * sin(u * 0.22 - ph(0.31) + i * 2.0 + sx) + 0.2 * sin(ph(0.19) + i * 1.1);
    let light = on * (0.45 + 0.7 * lev) + 0.6 * head * (0.2 + lev) + 0.17 + 0.24 * flow * flow + sweep * 0.7;
    let tone = sat((lev * 1.15 + 0.5 * (e - lev) + 0.4 * head * smoothstep(0.1, 0.4, lev)) * on + sweep * 0.5);
    let hue = gas(tone);

    // light on the lacquer between, and the halo
    col += hue * light * 0.22 * exp(-max(edge, 0.0) / 4.0) * smoothstep(50.0, 86.0, r0);
    if (edge < 1.0 && u > -2.0 && u < len + 1.0) {
        let s = clamp(lat / R, -0.985, 0.985);
        let nz = sqrt(1.0 - s * s);
        let rd = vec2<f32>(v.x, v.y) / r0;
        let tn = vec2<f32>(rd.y, -rd.x) * sx;
        let N = normalize(vec3<f32>(tn * s + rd * dR, nz));
        let tight = 1.0 - smoothstep(0.0, 8.0, u);
        var g = col * 0.6 + hue * light * sqrt(max(1.0 - s * s * 1.2, 0.0)) * (0.95 + 0.15 * tight);
        g += (hue * 0.6 + mix(vec3<f32>(0.14, 0.34, 0.55), vec3<f32>(0.46, 0.34, 0.22), smoothstep(0.2, 0.5, tone))) * light * light * bell(lat / 1.7) * (0.15 + 0.35 * tight + 0.5 * head);
        let as_ = abs(s);
        g *= 1.0 - 0.55 * smoothstep(0.66, 0.82, as_) * (1.0 - smoothstep(0.86, 0.97, as_));
        g += pow(1.0 - nz, 2.5) * (vec3<f32>(0.12, 0.15, 0.26) + hue * light * 0.6);
        g += vec3<f32>(0.62, 0.72, 1.0) * bell((dot(N.xy, vec2<f32>(-0.64, -0.77)) - 0.60) / 0.10) * smoothstep(0.55, 0.0, abs(dot(N.xy, vec2<f32>(-0.77, 0.64)))) * (0.62 + 1.2 * M.y * smoothstep(8.0, 14.0, i));
        g += vec3<f32>(1.0, 0.66, 0.42) * bell((dot(N.xy, vec2<f32>(0.64, 0.77)) - 0.74) / 0.08) * 0.26;
        col = mix(col, g, sat(0.5 - edge));
    }

    // the ring of glass they grow from: cups of light drift round it
    if (r0 > 102.0) {
        let RR = 5.7;
        let s = clamp((r0 - 110.0) / RR, -0.985, 0.985);
        let nz = sqrt(1.0 - s * s);
        let z = fract(atan2(v.y, v.x) / TAU * 96.0 + s * s * 0.3 - fract(f.time * 0.22));
        let at = clamp(th / seg - 0.5, 0.0, 15.0);
        let l0 = i32(floor(at));
        let rl = 0.17 + 0.06 * sin(th * 2.0 + ph(0.071)) + mix(soft(l0), soft(min(l0 + 1, 15)), at - floor(at));
        let cup = smoothstep(0.0, 0.25, z) * (1.0 - smoothstep(0.35, 0.9, z));
        let li = 0.24 + 0.16 * sin(th * 3.0 - ph(0.13)) + 0.75 * rl + 0.35 * M.z * exp(-th * 0.7) + sweep;
        let h2 = gas(sat(rl + sweep * 0.5));
        let rd = v / r0;
        var g = vec3<f32>(0.012, 0.013, 0.025) + h2 * li * sqrt(max(1.0 - s * s * 1.4, 0.0)) * (0.16 + 0.85 * cup);
        g *= 1.0 - 0.6 * smoothstep(0.66, 0.82, abs(s)) * (1.0 - smoothstep(0.86, 0.97, abs(s)));
        g += pow(1.0 - nz, 2.5) * (vec3<f32>(0.12, 0.15, 0.26) + h2 * li * 0.6);
        let N = rd * s;
        g += vec3<f32>(0.62, 0.72, 1.0) * bell((N.x * 0.7 + N.y * 0.7 + 0.5) / 0.14) * 0.5 * smoothstep(0.2, 0.9, abs(dot(rd, vec2<f32>(0.707, 0.707))));
        col = mix(col, g, sat(0.5 - (abs(r0 - 110.0) - RR)));
    }
    // the bezel: turned brass
    if (r0 > 115.0) {
        let s = (r0 - 118.0) / 2.4;
        let an = atan2(v.y, v.x);
        let sh = 0.16 + 0.8 * pow(abs(cos(an - 0.75)), 12.0) + 0.3 * pow(abs(cos(an + 0.6)), 20.0);
        var b = vec3<f32>(0.85, 0.52, 0.21) * sh * (0.35 + 0.65 * bell((s + 0.25) / 0.45)) + gas(lev) * 0.14 * smoothstep(0.0, -1.0, s);
        b *= 0.75 + 0.25 * smoothstep(-0.5, 0.2, sin(an * 180.0)) * smoothstep(0.1, 0.4, s) + 0.25 * step(s, 0.1);
        col = mix(col, b, sat(r0 - 115.3));
    }
    // the mercury
    if (r0 < shore + 1.0) {
        let near = smoothstep(58.0, 82.0, r0) * mix(0.30, 1.0, smoothstep(24.0, 56.0, abs(v.y))) / (1.0 + 1.6 * lev);
        var m = col * (0.03 + 0.62 * near) + vec3<f32>(0.010, 0.011, 0.022);
        m += vec3<f32>(0.40, 0.46, 0.72) * pow(sat(slope * 0.5 + 0.30), 3.0) * (0.12 + 0.26 * near);
        m += gas(0.05 + M.x * 0.8) * (0.035 + 0.10 * M.x + 0.05 * M.z) * (0.4 + 0.6 * smoothstep(-70.0, 70.0, v.y)) * (1.0 + 0.5 * slope);
        // the lamp of the room lies long and soft on the liquid
        let lie = v.y * 0.80 + v.x * 0.36 + slope * 9.0 + 26.0;
        m += vec3<f32>(0.10, 0.14, 0.27) * (bell(lie / 24.0) * 0.34 + bell((lie - 62.0) / 17.0) * 0.20) * smoothstep(shore, 40.0, r0);
        col = mix(col, m, sat(shore + 0.5 - r0));
    }
    col += (gas(0.1 + lev * 0.8) * (0.10 + 0.35 * lev) + 0.02) * exp(-abs(r0 - shore) / 1.1);
    return col * sat(120.4 - r0);
}
// a press on the keys comes over from the left: a ring in the mercury and a light round the rim
fn press_wave(r: f32) -> f32 {
    if (press_t < 0.0 || press_t > 2.2) { return 0.0; }
    let c = 82.0 - press_t * 70.0;
    return sin((r - c) * 0.30) * bell((r - c) / 16.0) * (1.0 - smoothstep(0.9, 2.2, press_t));
}
fn press_rim(th: f32, sx: f32) -> f32 {
    if (press_t < 0.0 || press_t > 2.2) { return 0.0; }
    // how far round from the left-hand side
    let from_left = select(1.5708 + min(th, 3.14159 - th), abs(th - 1.5708), sx < 0.0);
    return bell((from_left - press_t * 3.4) / 0.42) * (1.0 - smoothstep(0.7, 1.5, press_t)) * 1.2;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    remember(id.xy);
    let v = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    if (dot(v, v) > 14900.0) { put(id.xy, vec3<f32>(0.0)); return; }
    let bt = beat();
    heard = hears(bt.x);
    M = vec4<f32>(max(soft(0), max(soft(1), soft(2) * 0.8)), max(soft(12), max(soft(13), soft(14))), heard * blow(bt.y, 4.0), min(bt.y, 8.0));
    press_t = -1.0;
    for (var k = 0; k < 4; k++) {
        let t = f.time - f.aux[k].z - 0.30;
        if (f.aux[k].w > 0.5 && t > 0.0 && t < 2.2 && (press_t < 0.0 || t < press_t)) { press_t = t; }
    }
    var col = vec3<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let o = vec2<f32>(select(-0.125, 0.125, i == 1 || i == 2) + select(-0.25, 0.25, i > 1), select(-0.25, 0.25, i == 1 || i == 3) + select(-0.125, 0.125, i > 1));
        col += vec3<f32>(1.0) - exp(-shade(v + o) * (1.55 - 0.24 * heard));
    }
    put(id.xy, col * 0.25);
}
