// New Year's Eve: an old town on a hill across a winter river, shells over it, a crowd on the near
// snowy bank. The town is ~170 solids ray-cast in real perspective; sparks are simulated (drag,
// gravity, cooling). Each 16x16 tile first collects the solids, sparks and people that touch it
// (workgroup memory), then its pixels look only at those.

// ---------- camera: metres, y up from the water, z away from us; the eye at height EYE
const EYE: f32 = 9.0;
const BANK: f32 = 3.0;
const QUAY: f32 = 190.0;
const NSHELL: i32 = 5;   // shells of the show alive at once
const NPRESS: i32 = 3;   // the press and the two before it
const NALL: i32 = 8;
const NL: i32 = 8;       // lights: the show's shells, the press, its rocket, the press before
const NPUFF: i32 = 9;
const NSPARK: i32 = 128;
const NPEOPLE: i32 = 20;
const SLOT: f32 = 2.4;
const ACT: f32 = 48.0;   // 20 slots: one round of the show
const RISE: f32 = 1.5;
const DAY: f32 = 4080.0; // 1700 slots, 85 rounds
const PHASE: f32 = 14.4;  // where in the round the layer starts
const DARK: f32 = 35.4;  // the town turns its lights out
const BACK: f32 = 42.0;  // and on again, under the great willow
const MAXSEG: u32 = 512u;
const MAXH: u32 = 44u;
const NH: i32 = 182;

struct Cam { fl: f32, cx: f32, yh: f32, up: f32, vs: vec2<f32> }
fn cam() -> Cam {
    let vs = view_size();
    if (vs.x > vs.y) { return Cam(480.0, 240.0, 128.0, 0.0, vs); }
    return Cam(400.0, 136.0, 268.0, 1.0, vs);
}
fn unproj(cm: Cam, s: vec2<f32>, z: f32) -> vec3<f32> {
    return vec3<f32>((s.x - cm.cx) / cm.fl * z, EYE - (s.y - cm.yh) / cm.fl * z, z);
}
fn proj(cm: Cam, w: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(cm.cx + cm.fl * w.x / w.z, cm.yh - cm.fl * (w.y - EYE) / w.z);
}

struct Light { w: vec3<f32>, r: f32, col: vec3<f32>, e: f32, s: vec2<f32>, q: vec2<f32> }
struct House { c: vec3<f32>, yaw: f32, hx: f32, hz: f32, h: f32, rh: f32, kind: f32, id: f32 }
struct Puff { c: vec2<f32>, r: f32, d: f32, seed: f32, age: f32, x0: f32, y1: f32, x1: f32, on: f32 }
struct Folk { x: f32, y: f32, h: f32, pose: f32, z: f32, m: f32, sp: vec2<f32>, ch: f32, ki: f32 }

var<workgroup> wl: array<Light, 8>;
var<workgroup> wp: array<Puff, 9>;
var<workgroup> wsh: array<Shell, 8>;
var<workgroup> wpr: array<Press, 3>;
var<workgroup> wf: array<Folk, 20>;
var<workgroup> segs: array<vec4<u32>, 512>;
var<workgroup> segn: atomic<u32>;
var<workgroup> hs: array<House, 44>;
var<workgroup> hn: atomic<u32>;
var<workgroup> pmask: atomic<u32>;
var<private> mirrored: bool = false; // looking at the town in the river: no fine drawing there
var<workgroup> tw: array<vec4<f32>, 72>;
var<workgroup> tr2: array<vec4<f32>, 72>;
var<workgroup> tn2: atomic<u32>;

fn h1(n: f32, k: f32) -> f32 { return hash(vec2<f32>(n * 1.713 + 3.1, k * 7.37 + 11.7)); }
fn fbm(p: vec2<f32>, oct: i32) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    let rot = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    for (var i = 0; i < oct; i++) {
        v += a * vnoise(q);
        q = rot * q * 2.02 + vec2<f32>(17.3, 9.1);
        a *= 0.5;
    }
    return v;
}

// gradient noise, 0..1: no square cells, for smoke
fn gdir(i: vec2<f32>) -> vec2<f32> {
    let a = hash(i) * 6.28318;
    return vec2<f32>(cos(a), sin(a));
}
fn gnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let v = p - i;
    let u = v * v * v * (v * (v * 6.0 - 15.0) + 10.0);
    let a = dot(gdir(i), v);
    let b = dot(gdir(i + vec2<f32>(1.0, 0.0)), v - vec2<f32>(1.0, 0.0));
    let c = dot(gdir(i + vec2<f32>(0.0, 1.0)), v - vec2<f32>(0.0, 1.0));
    let d = dot(gdir(i + vec2<f32>(1.0, 1.0)), v - vec2<f32>(1.0, 1.0));
    return 0.5 + 0.72 * mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}
fn gfbm(p: vec2<f32>, oct: i32) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    let rot = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    for (var i = 0; i < oct; i++) {
        v += a * gnoise(q);
        q = rot * q * 2.02 + vec2<f32>(17.3, 9.1);
        a *= 0.5;
    }
    return v;
}

// ---------- shells
// kind: 0 the great willow (gold, hangs for nine seconds), 1 peony, 2 chrysanthemum, 3 ring and heart,
// 4 crackling gold, 5 palm, 6 a low fan from the quay, 7 a smaller willow, 8 a press's crown
struct Shell { on: f32, age: f32, c: vec2<f32>, z: f32, r: f32, kind: i32, life: f32, c1: vec3<f32>, seed: f32, c2: vec3<f32>, k: f32, g: f32, x0: f32, amp: f32, lum: f32 }

const GOLD: vec3<f32> = vec3<f32>(1.0, 0.53, 0.13);
const ROSE: vec3<f32> = vec3<f32>(1.0, 0.060, 0.135);
const EMERALD: vec3<f32> = vec3<f32>(0.050, 0.86, 0.24);
const BLUE: vec3<f32> = vec3<f32>(0.075, 0.36, 1.15);
const SILVER: vec3<f32> = vec3<f32>(0.86, 0.78, 0.66);
const EMBER: vec3<f32> = vec3<f32>(0.75, 0.09, 0.02);

fn hue(i: i32) -> vec3<f32> {
    if (i % 3 == 0) { return EMERALD; }
    if (i % 3 == 1) { return BLUE; }
    return ROSE;
}
fn dress(s0: Shell, up: f32) -> Shell {
    var s = s0;
    let big = mix(1.0, 1.42, up);
    s.lum = 1.0;
    if (s.kind == 0) { s.r = mix(98.0, 128.0, up); s.k = 0.80; s.g = mix(12.0, 15.0, up); s.life = 9.2; s.c1 = GOLD; s.c2 = GOLD; s.amp = 1.0; s.lum = 0.88; }
    else if (s.kind == 1) { s.r = 47.0 * big; s.k = 2.3; s.g = 6.0; s.life = 3.8; s.amp = 1.15; }
    else if (s.kind == 2) { s.r = 52.0 * big; s.k = 1.9; s.g = 8.0; s.life = 4.7; s.amp = 1.05; }
    else if (s.kind == 3) { s.r = 47.0 * big; s.k = 2.2; s.g = 6.0; s.life = 3.8; s.amp = 1.2; }
    else if (s.kind == 4) { s.r = 46.0 * big; s.k = 1.9; s.g = 8.0; s.life = 4.8; s.c1 = GOLD; s.c2 = SILVER; s.amp = 1.0; s.lum = 0.8; }
    else if (s.kind == 5) { s.r = 58.0 * big; s.k = 1.45; s.g = 15.0; s.life = 5.2; s.c1 = GOLD; s.amp = 1.1; s.lum = 0.95; }
    else if (s.kind == 6) { s.r = 92.0 * mix(1.0, 1.6, up); s.k = 1.5; s.g = 8.0; s.life = 4.2; s.amp = 1.0; s.lum = 0.5; }
    else { s.r = 55.0 * big; s.k = 1.00; s.g = 10.5; s.life = 7.6; s.c1 = GOLD; s.c2 = GOLD; s.amp = 0.95; s.lum = 0.9; }
    return s;
}
// the shell of slot n. The show is written, not drawn by lot: in 48 s three willows hang, colours answer
// them one at a time, two fans rise from the quay; then the town goes dark and the great willow opens.
// Sixteen shells, at most three at once, and never more than 2.5 s without one
fn shell(cm: Cam, n: f32, t: f32) -> Shell {
    var s: Shell;
    let m = n - floor(n / 1700.0) * 1700.0;
    let rnd = floor(m / 20.0);
    let k = i32(m - rnd * 20.0);
    // kind, place across, height (0 high .. 1 low)
    var score = array<vec3<f32>, 20>(
        vec3<f32>(1.0, 0.780, 0.50), vec3<f32>(7.0, 0.240, 0.25), vec3<f32>(-1.0, 0.000, 0.00), vec3<f32>(6.0, 0.740, 0.00),
        vec3<f32>(2.0, 0.600, 0.30), vec3<f32>(3.0, 0.260, 0.50), vec3<f32>(5.0, 0.820, 0.35), vec3<f32>(4.0, 0.300, 0.35),
        vec3<f32>(1.0, 0.620, 0.50), vec3<f32>(2.0, 0.850, 0.20), vec3<f32>(7.0, 0.270, 0.30), vec3<f32>(-1.0, 0.000, 0.00),
        vec3<f32>(1.0, 0.600, 0.35), vec3<f32>(7.0, 0.850, 0.20), vec3<f32>(6.0, 0.240, 0.00), vec3<f32>(-1.0, 0.000, 0.00),
        vec3<f32>(0.0, 0.560, 0.40), vec3<f32>(-1.0, 0.000, 0.00), vec3<f32>(1.0, 0.200, 0.60), vec3<f32>(2.0, 0.840, 0.35));
    let w = score[k];
    s.on = select(0.0, 1.0, w.x > -0.5);
    s.kind = i32(max(w.x, 0.0));
    s.age = t - (n + 0.12 * h1(m, 1.0)) * SLOT - select(RISE, 0.0, s.kind == 6);
    // every other round is the mirror of the one before; nothing small hides behind the tower
    var fx = w.y;
    if (rnd % 2.0 > 0.5 && s.kind != 0) { fx = 1.0 - fx; }
    fx += (h1(m, 3.0) - 0.5) * 0.07;
    if (s.kind != 0 && abs(fx - 0.44) < 0.09) { fx = 0.56; }
    let fy = w.z + (h1(m, 4.0) - 0.5) * 0.2;
    if (cm.up < 0.5) { s.c = vec2<f32>(480.0 * fx, 27.0 + 22.0 * fy); }
    else { s.c = vec2<f32>(136.0 + 272.0 * 0.80 * (fx - 0.5), 74.0 + 66.0 * fy); }
    s.z = select(200.0 + 90.0 * h1(m, 5.0), 178.0, s.kind == 0);
    s.seed = m;
    // one colour to each half of a round, gold between
    let h = i32(rnd) * 2 + select(0, 1, k >= 8) + select(0, 1, k >= 17);
    s.c1 = hue(h);
    s.c2 = select(GOLD, SILVER, h % 3 == 1);
    s.x0 = s.c.x + (h1(m, 8.0) - 0.5) * 22.0;
    return dress(s, cm.up);
}
// the shells presses send up; age < 0 while one climbs
struct Press { on: f32, t: f32, p: vec2<f32>, c: vec2<f32>, rise: f32, z: f32, amp: f32, kz: f32 }
fn made(cm: Cam, a: vec4<f32>) -> Press {
    var r: Press;
    r.on = a.w;
    r.t = f.time - a.z;
    r.z = a.z;
    r.amp = 1.0;
    if (r.t < 0.0 || r.t > 4.0) { r.on = 0.0; }
    r.p = to_view(a.xy);
    let aim = select(32.0 + 0.11 * r.p.y, 66.0 + 0.20 * r.p.y, cm.up > 0.5);
    r.c = vec2<f32>(mix(r.p.x, cm.cx, 0.10) + 7.0 * sin(a.z * 7.0), aim + 6.0 * sin(a.z * 3.0));
    // from a top key there is no sky left above: the rocket makes a short hop
    if (r.c.y > r.p.y - 12.0) { r.c.y = max(r.p.y - 14.0, 10.0); }
    r.rise = 0.38 + 0.0030 * (r.p.y - r.c.y);
    return r;
}
// The layer is given the last press only, so the scene remembers: three records (x, y, start, mark) at
// the end of `next`, which nothing else here uses. A new press is written over the OLDEST record, the one
// no tile reads, so a tile may read before or after the write and sees the same. Should the engine clear
// the buffer one day, the records lose their mark and only the memory is gone.
const MARK: f32 = 7.3125;
fn memo(j: u32) -> vec4<f32> {
    let b = arrayLength(&next) - 16u + j * 4u;
    let r = vec4<f32>(next[b], next[b + 1u], next[b + 2u], next[b + 3u]);
    if (r.w != MARK || r.z > f.time + 0.05 || r.z < f.time - 4.2) { return vec4<f32>(0.0, 0.0, -1e6, 0.0); }
    return vec4<f32>(r.xyz, 1.0);
}
fn remember(a: vec4<f32>) {
    if (a.w < 0.5) { return; }
    var old = 0u;
    var best = 1e9;
    for (var j = 0u; j < 3u; j++) {
        let r = memo(j);
        if (r.w > 0.5 && abs(r.z - a.z) < 0.001) { return; }
        if (r.z < best) { best = r.z; old = j; }
    }
    let b = arrayLength(&next) - 16u + old * 4u;
    next[b] = a.x;
    next[b + 1u] = a.y;
    next[b + 2u] = a.z;
    next[b + 3u] = MARK;
}
fn pressed(cm: Cam, which: i32) -> Press {
    let a = f.aux[0];
    if (which == 0) { return made(cm, a); }
    let cut = select(1e8, a.z - 0.001, a.w > 0.5);
    var r1 = vec4<f32>(0.0, 0.0, -1e6, 0.0);
    var r2 = r1;
    for (var j = 0u; j < 3u; j++) {
        let r = memo(j);
        if (r.w < 0.5 || r.z >= cut) { continue; }
        if (r.z > r1.z) { r2 = r1; r1 = r; } else if (r.z > r2.z) { r2 = r; }
    }
    // what an older press left gives way to the newer one, softly
    let since = select(0.0, f.time - a.z, a.w > 0.5);
    if (which == 1) {
        var q = made(cm, r1);
        q.amp = 1.0 - 0.45 * smoothstep(0.0, 1.0, since);
        return q;
    }
    var q = made(cm, r2);
    q.amp = (1.0 - 0.45 * smoothstep(0.0, 1.0, f.time - r1.z)) * (1.0 - smoothstep(0.0, 0.7, since));
    return q;
}
fn press_shell(cm: Cam, pr: Press) -> Shell {
    var s: Shell;
    s.on = pr.on;
    s.age = pr.t - pr.rise;
    s.c = pr.c;
    s.z = 120.0;
    s.r = select(60.0, 74.0, cm.up > 0.5);
    s.seed = floor(pr.z * 10.0) % 997.0;
    s.kind = 8;
    // over by 3.9 s whatever the key
    s.life = min(3.3, 3.9 - pr.rise);
    s.k = 2.1;
    s.g = 19.0;
    s.amp = 1.25 * pr.amp;
    s.lum = 0.88 * pr.amp;
    s.c1 = GOLD;
    s.c2 = hue(i32(h1(s.seed, 2.0) * 3.0));
    s.x0 = pr.p.x;
    return s;
}
// light of a burst: quick but not instant to come, slow to go
fn envelope(s: Shell) -> f32 {
    if (s.on < 0.5 || s.age < 0.0) { return 0.0; }
    if (s.kind == 6) { return s.lum * smoothstep(0.0, 0.9, s.age) * (1.0 - smoothstep(1.8, s.life, s.age)); }
    let great = s.kind == 0;
    let up = smoothstep(0.0, select(0.40, 1.3, great), s.age);
    let slow = exp(-s.age / (s.life * 0.36)) * (1.0 - smoothstep(s.life * 0.7, s.life, s.age));
    return s.lum * up * (select(0.45, 0.0, great) * exp(-s.age * 3.0) + 0.78 * slow);
}
// the town turns its lights out, from the tower outwards, and on again: 1 lit, 0 dark.
// `far` metres from the tower, `who` a window's own number
fn awake(t: f32, far: f32, who: f32) -> f32 {
    let p = t - floor(t / ACT) * ACT;
    let a = DARK + far / 85.0 + who * 1.3;
    let b = BACK + far / 62.0 + who * 1.6;
    return 1.0 - smoothstep(a, a + 0.5, p) + smoothstep(b, b + 0.5, p);
}

