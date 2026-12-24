const DEMO: bool = false;
// The glass organ. Five arches of blown discharge tubes, one round each column of keys, stand in a
// trough of mercury before a black lacquer wall. The gas in them is the music: each leg is filled
// from below by its bands, blue argon where it is low, coral neon where it is loud; every beat sends
// a pulse of light up all the glass and a ripple over the mercury; the highs glint on the bends.
// A press draws the plasma to the finger and sends a wave of sound out through the glass.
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
const MARK: f32 = 37.25;
const HOME: i32 = 0;
var<private> SHOWN: f32;     // 1 where the key shows an icon, a label or a picture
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
fn sdbox(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec2<f32>(r);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}
// the gas: 0 argon blue, 1 neon coral, through a short rose
fn gas(h: f32) -> vec3<f32> {
    let a = mix(vec3<f32>(0.08, 0.27, 1.0), vec3<f32>(0.80, 0.19, 0.46), smoothstep(0.16, 0.44, h));
    return mix(a, vec3<f32>(1.0, 0.285, 0.06), smoothstep(0.34, 0.62, h));
}
// one leg's gas at height e (0 the mercury, 1 the top of the arch): x light, y warmth. w softens.
fn fill(lev: f32, e: f32, w: f32) -> vec2<f32> {
    let on = 1.0 - smoothstep(lev - w, lev + w, e);
    let head = bell((e - lev + 0.04) / (w * 1.2));
    let warm = sat(lev * 1.15 + 1.0 * (e - lev) + 0.4 * head * smoothstep(0.1, 0.4, lev));
    return vec2<f32>(on * (0.40 + 0.65 * lev) + 0.6 * head * (0.2 + lev), warm * on);
}

var<private> levs: array<f32, 10>;
var<private> G: vec4<f32>;  // columns, half a window, the mercury's line, legs
var<private> pitch: vec2<f32>;
var<private> first: vec2<f32>;
var<private> tall: bool;
var<private> M: vec4<f32>;  // bass, highs, kick, seconds since the beat
var<private> heard: f32;