// how thick the smoke is at a screen point: each burst leaves a cloud, one drifting field gives them all
// their billows, so clear night stays between
fn smoke(cm: Cam, p: vec2<f32>, t: f32) -> f32 {
    var env = 0.0;
    for (var k = 0; k < NPUFF; k++) {
        if (wp[k].d < 0.01) { continue; }
        let d = (p - wp[k].c) / wp[k].r * vec2<f32>(0.85, 1.05);
        env += wp[k].d * exp(-1.1 * dot(d, d));
    }
    let low = smoothstep(cm.yh - 100.0, cm.yh - 34.0, p.y);
    let q = vec2<f32>(p.x - 4.5 * t, p.y + 1.1 * t);
    let n = gfbm(q * vec2<f32>(0.016, 0.023) + vec2<f32>(0.0, t * 0.012), 4);
    let th = 0.50 - 0.19 * min(env, 1.0) - 0.05 * low;
    return smoothstep(th, th + 0.36, n) * min(env * 1.35 + 0.26 * low + 0.05, 1.0);
}

// ---------- the town
fn ground_y(x: f32, z: f32) -> f32 {
    let a = (x - 62.0) / 105.0;
    return 3.5 + 37.0 * smoothstep(204.0, 322.0, z) * exp(-a * a);
}
fn solid(x: f32, y: f32, z: f32, yaw: f32, hw: f32, hz: f32, h: f32, rh: f32, kind: f32, id: f32) -> House {
    return House(vec3<f32>(x, y, z), yaw, hw, hz, h, rh, kind, id);
}
// kind: 0 gabled house, 1 pyramid house, 2 flood-lit stone (gabled), 3 flood-lit stone (pyramid),
// 4 clock stage, 5 copper roof
fn house(i: i32) -> House {
    if (i >= 160) {
        let k = i - 160;
        let gt = 3.5;
        // the town hall tower: shaft, cornice, clock stage, cornice, lantern, spire
        if (k == 0) { return solid(-12.3, gt, 216.0, 0.0, 5.0, 5.0, 25.5, 0.1, 3.0, 901.0); }
        if (k == 1) { return solid(-12.3, gt + 25.5, 216.0, 0.0, 5.7, 5.7, 1.0, 0.8, 3.0, 902.0); }
        if (k == 2) { return solid(-12.3, gt + 26.4, 216.0, 0.0, 4.9, 4.9, 10.2, 0.1, 4.0, 903.0); }
        if (k == 3) { return solid(-12.3, gt + 36.6, 216.0, 0.0, 5.7, 5.7, 0.9, 5.2, 5.0, 904.0); }
        if (k == 4) { return solid(-12.3, gt + 39.5, 216.0, 0.0, 2.3, 2.3, 4.6, 0.1, 3.0, 905.0); }
        if (k == 5) { return solid(-12.3, gt + 44.0, 216.0, 0.0, 2.8, 2.8, 0.3, 13.5, 5.0, 906.0); }
        // the church on the hill
        let gc = ground_y(72.0, 318.0) - 1.0;
        if (k == 6) { return solid(76.0, gc, 322.0, 1.45, 8.0, 17.0, 13.0, 12.0, 2.0, 911.0); }
        if (k == 7) { return solid(57.0, gc, 316.0, 0.0, 4.2, 4.2, 25.0, 0.1, 3.0, 912.0); }
        if (k == 8) { return solid(57.0, gc + 25.0, 316.0, 0.0, 4.7, 4.7, 0.5, 19.0, 5.0, 913.0); }
        if (k == 9) { return solid(95.0, gc, 320.0, 0.0, 5.5, 5.5, 11.0, 6.0, 3.0, 914.0); }
        // a small church low on the left
        if (k == 10) { return solid(-74.0, 3.5, 214.0, 0.1, 3.2, 3.2, 17.0, 0.1, 3.0, 921.0); }
        if (k == 11) { return solid(-74.0, 20.5, 214.0, 0.1, 3.7, 3.7, 0.4, 11.0, 5.0, 922.0); }
        if (k == 12) { return solid(-66.0, 3.5, 218.0, 1.55, 5.0, 10.0, 8.0, 7.0, 2.0, 923.0); }
        // wall of the hill terrace
        if (k == 13) { return solid(70.0, gc - 9.0, 303.0, 0.0, 34.0, 1.2, 8.0, 0.3, 3.0, 931.0); }
        if (k == 14) { return solid(36.0, gc - 9.0, 303.0, 0.0, 3.6, 3.6, 12.0, 6.0, 3.0, 932.0); }
        if (k == 15) { return solid(104.0, gc - 10.0, 303.0, 0.0, 3.6, 3.6, 12.0, 6.0, 3.0, 933.0); }
        // a steamer and two barges at the quay
        if (k == 16) { return solid(36.0, 0.0, 187.0, 0.0, 17.0, 1.6, 2.3, 0.05, 6.0, 941.0); }
        if (k == 17) { return solid(35.0, 2.3, 187.4, 0.0, 12.5, 1.3, 2.5, 0.25, 7.0, 942.0); }
        if (k == 18) { return solid(38.0, 4.8, 187.4, 0.0, 0.8, 0.8, 3.6, 0.1, 6.0, 943.0); }
        if (k == 19) { return solid(-58.0, 0.0, 187.0, 0.0, 9.0, 1.5, 1.7, 0.05, 6.0, 944.0); }
        if (k == 20) { return solid(-63.0, 1.7, 187.2, 0.0, 2.6, 1.2, 2.2, 0.3, 7.0, 945.0); }
        return solid(84.0, 0.0, 187.0, 0.0, 6.0, 1.4, 1.5, 0.05, 6.0, 946.0);
    }
    let row = i / 20;
    let clm = i % 20;
    let fi = f32(i);
    let r = f32(row);
    var zz = 197.0 + r * 15.5 + r * r * 0.6;
    let sp = 10.6 + r * 1.1;
    var x = (f32(clm) - 9.5) * sp + (h1(fi, 1.0) - 0.5) * 2.5 + (r % 2.0) * 5.0;
    zz += (h1(fi, 2.0) - 0.5) * 5.0;
    let turn = select(0.0, 1.5708, h1(fi, 3.0) > 0.45);
    let yaw = turn + (h1(fi, 4.0) - 0.5) * 0.34;
    let hw = 4.3 + 1.1 * h1(fi, 5.0);
    let hz = 5.2 + 1.6 * h1(fi, 6.0);
    var h = 5.5 + 5.0 * h1(fi, 7.0);
    if (row == 0) { h = 6.5 + 9.0 * h1(fi, 7.0); }
    let rh = 4.4 + 3.6 * h1(fi, 8.0);
    var kind = 0.0;
    if (h1(fi, 9.0) > 0.86) { kind = 1.0; }
    // the hill thins out at its sides and leaves room for the landmarks
    let gy = ground_y(x, zz);
    if (row > 0 && abs(x + 12.3) < 8.0 && abs(zz - 216.0) < 11.0) { h = 0.0; }
    if (abs(x + 70.0) < 12.0 && abs(zz - 216.0) < 10.0 && row > 0) { h = 0.0; }
    if (row > 2 && (gy - 3.5) < 1.8 * (r - 2.0) + 3.0 * h1(fi, 10.0)) { h = 0.0; }
    if (zz > 296.0 && abs(x - 72.0) < 42.0) { h = 0.0; }
    if (h == 0.0) { x = 9000.0; }
    return solid(x, gy - 1.0, zz, yaw, hw, hz, h + 1.0, rh, kind, fi);
}
// the boat at v (pixels from its waterline's middle, y up): colour and cover; `sd` the way it sails
fn boat(v0: vec2<f32>, sd: f32, t: f32) -> vec4<f32> {
    let v = vec2<f32>(v0.x * sd, v0.y - 0.5 * sin(t * 0.9));
    if (abs(v.x) > 46.0 || v.y < -2.0 || v.y > 36.0) { return vec4<f32>(0.0); }
    var c = vec4<f32>(0.0);
    // hull: a raised bow ahead, a round stern
    let sheer = 6.0 + 3.2 * smoothstep(4.0, 37.0, v.x) + 0.8 * smoothstep(-20.0, -34.0, v.x);
    let half = mix(30.0, 36.0, clamp(v.y / 8.0, 0.0, 1.0));
    let hull = clamp(sheer - v.y, 0.0, 1.0) * clamp(half - abs(v.x + 0.5) + 0.5, 0.0, 1.0) * clamp(v.y + 0.5, 0.0, 1.0);
    let band = smoothstep(1.4, 0.8, abs(sheer - 1.6 - v.y));
    c = mix(c, vec4<f32>(mix(vec3<f32>(0.020, 0.014, 0.022), vec3<f32>(0.10, 0.10, 0.12), band), 1.0), hull);
    // cabin, its windows, its roof with snow
    let cab = aa_box(v - vec2<f32>(-7.0, 9.0), vec2<f32>(14.0, 3.6));
    let wn = aa_box(vec2<f32>((fract((v.x + 7.0) / 4.4) - 0.5) * 4.4, v.y - 9.4), vec2<f32>(1.35, 1.25)) * step(abs(v.x + 7.0), 13.0);
    c = mix(c, vec4<f32>(mix(vec3<f32>(0.055, 0.045, 0.050), vec3<f32>(1.0, 0.50, 0.16) * 0.75, wn), 1.0), cab);
    c = mix(c, vec4<f32>(0.10, 0.125, 0.20, 1.0), aa_box(v - vec2<f32>(-7.0, 13.2), vec2<f32>(15.0, 0.6)));
    c = mix(c, vec4<f32>(0.05, 0.045, 0.05, 1.0), aa_box(v - vec2<f32>(10.0, 18.5), vec2<f32>(0.45, 12.0)));
    // a string of bulbs from stern over the mast to the bow
    for (var k = 0; k < 2; k++) {
        let a = select(vec2<f32>(-35.0, 7.0), vec2<f32>(36.0, 9.5), k == 1);
        let b = vec2<f32>(10.0, 30.0);
        let n = select(9.0, 6.0, k == 1);
        let u0 = clamp((v.x - a.x) / (b.x - a.x), 0.0, 1.0);
        let u = (floor(u0 * n) + 0.5) / n;
        let q = mix(a, b, u) - vec2<f32>(0.0, 11.0 * u * (1.0 - u));
        let d = v - q;
        let g = exp(-dot(d, d) / 1.0) + 0.10 * exp(-length(d) / 2.6);
        c = vec4<f32>(c.rgb + vec3<f32>(1.0, 0.58, 0.22) * g * 1.1, max(c.a, min(g * 1.1, 1.0)));
    }
    return c;
}
struct Hit { s: f32, n: vec3<f32>, l: vec3<f32>, f: i32 }
// ray o + d*s against a convex solid: a box under a two- or four-sided roof
fn trace(o: vec3<f32>, d: vec3<f32>, hh: House) -> Hit {
    let cs = cos(hh.yaw);
    let sn = sin(hh.yaw);
    let r = o - hh.c;
    let lo = vec3<f32>(r.x * cs - r.z * sn, r.y, r.x * sn + r.z * cs);
    let ld = vec3<f32>(d.x * cs - d.z * sn, d.y, d.x * sn + d.z * cs);
    let ix = 1.0 / select(ld.x, 1e-5, abs(ld.x) < 1e-5);
    let iz = 1.0 / select(ld.z, 1e-5, abs(ld.z) < 1e-5);
    let iy = 1.0 / select(ld.y, 1e-5, abs(ld.y) < 1e-5);
    let x1 = (-hh.hx * sign(ix) - lo.x) * ix;
    let x2 = (hh.hx * sign(ix) - lo.x) * ix;
    let z1 = (-hh.hz * sign(iz) - lo.z) * iz;
    let z2 = (hh.hz * sign(iz) - lo.z) * iz;
    let ya = (-lo.y) * iy;
    let yb = (hh.h + hh.rh - lo.y) * iy;
    var tn = x1;
    var fc = 0;
    if (z1 > tn) { tn = z1; fc = 1; }
    if (min(ya, yb) > tn) { tn = min(ya, yb); fc = 4; }
    var tf = min(min(x2, z2), max(ya, yb));
    var res: Hit;
    res.s = 1e9;
    if (tn > tf) { return res; }
    let pyr = hh.kind == 1.0 || hh.kind >= 3.0;
    // roof planes: rh*|x| + hx*(y-h) <= hx*rh
    for (var i = 0; i < 4; i++) {
        if (i >= 2 && !pyr) { break; }
        let sg = select(1.0, -1.0, (i & 1) == 1);
        var nn = vec3<f32>(sg * hh.rh, hh.hx, 0.0);
        var c = hh.hx * (hh.rh + hh.h);
        if (i >= 2) { nn = vec3<f32>(0.0, hh.hz, sg * hh.rh); c = hh.hz * (hh.rh + hh.h); }
        let den = dot(nn, ld);
        let num = c - dot(nn, lo);
        if (abs(den) < 1e-6) { if (num < 0.0) { tn = 1e9; } continue; }
        let tt = num / den;
        if (den < 0.0) { if (tt > tn) { tn = tt; fc = 5 + i; } } else { tf = min(tf, tt); }
    }
    if (tn > tf || tn < 0.0) { return res; }
    res.s = tn;
    res.f = fc;
    res.l = lo + ld * tn;
    var ln = vec3<f32>(-sign(ld.x), 0.0, 0.0);
    if (fc == 1) { ln = vec3<f32>(0.0, 0.0, -sign(ld.z)); }
    if (fc == 4) { ln = vec3<f32>(0.0, 1.0, 0.0); }
    if (fc == 5 || fc == 6) { ln = normalize(vec3<f32>(select(1.0, -1.0, fc == 6) * hh.rh, hh.hx, 0.0)); }
    if (fc >= 7) { ln = normalize(vec3<f32>(0.0, hh.hz, select(1.0, -1.0, fc == 8) * hh.rh)); }
    res.n = vec3<f32>(ln.x * cs + ln.z * sn, ln.y, -ln.x * sn + ln.z * cs);
    return res;
}

// a coloured star lights snow and stone paler than it is itself
fn pale(c: vec3<f32>) -> vec3<f32> {
    return mix(c, vec3<f32>(1.02, 0.96, 0.92) * dot(c, vec3<f32>(0.34, 0.46, 0.20)), 0.42);
}
// light of the bursts on a surface point
fn lit(w: vec3<f32>, n: vec3<f32>, wrap: f32, reach: f32) -> vec3<f32> {
    var s = vec3<f32>(0.0);
    for (var i = 0; i < NL; i++) {
        if (wl[i].e < 0.003) { continue; }
        let l = wl[i].w - w;
        let d2 = dot(l, l);
        let c = max((dot(n, l) / sqrt(d2) + wrap) / (1.0 + wrap), 0.0) + 0.30 * (0.35 + 0.65 * max(n.y, 0.0));
        let q = d2 / (reach * reach);
        s += pale(wl[i].col) * (wl[i].e * c * 1.45 / (1.0 + 1.5 * q + 1.4 * q * q));
    }
    return s;
}
// the same light scattered by the air at a screen point
fn scatter(p: vec2<f32>) -> vec3<f32> {
    var s = vec3<f32>(0.0);
    for (var i = 0; i < NL; i++) {
        if (wl[i].e < 0.003) { continue; }
        let d = p - wl[i].s;
        let q = dot(d, d) / (wl[i].r * wl[i].r);
        s += wl[i].col * (wl[i].e / (1.0 + q * 2.2 + q * q * 0.5));
    }
    return s;
}

const BOATWHITE: vec3<f32> = vec3<f32>(0.50, 0.50, 0.50);
const AMB: vec3<f32> = vec3<f32>(0.037, 0.055, 0.116);
fn knee(c: vec3<f32>, k: f32, slope: f32) -> vec3<f32> {
    let l = dot(c, vec3<f32>(0.299, 0.587, 0.114));
    if (l <= k) { return c; }
    return c * ((k + (l - k) * slope) / l);
}
const AMBER: vec3<f32> = vec3<f32>(1.0, 0.48, 0.13);

fn air(cm: Cam, y: f32) -> vec3<f32> {
    let u = clamp((cm.yh + 10.0 - y) / (cm.yh + 10.0), 0.0, 1.0);
    let lowc = vec3<f32>(0.019, 0.034, 0.080);
    let top = vec3<f32>(0.0030, 0.0070, 0.0230);
    return mix(lowc, top, pow(u, 0.62));
}
fn aa_box(p: vec2<f32>, h: vec2<f32>) -> f32 {
    let d = abs(p) - h;
    return clamp(0.5 - max(d.x, d.y) / 0.45, 0.0, 1.0);
}
fn seg_d(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0));
}
// a quay lamp's own strength: some are out, none like the next; they sink with the town
fn lamp(n: f32, t: f32) -> f32 {
    let r = h1(n, 91.0);
    return select(0.35 + 0.75 * fract(r * 7.3), 0.0, r < 0.34) * (0.35 + 0.65 * awake(t, abs(n) * 13.0, 0.5));
}
fn clock(p: vec2<f32>) -> vec3<f32> {
    let r = length(p);
    let a = atan2(p.x, p.y);
    var c = vec3<f32>(1.0, 0.80, 0.47) * (1.25 - 0.35 * r / 4.0);
    let tick = abs(fract(a / 6.28318 * 12.0 + 0.5) - 0.5) / 12.0 * 6.28318 * r;
    c = mix(c, vec3<f32>(0.10, 0.04, 0.015), smoothstep(0.40, 0.15, tick) * smoothstep(2.45, 2.7, r));
    let e1 = vec2<f32>(sin(-0.42), cos(-0.42)) * 3.0;
    let e2 = vec2<f32>(sin(-0.03), cos(-0.03)) * 2.1;
    let d = min(seg_d(p, vec2<f32>(0.0), e1) - 0.22, seg_d(p, vec2<f32>(0.0), e2) - 0.36);
    c = mix(c, vec3<f32>(0.05, 0.02, 0.01), smoothstep(0.25, -0.1, d));
    return mix(c, vec3<f32>(0.30, 0.17, 0.06), smoothstep(3.75, 3.95, r));
}
fn shade_house(hh: House, h: Hit, w: vec3<f32>, t: f32) -> vec3<f32> {
    let far = length(vec2<f32>(w.x + 12.3, (w.z - 216.0) * 0.7));
    let hush = awake(t, far, 0.5); // street and flood lights go down with the windows, not quite out
    if (hh.kind >= 6.0) {
        var a = vec3<f32>(0.030, 0.035, 0.050);
        var em2 = vec3<f32>(0.0);
        if (h.f >= 4) { a = vec3<f32>(0.75, 0.82, 0.92); }
        else if (hh.kind == 7.0) {
            a = BOATWHITE * 0.6;
            let wb = aa_box(vec2<f32>((fract(h.l.x / 1.9) - 0.5) * 1.9, h.l.y - 1.35), vec2<f32>(0.62, 0.50));
            em2 = vec3<f32>(1.0, 0.60, 0.24) * 0.95 * wb;
        } else if (hh.id == 941.0) { a = mix(a, BOATWHITE, smoothstep(1.5, 1.8, h.l.y)); }
        else if (hh.id == 943.0) { a = mix(vec3<f32>(0.30, 0.05, 0.04), vec3<f32>(0.03), step(2.6, h.l.y)); }
        return a * (AMB + AMBER * 0.10 + lit(w, h.n, 0.35, 120.0)) + em2;
    }
    let stone = hh.kind >= 2.0;
    let roof = h.f >= 4;
    let up = w.y - ground_y(w.x, w.z);
    var col: vec3<f32>;
    let rnd = h1(hh.id, 21.0);
    let pool = smoothstep(0.35, 0.80, vnoise(vec2<f32>(w.x * 0.085 + 5.0, w.z * 0.05)));
    let street = AMBER * ((0.015 + 0.17 * pool) * exp(-max(up, 0.0) / 3.4) + 0.010) * (0.25 + 0.75 * hush);
    if (roof) {
        // snow on tiles: thin near the ridge, thick at the eaves
        let along = select(h.l.z, h.l.x, h.f >= 7);
        let e = (h.l.y - hh.h) / max(hh.rh, 0.2);
        let bare = smoothstep(0.56, 0.80, vnoise(vec2<f32>(along * 0.40 + hh.id * 3.1, e * 1.6)) * 0.60 + e * 0.40) * select(1.0, 0.25, stone);
        let tile = mix(vec3<f32>(0.16, 0.07, 0.055), vec3<f32>(0.08, 0.085, 0.11), step(0.5, rnd));
        var alb = mix(vec3<f32>(0.80, 0.86, 0.95), tile, bare * 0.85);
        if (hh.kind == 5.0) { alb = mix(vec3<f32>(0.10, 0.22, 0.20), vec3<f32>(0.75, 0.82, 0.92), smoothstep(0.34, 0.78, vnoise(vec2<f32>(along * 0.45 + 3.0, h.l.y * 0.22 + hh.id)) * 0.8 - 0.20 * e + 0.22 - 0.10 * along)); }
        let sky = AMB * (0.55 + 0.75 * h.n.y) * (0.75 + 0.25 * e);
        col = alb * (sky * vec3<f32>(1.32, 1.24, 1.12) + lit(w, h.n, 0.18, 110.0) * 0.92 + street * 0.10);
        // a soft lip of snow at the eaves
        col += alb * AMB * 0.5 * smoothstep(0.16, 0.0, e);
        return col;
    }
    let u = select(h.l.z, h.l.x, h.f == 1);
    let hw = select(hh.hz, hh.hx, h.f == 1);
    let v = h.l.y;
    var alb = mix(vec3<f32>(0.36, 0.25, 0.16), vec3<f32>(0.33, 0.19, 0.16), rnd);
    if (rnd > 0.55) { alb = vec3<f32>(0.24, 0.25, 0.27); }
    if (rnd > 0.72) { alb = vec3<f32>(0.46, 0.41, 0.33); }
    if (rnd > 0.86) { alb = vec3<f32>(0.17, 0.23, 0.27); }
    alb *= 0.56;
    if (stone) { alb = vec3<f32>(0.40, 0.32, 0.23); }
    let sky = AMB * 0.62;
    let occ = (0.40 + 0.60 * smoothstep(0.0, 2.6, hh.h - v)) * (0.55 + 0.45 * smoothstep(0.0, 1.6, hw - abs(u))) * (0.30 + 0.70 * smoothstep(0.0, 8.0, up));
    col = alb * ((sky + lit(w, h.n, 0.22, 110.0) * 0.62) * occ + street * 2.6);
    if (stone) {
        // flood light from the foot of each stage
        let fl = exp(-max(v, 0.0) / max(hh.h * 0.75, 4.0));
        let edge = 1.0 - 0.45 * smoothstep(0.55, 1.0, abs(u) / hw);
        col += alb * vec3<f32>(1.0, 0.62, 0.27) * (0.10 + 0.80 * fl) * edge * mix(occ, 1.0, 0.5) * (0.65 + 0.35 * max(-h.n.z, 0.0)) * (0.22 + 0.78 * hush);
        let nar = abs(fract(v / 6.4 + 0.5) - 0.5) * 6.4;
        if (hh.id == 901.0 || hh.id == 912.0 || hh.id == 921.0) {
            let op = aa_box(vec2<f32>(u, (fract(v / 8.2) - 0.55) * 8.2), vec2<f32>(0.75, 1.7));
            col = mix(col, vec3<f32>(0.9, 0.45, 0.13) * 0.55 * (0.2 + 0.8 * hush), op * step(5.0, v));
            col *= 1.0 + 0.25 * smoothstep(0.5, 0.1, nar) - 0.12 * smoothstep(0.9, 0.5, nar);
        }
        if (hh.id == 911.0 || hh.id == 923.0) {
            let op = aa_box(vec2<f32>((fract(u / 4.6) - 0.5) * 4.6, v - hh.h * 0.48), vec2<f32>(0.7, hh.h * 0.26));
            col = mix(col, vec3<f32>(1.0, 0.50, 0.16) * (0.15 + 0.75 * hush), op);
        }
        if (hh.kind == 4.0 && mirrored) { col = mix(col, vec3<f32>(0.62, 0.44, 0.21), 1.0 - smoothstep(1.8, 5.6, length(vec2<f32>(u, v - 5.1)))); }
        else if (hh.kind == 4.0) { col = mix(col, clock(vec2<f32>(u, v - 5.1)), step(length(vec2<f32>(u, v - 5.1)), 4.35)); }
        return col;
    }
    // windows
    let spx = 2.5 + 0.5 * h1(hh.id, 22.0);
    let cnt = max(floor((2.0 * hw - 1.0) / spx), 1.0);
    let uu = (u / (2.0 * hw - 0.9) + 0.5) * cnt;
    let vv = (v - 2.2) / 3.0;
    let cell = vec2<f32>(floor(uu), floor(vv));
    let wq = vec2<f32>((fract(uu) - 0.5) * (2.0 * hw) / cnt, (fract(vv) - 0.48) * 3.0);
    let inside = step(0.0, uu) * step(uu, cnt) * step(0.0, vv) * step(v, hh.h + hh.rh * 0.45);
    let win = aa_box(wq, vec2<f32>(0.58, 0.88)) * inside;
    let who = hash(cell + vec2<f32>(hh.id * 13.7 + f32(h.f) * 5.0, hh.id * 3.3));
    let phase = floor(t / 40.0 + who * 9.0) % 102.0;
    // a third of the houses sleep or are out on the bank, a few are wide awake, some have a cool lamp
    let home = h1(hh.id, 40.0);
    var share = 0.34;
    if (home < 0.36) { share = 0.05; }
    if (home > 0.82) { share = 0.62; }
    if (cell.y < 0.5) { share *= 0.45; }
    let on = step(1.0 - share, hash(vec2<f32>(who * 91.0, phase))) * select(awake(t, far, fract(who * 5.3)), 1.0, who > 0.965);
    var warm = mix(vec3<f32>(1.0, 0.45, 0.12), vec3<f32>(1.0, 0.70, 0.38), fract(who * 17.0));
    if (fract(who * 31.0 + home) < select(0.10, 0.55, home > 0.60 && home < 0.72)) { warm = vec3<f32>(0.42, 0.62, 0.95) * 0.75; }
    let em = mix(vec3<f32>(0.006, 0.009, 0.02) + lit(w, h.n, 0.6, 95.0) * 0.10, warm * (0.28 + 0.85 * fract(who * 7.7)), on);
    col = mix(col, em, win);
    col += warm * on * inside * 0.05 * exp(-length(wq) * 0.9);
    return col;
}

// nearest solid of the tile, its colour; s = 1e9 when the ray misses the town
struct Sam { c: vec3<f32>, s: f32 }
fn town(o: vec3<f32>, d: vec3<f32>, t: f32) -> Sam {
    var best: Hit;
    best.s = 1e9;
    var bi = 0u;
    var chim = false;
    let n = min(atomicLoad(&hn), MAXH);
    for (var i = 0u; i < n; i++) {
        let hh = hs[i];
        let h = trace(o, d, hh);
        if (h.s < best.s) { best = h; bi = i; chim = false; }
        if (hh.kind < 2.0) {
            let cz = hh.hz * (0.55 - 1.1 * fract(hh.id * 0.37));
            let cxl = hh.hx * 0.34 * sign(fract(hh.id * 0.53) - 0.5);
            let cs = cos(hh.yaw);
            let sn = sin(hh.yaw);
            let cc = House(hh.c + vec3<f32>(cxl * cs + cz * sn, hh.h + 0.4 * hh.rh, -cxl * sn + cz * cs), hh.yaw, 0.62, 0.62, 0.6 * hh.rh + 0.9, 0.25, 8.0, hh.id);
            let g = trace(o, d, cc);
            if (g.s < best.s) { best = g; bi = i; chim = true; }
        }
    }
    // the snowy slope between the houses
    var gs = 1e9;
    if (d.y < 0.20) {
        var za = QUAY + 2.0;
        var ea = (o.y + d.y * (za - o.z)) - ground_y(o.x + d.x * (za - o.z), za);
        if (ea > 0.0) {
            for (var k = 1; k <= 9; k++) {
                let zb = QUAY + 2.0 + f32(k) * 17.0;
                let eb = (o.y + d.y * (zb - o.z)) - ground_y(o.x + d.x * (zb - o.z), zb);
                if (eb < 0.0) { gs = mix(za, zb, ea / (ea - eb)) - o.z; break; }
                za = zb;
                ea = eb;
            }
        } else { gs = QUAY - o.z; }
    }
    var r: Sam;
    r.s = min(best.s, gs);
    if (r.s > 1e8) { return r; }
    let w = o + d * r.s;
    if (gs < best.s) {
        if (gs < QUAY - o.z + 0.01) {
            // stone quay, a lip of snow on top, warm under the lamps
            let lamp = 1.0 - abs(fract(w.x / 13.0) - 0.5) * 2.0;
            let snow = smoothstep(2.8, 3.2, w.y) * 0.6;
            let st = vec3<f32>(0.13, 0.12, 0.13) * (0.7 + 0.6 * vnoise(w.xy * vec2<f32>(0.8, 2.2)));
            r.c = mix(st, vec3<f32>(0.8), snow) * (AMB * 0.8 + AMBER * (0.03 + 0.42 * (1.0 - lamp) * (1.0 - lamp)) * smoothstep(-1.0, 3.5, w.y) + lit(w, vec3<f32>(0.0, 0.3, -0.95), 0.4, 95.0) * 0.6);
        } else {
            let n2 = normalize(vec3<f32>(0.0, 1.0, -0.25));
            let tr = smoothstep(0.52, 0.72, fbm(w.xz * vec2<f32>(0.16, 0.10), 3));
            let alb = mix(vec3<f32>(0.75, 0.82, 0.92), vec3<f32>(0.035, 0.05, 0.05), tr);
            r.c = alb * (AMB * 1.2 + lit(w, n2, 0.35, 95.0) * 0.9 + AMBER * 0.10 * vnoise(w.xz * 0.09));
        }
    } else {
        if (chim) {
            let a = select(vec3<f32>(0.10, 0.05, 0.04), vec3<f32>(0.78, 0.84, 0.94), best.f >= 4);
            r.c = a * (AMB * 1.2 + lit(w, best.n, 0.25, 110.0) * 0.9);
        } else {
            r.c = shade_house(hs[bi], best, w, t);
            if (hs[bi].kind < 2.0 || best.f >= 4) { r.c = mix(knee(r.c, 0.17, 0.45), r.c, select(0.0, 1.0, best.f < 4 && r.c.r > 0.42 && r.c.b < r.c.r * 0.6)); }
        }
    }
    return r;
}