// the picture at p; ring: how much of a press's wave is here
fn shade(p: vec2<f32>, ring: f32) -> vec3<f32> {
    let pool = G.z;
    let depth = p.y - pool;
    var q = p;
    var slope = 0.0;
    if (depth > 0.0) {
        // the mercury: slow swells, near ones wide, far ones narrow; a beat pushes one forward
        let z = 34.0 / (depth + 6.0);
        slope = 0.55 * sin(p.x * 0.055 + z * 4.0 + ph(0.13)) + 0.35 * sin(p.x * 0.10 - z * 6.0 - ph(0.21)) + (0.22 + 0.55 * M.x + ring) * sin(z * 7.0 + ph(0.6)) + 1.3 * M.z * sin(z * 8.0 + M.w * 13.0);
        q = vec2<f32>(p.x + slope * (0.6 + depth * 0.13), pool - depth * 1.7 - slope * 1.6);
    }
    let k = clamp(round((q.x - first.x) / pitch.x), 0.0, G.x - 1.0);
    let x = q.x - first.x - k * pitch.x;
    let sx = select(-1.0, 1.0, x >= 0.0);
    let ax = abs(x);
    let a = G.y - select(7.2, 6.5, tall);
    let rc = 21.0;
    let yc = 6.3 + rc;
    let total = pool - yc + rc * 1.5708 + a - rc;
    let row = clamp(round((q.y - first.y) / pitch.y), 0.0, 4.0);
    let calm = mix(1.0, smoothstep(0.5, 19.0, sdbox(vec2<f32>(x, q.y - first.y - row * pitch.y), vec2<f32>(25.0), 9.0)), SHOWN);

    // ---- the wall: reeded black lacquer; each reed's left flank mirrors the glass on its left
    let ew = clamp((pool - q.y) / total, 0.0, 1.0);
    var from_l = vec3<f32>(0.0);
    var from_r = vec3<f32>(0.0);
    for (var j = 0; j < 4; j++) {
        let leg = k * 2.0 + f32(j) - 1.0;
        if (leg < 0.0 || leg > G.w - 1.0) { continue; }
        let col = floor(leg * 0.5);
        let lx = first.x + col * pitch.x + ((leg - col * 2.0) * 2.0 - 1.0) * a;
        let g = fill(levs[i32(leg)], ew, 0.15);
        let dx = (q.x - lx) / 11.0;
        let li = gas(g.y) * (g.x + 0.07) / (1.0 + dx * dx * 1.2);
        if (dx > 0.0) { from_l += li; } else { from_r += li; }
    }
    let reed = fract(x / 5.5 + 0.5) - 0.5;            // -.5 .. .5 across one reed
    let rn = reed * 2.0;
    let still = select(0.0, 1.0, depth > 0.0);
    let gro = max(smoothstep(0.5, 0.34, abs(reed)), still * 0.8);       // the dark groove between
    let lit = mix(from_l * smoothstep(0.35, -0.75, rn) + from_r * smoothstep(-0.35, 0.75, rn), (from_l + from_r) * 0.4, still);
    var col = vec3<f32>(0.016, 0.014, 0.027) * (0.45 + 0.75 * gro) + vec3<f32>(0.030, 0.034, 0.062) * bell((rn + 0.3) / 0.28) * (1.0 - still) * mix(0.45, 1.3, calm);
    col += lit * gro * mix(0.008, 0.48, calm) + (from_l + from_r) * 0.04 * calm;
    // the pilasters between the columns, edged with brass
    let gx = (ax - pitch.x * 0.5) / 9.5;
    if (abs(gx) < 1.0) {
        let fl = 0.5 + 0.5 * cos(gx * 9.42);
        col = vec3<f32>(0.014, 0.014, 0.026) * (0.5 + fl) + (from_l + from_r) * 0.10 * fl;
        col += (vec3<f32>(0.22, 0.14, 0.06) + (from_l + from_r) * 0.4) * smoothstep(0.84, 0.92, abs(gx));
    }

    // ---- the glass: where on the tube (lat across, u along from the mercury)
    var lat = ax - a;
    var u = pool - q.y;
    var o = vec2<f32>(sx, 0.0);
    if (q.y < yc) {
        if (ax > a - rc) {
            let v = vec2<f32>(ax - a + rc, yc - q.y);
            let d = max(length(v), 0.001);
            lat = d - rc;
            o = vec2<f32>(sx * v.x, -v.y) / d;
            u = pool - yc + atan2(v.y, v.x) * rc;
        } else {
            lat = yc - q.y - rc;
            o = vec2<f32>(0.0, -1.0);
            u = pool - yc + rc * 1.5708 + a - rc - ax;
        }
    }
    let e = u / total;
    let kind = i32(select(k, k * 2.0, tall) + 0.5);
    var R = 6.3;
    var dR = 0.0;
    if (kind == 0 || kind == 4) { // blown bulbs; pearls
        let per = select(15.0, 33.0, kind == 0);
        let lo = select(2.5, 3.2, kind == 0);
        let up = select(3.4, 3.8, kind == 0);
        let w = u * TAU / per;
        let s = 0.5 - 0.5 * cos(w);
        let rt = sqrt(s + 0.06);
        R = lo + up * (rt - 0.245) * 1.27;
        dR = up * 1.27 * 0.25 / rt * sin(w) * TAU / per;
    }
    let edge = (abs(lat) - R) / sqrt(1.0 + dR * dR);

    // the gas at this height: its column, a beat's pulse running up, a slow breath that wanders
    let over = select(0.0, 0.5 * bell(ax / 13.0), q.y < yc);
    let lev = mix(levs[i32(k * 2.0 + select(0.0, 1.0, sx > 0.0))], levs[i32(k * 2.0 + select(1.0, 0.0, sx > 0.0))], over);
    let pulse = heard * exp(-M.w * 2.4) * bell((u - M.w * 640.0) / 30.0);
    let seed = k * 2.0 + sx;
    let flow = 0.5 + (0.28 * sin(u * 0.095 - ph(0.43) + seed * 2.0) + 0.22 * sin(u * 0.041 + ph(0.23) + seed)) * (1.0 - 2.0 * over);
    let climb = fract(f.time * 0.085 + seed * 0.237);
    let breath = bell((e - climb * 1.3 + 0.15) / 0.10) * (1.0 - 0.6 * heard) * (1.0 - 2.0 * over);
    let gf = fill(lev, e, 0.075);
    // now and then, one spark runs through the whole organ: up a leg, over, down, and on to the next arch
    let along = select(2.0 * total - u, u, sx < 0.0);
    let run = (fract(f.time / 41.0) * 41.0 * 0.62 - k) * 2.0 * total - along;
    let spark = (bell(run / 7.0) + 0.55 * smoothstep(-2.0, 4.0, run) * exp(-max(run, 0.0) / 34.0)) * (1.0 - 0.6 * heard);
    let light = spark * 1.1 + gf.x * (0.62 + 0.42 * flow) + 0.14 + 0.46 * flow * flow + breath * 0.34 + pulse * 0.8 + ring * 0.8;
    let tone = sat(gf.y + breath * 0.34 + pulse * 0.45 + ring * 0.6 + spark);
    let hue = gas(tone);

    col += hue * light * 0.24 * exp(-max(edge, 0.0) / 3.4) * mix(0.02, 1.0, smoothstep(0.0, 0.45, calm));
    if (edge < 1.0 && u > -1.0) {
        let s = clamp(lat / R, -0.985, 0.985);
        let nz = sqrt(1.0 - s * s);
        let ta = vec2<f32>(o.y * sx, -o.x * sx);
        let N = normalize(vec3<f32>(o * s - ta * dR, nz));
        var em = 0.0;
        var core = 0.0;
        if (kind == 0 || kind == 4) {
            // a cloud in each bulb, a hot thread through the necks
            let tight = smoothstep(select(5.6, 7.4, kind == 0), 2.8, R);
            em = sqrt(max(1.0 - s * s * 1.25, 0.0)) * (0.50 + 0.40 * tight);
            core = bell(lat / 1.5) * (0.12 + 0.75 * tight);
        } else if (kind == 1) { // a spiral of thin glass inside
            let w = u * TAU / 15.0;
            let dd = abs(lat - 3.4 * sin(w)) / sqrt(1.0 + pow(1.424 * cos(w), 2.0));
            let fr = 0.60 + 0.40 * cos(w);
            em = 0.13 + 0.55 * exp(-dd * 0.8) * fr;
            core = bell(dd) * fr;
        } else if (kind == 2) { // striated: cups of light, drifting up
            let z = fract(u / 7.0 + s * s * 0.32 - fract(f.time * 0.22));
            let cup = smoothstep(0.0, 0.25, z) * (1.0 - smoothstep(0.35, 0.9, z));
            em = sqrt(max(1.0 - s * s * 1.45, 0.0)) * (0.16 + 0.9 * cup);
            core = cup * bell(s * 2.0) * 0.5;
        } else { // two threads wound round each other
            let w = u * TAU / 34.0;
            let st = sqrt(1.0 + pow(0.573 * cos(w), 2.0));
            let d1 = abs(lat - 3.1 * sin(w)) / st;
            let d2 = abs(lat + 3.1 * sin(w)) / st;
            let f1 = 0.65 + 0.35 * cos(w);
            em = 0.10 + 0.45 * exp(-d1 * 0.8) * f1 + 0.45 * exp(-d2 * 0.8) * (1.3 - f1);
            core = bell(d1 * 0.95) * f1 + bell(d2 * 0.95) * (1.3 - f1);
        }
        let as_ = abs(s);
        var g = col * (0.5 + 0.3 * nz) + hue * em * light * 1.55 + (hue * 0.6 + mix(vec3<f32>(0.14, 0.34, 0.55), vec3<f32>(0.46, 0.34, 0.22), smoothstep(0.2, 0.5, tone))) * core * light * light * 0.9;
        g *= 1.0 - 0.6 * smoothstep(0.66, 0.82, as_) * (1.0 - smoothstep(0.86, 0.97, as_));
        g += pow(1.0 - nz, 2.5) * (vec3<f32>(0.12, 0.15, 0.26) + hue * light * 0.7);
        // the room in the glass: a tall window from the left, a lamp from the right
        let w1 = bell((N.x + 0.50) / 0.13) * smoothstep(-0.65, -0.35, -N.y) * (1.0 - smoothstep(0.55, 0.80, -N.y));
        let lie = o.y * o.y;
        let w3 = bell((s - 0.45) / 0.16) * lie * (1.0 - 0.7 * smoothstep(0.2, 0.7, abs(dR)));
        let w2 = bell((N.x - 0.70) / 0.10) * (1.0 - smoothstep(0.1, 0.5, abs(N.y)));
        g += vec3<f32>(0.62, 0.72, 1.0) * (w1 * (1.0 - lie) * 0.50 + w3 * 0.34) + vec3<f32>(1.0, 0.66, 0.42) * w2 * 0.20;
        // the heater glows in the foot of each tube
        g += vec3<f32>(1.0, 0.42, 0.12) * bell(max(u - 9.0, 0.0) / 5.5) * (1.0 - as_) * (0.75 + 0.12 * sin(ph(0.19) + seed * 3.0) + 0.6 * M.z);
        col = mix(col, g, sat(0.5 - edge));
    }

    // ---- brass: a collar on each leg in each row, and the foot in the mercury
    if (q.y > yc) {
        let foot = u < 20.0;
        let coll = select(abs(fract((pool - q.y - 4.0) / pitch.y + 0.5) - 0.5) * pitch.y, abs(u - 3.0), foot);
        let ch = select(2.8, 6.0, foot);
        let cr = select(7.6, 7.9, foot);
        let cd = sdbox(vec2<f32>(lat, coll), vec2<f32>(cr, ch), 1.4);
        col *= 1.0 - 0.5 * exp(-max(cd, 0.0) / 1.6) * step(0.0, cd) * calm;
        if (cd < 1.0) {
            let s = clamp(lat * sx / cr, -1.0, 1.0);
            let refl = 0.17 + 1.15 * bell((s + 0.45) / 0.2) + 0.4 * bell((s - 0.7) / 0.12) + 0.2 * smoothstep(-0.2, 0.3, s) * (1.0 - smoothstep(0.3, 0.6, s));
            var br = vec3<f32>(0.85, 0.52, 0.21) * refl * (0.5 + 0.5 * smoothstep(0.0, 1.3, -cd));
            br *= 1.0 - 0.55 * bell((coll - ch * 0.45) / 0.6);   // a turned groove
            br += hue * light * 0.4 * (1.0 - s * s) * smoothstep(ch - 2.5, ch, coll);
            col = mix(col, br, sat(0.5 - cd));
        }
    }

    // ---- the mercury itself: a bright liquid mirror, the bass swelling under its far edge
    let side = mix(0.12, 1.0, smoothstep(19.0, 33.0, abs(p.x - first.x - pitch.x * round((p.x - first.x) / pitch.x))));
    if (depth > 0.0) {
        col = col * 0.85 + vec3<f32>(0.020, 0.024, 0.042);
        col += gas(0.1 + M.x * 0.85) * (0.10 + 0.75 * M.x + 0.45 * M.z) * exp(-depth / 10.0) * (0.75 + 0.35 * slope) * side;
        col += vec3<f32>(0.50, 0.56, 0.80) * pow(sat(slope * 0.45 + 0.35), 4.0) * 0.30 * side;
    }
    col += (gas(0.1 + M.x * 0.9) * (0.15 + 0.6 * M.x) + 0.03) * exp(-abs(depth) / 1.2) * side;
    // the bass rises as a haze of light off the mercury
    if (depth < 0.0) { col += gas(0.1 + M.x * 0.85) * (0.02 + 0.20 * M.x + 0.10 * M.z) * exp(depth / 22.0) * calm; }
    // the highs: small stars of light on the bends of the glass
    if (q.y < 46.0 && depth < 0.0) {
        for (var j = 0; j < 3; j++) {
            let tick = f32(j) * 7.3 + k * 3.1 + sx;
            let an = (0.15 + 0.38 * f32(j)) * 1.5708;
            let c = vec2<f32>(sx * (a - rc + cos(an) * (rc + 2.0)), yc - sin(an) * (rc + 2.0));
            let d = abs(vec2<f32>(x, q.y) - c);
            let tw = 0.5 + 0.5 * sin(ph(0.27 + 0.05 * f32(j)) + tick * 5.0);
            let pw = pow(tw, 6.0) * 0.35 + M.y * (0.4 + 1.2 * tw);
            col += vec3<f32>(1.0, 0.86, 0.74) * pw * (exp(-(d.x + d.y) * 1.1) + 0.55 * exp(-d.x * 0.30 - d.y * 2.6) + 0.55 * exp(-d.y * 0.30 - d.x * 2.6)) * calm;
        }
    }
    return col;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    remember(id.xy);
    SHOWN = filled(vec2<f32>(id.xy));
    let base = px(i32(id.x), i32(id.y)).rgb;
    let size = view_size();
    tall = size.y > size.x;
    pitch = select(vec2<f32>(100.0, 99.0), vec2<f32>(99.0, 100.0), tall);
    first = select(vec2<f32>(39.5, 37.0), vec2<f32>(37.0, 39.5), tall);
    let n = select(5.0, 3.0, tall);
    G = vec4<f32>(n, first.x, size.y - 24.0, n * 2.0);
    let bt = beat();
    heard = hears(bt.x);
    M = vec4<f32>(max(soft(0), max(soft(1), soft(2) * 0.8)), max(soft(12), max(soft(13), soft(14))), heard * blow(bt.y, 5.0), min(bt.y, 8.0));
    for (var i = 0; i < i32(n) * 2; i++) {
        let bf = clamp((f32(i) + 0.5) * 16.0 / (n * 2.0) - 0.5, 0.0, 15.0);
        let b0 = i32(floor(bf));
        let br = 0.21 + 0.06 * sin(ph(0.071) + f32(i) * 1.9) + 0.04 * sin(ph(0.113) - f32(i) * 2.7);
        levs[i] = br * (1.0 - 0.5 * heard) + mix(soft(b0), soft(min(b0 + 1, 15)), bf - floor(bf)) * 1.02;
    }

    // ---- a press: a ring of sound that shakes what it passes, and the plasma drawn to the finger
    let p0 = to_view(vec2<f32>(id.xy) + 0.5);
    var p = p0;
    var ring = 0.0;
    var pull = vec3<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let b = f.aux[k];
        let age = f.time - b.z;
        if (b.w < 0.5 || age < 0.0 || age > 2.6) { continue; }
        let v = p0 - to_view(b.xy);
        let d = max(length(v), 0.5);
        let r = age * 115.0;
        let fade = exp(-r / 125.0) * (1.0 - smoothstep(1.7, 2.6, age));
        let env = bell((d - r) / 20.0) + 0.35 * bell((d - r + 45.0) / 16.0);
        p += v / d * sin((d - r) * 0.28) * env * fade * 5.0;
        ring += env * fade * 2.1;
        let zap = exp(-age * 2.8) * smoothstep(0.0, 0.05, age);
        if (d < 60.0 && zap > 0.01) {
            let an = atan2(v.y, v.x) / TAU;
            let tick = floor(age * 17.0);
            for (var j = 0; j < 7; j++) {
                let at = (f32(j) + 0.8 * hash(vec2<f32>(f32(j), floor(fract(b.z * 0.1) * 100.0) + tick * 0.03))) / 7.0;
                let wob = (vnoise(vec2<f32>(d * 0.12, f32(j) * 9.0 + tick)) - 0.5) * 0.16 + (vnoise(vec2<f32>(d * 0.4, f32(j) * 5.0 + tick)) - 0.5) * 0.04;
                let da = abs(fract(an - at - wob + 0.5) - 0.5) * TAU * d;
                pull += (0.9 / (1.0 + da * da * 1.4) + 0.10 / (1.0 + da * da * 0.05)) * (1.0 - smoothstep(34.0, 56.0, d)) * mix(vec3<f32>(1.0, 0.45, 0.22), vec3<f32>(0.35, 0.4, 1.0), sat(d / 40.0)) * zap * 2.0;
            }
        }
    }

    // four looks at every pixel: thin glass needs them
    var col = vec3<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let o = vec2<f32>(select(-0.125, 0.125, i == 1 || i == 2) + select(-0.25, 0.25, i > 1), select(-0.25, 0.25, i == 1 || i == 3) + select(-0.125, 0.125, i > 1));
        // film: bright light burns toward white, keeps its hue
        col += vec3<f32>(1.0) - exp(-(shade(p + o, ring) + pull) * (1.55 - 0.24 * heard));
    }
    let c = mix(base, col * 0.25, f.strength / 0.6 * 0.97 * (1.0 - keep_bg(base)));
    put(id.xy, c);
}