// ---------- the crowd on the near bank: x on screen, distance, height, pose
fn person(cm: Cam, i: i32) -> vec4<f32> {
    if (cm.up < 0.5) {
        var a = array<vec4<f32>, 20>(
            vec4<f32>(11.0, 21.4, 1.84, 3.0), vec4<f32>(20.5, 21.6, 1.68, 2.0),
            vec4<f32>(61.0, 23.0, 1.75, 1.0), vec4<f32>(72.0, 22.2, 1.20, 0.0),
            vec4<f32>(106.0, 21.9, 1.82, 7.0), vec4<f32>(116.0, 22.7, 1.66, 0.0),
            vec4<f32>(126.5, 21.7, 1.78, 2.0), vec4<f32>(137.0, 21.3, 1.18, 1.0),
            vec4<f32>(172.0, 24.0, 1.74, 6.0), vec4<f32>(206.0, 21.5, 1.86, 5.0),
            vec4<f32>(217.5, 21.8, 1.67, 0.0), vec4<f32>(233.0, 21.2, 0.78, 8.0),
            vec4<f32>(271.0, 23.6, 1.72, 4.0), vec4<f32>(307.0, 22.0, 1.80, 0.0),
            vec4<f32>(315.5, 21.8, 1.70, 3.0), vec4<f32>(367.0, 23.4, 1.78, 7.0),
            vec4<f32>(377.0, 22.8, 1.66, 2.0), vec4<f32>(408.0, 21.6, 1.16, 6.0),
            vec4<f32>(419.0, 21.5, 1.80, 1.0), vec4<f32>(466.0, 22.6, 1.76, 0.0));
        return a[i];
    }
    var b = array<vec4<f32>, 20>(
        vec4<f32>(11.0, 13.3, 1.84, 3.0), vec4<f32>(24.0, 13.5, 1.68, 2.0),
        vec4<f32>(62.0, 17.2, 1.74, 1.0), vec4<f32>(71.0, 16.6, 1.20, 0.0),
        vec4<f32>(106.0, 13.2, 1.82, 7.0), vec4<f32>(119.0, 13.9, 1.66, 0.0),
        vec4<f32>(160.0, 17.8, 1.78, 2.0), vec4<f32>(150.0, 17.4, 1.18, 1.0),
        vec4<f32>(114.0, 18.6, 1.74, 6.0), vec4<f32>(206.0, 13.4, 1.86, 5.0),
        vec4<f32>(221.0, 13.6, 1.67, 0.0), vec4<f32>(163.0, 13.0, 0.78, 8.0),
        vec4<f32>(263.0, 14.4, 1.72, 4.0), vec4<f32>(36.0, 18.4, 1.80, 0.0),
        vec4<f32>(44.0, 18.2, 1.70, 3.0), vec4<f32>(238.0, 18.0, 1.78, 7.0),
        vec4<f32>(247.0, 17.7, 1.66, 2.0), vec4<f32>(209.0, 18.3, 1.16, 6.0),
        vec4<f32>(69.0, 13.5, 1.80, 1.0), vec4<f32>(186.0, 18.9, 1.76, 0.0));
    return b[i];
}
fn sway(i: i32, t: f32) -> f32 {
    let s = f32(i);
    return 0.018 * sin(t * (0.7 + 0.23 * fract(s * 0.37)) + s * 2.1) + 0.010 * sin(t * 1.9 + s);
}
// the raised hand, in the person's own units
fn hand(i: i32, t: f32) -> vec2<f32> {
    let s = f32(i);
    return vec2<f32>(0.25 + 0.05 * sin(t * 1.3 + s), 1.10 + 0.035 * sin(t * 1.9 + s * 1.7));
}
fn has_sparkler(pose: f32) -> bool { return pose == 1.0 || pose == 4.0; }
// how high the arms are: a cheer runs through the crowd when a shell opens, not all of them every time
fn cheer(i: i32) -> f32 {
    var c = 0.0;
    for (var k = 0; k < NALL; k++) {
        let s = wsh[k];
        if (s.on < 0.5) { continue; }
        let r = h1(f32(i), s.seed + 70.0);
        if (s.kind != 0 && r > 0.50) { continue; }
        let a = s.age - 0.25 - 1.0 * h1(f32(i), s.seed + 71.0) - select(0.0, 0.5, s.kind == 6);
        // a press's cheer is over with its last ember
        let last = select(1.0, 1.0 - smoothstep(s.life - 1.0, s.life - 0.05, s.age), s.kind == 8);
        c = max(c, smoothstep(0.0, 0.40, a) * (1.0 - smoothstep(1.3 + r, 2.2 + r, a)) * last);
    }
    return c;
}
// while the town is dark: 1
fn hushed(t: f32) -> f32 {
    let p = t - floor(t / ACT) * ACT;
    return smoothstep(DARK + 0.6, DARK + 2.0, p) * (1.0 - smoothstep(BACK - 0.6, BACK + 0.8, p));
}
fn torch(i: i32) -> bool { return i == 3 || i == 8 || i == 13 || i == 17 || i == 19; }
fn folk(cm: Cam, i: i32, t: f32) -> Folk {
    let p = person(cm, i);
    var r: Folk;
    r.x = p.x;
    r.y = cm.yh + cm.fl * (EYE - BANK) / p.y;
    r.h = cm.fl * p.z / p.y;
    r.pose = p.w;
    r.z = p.y;
    r.m = p.z;
    r.ch = cheer(i);
    // in the dark some hold up a phone's light
    if (torch(i)) { r.ch = max(r.ch, hushed(t)); }
    // and two pairs kiss under the great willow
    let p_ = t - floor(t / ACT) * ACT;
    r.ki = smoothstep(42.0, 43.2, p_) * (1.0 - smoothstep(46.6, 47.8, p_));
    var hd = hand(i, t) + vec2<f32>(0.05, 0.16);
    if (torch(i)) { hd = hand(i, t) + vec2<f32>(0.0, 0.04); }
    let fl = select(1.0, -1.0, (i & 1) == 1);
    r.sp = vec2<f32>(r.x + (hd.x * fl + sway(i, t) * hd.y) * r.h, r.y - hd.y * r.h);
    return r;
}
fn tap(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ra, rb, h);
}
fn sm(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
// a figure seen from behind: q in heights, y up from the feet; distance and part
// (0 coat, 1 legs, 2 hat, 3 scarf, 4 child's coat, 5 child's hat, 6 a lit phone, 7 dog)
// pose: 0 hands in pockets, 1 and 4 a sparkler, 2 and 3 a pair leaning together, 5 a child on the
// shoulders, 6 both arms up, 7 filming, 8 a dog
fn figure(q0: vec2<f32>, i: i32, pose: i32, t: f32, ch: f32, ki: f32) -> vec2<f32> {
    var q = q0;
    if (pose != 8 && pose != 5) { q.y -= 0.030 * ch * abs(sin(t * 5.2 + f32(i) * 1.3)); }
    let s = f32(i);
    let v1 = fract(s * 0.618 + 0.13);
    let v2 = fract(s * 0.414 + 0.37);
    let v3 = fract(s * 0.732 + 0.71);
    if (pose == 8) {
        let wag = 0.09 * sin(t * 7.0) * smoothstep(-0.2, 0.6, sin(t * 0.5));
        var g = length((q - vec2<f32>(-0.12, 0.23)) * vec2<f32>(0.92, 1.0)) - 0.235;
        g = sm(g, tap(q, vec2<f32>(-0.06, 0.34), vec2<f32>(0.10, 0.70), 0.205, 0.145), 0.10);
        g = sm(g, tap(q, vec2<f32>(0.10, 0.70), vec2<f32>(0.14, 0.90), 0.125, 0.120), 0.06);
        g = sm(g, tap(q, vec2<f32>(0.18, 0.93), vec2<f32>(0.36, 1.02), 0.078, 0.046), 0.04);
        g = min(g, tap(q, vec2<f32>(0.07, 0.96), vec2<f32>(-0.02, 0.86), 0.052, 0.030));
        g = min(g, tap(q, vec2<f32>(0.14, 0.55), vec2<f32>(0.17, 0.03), 0.078, 0.052));
        g = min(g, tap(q, vec2<f32>(-0.06, 0.05), vec2<f32>(0.08, 0.03), 0.060, 0.045));
        g = min(g, tap(q, vec2<f32>(-0.30, 0.08), vec2<f32>(-0.60, 0.15 + wag), 0.062, 0.030));
        return vec2<f32>(g, 7.0);
    }
    q.x -= sway(i, t) * q.y;
    let fl = select(1.0, -1.0, (i & 1) == 1);
    q.x *= fl;
    if (pose == 3 || pose == 2) { q.x -= (0.06 + 0.050 * ki) * q.y * q.y; }
    q.x += (v2 - 0.5) * 0.05 * sin(q.y * 4.0);
    let wd = 0.88 + 0.26 * v3;
    let lng = 0.24 + 0.22 * v1;
    let st = 0.020 + 0.030 * v2;
    let legs = min(tap(q, vec2<f32>(-0.050, 0.45), vec2<f32>(-0.045 - st, 0.015), 0.062, 0.040), tap(q, vec2<f32>(0.050, 0.45), vec2<f32>(0.050 + st * 0.4, 0.035), 0.062, 0.040));
    var coat = tap(q, vec2<f32>(0.0, lng + 0.10), vec2<f32>(0.0, 0.70), 0.135 * wd, 0.100 * wd);
    // the hem is cut straight, not round
    coat = max(coat, lng - q.y + 0.02 * sin(q.x * 14.0 + s));
    coat = sm(coat, tap(q, vec2<f32>(-0.072 * wd, 0.742), vec2<f32>(0.072 * wd, 0.752), 0.052, 0.052), 0.06);
    let sx = 0.112 * wd;
    // left arm: pocket, round the other's back, or up
    var la = min(tap(q, vec2<f32>(-sx, 0.745), vec2<f32>(-sx - 0.062, 0.575), 0.048, 0.043), tap(q, vec2<f32>(-sx - 0.062, 0.575), vec2<f32>(-sx - 0.005, 0.46), 0.043, 0.036));
    var ra = min(tap(q, vec2<f32>(sx, 0.745), vec2<f32>(sx + 0.058, 0.580), 0.048, 0.043), tap(q, vec2<f32>(sx + 0.058, 0.580), vec2<f32>(sx + 0.002, 0.47), 0.043, 0.036));
    if (pose == 2 || pose == 3) { ra = min(tap(q, vec2<f32>(sx, 0.745), vec2<f32>(0.21, 0.66), 0.046, 0.042), tap(q, vec2<f32>(0.21, 0.66), vec2<f32>(0.31, 0.70), 0.042, 0.034)); }
    // arms go up from the pockets, through the side
    let up = select(ch, 1.0, pose == 1 || pose == 4);
    if (pose == 1 || pose == 6 || pose == 4 || (pose == 0 && ch > 0.01)) {
        let hd = mix(vec2<f32>(sx + 0.03, 0.47), hand(i, t), up) + vec2<f32>(0.22 * up * (1.0 - up), 0.0);
        let el = mix(vec2<f32>(sx + 0.060, 0.580), vec2<f32>(0.215, 0.86), up);
        ra = min(tap(q, vec2<f32>(sx, 0.745), el, 0.048, 0.040), tap(q, el, hd, 0.040, 0.027));
    }
    if ((pose == 6 || ((pose == 0 || pose == 2 || pose == 3) && v2 > 0.3 && !torch(i))) && ch > 0.01) {
        let h2 = hand(i, t + 0.6);
        let el = mix(vec2<f32>(-sx - 0.062, 0.575), vec2<f32>(-0.215, 0.85), ch);
        la = min(tap(q, vec2<f32>(-sx, 0.745), el, 0.048, 0.040), tap(q, el, mix(vec2<f32>(-sx - 0.03, 0.46), vec2<f32>(-h2.x * 0.8, h2.y - 0.03), ch) - vec2<f32>(0.22 * ch * (1.0 - ch), 0.0), 0.040, 0.027));
    }
    if (pose == 7) {
        ra = min(tap(q, vec2<f32>(sx, 0.745), vec2<f32>(0.185, 0.80), 0.048, 0.040), tap(q, vec2<f32>(0.185, 0.80), vec2<f32>(0.105, 1.00), 0.038, 0.028));
        la = min(tap(q, vec2<f32>(-sx, 0.745), vec2<f32>(-0.150, 0.83), 0.048, 0.040), tap(q, vec2<f32>(-0.150, 0.83), vec2<f32>(0.005, 1.01), 0.038, 0.026));
    }
    coat = min(sm(coat, ra, 0.015), la);
    let hc = vec2<f32>(0.012 * (v2 - 0.5), 0.888);
    let scarf = tap(q, vec2<f32>(-0.036, 0.812), vec2<f32>(0.036, 0.816), 0.034, 0.034);
    var head = length((q - hc) * vec2<f32>(1.14, 0.95)) - 0.060;
    if (v3 < 0.34) {
        // a hood with its fur rim
        head = sm(tap(q, hc - vec2<f32>(0.0, 0.05), hc + vec2<f32>(0.0, 0.022), 0.066, 0.066), tap(q, vec2<f32>(0.0, 0.80), vec2<f32>(0.0, 0.83), 0.07, 0.06), 0.03);
    } else if (v3 < 0.78) {
        head = min(head, tap(q, hc + vec2<f32>(0.0, 0.012), hc + vec2<f32>(0.0, 0.040), 0.066, 0.050));
        if (v1 > 0.4) { head = min(head, length(q - hc - vec2<f32>(0.0, 0.112)) - 0.024); }
    } else {
        // a brimmed hat
        head = min(head, min(tap(q, hc + vec2<f32>(-0.078, 0.010), hc + vec2<f32>(0.078, 0.018), 0.011, 0.011), tap(q, hc + vec2<f32>(0.0, 0.03), hc + vec2<f32>(0.0, 0.065), 0.052, 0.046)));
    }
    var r = vec2<f32>(coat, 0.0);
    if (legs < r.x) { r = vec2<f32>(legs, 1.0); }
    if (head < r.x) { r = vec2<f32>(head, 2.0); }
    if (scarf < r.x) { r = vec2<f32>(scarf, 3.0); }
    if (pose == 7) {
        let ph = max(abs(q.x - 0.055) - 0.048, abs(q.y - 1.035) - 0.030);
        if (ph < r.x) { r = vec2<f32>(ph, 6.0); }
    }
    if (pose == 5) {
        // a child on the shoulders
        let c = q - vec2<f32>(0.0, 0.79);
        var kid = tap(c, vec2<f32>(0.0, 0.16), vec2<f32>(0.0, 0.30), 0.086, 0.064);
        let wv = vec2<f32>(0.17, mix(0.17, 0.46, 0.25 + 0.75 * up) + 0.035 * sin(t * 4.6) * up);
        kid = min(kid, min(tap(c, vec2<f32>(0.06, 0.30), wv, 0.034, 0.024), tap(c, vec2<f32>(-0.06, 0.30), vec2<f32>(-0.18, wv.y - 0.03 + 0.03 * sin(t * 4.0 + 1.0) * up), 0.034, 0.024)));
        kid = min(kid, min(tap(c, vec2<f32>(0.06, 0.12), vec2<f32>(0.085, -0.08), 0.034, 0.028), tap(c, vec2<f32>(-0.06, 0.12), vec2<f32>(-0.085, -0.08), 0.034, 0.028)));
        let chh = min(length(c - vec2<f32>(0.0, 0.415)) - 0.060, length(c - vec2<f32>(0.0, 0.50)) - 0.022);
        if (kid < r.x) { r = vec2<f32>(kid, 4.0); }
        if (chh < r.x) { r = vec2<f32>(chh, 5.0); }
    }
    return r;
}
fn coat_col(i: i32, part: i32) -> vec3<f32> {
    let s = fract(f32(i) * 0.618 + f32(part / 4) * 0.37);
    if (part == 1) { return vec3<f32>(0.022, 0.022, 0.032); }
    if (part == 7) { return vec3<f32>(0.17, 0.095, 0.045); }
    var c = vec3<f32>(0.045, 0.060, 0.11);
    if (s > 0.25) { c = vec3<f32>(0.17, 0.026, 0.030); }
    if (s > 0.42) { c = vec3<f32>(0.13, 0.085, 0.045); }
    if (s > 0.62) { c = vec3<f32>(0.035, 0.075, 0.070); }
    if (s > 0.80) { c = vec3<f32>(0.065, 0.062, 0.078); }
    if (part == 2 || part == 5) {
        let k = fract(s * 7.0);
        c = select(select(vec3<f32>(0.20, 0.035, 0.035), c * 0.8, k > 0.35), vec3<f32>(0.22, 0.19, 0.16), k > 0.75);
    }
    if (part == 3) { c = mix(vec3<f32>(0.24, 0.17, 0.09), vec3<f32>(0.07, 0.11, 0.20), step(0.5, fract(s * 5.0))); }
    return c;
}
// the snow of the near bank: soft drifts, trodden round the crowd
fn bank(g: vec2<f32>) -> f32 {
    return 0.95 * vnoise(g * vec2<f32>(0.34, 0.42)) + 0.20 * vnoise(g * vec2<f32>(1.2, 1.3) + 9.0) + 0.022 * vnoise(g * 5.5);
}

// ---------- sparks into the tile's list. cls 0 behind the town, 1 in front, 2 mirrored in the water
struct Box { lo: vec2<f32>, hi: vec2<f32> }
fn push(bx: Box, a: vec2<f32>, b: vec2<f32>, col: vec3<f32>, ia: f32, ib: f32, w: f32, cls: f32) {
    let pad = w * 2.0 + 4.0 + select(0.0, 7.0, cls == 2.0);
    if (any(max(a, b) < bx.lo - pad) || any(min(a, b) > bx.hi + pad)) { return; }
    if (max(ia, ib) < 0.006) { return; }
    let i = atomicAdd(&segn, 1u);
    if (i >= MAXSEG) { return; }
    let m = max(max(col.r, col.g), max(col.b, 0.001));
    segs[i] = vec4<u32>(pack2x16snorm(a / 1024.0), pack2x16snorm(b / 1024.0),
        pack4x8unorm(vec4<f32>(col / m, (cls * 64.0 + min(w, 3.9) * 16.0) / 255.0)), pack2x16float(vec2<f32>(ia * m, ib * m)));
}
fn spark_pos(s: Shell, v: vec2<f32>, tau: f32) -> vec2<f32> {
    let e = 1.0 - exp(-s.k * tau);
    return s.c + v * (s.r * e) + vec2<f32>(3.0 * tau, s.g * (tau - e / s.k));
}
// where the ember a star shed at `tb` is now: it hangs, drifts and settles
fn shed_pos(s: Shell, v: vec2<f32>, tb: f32, sag: f32) -> vec2<f32> {
    let a = s.age - tb;
    return spark_pos(s, v, tb) + vec2<f32>(3.0, sag) * a;
}
// the water's picture of the sky, folded shorter so that it lies in the river and not under the bank
fn mir(cm: Cam, y: f32) -> f32 {
    let w = cm.yh + cm.fl * EYE / QUAY + 2.0;
    return w + (w - y) * mix(0.50, 0.42, cm.up);
}
fn both(cm: Cam, bx: Box, a: vec2<f32>, b: vec2<f32>, c: vec3<f32>, ia: f32, ib: f32, w: f32, cls: f32, h1_: bool, h2_: bool) {
    if (h1_) { push(bx, a, b, c, ia, ib, w, cls); }
    if (h2_) { push(bx, vec2<f32>(a.x, mir(cm, a.y)), vec2<f32>(b.x, mir(cm, b.y)), c, ia * 0.46, ib * 0.46, 1.4, 2.0); }
}
// comets that rise from the quay one after another and break into small stars
fn fan_spark(cm: Cam, bx: Box, s: Shell, j: i32) {
    let foot = vec2<f32>(s.x0, cm.yh + cm.fl * (EYE - 3.0) / QUAY);
    let w = s.r * 0.72 + 14.0;
    if (bx.hi.x < foot.x - w || bx.lo.x > foot.x + w || bx.hi.y < foot.y - s.r - 26.0) { return; }
    let i = select(j % 5, j / 8, j < 40);
    let fi = f32(i);
    let order = select(fi, 4.0 - fi, s.seed % 2.0 > 0.5);
    let tt = s.age - 0.26 * order;
    if (tt < 0.0) { return; }
    let an = (fi - 2.0) * 0.26;
    let v = vec2<f32>(sin(an), -cos(an)) * (1.0 - 0.10 * abs(fi - 2.0));
    var q = s;
    q.c = foot;
    q.age = tt;
    let top = 1.55;
    if (j < 40) {
        let k = f32(j % 8);
        let ta = min(tt - 1.5 * k / 8.0, top);
        let tb = clamp(tt - 1.5 * (k + 1.0) / 8.0, 0.0, top);
        if (ta <= tb) { return; }
        let lit_run = 0.65 + 0.7 * h1(f32(j) + s.seed, floor(s.age * 8.0));
        let u = k / 8.0;
        let a = shed_pos(q, v, ta, 5.0);
        let b = shed_pos(q, v, tb, 5.0);
        let on = 1.2 * smoothstep(0.0, 0.2, tt);
        both(cm, bx, a, b, mix(GOLD, EMBER, u * 0.7), on * pow(1.0 - u, 1.4) * lit_run, on * pow(0.875 - u, 1.4) * lit_run, 0.95, 3.0, true, (j & 1) == 0);
        return;
    }
    let a = tt - top + 0.06;
    let r1 = h1(f32(j) + s.seed * 3.7, 31.0);
    let r2 = h1(f32(j) + s.seed * 3.7, 32.0);
    let life = 0.9 + 0.7 * r2;
    if (a < 0.0 || a > life) { return; }
    let an2 = f32(j) * 2.39996 + r1;
    let d = vec2<f32>(cos(an2), sin(an2)) * sqrt(r1) * s.r * 0.15;
    let c0 = spark_pos(q, v, top);
    let e = 1.0 - exp(-3.0 * a);
    let e2 = 1.0 - exp(-3.0 * max(a - 0.16, 0.0));
    let u = a / life;
    let x = c0 + d * e + vec2<f32>(3.0 * a, 7.0 * a * a);
    let y = c0 + d * e2 + vec2<f32>(3.0 * a, 7.0 * max(a - 0.16, 0.0) * a);
    both(cm, bx, x, y, mix(s.c1, EMBER, smoothstep(0.6, 1.0, u)), 1.1 * (1.0 - u), 0.2 * (1.0 - u), 0.8, 3.0, true, (j & 1) == 0);
}
fn spark(cm: Cam, bx: Box, s: Shell, j: i32) {
    if (s.on < 0.5 || s.age < 0.0 || s.age > s.life) { return; }
    if (s.kind == 6) { fan_spark(cm, bx, s, j); return; }
    let lowest = s.g * s.age + 12.0;
    let rr = s.r * 1.14 + 8.0;
    let hit1 = !(any(bx.hi < s.c - rr) || any(bx.lo > s.c + vec2<f32>(rr + 30.0, rr + lowest)));
    let hit2 = !(bx.hi.x < s.c.x - rr - 8.0 || bx.lo.x > s.c.x + rr + 38.0 || bx.hi.y < mir(cm, s.c.y + rr + lowest) - 12.0 || bx.lo.y > mir(cm, s.c.y - rr) + 12.0);
    if (!hit1 && !hit2) { return; }
    let front = s.kind == 8;
    let cls = select(select(0.0, 1.0, front), 3.0, s.kind == 0);
    let fj = f32(j);
    let r1 = h1(fj + s.seed * 3.7, 31.0);
    let r2 = h1(fj + s.seed * 3.7, 32.0);
    let r3 = h1(fj + s.seed * 3.7, 33.0);
    let cnt = f32(NSPARK);
    let zc = 1.0 - 2.0 * (fj + 0.5) / cnt;
    let phi = fj * 2.39996 + s.seed + r1 * 0.5;
    var dir = vec2<f32>(cos(phi), sin(phi)) * sqrt(max(1.0 - zc * zc, 0.0));
    var sp = 0.88 + 0.18 * r2;
    var col = s.c1;       // the star
    var trail = s.c1;     // what it sheds
    var tail = 0.40;
    var segn_ = 2;
    var sag = 0.0;
    var wdt = 0.85;
    var amp = s.amp;
    var life = s.life * (0.70 + 0.30 * r3);
    var u = s.age / life;
    var fadep = 1.15;
    if (s.kind == 0 || s.kind == 7) {
        // willow: few heavy stars, long sinking boughs of gold
        if (j >= select(84, 116, s.kind == 0)) { return; }
        sp = 0.55 + 0.50 * r2;
        tail = min(0.5 + s.age * 0.75, select(3.4, 4.6, s.kind == 0));
        segn_ = 6;
        sag = 3.0;
        wdt = 0.70;
        amp *= 0.95;
        life = s.life * (0.80 + 0.20 * r3);
        u = s.age / life;
        fadep = 0.62;
    } else if (s.kind == 1) {
        if (fj > cnt * 0.80) {
            sp = 0.42;
            col = s.c2;
            trail = s.c2;
            dir = vec2<f32>(cos(phi), sin(phi)) * sqrt(r1);
        }
    } else if (s.kind == 2) {
        // gold boughs whose tips take the colour
        sp = 0.76 + 0.28 * r2;
        tail = 0.95;
        segn_ = 4;
        sag = 2.0;
        trail = s.c2;
        wdt = 0.80;
    } else if (s.kind == 3) {
        // a tilted ring and a loose heart
        if (j < 56) {
            let a = fj / 56.0 * 6.28318 + r1 * 0.05;
            let ta = s.seed * 1.7;
            let v = vec2<f32>(cos(a), sin(a) * 0.40);
            dir = vec2<f32>(v.x * cos(ta * 0.4) - v.y * sin(ta * 0.4) * 0.6, v.x * sin(ta * 0.4) * 0.5 + v.y);
            sp = 1.08;
        } else { sp = 0.50 + 0.12 * r2; col = s.c2; trail = s.c2; }
    } else if (s.kind == 4) {
        sp = 0.45 + 0.60 * r2;
        tail = 0.5;
        wdt = 0.75;
    } else if (s.kind == 5) {
        // palm: a few thick fronds, the rest of the stars are the glitter they shed
        let fr = f32(j % 15);
        let w1 = h1(fr + s.seed, 35.0);
        let an = -1.5708 + (fr / 14.0 - 0.5) * 4.3 + (w1 - 0.5) * 0.22;
        dir = vec2<f32>(cos(an), sin(an) * 0.92);
        sp = 0.74 + 0.32 * h1(fr + s.seed, 36.0);
        if (j < 15) {
            tail = min(0.4 + s.age * 0.7, 1.9);
            segn_ = 7;
            sag = 5.0;
            wdt = 1.30;
            amp *= 1.15;
            life = s.life * (0.80 + 0.2 * w1);
            u = s.age / life;
        } else {
            let tb = 0.08 + r3 * r3 * 2.4;
            let a = s.age - tb;
            let lf = 0.6 + 1.5 * r1;
            if (a < 0.0 || a > lf) { return; }
            let q = spark_pos(s, dir * sp, tb) + vec2<f32>(3.0 * a + (r2 - 0.5) * 9.0 * a, 4.0 * a + 4.0 * a * a);
            let tw_ = 0.45 + 0.9 * h1(fj, floor(s.age * 8.0) + 9.0);
            let w0 = (1.0 - a / lf);
            both(cm, bx, q, q - vec2<f32>(0.0, 1.5), mix(EMBER, s.c2, w0), 0.85 * w0 * tw_, 0.4 * w0 * tw_, 0.65, cls, hit1, hit2 && (j & 1) == 0);
            return;
        }
    } else {
        // a press: a crown of gold, its tips turn
        sp = 0.62 + 0.42 * r2;
        tail = 0.95;
        segn_ = 3;
        amp *= 0.85;
        wdt = 0.80;
        trail = GOLD;
        col = mix(GOLD, s.c2, smoothstep(0.22, 0.42, u));
    }
    if (u > 1.0) { return; }
    // white heat, the shell's colour, then dull red
    var c = mix(vec3<f32>(1.0, 0.82, 0.58), col, smoothstep(0.0, 0.20, s.age));
    let willow = s.kind == 0 || s.kind == 7;
    c = mix(c, mix(EMBER, col * 0.55, 0.55), smoothstep(select(0.66, 0.74, willow), 1.0, u) * 0.85);
    var inten = amp * (0.70 * exp(-s.age * 3.0) + 1.10 * pow(1.0 - u, fadep)) * (0.16 + 0.84 * smoothstep(0.02, 0.34, s.age)) * (0.72 + 0.5 * r1);
    // late embers gutter
    inten *= 1.0 - smoothstep(0.45, 0.9, u) * select(0.50, 0.28, willow) * (0.5 + 0.5 * sin(s.age * (7.0 + 6.0 * r2) + r1 * 40.0));
    if (s.kind == 4) {
        let tw2 = h1(fj, floor(s.age * 7.0 + r3) + 50.0);
        let cr = smoothstep(0.22, 0.40, u);
        inten *= mix(1.0, 0.30 + 3.0 * step(0.66, tw2), cr);
        c = mix(c, s.c2, cr * step(0.66, tw2) * 0.8);
        tail = mix(tail, 0.10, cr);
    }
    let tlen = tail * (0.78 + 0.44 * r3);
    var a = spark_pos(s, dir * sp, s.age);
    var ia = inten;
    let fs = f32(segn_);
    let long = segn_ >= 4;
    for (var k = 1; k <= segn_; k++) {
        let fk = f32(k) / fs;
        let tb = max(s.age - tlen * fk * (0.45 + 0.55 * fk), 0.0);
        let b = shed_pos(s, dir * sp, tb, sag);
        var ib = inten * 0.74 * pow(max(1.0 - fk, 0.0), select(2.0, 1.05, long));
        if (long) { ib *= 0.76 + 0.48 * h1(fj * 8.0 + f32(k), floor(s.age * 5.0 + r2)); }
        let cc = mix(mix(c, trail, smoothstep(0.0, 0.5, fk) * smoothstep(0.1, 0.4, s.age)), mix(EMBER, trail * 0.45, 0.55), fk * select(0.60, 0.42, willow));
        both(cm, bx, a, b, cc, ia, ib, wdt, cls, hit1, hit2 && k < 4 && s.age > 0.12);
        a = b;
        ia = ib;
        if (tb <= 0.0) { break; }
    }
}
// a shell on its way up: a wobbling head that sheds sparks
fn climb(bx: Box, p0: vec2<f32>, p1: vec2<f32>, u: f32, j: i32, seed: f32, front: bool, amp: f32, t: f32) {
    if (u <= 0.0 || u >= 1.15) { return; }
    let cls = select(0.0, 1.0, front);
    let fj = f32(j);
    let age = fract(h1(fj, seed + 3.0) + t * 1.6) * 0.42;
    let ub = u - age * (0.6 + 0.5 * h1(fj, 4.0));
    if (ub < 0.0 || ub > 1.0) { return; }
    let e = 1.0 - (1.0 - ub) * (1.0 - ub);
    var q = mix(p0, p1, e);
    q.x += sin(e * 9.0 + seed) * 1.2;
    let sd = (h1(fj, seed + 5.0) - 0.5);
    q += vec2<f32>(sd * 22.0 * age, 26.0 * age * age + 5.0 * age);
    let k = 1.0 - age / 0.42;
    push(bx, q, q + vec2<f32>(-sd * 2.0, -2.2), mix(EMBER, GOLD, k), amp * k * k, amp * 0.3 * k, 0.7, cls);
}

// limb n (1..255, a binary tree) of the bare tree that stands just out of the picture on the left
fn limb(cm: Cam, n: i32, t: f32) -> array<vec4<f32>, 2> {
    let port = cm.up > 0.5;
    var p = vec2<f32>(-13.0, select(96.0, 166.0, port));
    var ang = -1.40;
    var len = select(44.0, 58.0, port);
    var wd = 4.6;
    var lev = 0;
    for (var k = 0; k < 8; k++) { if ((n >> u32(k)) > 0) { lev = k; } }
    var a = p;
    var b = p;
    var wa = wd;
    var id = 1;
    for (var k = 0; k <= lev; k++) {
        if (k > 0) {
            let bit = (n >> u32(lev - k)) & 1;
            id = id * 2 + bit;
            let r1 = h1(f32(id), 67.0);
            let r2 = h1(f32(id), 62.0);
            if (bit == 0) { ang += 0.06 + 0.30 * r1; len *= 0.78 + 0.16 * r2; wd *= 0.70; }
            else { ang -= 0.30 + 0.45 * r1; len *= 0.50 + 0.28 * r2; wd *= 0.52; }
            if (k == 1 && bit == 0) { ang += 0.62; }
            if (k == 1 && bit == 1) { ang += 0.55; len *= 1.25; wd *= 1.25; }
            // the weight of the snow bends the far ends down a little
            ang += 0.045 * cos(ang) * f32(k) * 0.5 + 0.0035 * f32(k) * sin(t * 0.7 + f32(k) * 0.6 + r1 * 3.0);
        }
        a = b;
        b = a + vec2<f32>(cos(ang), sin(ang)) * len;
        wa = wd;
    }
    let bend = (h1(f32(id), 64.0) - 0.5) * 0.30 * len;
    return array<vec4<f32>, 2>(vec4<f32>(a, b), vec4<f32>(max(wa, 0.34), max(wa * 0.68, 0.24), bend, f32(id)));
}
// distance to a bent, tapering limb; x the distance, y the place along it
fn bough(p: vec2<f32>, g: vec4<f32>, w: vec4<f32>, fat: f32) -> vec2<f32> {
    let ba = g.zw - g.xy;
    let l2 = dot(ba, ba);
    let pa = p - g.xy;
    let h = clamp(dot(pa, ba) / l2, 0.0, 1.0);
    let nn = vec2<f32>(-ba.y, ba.x) / sqrt(l2);
    let c = g.xy + ba * h + nn * (w.z * 4.0 * h * (1.0 - h) * (0.6 + 0.8 * h));
    return vec2<f32>(length(p - c) - mix(w.x, w.y, h) * fat, h);
}
// a shell over another town, far behind the hills
fn far_spark(cm: Cam, bx: Box, i: i32, t: f32) {
    let per = 3.75;
    let n = floor(t / per) - f32(i / 30);
    let m = n - floor(n / 1088.0) * 1088.0;
    if (h1(m, 71.0) > 0.72) { return; }
    let age = t - (n + 0.6 * h1(m, 72.0)) * per;
    let life = 1.9;
    let fj = f32(i % 30);
    if (age < 0.0 || age > life) { return; }
    let u = age / life;
    let x = select(mix(8.0, 188.0, h1(m, 73.0)), mix(4.0, 92.0, h1(m, 73.0)), cm.up > 0.5);
    let c = vec2<f32>(x, cm.yh - 44.0 - 16.0 * h1(m, 74.0));
    let rr = 7.0 + 6.0 * h1(m, 75.0);
    let a = fj * 2.39996 + m + 1.3 * h1(fj, m + 0.3);
    let d = vec2<f32>(cos(a), sin(a)) * (0.35 + 0.65 * sqrt(h1(fj, m + 0.7))) * rr;
    let e = 1.0 - exp(-2.6 * age);
    let q = c + d * e + vec2<f32>(0.0, 2.2 * age * age);
    let k = h1(m, 76.0);
    let cl = select(select(GOLD, ROSE, k > 0.45), BLUE, k > 0.75);
    push(bx, q, c + d * (1.0 - exp(-2.6 * max(age - 0.12, 0.0))), mix(cl, EMBER, smoothstep(0.5, 1.0, u)), 0.34 * (1.0 - u) * (0.5 + h1(fj, m + 0.9)) * smoothstep(0.0, 0.14, age), 0.06 * (1.0 - u), 0.50, 0.0);
}
// paper lanterns let go from the town: warm, slow, each on its own way up
fn lantern(cm: Cam, i: i32, t: f32) -> vec4<f32> {
    let s = f32(i);
    let cnt = 42.0 + 2.0 * s;
    let cyc = t * cnt / DAY + fract(s * 0.4142 + 0.17);
    let u = fract(cyc);
    let n = floor(cyc) % cnt;
    let x0 = fract(h1(n, s + 81.0) + s * 0.38) * cm.vs.x;
    let x = x0 + 26.0 * u + 5.0 * sin(u * 11.0 + s * 2.0);
    let y = mix(cm.yh - 34.0, -10.0, pow(u, 0.85));
    let sz = mix(1.5, 2.9, h1(n, s + 82.0)) * mix(0.75, 1.15, u);
    return vec4<f32>(x, y, sz, smoothstep(0.0, 0.10, u) * (1.0 - smoothstep(0.88, 1.0, u)) * (0.86 + 0.14 * sin(t * 2.3 + s * 4.0)));
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>, @builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let cm = cam();
    let ft = f.time + PHASE;
    let t = ft - floor(ft / DAY) * DAY;
    let i = i32(li);
    // ---------- what touches this tile
    let ca = to_view(vec2<f32>(wg.xy * 16u));
    let cb = to_view(vec2<f32>(wg.xy * 16u) + 16.0);
    let bx = Box(min(ca, cb), max(ca, cb));
    let n0 = floor(t / SLOT);
    let wind = vec2<f32>(4.5, -1.1);
    // the shells and the lights first: everything below reads them
    if (i < NPRESS) { wpr[i] = pressed(cm, i); }
    if (i < NSHELL) { wsh[i] = shell(cm, n0 - f32(i), t); }
    else if (i < NALL) { wsh[i] = press_shell(cm, pressed(cm, i - NSHELL)); }
    if (li == 255u && all(wg.xy == vec2<u32>(0u))) { remember(f.aux[0]); }
    workgroupBarrier();
    if (i < NL) {
        var l: Light;
        if (i < NSHELL) {
            let s = wsh[i];
            l.s = s.c + vec2<f32>(2.0 * s.age, 3.0 * s.age);
            l.w = unproj(cm, s.c + vec2<f32>(0.0, 4.0), s.z - 12.0);
            if (s.kind == 6) {
                l.s = vec2<f32>(s.x0, cm.yh - s.r * 0.50);
                l.w = unproj(cm, l.s, 180.0);
            }
            l.r = s.r * select(1.20, 0.60, s.kind == 6);
            l.e = envelope(s);
            l.col = mix(s.c1, s.c2, 0.15) * 1.7;
            if (s.kind == 2) { l.col = mix(s.c2, s.c1, 0.60) * 1.7; }
        } else if (i != 6) {
            let s = wsh[select(5, 6, i == 7)];
            l.w = unproj(cm, s.c + vec2<f32>(0.0, 6.0), 130.0);
            l.s = s.c + vec2<f32>(2.0 * s.age, 5.0 * s.age);
            l.r = s.r * 1.30;
            l.e = envelope(s);
            l.col = mix(GOLD, s.c2, 0.35 * smoothstep(0.5, 1.3, s.age)) * 1.7;
        } else {
            // the climbing rocket's own small light
            let pr = wpr[0];
            let u = clamp(pr.t / pr.rise, 0.0, 1.0);
            let e = 1.0 - (1.0 - u) * (1.0 - u);
            l.s = mix(pr.p, pr.c, e);
            l.w = unproj(cm, l.s, 70.0);
            l.r = 15.0;
            l.e = pr.on * 0.40 * smoothstep(0.0, 0.1, pr.t) * (1.0 - smoothstep(pr.rise * 0.95, pr.rise + 0.35, pr.t));
            l.col = GOLD * 1.6;
        }
        wl[i] = l;
    }
    if (i < NPUFF) {
        var s: Shell;
        var pa = 1.0;
        if (i < NPUFF - 2) { s = shell(cm, n0 - f32(i), t); }
        else { s = wsh[NSHELL + i - (NPUFF - 2)]; pa = (1.0 - smoothstep(2.6, 4.0, wpr[i - (NPUFF - 2)].t)) * wpr[i - (NPUFF - 2)].amp; }
        var q: Puff;
        let a = max(s.age, 0.0);
        q.c = s.c + wind * a + vec2<f32>(0.0, min(a * 3.0, 9.0));
        q.r = s.r * (0.42 + 0.40 * (1.0 - exp(-a * 1.4))) + a * 2.0;
        if (s.kind == 6) { q.c = vec2<f32>(s.x0, cm.yh - s.r * 0.55) + wind * a; q.r = s.r * 0.45 + a * 2.0; }
        q.d = s.on * smoothstep(0.1, 1.5, a) * exp(-a / 9.0) * (1.0 - smoothstep(10.0, 15.0, a)) * pa;
        q.seed = s.seed;
        q.age = s.age;
        q.x0 = s.x0;
        q.y1 = s.c.y;
        q.x1 = s.c.x;
        q.on = select(s.on, 0.0, s.kind == 6);
        wp[i] = q;
    }
    for (var m = 0; m < 4; m++) {
        let g = i + m * 256;
        spark(cm, bx, wsh[g / NSPARK], g % NSPARK);
    }
    if (i < 160) {
        let k = i / 32;
        if (k < 2) {
            let s = wsh[k];
            if (s.on > 0.5 && s.kind != 6) { climb(bx, vec2<f32>(s.x0, cm.yh + 6.0), s.c, (s.age + RISE) / RISE, i % 32, s.seed, false, 0.75, t); }
        } else {
            let pr = wpr[k - 2];
            if (pr.on > 0.5) { climb(bx, pr.p, pr.c, pr.t / pr.rise, i % 32, wsh[NSHELL + k - 2].seed, true, 1.3 * pr.amp, t); }
        }
    }
    // sparklers in the crowd
    {
        let who = i % NPEOPLE;
        let p = folk(cm, who, t);
        if (i < NPEOPLE) {
            wf[i] = p;
            if (bx.hi.x > p.x - p.h * 0.42 && bx.lo.x < p.x + p.h * 0.42 && bx.hi.y > p.y - p.h * 1.45 && bx.lo.y < p.y + 3.0) {
                atomicOr(&pmask, 1u << li);
            }
        }
        if (has_sparkler(p.pose)) {
            let c = p.sp;
            if (all(c > bx.lo - 24.0) && all(c < bx.hi + 24.0)) {
                let life = 0.20 + 0.16 * h1(f32(i), 3.0);
                let cyc = t / life + h1(f32(i), 4.0);
                let u = fract(cyc);
                let n = floor(cyc) % 1021.0;
                let a = h1(n, f32(i)) * 6.28318;
                let v = (7.0 + 9.0 * h1(n, f32(i) + 0.5)) * vec2<f32>(cos(a), sin(a)) * p.h / 38.0;
                let q0 = c + v * u * 0.8 + vec2<f32>(0.0, 5.0 * u * u);
                let q1 = c + v * max(u - 0.28, 0.0) * 0.8;
                push(bx, q0, q1, mix(vec3<f32>(1.0, 0.82, 0.52), GOLD, u), 0.95 * (1.0 - u), 0.12 * (1.0 - u), 0.55, 1.0);
            }
        }
    }
    if (i < 60) { far_spark(cm, bx, i, t); }
    if (i > 0 && (cm.up < 0.5 || i < 64 || (i & 3) == 1) && bx.lo.x < cm.vs.x * 0.75) {
        let l = limb(cm, i, t);
        let a = l[0].xy;
        let b = l[0].zw;
        let pad = l[1].x + 2.5 + abs(l[1].z);
        if (!(any(max(a, b) < bx.lo - pad) || any(min(a, b) > bx.hi + pad))) {
            let k = atomicAdd(&tn2, 1u);
            if (k < 72u) { tw[k] = l[0]; tr2[k] = l[1]; }
        }
    }
    if (i < NH) {
        let h = house(i);
        if (h.c.x < 5000.0) {
            let rad = length(vec2<f32>(h.hx, h.hz));
            let zn = h.c.z - rad;
            let tp = h.c.y + h.h + h.rh + 1.2;
            let a = proj(cm, vec3<f32>(h.c.x - rad, tp, zn));
            let b = proj(cm, vec3<f32>(h.c.x + rad, h.c.y, zn));
            let x0 = min(a.x, proj(cm, vec3<f32>(h.c.x - rad, tp, h.c.z + rad)).x);
            let x1 = max(b.x, proj(cm, vec3<f32>(h.c.x + rad, tp, h.c.z + rad)).x);
            let ym = cm.yh + cm.fl * (tp + EYE) / zn;
            if (bx.hi.x > x0 - 1.0 && bx.lo.x < x1 + 1.0) {
                let d = bx.hi.y > a.y - 1.0 && bx.lo.y < b.y + 8.0;
                let r = bx.hi.y > cm.yh + 14.0 && bx.lo.y < ym + 26.0;
                if (d || r) {
                    let k = atomicAdd(&hn, 1u);
                    if (k < MAXH) { hs[k] = h; }
                }
            }
        }
    }
    workgroupBarrier();

    // ---------- the picture
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let base = px(i32(id.x), i32(id.y)).rgb;
    let keep = keep_bg(base);
    let p = to_view(vec2<f32>(id.xy) + 0.5);
    let sc = scatter(p);
    var col = vec3<f32>(0.0);
    var depth = 1e9;
    var q = p; // where the sparks' mirror image is looked up
    var isw = 0.0;

    let ywq = cm.yh + cm.fl * EYE / QUAY;
    let zedge = select(27.0, 20.5, cm.up > 0.5);
    let edge_n = fbm(vec2<f32>(p.x * 0.035, 4.0), 4) - 0.45;
    let yedge = cm.yh + cm.fl * (EYE - BANK) / zedge + edge_n * 13.0;

    if (p.y < ywq + 1.0) {
        // ---------- sky
        var sky = air(cm, p.y);
        let sc2 = floor(p / 5.0);
        let star = hash(sc2 + 7.0);
        if (star > 0.93) {
            let c = (sc2 + 0.25 + 0.5 * vec2<f32>(hash(sc2 + 3.3), hash(sc2 + 9.1))) * 5.0;
            let g = exp(-dot(p - c, p - c) * 2.2);
            sky += vec3<f32>(0.5, 0.6, 0.8) * g * (star - 0.93) * (star - 0.93) * 110.0 * (0.8 + 0.2 * sin(t * 0.9 + star * 9000.0)) * smoothstep(cm.yh, cm.yh * 0.35, p.y);
        }
        // the air itself takes only a breath of the light; the smoke takes the rest
        sky += sc * 0.010;
        // smoke: banks with clear night between them. Two looks at the same field, here and a step
        // towards the light: where the second is thinner, this side faces the burst
        var to = vec2<f32>(0.35, -0.60);
        for (var k = 0; k < NL; k++) {
            if (wl[k].e < 0.01) { continue; }
            let d = wl[k].s - p;
            to += d * (wl[k].e * 4.0 / (12.0 + length(d)) / (1.0 + dot(d, d) / (wl[k].r * wl[k].r * 2.0)));
        }
        let den = smoke(cm, p, t);
        var thread = 0.0;
        for (var k = 0; k < NPUFF - 2; k++) {
            let w = wp[k];
            // the thread of smoke the rocket left
            if (w.on > 0.5 && w.age > -RISE && w.age < 8.0 && p.y > w.y1) {
                let e = clamp((cm.yh + 6.0 - p.y) / (cm.yh + 6.0 - w.y1), 0.0, 1.0);
                let a = w.age + RISE - RISE * (1.0 - sqrt(1.0 - e));
                if (a > 0.0) {
                    let cx = mix(w.x0, w.x1, e) + sin(e * 9.0 + w.seed) * 1.2 + a * (2.0 + 5.0 * vnoise(vec2<f32>(p.y * 0.05, w.seed)));
                    let ww = 1.0 + a * 1.1;
                    thread += 0.55 * exp(-(p.x - cx) * (p.x - cx) / (ww * ww)) * exp(-a / 2.6) * (0.4 + e * 0.6);
                }
            }
        }
        let band = smoothstep(cm.yh - 110.0, cm.yh - 20.0, p.y);
        var side = 0.0;
        if (den > 0.01) { side = den - smoke(cm, p + to / (length(to) + 0.001) * 8.0, t); }
        let face = clamp(0.34 + 2.4 * side, 0.05, 1.5);
        let cov = 1.0 - exp(-(den * 1.25 + thread));
        let smc = vec3<f32>(0.013, 0.021, 0.044) * (0.6 + 1.2 * face) + AMBER * 0.030 * band * (1.3 - 0.6 * face) + sc * (0.36 * face + 0.03);
        col = mix(sky, smc, cov * 0.88);
        // the town's own glow on the low air
        col += AMBER * 0.013 * exp(-max(cm.yh - 22.0 - p.y, 0.0) / 34.0) ;
        for (var k = 0; k < 8; k++) {
            let l = lantern(cm, k, t);
            let d = (p - l.xy) / l.z;
            let dd = dot(d, d);
            if (dd > 120.0) { continue; }
            // a paper barrel, wider at the top, the flame at its mouth
            let w = 0.82 + 0.20 * clamp(-d.y, -1.0, 1.0);
            let b = max(abs(d.x) - w, abs(d.y) - 1.18) * l.z;
            let body = clamp(0.5 - b, 0.0, 1.0);
            col = mix(col, mix(vec3<f32>(1.0, 0.36, 0.09), vec3<f32>(1.0, 0.66, 0.28), smoothstep(-1.2, 1.1, d.y)) * (0.55 + 0.55 * smoothstep(-1.0, 1.1, d.y)), body * l.w);
            col += AMBER * 0.10 * l.w * exp(-sqrt(dd) / 2.4);
        }
        // far hills
        let hp = p.x + select(0.0, 104.0, cm.up > 0.5);
        for (var k = 0; k < 2; k++) {
            let fk = f32(k);
            let hy = cm.yh - 22.0 + fk * 10.0 - 15.0 * (fbm(vec2<f32>(hp * (0.011 + 0.006 * fk) + fk * 31.0, 2.0), 4) - 0.35) * (2.0 - fk);
            let c = smoothstep(hy - 0.7, hy + 0.7, p.y);
            let wd = smoothstep(0.46, 0.60, fbm(vec2<f32>(hp * 0.07, (p.y - hy) * 0.16 + fk * 9.0), 3) + (p.y - hy) * 0.006);
            let hc = mix(vec3<f32>(0.052, 0.068, 0.135), vec3<f32>(0.020, 0.028, 0.058), wd) * (1.0 - 0.15 * fk) + sc * mix(0.12, 0.03, wd);
            col = mix(col, hc, c);
        }
    }
    // ---------- town, four samples a pixel
    if (p.y < ywq + 1.0) {
        let nh = atomicLoad(&hn);
        if (nh > 0u || p.y > cm.yh - 40.0) {
            var acc = vec3<f32>(0.0);
            var cv = 0.0;
            var zs = 0.0;
            for (var k = 0; k < 4; k++) {
                var off = vec2<f32>(-0.125, -0.375);
                if (k == 1) { off = vec2<f32>(0.375, -0.125); }
                if (k == 2) { off = vec2<f32>(-0.375, 0.125); }
                if (k == 3) { off = vec2<f32>(0.125, 0.375); }
                let pp = p + off;
                let d = vec3<f32>((pp.x - cm.cx) / cm.fl, -(pp.y - cm.yh) / cm.fl, 1.0);
                let r = town(vec3<f32>(0.0, EYE, 0.0), d, t);
                if (r.s < 1e8) {
                    // air between us and the house
                    let fog = 1.0 - exp(-max(r.s - 185.0, 0.0) / 210.0);
                    acc += mix(r.c, vec3<f32>(0.040, 0.048, 0.10) + AMBER * 0.012 + sc * 0.045, fog);
                    cv += 1.0;
                    zs += r.s;
                }
            }
            if (cv > 0.0) {
                col = mix(col, acc / cv, cv / 4.0);
                if (cv > 1.5) { depth = zs / cv; }
            }
        }
        // breath of the chimneys, leaning with the wind
        var ch = 0.0;
        for (var k = 0; k < 7; k++) {
            let fk = f32(k);
            let o = vec2<f32>((fk + 0.2 + 0.6 * fract(fk * 0.618)) / 7.0 * cm.vs.x, cm.yh - 33.0 - select(0.0, 22.0, k > 3) - 8.0 * fract(fk * 0.414));
            let up = o.y - p.y;
            if (up < 0.0 || up > 52.0) { continue; }
            let cxx = o.x + up * 0.10 + up * up * 0.011 + 5.0 * (vnoise(vec2<f32>(up * 0.07 - t * 0.35, fk * 9.0)) - 0.5) * min(up * 0.12, 1.0);
            let ww = 1.8 + up * 0.34;
            ch += exp(-(p.x - cxx) * (p.x - cxx) / (ww * ww)) * smoothstep(0.0, 9.0, up) * (1.0 - smoothstep(8.0, 46.0, up)) * (0.25 + 0.9 * vnoise(vec2<f32>(p.x * 0.12, up * 0.10 - t * 0.55 + fk * 5.0)));
        }
        col = mix(col, vec3<f32>(0.060, 0.070, 0.125) + AMBER * 0.012 + sc * 0.22, clamp(ch * 0.19, 0.0, 0.3));
        // lamps on the quay
        let lx = p.x - cm.cx;
        let stp = 13.0 * cm.fl / 189.0;
        let lit_ = lamp(floor(lx / stp), t);
        let c = (floor(lx / stp) + 0.5 + 0.5 * (h1(floor(lx / stp), 92.0) - 0.5)) * stp;
        let lq = vec2<f32>(lx - c, p.y - (cm.yh + cm.fl * (EYE - 7.6) / 189.0));
        let ld = length(lq);
        col += AMBER * lit_ * (1.5 * exp(-ld * ld * 1.2) + 0.18 * exp(-ld / 3.2));
    }
    if (p.y >= ywq - 0.5 && p.y < yedge + 2.0) {
        // ---------- river
        let z = cm.fl * EYE / max(p.y - cm.yh, 1.0);
        let x = (p.x - cm.cx) / cm.fl * z;
        let near = 1.0 - smoothstep(30.0, 190.0, z);
        let fine = vnoise(vec2<f32>(p.x * 0.15 + t * 0.35, p.y * 0.95 - t * 0.75)) - 0.5;
        let midr = vnoise(vec2<f32>(p.x * 0.065 - t * 0.22, p.y * mix(0.44, 0.26, near) - t * 0.42 + 40.0)) - 0.5;
        let wide = vnoise(vec2<f32>(p.x * 0.022 + t * 0.10, p.y * 0.15 - t * 0.14 + 80.0)) - 0.5;
        let r3 = mix(fine, midr, 0.25 + 0.70 * near);
        let r2 = mix(fine, wide, near * 0.7);
        let nx = midr * 0.9 + fine * 0.5 * (1.0 - near) + wide * 0.5;
        let ny = r3 * 1.2 + wide * 0.6 + fine * 0.5 * (1.0 - near);
        let o = vec3<f32>(x, 0.0, z);
        let d0 = vec3<f32>((p.x - cm.cx) / cm.fl, (p.y - cm.yh) / cm.fl, 1.0);
        let d = vec3<f32>(d0.x + nx * 0.010, d0.y + ny * (0.014 + 0.030 * near), 1.0);
        var r: Sam;
        let yr = cm.yh - (d.y * cm.fl);
        var rc = vec3<f32>(0.0);
        mirrored = true;
        let open = air(cm, yr) * 1.25 + scatter(vec2<f32>(p.x + nx * 9.0, 2.0 * cm.yh - p.y + 34.0 + ny * 30.0)) * 0.055;
        for (var k = 0; k < 5; k++) {
            let fk = f32(k) - 2.0;
            r = town(o, d + vec3<f32>(0.0011 * fk, (0.0022 + 0.0120 * near) * fk, 0.0), t);
            rc += select(open, mix(knee(r.c, 0.07, 0.42), vec3<f32>(0.026, 0.032, 0.072), 0.28), r.s < 1e8) * 0.2;
        }
        mirrored = false;
        rc = mix(rc, open, 0.55 * smoothstep(0.45, 0.95, near));
        let fres = mix(0.72, 0.46, near);
        var wc = rc * fres + vec3<f32>(0.004, 0.008, 0.018);
        let sw = gnoise(vec2<f32>(p.x * 0.030 + t * 0.16, p.y * mix(0.55, 0.20, near) - t * 0.34));
        let sw2 = gnoise(vec2<f32>(p.x * 0.075 - t * 0.21 + 9.0, p.y * mix(0.90, 0.36, near) - t * 0.50));
        let crest = smoothstep(0.50, 0.80, sw * 0.6 + sw2 * 0.4);
        let hollow = (1.0 - smoothstep(0.24, 0.50, sw * 0.6 + sw2 * 0.4));
        wc *= 1.0 - 0.34 * hollow * (0.5 + 0.4 * near);
        wc += (vec3<f32>(0.026, 0.036, 0.074) + scatter(vec2<f32>(p.x + nx * 8.0, cm.yh * 0.45)) * 0.085) * crest * (0.40 + 0.35 * near);
        // lamps' long broken columns
        let stp = 13.0 * cm.fl / 189.0;
        let lx = p.x - cm.cx + nx * 5.0;
        let ln_ = floor(lx / stp);
        let lc = lx - (ln_ + 0.5 + 0.5 * (h1(ln_, 92.0) - 0.5)) * stp;
        let run = p.y - ywq;
        let lit_run = smoothstep(-0.16, 0.36, r3 + r2 * 0.8);
        wc += AMBER * lamp(ln_, t) * 0.66 * exp(-lc * lc / (2.2 + run * 0.10)) * exp(-run / 24.0) * (0.25 + 1.1 * lit_run);
        // and the bursts' paths: long, broken by every ripple, whole only right under the burst
        let gln = clamp(0.5 + r3 * 0.85 + r2 * 0.35 + (sw2 - 0.5) * 0.35, 0.0, 1.0);
        for (var k = 0; k < NL; k++) {
            if (wl[k].e < 0.003) { continue; }
            let dx = p.x - wl[k].s.x + nx * 16.0;
            let ww = wl[k].r * 0.30 + 4.0 + run * 0.10;
            let m = exp(-dx * dx / (ww * ww));
            let upw = smoothstep(-2.0, 16.0, run);
            let dash = smoothstep(0.74 - 0.42 * m, 0.92 - 0.44 * m, gln);
            wc += wl[k].col * wl[k].e * upw * (0.54 * m * dash + 0.08 * m + 0.040 * exp(-abs(dx) / 60.0));
        }
        wc = knee(wc, 0.34, 0.55);
        col = mix(col, wc, smoothstep(ywq - 0.5, ywq + 0.5, p.y));
        depth = z;
        q = p + vec2<f32>(nx * 5.0, ny * 10.0);
        isw = 1.0;
    }
    if (p.y >= ywq - 40.0 && p.y < yedge) {
        // ---------- the boat: across in about a minute, one way and the other
        let bt = t - floor(t / (2.0 * ACT)) * 2.0 * ACT;
        let wayb = select(1.0, -1.0, floor(t / (2.0 * ACT)) % 2.0 > 0.5);
        let trip = (bt - 4.0) / 62.0;
        if (trip > 0.0 && trip < 1.0) {
            let bxp = cm.cx + wayb * (trip - 0.5) * (cm.vs.x + 110.0);
            let wl_ = cm.yh + select(54.0, 52.0, cm.up > 0.5);
            let v = vec2<f32>(p.x - bxp, wl_ - p.y);
            if (v.y < 0.5) {
                let dp = -v.y;
                let rf = boat(vec2<f32>(v.x + (q.x - p.x) * 1.4, dp * 0.80 + (q.y - p.y) * 0.5), wayb, t);
                col = mix(col, rf.rgb * 0.55, rf.a * 0.70 * (1.0 - smoothstep(4.0, 34.0, dp)));
                // the wake: two low ridges that open behind her
                let bk = -v.x * wayb - 24.0;
                let rg = exp(-pow((dp - 1.0 - max(bk, 0.0) * 0.07) / (0.9 + max(bk, 0.0) * 0.012), 2.0));
                col += (vec3<f32>(0.030, 0.042, 0.075) + sc * 0.10) * rg * smoothstep(-40.0, 0.0, bk) * exp(-max(bk, 0.0) / 60.0);
            }
            let bo = boat(v, wayb, t);
            col = mix(col, bo.rgb + sc * 0.05 * bo.a, bo.a);
            isw *= 1.0 - step(0.5, bo.a);
        }
    }
    // ---------- mist on the river: air between the town and us, it takes every light
    {
        let my = (p.y - (ywq + 5.0)) / select(15.0, 22.0, cm.up > 0.5);
        let mn = gfbm(vec2<f32>(p.x * 0.016 - t * 0.022, p.y * 0.050 + t * 0.006 + 30.0), 3);
        let m = exp(-my * my) * smoothstep(0.34, 0.66, mn);
        var ml = vec3<f32>(0.0);
        for (var k = 0; k < NL; k++) {
            if (wl[k].e < 0.003) { continue; }
            ml += wl[k].col * wl[k].e * 0.075 / (1.0 + pow((p.x - wl[k].s.x) / 110.0, 2.0));
        }
        col = mix(col, vec3<f32>(0.040, 0.048, 0.092) + AMBER * 0.030 + ml, m * 0.52);
    }
    // ---------- near bank
    if (p.y > yedge - 3.0) {
        let zz = cm.fl * (EYE - BANK) / max(p.y - cm.yh, 1.0);
        let wpt = vec3<f32>((p.x - cm.cx) / cm.fl * zz, BANK, zz);
        let g = wpt.xz;
        let e = 0.12;
        let b0 = bank(g);
        let nrm = normalize(vec3<f32>((b0 - bank(g + vec2<f32>(e, 0.0))) / e, 1.0, (b0 - bank(g + vec2<f32>(0.0, e))) / e));
        var l = vec3<f32>(0.0);
        // the bursts' light, with the crowd's shadows thrown towards us
        for (var k = 0; k < NL; k++) {
            if (wl[k].e < 0.003) { continue; }
            let lw = wl[k].w - wpt;
            var sh = 0.0;
            if (wl[k].e > 0.05) {
                let sx = -lw.x / lw.z;
                let sy = lw.y / lw.z * 0.75 + 0.12;
                for (var m = 0; m < NPEOPLE; m++) {
                    let dz = wf[m].z - zz;
                    if (dz < 0.0 || dz > 7.0) { continue; }
                    let fx = (wf[m].x - cm.cx) / cm.fl * wf[m].z;
                    let h = dz * sy / wf[m].m;
                    let dx = (wpt.x - fx - dz * sx) / wf[m].m;
                    let wd = 0.13 - 0.06 * smoothstep(0.75, 0.95, h);
                    sh = max(sh, (1.0 - smoothstep(wd - 0.05, wd + 0.04 + 0.03 * dz, abs(dx))) * (1.0 - smoothstep(0.96, 1.06, h)));
                }
            }
            let nl = max((dot(nrm, normalize(lw)) + 0.1) / 1.1, 0.0);
            l += pale(wl[k].col) * (wl[k].e * nl / (1.0 + dot(lw, lw) / 30000.0)) * 0.72 * (1.0 - 0.8 * sh);
        }
        // contact shade and the sparklers' warm pools
        var ao = 1.0;
        var pool = vec3<f32>(0.0);
        for (var m = 0; m < NPEOPLE; m++) {
            let dd = (p - vec2<f32>(wf[m].x, wf[m].y)) / wf[m].h;
            let d1 = dd * vec2<f32>(4.2, 11.0);
            ao *= 1.0 - 0.55 * exp(-dot(d1, d1));
            if (has_sparkler(wf[m].pose)) {
                let fl = 0.85 + 0.15 * vnoise(vec2<f32>(t * 5.0, f32(m) * 7.0));
                let d2 = dd * vec2<f32>(2.2, 5.0);
                pool += vec3<f32>(1.0, 0.60, 0.26) * 0.28 * fl / (1.0 + dot(d2, d2));
            }
        }
        // the snow is trodden round the groups: hollows of uneven size, none in the open drifts
        let cellp = wpt.xz * vec2<f32>(2.6, 2.0);
        let ci = floor(cellp);
        let jit = vec2<f32>(hash(ci + 1.3), hash(ci + 6.1)) * 0.4 + 0.30;
        let fd = (fract(cellp) - jit) * vec2<f32>(1.0, 0.80 + 0.5 * hash(ci + 2.2));
        let trod = smoothstep(0.50, 0.66, gfbm(wpt.xz * vec2<f32>(0.28, 0.45) + 3.0, 2)) * step(0.35, hash(ci + 9.7));
        let prints = trod * (1.0 - smoothstep(0.05, 0.17, length(fd)));
        let lipp = trod * smoothstep(0.12, 0.18, length(fd)) * (1.0 - smoothstep(0.18, 0.26, length(fd))) * step(fd.y, 0.0);
        ao *= 1.0 - 0.34 * prints + 0.12 * lipp;
        l *= 1.0 - 0.40 * prints + 0.15 * lipp;
        let alb = vec3<f32>(0.80, 0.86, 0.96);
        let amb = AMB * (0.80 - 0.55 * nrm.z + 0.25 * nrm.x);
        var sn = knee(alb * (amb * ao + l + pool * ao * (0.8 + 0.5 * nrm.y)), 0.115, 0.40);
        // nearer snow sinks into the dusk
        sn *= mix(1.0, 0.62, smoothstep(yedge + 14.0, cm.vs.y + 6.0, p.y));
        let edge = smoothstep(yedge - 1.0, yedge + 0.8, p.y);
        // the undercut of the bank over dark water
        col *= 1.0 - 0.6 * smoothstep(yedge - 3.0, yedge, p.y) * (1.0 - edge);
        col = mix(col, sn, edge);
        if (edge > 0.5) { depth = zz; isw = 0.0; }
    }
    // ---------- people
    let pm = atomicLoad(&pmask);
    if (pm != 0u) {
        for (var m = 0; m < NPEOPLE; m++) {
            if ((pm & (1u << u32(m))) == 0u) { continue; }
            let pp = wf[m];
            let uq = vec2<f32>(p.x - pp.x, pp.y - p.y) / pp.h;
            let pose = i32(pp.pose);
            let d = figure(uq, m, pose, t, pp.ch, pp.ki);
            let cvr = clamp(0.5 - d.x * pp.h, 0.0, 1.0);
            if (cvr <= 0.0) { continue; }
            let e = 0.02;
            let gr = vec2<f32>(figure(uq + vec2<f32>(e, 0.0), m, pose, t, pp.ch, pp.ki).x - d.x, figure(uq + vec2<f32>(0.0, e), m, pose, t, pp.ch, pp.ki).x - d.x) / e;
            let th = clamp(-d.x / 0.075, 0.0, 1.0);
            let n = normalize(vec3<f32>(gr * (1.0 - th * 0.8), -0.25 - 0.9 * th));
            let w = vec3<f32>((p.x - cm.cx) / cm.fl * pp.z, BANK + uq.y * pp.m, pp.z);
            var alb = coat_col(m, i32(d.y));
            var lg = AMB * (1.2 + 1.5 * max(n.y, 0.0));
            let thin = (1.0 - th) * (1.0 - th);
            lg += AMBER * 0.13 * thin * smoothstep(-0.3, 0.9, n.y);
            // light from beyond wraps the edges
            for (var k = 0; k < NL; k++) {
                if (wl[k].e < 0.01) { continue; }
                let lv = wl[k].w - w;
                let lw = normalize(lv);
                let rim = (1.0 - th) * (1.0 - th) * max(dot(normalize(vec3<f32>(gr, 0.35)), lw), 0.0);
                lg += pale(wl[k].col) * wl[k].e * (rim * 2.4 + 0.22 * max(n.y + 0.2, 0.0)) / (1.0 + dot(lv, lv) / 67600.0);
            }
            for (var k = 0; k < NPEOPLE; k++) {
                if (!has_sparkler(wf[k].pose)) { continue; }
                let dv = (wf[k].sp - p) / pp.h;
                let dl = length(dv);
                if (dl > 1.6) { continue; }
                lg += vec3<f32>(1.0, 0.58, 0.24) * 0.9 * max(dot(n.xy, vec2<f32>(dv.x, -dv.y) / max(dl, 0.01)) * 0.6 + 0.4, 0.0) / (1.0 + dl * dl * 9.0);
            }
            alb += 0.13 * thin;
            var pc = alb * lg;
            if (d.y == 6.0) { pc = vec3<f32>(0.42, 0.50, 0.62) * 0.9 + scatter(vec2<f32>(p.x, cm.yh * 0.4)) * 0.3; }
            col = mix(col, pc, cvr);
            depth = mix(depth, pp.z, cvr);
            isw *= 1.0 - cvr;
        }
    }
    var tree = 0.0;
    // ---------- the bare tree at the edge, snow on every bough
    let ntw = min(atomicLoad(&tn2), 72u);
    if (ntw > 0u) {
        var bark = 0.0;
        var snow = 0.0;
        var core = 0.0;
        let nz = vnoise(p * 0.45) ;
        for (var k = 0u; k < ntw; k++) {
            let g = tw[k];
            let w = tr2[k];
            let d = bough(p, g, w, 1.0);
            bark = max(bark, clamp(0.5 - d.x, 0.0, 1.0) * clamp(mix(w.x, w.y, d.y) * 2.2, 0.0, 1.0));
            core = max(core, clamp(-d.x / max(w.x, 0.6), 0.0, 1.0));
            // snow lies along the upper side of the level boughs, broken where the wind took it
            let dir = normalize(g.zw - g.xy);
            let ww = mix(w.x, w.y, d.y);
            let d2 = bough(p + vec2<f32>(0.0, ww * 0.75 + 0.45), g, w, 0.50).x - 0.20;
            snow = max(snow, clamp(0.5 - d2, 0.0, 1.0) * smoothstep(0.35, 0.80, abs(dir.x)) * smoothstep(0.22, 0.50, nz + 0.12 * ww) * clamp(0.35 + ww * 0.8, 0.0, 1.0));
        }
        let lt = scatter(p) * 0.30;
        col = mix(col, vec3<f32>(0.0045, 0.0045, 0.0085) + lt * vec3<f32>(0.10, 0.085, 0.075) * (1.0 - 0.7 * core), bark * 0.94);
        col = mix(col, vec3<f32>(0.80, 0.86, 0.96) * (AMB * 0.75 + lt * 0.70), snow * 0.85);
        tree = max(bark, snow);
    }
    // ---------- a little snow falling, three depths
    for (var k = 0; k < 3; k++) {
        let fk = f32(k);
        let cell = 30.0 + 17.0 * fk;
        let v = vec2<f32>(-4.0 - 2.0 * fk, -(7.0 + 5.5 * fk)) * t;
        let u = (p + v + vec2<f32>(5.0 * sin(t * 0.5 + p.y * 0.02 + fk), 0.0)) / cell;
        let c = floor(u);
        let rnd = hash(c + 17.0 * fk + 5.0);
        if (rnd > 0.55) { continue; }
        let o = (vec2<f32>(hash(c + 3.7 + fk), hash(c + 8.9 + fk)) * 0.7 + 0.15 - fract(u)) * cell;
        let sz = 0.50 + 0.28 * fk;
        col += (vec3<f32>(0.10, 0.12, 0.18) + sc * 0.22) * exp(-dot(o, o) / (sz * sz)) * (0.4 + rnd);
    }
    // ---------- fire
    let sn2 = min(atomicLoad(&segn), MAXSEG);
    var fire = vec3<f32>(0.0);
    var fire0 = vec3<f32>(0.0);
    for (var k = 0u; k < sn2; k++) {
        let s = segs[k];
        let c = unpack4x8unorm(s.z);
        let cw = c.w * 255.0;
        let cls = floor(cw / 64.0);
        let w = (cw - cls * 64.0) / 16.0;
        if (cls == 0.0 && depth < 1e8) { continue; }
        if (cls == 3.0 && (isw > 0.5 || depth < 150.0)) { continue; }
        if (cls == 2.0 && isw < 0.5) { continue; }
        let a = unpack2x16snorm(s.x) * 1024.0;
        let b = unpack2x16snorm(s.y) * 1024.0;
        let inten = unpack2x16float(s.w);
        var pp = p;
        if (cls == 2.0) { pp = q; }
        let pa = pp - a;
        let ba = b - a;
        let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-4), 0.0, 1.0);
        let dv = pa - ba * h;
        let d2 = dot(dv, dv);
        let fl = c.rgb * mix(inten.x, inten.y, h) * (exp(-d2 / (w * w)) + 0.055 * exp(-d2 / 10.0));
        if (cls == 1.0) { fire += fl; } else { fire0 += fl * select(1.0, 0.45, cls == 2.0); }
    }
    col += fire + fire0 * (1.0 - tree * 0.97);
    // phones held up in the dark
    let hs_ = hushed(t);
    if (hs_ > 0.01) {
        for (var k = 0; k < NPEOPLE; k++) {
            if (!torch(k)) { continue; }
            let dv = wf[k].sp - p;
            let d2 = dot(dv, dv);
            if (d2 < 900.0) { col += vec3<f32>(0.80, 0.90, 1.0) * hs_ * (1.0 * exp(-d2 / 0.7) + 0.055 * exp(-sqrt(d2) / 4.0)); }
        }
    }
    // sparkler hearts
    for (var k = 0; k < NPEOPLE; k++) {
        if (!has_sparkler(wf[k].pose)) { continue; }
        let dv = wf[k].sp - p;
        let d2 = dot(dv, dv);
        if (d2 < 900.0) {
            let fl = 0.85 + 0.15 * vnoise(vec2<f32>(t * 5.0, f32(k) * 7.0));
            col += vec3<f32>(1.0, 0.66, 0.32) * fl * (1.5 * exp(-d2 / 1.8) + 0.16 * exp(-sqrt(d2) / 5.0));
        }
    }
    // the finger's spark: the fuse lights
    let pr = wpr[0];
    if (pr.on > 0.5 && pr.t < 0.6) {
        let dv = p - pr.p;
        let e = smoothstep(0.0, 0.06, pr.t) * (1.0 - smoothstep(0.1, 0.6, pr.t));
        col += GOLD * e * (0.9 * exp(-dot(dv, dv) / 12.0) + 0.16 * exp(-length(dv) / 12.0));
    }
    var near_c = 0.0;
    for (var k = 0; k < 12; k++) {
        let a = f32(k) * 2.39996;
        let o = vec2<f32>(cos(a), sin(a)) * (2.0 + 0.62 * f32(k));
        near_c += cover(i32(id.x) + i32(round(o.x)), i32(id.y) + i32(round(o.y))) / 12.0;
    }
    // round a key's icon and label the picture steps back, and what is bright there steps back further
    let by = smoothstep(0.0, 0.45, near_c);
    col = mix(col, knee(col, 0.10, 0.30), by) * (1.0 - 0.40 * by);
    // ---------- film response
    col = max(col, vec3<f32>(0.0)) * 1.28;
    col = clamp(col * (2.51 * col + 0.03) / (col * (2.43 * col + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
    col = pow(col, vec3<f32>(0.4545));
    put(id.xy, mix(col, base, keep));
}
