// Midnight over the River, its dial: the glass face of the town hall's clock, seen from inside the tower.
// Through it: the snowy roofs, the river from its other side, and the same fireworks as on the keys, slot by
// slot and at the same second (same score, same clock). Iron rings with a rung each minute, opal panes
// between them that take the colour of the sky behind, frost, snow on the iron, and the cat of the clock room.
// Two programs, because DirectX 12 took over a minute with one: `step` paints what lies behind the glass (sky, smoke,
// river, roofs) into the state, two cells a pixel; `under` reads it and adds the fire, the clock face and the cat.
// Each 16x16 tile first collects the houses or sparks that touch it, then its pixels look only at those.
// Coordinates: pixels from the dial's centre, y down.
const TAU: f32 = 6.2831853;
const CEN: vec2<f32> = vec2<f32>(240.0, 136.0);
const RIN: f32 = 99.0;    // the inner iron ring
const ROUT: f32 = 112.0;  // the outer one
const SEAT: vec2<f32> = vec2<f32>(41.0, 87.0); // where the cat sits
// the view: metres, the eye at height EYE, the horizon at HOR, FL pixels to a unit of slope
const EYE: f32 = 40.0;
const HOR: f32 = 34.0;
const FL: f32 = 120.0;
const GND: f32 = 3.0;
const QUAY: f32 = 109.0;
const FAR: f32 = 290.0;
const FOOT: f32 = 48.0;   // where the shells of the show start, px
const TREE: vec3<f32> = vec3<f32>(-19.0, 15.5, 82.0); // x, height, z
const NSHELL: i32 = 5;
const NPRESS: i32 = 3;
const NL: i32 = 8;
const NPUFF: i32 = 9;
const NSPARK: i32 = 128;
const SLOT: f32 = 2.4;
const ACT: f32 = 48.0;
const RISE: f32 = 1.5;
const DAY: f32 = 4080.0;
const PHASE: f32 = 14.4;
const DARK: f32 = 35.4;
const BACK: f32 = 42.0;
const MAXSEG: u32 = 512u;
const MAXH: u32 = 32u;
const NH: i32 = 41;

struct Light { w: vec3<f32>, r: f32, col: vec3<f32>, e: f32, s: vec2<f32>, q: vec2<f32> }
struct House { c: vec3<f32>, yaw: f32, hx: f32, hz: f32, h: f32, rh: f32, kind: f32, id: f32 }
struct Puff { c: vec2<f32>, r: f32, d: f32 }
struct Shell { on: f32, age: f32, c: vec2<f32>, z: f32, r: f32, kind: i32, life: f32, c1: vec3<f32>, seed: f32, c2: vec3<f32>, k: f32, g: f32, x0: f32, amp: f32, lum: f32, sp: vec2<f32>, tail: f32, n: i32, segs: i32, sag: f32, w: f32, fade: f32 }
struct Press { on: f32, t: f32, c: vec2<f32>, rise: f32, z: f32, amp: f32, side: f32 }

var<workgroup> wl: array<Light, 8>;
var<workgroup> wp: array<Puff, 9>;
var<workgroup> wsh: array<Shell, 10>; // 0..4 the show, 5..7 the presses, 8..9 two older of the show (their smoke)
var<workgroup> wpr: array<Press, 3>;
var<workgroup> segs: array<vec4<u32>, 512>;
var<workgroup> segn: atomic<u32>;
var<workgroup> hs: array<House, 32>;
var<workgroup> hn: atomic<u32>;

const GOLD: vec3<f32> = vec3<f32>(1.0, 0.53, 0.13);
const ROSE: vec3<f32> = vec3<f32>(1.0, 0.060, 0.135);
const EMERALD: vec3<f32> = vec3<f32>(0.050, 0.86, 0.24);
const BLUE: vec3<f32> = vec3<f32>(0.075, 0.36, 1.15);
const SILVER: vec3<f32> = vec3<f32>(0.86, 0.78, 0.66);
const EMBER: vec3<f32> = vec3<f32>(0.75, 0.09, 0.02);
const AMB: vec3<f32> = vec3<f32>(0.037, 0.055, 0.116);
const AMBER: vec3<f32> = vec3<f32>(1.0, 0.48, 0.13);

fn ONE() -> i32 { return i32(f.size.x / 480u); }
fn stp(a: f32, b: f32) -> f32 { return select(0.0, 1.0, b >= a); }
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
fn h1(n: f32, k: f32) -> f32 { return hash(vec2<f32>(n * 1.713 + 3.1, k * 7.37 + 11.7)); }
fn gdir(i: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(hash(i), hash(i + 19.0)) * 2.6 - 1.3;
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
    for (var i = 0; i < oct * ONE(); i++) {
        v += a * gnoise(q);
        q = rot * q * 2.02 + vec2<f32>(17.3, 9.1);
        a *= 0.5;
    }
    return v;
}
fn hue(i: i32) -> vec3<f32> {
    if (i % 3 == 0) { return EMERALD; }
    if (i % 3 == 1) { return BLUE; }
    return ROSE;
}
fn envelope(s: Shell) -> f32 {
    if (s.on < 0.5 || s.age < 0.0) { return 0.0; }
    if (s.kind == 6) { return s.lum * smoothstep(0.0, 0.9, s.age) * (1.0 - smoothstep(1.8, s.life, s.age)); }
    let great = s.kind == 0;
    let up = smoothstep(0.0, select(0.40, 1.3, great), s.age);
    let slow = exp(-s.age / (s.life * 0.36)) * (1.0 - smoothstep(s.life * 0.7, s.life, s.age));
    return s.lum * up * (select(0.45, 0.0, great) * exp(-s.age * 3.0) + 0.78 * slow);
}
fn awake(t: f32, far: f32, who: f32) -> f32 {
    let p = t - floor(t / ACT) * ACT;
    let a = DARK + far / 85.0 + who * 1.3;
    let b = BACK + far / 62.0 + who * 1.6;
    return 1.0 - smoothstep(a, a + 0.5, p) + smoothstep(b, b + 0.5, p);
}
fn pale(c: vec3<f32>) -> vec3<f32> {
    return mix(c, vec3<f32>(1.02, 0.96, 0.92) * dot(c, vec3<f32>(0.34, 0.46, 0.20)), 0.42);
}
fn knee(c: vec3<f32>, k: f32, slope: f32) -> vec3<f32> {
    let l = dot(c, vec3<f32>(0.299, 0.587, 0.114));
    if (l <= k) { return c; }
    return c * ((k + (l - k) * slope) / l);
}
fn aa_box(p: vec2<f32>, h: vec2<f32>) -> f32 {
    let d = abs(p) - h;
    return clamp(0.5 - max(d.x, d.y) / 0.45, 0.0, 1.0);
}
fn tap(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ra, rb, h);
}
struct Hit { s: f32, n: vec3<f32>, l: vec3<f32>, f: i32 }

// how each kind flies: (radius, drag, gravity, life), (amp, light, slowest star, spread of speed), (tail s, sag, width, fade), (stars, bits of a tail)
const FLY: array<vec4<f32>, 9> = array<vec4<f32>, 9>(
    vec4<f32>(88.0, 0.80, 12.0, 9.2), vec4<f32>(43.0, 2.3, 6.0, 3.8), vec4<f32>(47.0, 1.9, 8.0, 4.7), vec4<f32>(42.0, 2.2, 6.0, 3.8), vec4<f32>(43.0, 1.9, 8.0, 4.8),
    vec4<f32>(50.0, 1.45, 13.0, 5.2), vec4<f32>(88.0, 1.5, 8.0, 3.4), vec4<f32>(50.0, 1.0, 10.0, 7.6), vec4<f32>(60.0, 2.1, 15.0, 3.1));
const LOOKS: array<vec4<f32>, 9> = array<vec4<f32>, 9>(
    vec4<f32>(0.95, 0.95, 0.55, 0.50), vec4<f32>(1.15, 1.0, 0.88, 0.18), vec4<f32>(1.05, 1.0, 0.76, 0.28), vec4<f32>(1.2, 1.0, 1.0, 0.12), vec4<f32>(1.0, 0.8, 0.45, 0.60),
    vec4<f32>(1.25, 0.95, 0.74, 0.32), vec4<f32>(1.2, 0.6, 0.90, 0.12), vec4<f32>(0.90, 0.9, 0.55, 0.50), vec4<f32>(1.06, 1.0, 0.62, 0.42));
const TAILS: array<vec4<f32>, 9> = array<vec4<f32>, 9>(
    vec4<f32>(4.6, 3.0, 0.70, 0.62), vec4<f32>(0.40, 0.0, 0.85, 1.15), vec4<f32>(0.95, 2.0, 0.80, 1.15), vec4<f32>(0.40, 0.0, 0.85, 1.15), vec4<f32>(0.5, 0.0, 0.75, 1.15),
    vec4<f32>(1.9, 5.0, 1.25, 1.15), vec4<f32>(1.4, 5.0, 0.95, 1.30), vec4<f32>(3.4, 3.0, 0.70, 0.62), vec4<f32>(0.95, 0.0, 0.80, 1.15));
const STARS: array<vec2<i32>, 9> = array<vec2<i32>, 9>(
    vec2<i32>(116, 6), vec2<i32>(128, 2), vec2<i32>(128, 4), vec2<i32>(128, 2), vec2<i32>(128, 2), vec2<i32>(30, 7), vec2<i32>(15, 7), vec2<i32>(84, 6), vec2<i32>(128, 3));
fn dress(s0: Shell) -> Shell {
    var s = s0;
    let a = FLY[s.kind];
    let b = LOOKS[s.kind];
    let c = TAILS[s.kind];
    s.r = a.x; s.k = a.y; s.g = a.z; s.life = a.w;
    s.amp = b.x; s.lum = b.y; s.sp = b.zw;
    s.tail = c.x; s.sag = c.y; s.w = c.z; s.fade = c.w;
    s.n = STARS[s.kind].x; s.segs = STARS[s.kind].y;
    if (s.kind == 0 || s.kind == 4 || s.kind == 5 || s.kind == 7) { s.c1 = GOLD; }
    if (s.kind == 0 || s.kind == 7) { s.c2 = GOLD; }
    if (s.kind == 4) { s.c2 = SILVER; }
    return s;
}
// kind, place across, height (as on the keys)
const SCORE: array<vec3<f32>, 20> = array<vec3<f32>, 20>(
    vec3<f32>(1.0, 0.780, 0.50), vec3<f32>(7.0, 0.240, 0.25), vec3<f32>(-1.0, 0.000, 0.00), vec3<f32>(6.0, 0.740, 0.00),
    vec3<f32>(2.0, 0.600, 0.30), vec3<f32>(3.0, 0.260, 0.50), vec3<f32>(5.0, 0.820, 0.35), vec3<f32>(4.0, 0.300, 0.35),
    vec3<f32>(1.0, 0.620, 0.50), vec3<f32>(2.0, 0.850, 0.20), vec3<f32>(7.0, 0.270, 0.30), vec3<f32>(-1.0, 0.000, 0.00),
    vec3<f32>(1.0, 0.600, 0.35), vec3<f32>(7.0, 0.850, 0.20), vec3<f32>(6.0, 0.240, 0.00), vec3<f32>(-1.0, 0.000, 0.00),
    vec3<f32>(0.0, 0.500, 0.40), vec3<f32>(-1.0, 0.000, 0.00), vec3<f32>(1.0, 0.200, 0.60), vec3<f32>(2.0, 0.840, 0.35));
// the shell of slot n: kind, colour and second are those of the keys' show; the place is the same one seen from
// the other side, brought to the rim of the round
fn shell(n: f32, t: f32) -> Shell {
    var s: Shell;
    let m = n - floor(n / 1700.0) * 1700.0;
    let rnd = floor(m / 20.0);
    let k = i32(m - rnd * 20.0);
    let w = SCORE[k];
    s.on = select(0.0, 1.0, w.x > -0.5);
    s.kind = i32(max(w.x, 0.0));
    s.age = t - (n + 0.12 * h1(m, 1.0)) * SLOT - select(RISE, 0.0, s.kind == 6);
    var fx = w.y;
    if (rnd % 2.0 > 0.5 && s.kind != 0) { fx = 1.0 - fx; }
    fx += (h1(m, 3.0) - 0.5) * 0.07;
    let an = (0.5 - fx) * 2.9;
    let far = 72.0 + 7.0 * (h1(m, 4.0) - 0.5);
    s.c = vec2<f32>(sin(an), -cos(an)) * far;
    if (s.kind == 0) { s.c = vec2<f32>(0.0, -68.0); }
    s.z = 130.0;
    s.seed = m;
    let h = i32(rnd) * 2 + select(0, 1, k >= 8) + select(0, 1, k >= 17);
    s.c1 = hue(h);
    s.c2 = select(GOLD, SILVER, h % 3 == 1);
    s.x0 = s.c.x + (h1(m, 8.0) - 0.5) * 16.0;
    if (s.kind == 6) { s.x0 = 58.0 * sign(0.5 - fx); }
    return dress(s);
}
// a press: the rocket climbs along the rim on the key's side and opens over the top
fn made(a: vec4<f32>) -> Press {
    var r: Press;
    r.on = a.w;
    r.t = f.time - a.z;
    r.z = a.z;
    r.amp = 1.0;
    if (r.t < 0.0 || r.t > 4.0) { r.on = 0.0; }
    r.side = select(1.0, -1.0, a.x < 240.0);
    r.c = vec2<f32>(r.side * 6.0 + 7.0 * sin(a.z * 7.0), -71.0 + 3.0 * sin(a.z * 3.0));
    r.rise = 0.80;
    return r;
}
fn way(pr: Press, u: f32) -> vec2<f32> {
    let e = 1.0 - (1.0 - u) * (1.0 - u);
    let an = pr.side * mix(2.35, 0.35, e);
    let rim = vec2<f32>(sin(an), -cos(an)) * 90.0;
    return mix(rim, pr.c, smoothstep(0.72, 1.0, e));
}
// the engine keeps the last presses in `aux`, the newest first; what an older one left gives way to a newer, softly
fn pressed(which: i32) -> Press {
    var q = made(f.aux[which]);
    if (which > 0) {
        let nw = f.aux[which - 1];
        q.amp = 1.0 - select(0.45, 1.0, which == 2) * smoothstep(0.0, 0.9, f.time - nw.z);
    }
    return q;
}
fn press_shell(pr: Press) -> Shell {
    var s: Shell;
    s.on = pr.on;
    s.age = pr.t - pr.rise;
    s.c = pr.c;
    s.z = 120.0;
    s.seed = floor(pr.z * 10.0) % 997.0;
    s.kind = 8;
    s.c1 = GOLD;
    s.c2 = hue(i32(h1(s.seed, 2.0) * 3.0));
    s.x0 = pr.c.x;
    s = dress(s);
    s.amp *= pr.amp;
    s.lum = pr.amp;
    return s;
}
// the bang shakes the snow off the iron; it lies again a while later
fn shake() -> f32 {
    var e = 0.0;
    for (var k = 0; k < 4 * ONE(); k++) {
        let t = f.time - f.aux[k].z - 0.85;
        e = max(e, f.aux[k].w * smoothstep(0.0, 0.5, t) * (1.0 - smoothstep(3.0, 16.5, t)));
    }
    return e;
}

fn smoke(p: vec2<f32>, t: f32) -> f32 {
    var env = 0.0;
    for (var k = 0; k < NPUFF * ONE(); k++) {
        if (wp[k].d < 0.01) { continue; }
        let d = (p - wp[k].c) / wp[k].r * vec2<f32>(0.85, 1.05);
        env += wp[k].d * exp(-1.1 * dot(d, d));
    }
    let low = smoothstep(HOR - 80.0, HOR, p.y);
    let q = vec2<f32>(p.x - 3.4 * t, p.y + 0.9 * t);
    let n = gfbm(q * vec2<f32>(0.020, 0.028) + vec2<f32>(0.0, t * 0.012), 4);
    let th = 0.50 - 0.19 * min(env, 1.0) - 0.05 * low;
    return smoothstep(th, th + 0.36, n) * min(env * 1.35 + 0.26 * low + 0.10, 1.0);
}

// ---------- sparks into the tile's list. cls 0 behind the town, 1 in front of it
struct Box { lo: vec2<f32>, hi: vec2<f32> }
fn push(bx: Box, a: vec2<f32>, b: vec2<f32>, col: vec3<f32>, ia: f32, ib: f32, w: f32, cls: f32) {
    let pad = w * 2.0 + 4.0;
    if (all(max(a, b) > bx.lo - pad) && all(min(a, b) < bx.hi + pad) && max(ia, ib) > 0.006) {
        let i = atomicAdd(&segn, 1u);
        if (i < MAXSEG) {
            let m = max(max(col.r, col.g), max(col.b, 0.001));
            segs[i] = vec4<u32>(pack2x16snorm(a / 1024.0), pack2x16snorm(b / 1024.0),
                pack4x8unorm(vec4<f32>(col / m, (cls * 64.0 + min(w, 3.9) * 16.0) / 255.0)), pack2x16float(vec2<f32>(ia * m, ib * m)));
        }
    }
}
fn spark_pos(s: Shell, v: vec2<f32>, tau: f32) -> vec2<f32> {
    let e = 1.0 - exp(-s.k * tau);
    return s.c + v * (s.r * e) + vec2<f32>(3.0 * tau, s.g * (tau - e / s.k));
}
fn shed_pos(s: Shell, v: vec2<f32>, tb: f32, sag: f32) -> vec2<f32> {
    let a = s.age - tb;
    return spark_pos(s, v, tb) + vec2<f32>(3.0, sag) * a;
}
// star j of a shell: where it flies, what it sheds behind it. One path for every kind (nine written out took D3D12 long)
fn spark(bx: Box, s: Shell, j: i32) {
    let fj = f32(j);
    let r1 = h1(fj + s.seed * 3.7, 31.0);
    let r2 = h1(fj + s.seed * 3.7, 32.0);
    let r3 = h1(fj + s.seed * 3.7, 33.0);
    let fan = s.kind == 6;
    let willow = s.kind == 0 || s.kind == 7;
    var q = s;
    // comets of a fan leave the ground one after another
    let fr5 = f32(j % 5);
    if (fan) { q.c = vec2<f32>(s.x0, FOOT); q.age = s.age - 0.26 * select(fr5, 4.0 - fr5, s.seed % 2.0 > 0.5) - 0.05 * f32(j / 5); }
    let life = s.life * (0.70 + 0.30 * r3);
    let u = q.age / life;
    let rr = s.r * 1.14 + 8.0;
    let near = all(bx.hi > q.c - rr) && bx.lo.x < q.c.x + rr + 30.0 && bx.lo.y < q.c.y + rr + s.g * q.age + 12.0;
    if (s.on < 0.5 || q.age < 0.0 || u > 1.0 || j >= s.n || !near) { return; }
    // where to: a sphere of stars; a tilted ring; the fronds of a palm; the five ways of a fan
    let zc = 1.0 - 2.0 * (fj + 0.5) / f32(NSPARK);
    let phi = fj * 2.39996 + s.seed + r1 * 0.5;
    var dir = vec2<f32>(cos(phi), sin(phi)) * sqrt(max(1.0 - zc * zc, 0.0));
    let sp = s.sp.x + s.sp.y * r2;
    var col = s.c1;
    var trail = select(s.c1, s.c2, s.kind == 2);
    var fast = sp;
    let core = (s.kind == 1 && j > 102) || (s.kind == 3 && j >= 56);
    if (core) { fast = 0.46 + 0.10 * r2; col = s.c2; trail = s.c2; }
    if (s.kind == 3 && !core) {
        let a = fj / 56.0 * TAU;
        dir = vec2<f32>(cos(a), sin(a) * 0.40 + cos(a) * 0.5 * sin(s.seed * 0.68));
    }
    if (s.kind == 5) { let an = -1.5708 + (f32(j % 15) / 14.0 - 0.5) * 4.3 + (r1 - 0.5) * 0.3; dir = vec2<f32>(cos(an), sin(an) * 0.92); }
    if (fan) { let an = (fr5 - 2.0) * 0.26 + (r1 - 0.5) * 0.05; dir = vec2<f32>(sin(an), -cos(an)); }
    let v = dir * fast;
    if (s.kind == 8) { trail = GOLD; col = mix(GOLD, s.c2, smoothstep(0.22, 0.42, u)); }
    // white heat, the shell's colour, then dull red
    var c = mix(vec3<f32>(1.0, 0.82, 0.58), col, smoothstep(0.0, 0.20, q.age));
    c = mix(c, mix(EMBER, col * 0.55, 0.55), smoothstep(select(0.66, 0.74, willow), 1.0, u) * 0.85);
    var inten = s.amp * (0.70 * exp(-q.age * 3.0) + 1.10 * pow(1.0 - u, s.fade)) * (0.16 + 0.84 * smoothstep(0.02, 0.34, q.age)) * (0.72 + 0.5 * r1);
    inten *= 1.0 - smoothstep(0.45, 0.9, u) * select(0.50, 0.28, willow) * (0.5 + 0.5 * sin(q.age * (7.0 + 6.0 * r2) + r1 * 40.0));
    // crackle: silver points that jump out of the gold
    let pop = select(0.0, smoothstep(0.22, 0.40, u), s.kind == 4) ;
    let jump = select(0.0, 1.0, h1(fj, floor(q.age * 7.0 + r3) + 50.0) > 0.66);
    inten *= mix(1.0, 0.30 + 3.0 * jump, pop);
    c = mix(c, s.c2, pop * jump * 0.8);
    let long = s.segs >= 4;
    let tail = min(s.tail, select(99.0, 0.5 + q.age * 0.75, long)) * (0.78 + 0.44 * r3) * (1.0 - 0.8 * pop);
    let cls = select(0.0, 1.0, s.kind == 8);
    var a = spark_pos(q, v, q.age);
    var ia = inten;
    for (var k = 1; k <= s.segs; k++) {
        let fk = f32(k) / f32(s.segs);
        let b = shed_pos(q, v, max(q.age - tail * fk * (0.45 + 0.55 * fk), 0.0), s.sag);
        let ib = inten * 0.74 * pow(1.0 - fk, select(2.0, 1.05, long)) * select(1.0, 0.76 + 0.48 * h1(fj * 8.0 + f32(k), floor(q.age * 5.0 + r2)), long);
        let cc = mix(mix(c, trail, smoothstep(0.0, 0.5, fk) * smoothstep(0.1, 0.4, q.age)), mix(EMBER, trail * 0.45, 0.55), fk * select(0.60, 0.42, willow));
        push(bx, a, b, cc, ia, ib, s.w, cls);
        a = b;
        ia = ib;
    }
}
struct Bit { a: vec2<f32>, b: vec2<f32>, col: vec3<f32>, ia: f32, ib: f32, w: f32, cls: f32 }
// the rest of the fire, one bit from each: 0..63 the show's rockets, 64..191 a press's rocket, 192..255 snow the bang shook off
fn loose(i: i32, t: f32) -> Bit {
    var o: Bit;
    if (i < 64) {
        let s = wsh[i / 32];
        let fj = f32(i % 32);
        let r1 = h1(fj, s.seed + 5.0) - 0.5;
        let age = fract(h1(fj, s.seed + 3.0) + t * 1.6) * 0.42;
        let ub = (s.age + RISE) / RISE - age * (0.6 + 0.5 * h1(fj, 4.0));
        let e = 1.0 - (1.0 - ub) * (1.0 - ub);
        let k = 1.0 - age / 0.42;
        let on = select(0.0, s.on, ub > 0.0 && ub < 1.0 && s.kind != 6);
        o.a = mix(vec2<f32>(s.x0, FOOT), s.c, e) + vec2<f32>(sin(e * 9.0 + s.seed) * 1.2 + r1 * 16.0 * age, 26.0 * age * age + 5.0 * age);
        o.b = o.a + vec2<f32>(-r1 * 2.0, -2.2);
        o.col = mix(EMBER, GOLD, k);
        o.ia = 0.75 * k * k * on;
        o.ib = 0.22 * k * on;
        o.w = 0.7;
    } else if (i < 192) {
        // a hot head, a long brush of sparks that falls from the rim; each spark leaves the head once
        let pr = wpr[(i - 64) / 64];
        let j = (i - 64) % 64;
        let head = j < 8;
        let u = pr.t / pr.rise;
        let r1 = h1(f32(j), pr.z % 977.0);
        let r2 = h1(f32(j) + 0.5, pr.z % 977.0);
        let born = select((f32(j) - 8.0 + r1) / 56.0, clamp(u - 0.018 * f32(j), 0.0, 1.0), head);
        let p0 = way(pr, born);
        let back = way(pr, max(born - 0.02, 0.0));
        let a = (u - born) * pr.rise;
        let life = 0.35 + 0.5 * r2;
        let k = select(clamp(1.0 - a / life, 0.0, 1.0), 1.0 - f32(j) / 8.0, head);
        let v = (back - p0) * 2.4 + vec2<f32>(r1 - 0.5, r2 - 0.5) * 26.0;
        let on = pr.on * pr.amp * select(select(0.0, 1.0, a > 0.0), select(0.0, 1.0, u < 1.02), head);
        o.a = select(p0 + v * a + vec2<f32>(0.0, 44.0 * a * a), p0, head);
        o.b = select(o.a - v * 0.05 - vec2<f32>(0.0, 4.4 * a), back, head);
        o.col = mix(mix(EMBER, GOLD, k), vec3<f32>(1.0, 0.85, 0.62), select(0.0, k * k, head));
        o.ia = select(1.3, 1.9, head) * k * on;
        o.ib = select(0.4, 1.6, head) * k * on;
        o.w = select(0.75, 1.0 + 0.4 * k, head);
        o.cls = 1.0;
    } else {
        // clots drop, powder hangs, lit by the shell they fall in front of
        let pr = wpr[0];
        let fj = f32(i - 192);
        let r1 = h1(fj, pr.z % 971.0 + 0.3);
        let r2 = h1(fj + 0.5, pr.z % 971.0 + 0.7);
        let a = pr.t - pr.rise - 0.10 - 0.55 * r1;
        let an = (fj / 63.0 - 0.5) * 2.9 + 0.1 * r2;
        let light = r2 > 0.45;
        let drag = select(0.7, 2.6, light);
        let fall = 150.0 / drag * (a - (1.0 - exp(-drag * a)) / drag);
        let k = pr.on * smoothstep(0.0, 0.1, a) * (1.0 - smoothstep(1.2, 1.9, a));
        o.a = vec2<f32>(sin(an), -cos(an)) * (RIN - 3.0) + vec2<f32>((r1 - 0.5) * 9.0 * a + 2.0 * sin(a * 3.0 + fj), fall);
        o.b = o.a - vec2<f32>(0.0, clamp(fall * 0.05, 0.0, 1.4));
        o.col = vec3<f32>(0.30, 0.36, 0.48) + pale(mix(GOLD, wsh[5].c2, 0.6)) * 0.5 * exp(-max(a, 0.0));
        o.ia = 0.55 * k;
        o.ib = 0.25 * k;
        o.w = select(0.85, 0.55, light);
        o.cls = 1.0;
    }
    return o;
}
// paper lanterns: they rise along both sides
fn lantern(i: i32, t: f32) -> vec4<f32> {
    let s = f32(i);
    let cnt = 50.0 + 3.0 * s;
    let cyc = t * cnt / DAY + fract(s * 0.4142 + 0.17);
    let u = fract(cyc);
    let n = floor(cyc) % cnt;
    let sd = select(-1.0, 1.0, (i & 1) == 1);
    let y = mix(HOR + 14.0, -108.0, pow(u, 0.9));
    let x = sd * (48.0 + 34.0 * h1(n, s + 81.0)) * mix(1.0, 0.72, u * u) + 4.0 * sin(u * 11.0 + s * 2.0);
    let sz = mix(1.4, 2.8, h1(n, s + 82.0)) * mix(0.75, 1.15, u);
    return vec4<f32>(x, y, sz, smoothstep(0.0, 0.10, u) * (1.0 - smoothstep(0.90, 1.0, u)) * (0.86 + 0.14 * sin(t * 2.3 + s * 4.0)));
}

// the river boat, v from the middle of her waterline, y up: hull, lit cabin, two strings of bulbs over the mast
fn boat(v0: vec2<f32>, sd: f32, t: f32) -> vec4<f32> {
    let v = vec2<f32>(v0.x * sd, v0.y - 0.5 * sin(t * 0.9));
    let sheer = 6.0 + 3.2 * smoothstep(4.0, 37.0, v.x) + 0.8 * smoothstep(-20.0, -34.0, v.x);
    let half = mix(30.0, 36.0, clamp(v.y / 8.0, 0.0, 1.0));
    let hull = clamp((min(sheer - v.y, half - abs(v.x + 0.5))) * 0.6 + 0.5, 0.0, 1.0) * clamp(v.y + 0.5, 0.0, 1.0);
    var c = vec4<f32>(mix(vec3<f32>(0.020, 0.014, 0.022), vec3<f32>(0.14, 0.14, 0.17), smoothstep(1.8, 0.8, abs(sheer - 1.6 - v.y))), 1.0) * hull;
    let e = abs(v - vec2<f32>(-7.0, 9.6)) - vec2<f32>(14.0, 4.0);
    let cab = clamp(0.5 - max(e.x, e.y) * 0.6, 0.0, 1.0);
    let wn = smoothstep(0.9, 0.3, abs(fract((v.x + 7.0) / 4.4) - 0.5) * 2.9) * smoothstep(2.0, 1.0, abs(v.y - 9.4));
    c = mix(c, vec4<f32>(mix(mix(vec3<f32>(0.055, 0.045, 0.050), vec3<f32>(0.10, 0.125, 0.20), smoothstep(12.0, 12.8, v.y)), vec3<f32>(1.0, 0.50, 0.16) * 0.9, wn), 1.0), cab);
    let fore = v.x > 10.0;
    let a = select(vec2<f32>(-35.0, 7.0), vec2<f32>(36.0, 9.5), fore);
    let n = select(8.0, 5.0, fore);
    let u = (floor(clamp((v.x - a.x) / (10.0 - a.x), 0.0, 1.0) * n) + 0.5) / n;
    let d = v - mix(a, vec2<f32>(10.0, 30.0), u) + vec2<f32>(0.0, 11.0 * u * (1.0 - u));
    let g = exp(-dot(d, d) / 2.2) + 0.10 * exp(-length(d) / 2.6);
    return vec4<f32>(c.rgb + vec3<f32>(1.0, 0.58, 0.22) * g * 1.1, max(c.a, min(g, 1.0)));
}
// ---------- the town below the tower
fn solid(x: f32, y: f32, z: f32, yaw: f32, hw: f32, hz: f32, h: f32, rh: f32, kind: f32, id: f32) -> House {
    return House(vec3<f32>(x, y, z), yaw, hw, hz, h, rh, kind, id);
}
// kind: 0 gabled house, 1 pyramid house, 2 flood-lit stone (gabled), 3 flood-lit stone (pyramid), 5 copper roof
fn house(i: i32) -> House {
    if (i >= 36) {
        let k = i - 36;
        // the church on the left, its spire up the rim
        if (k == 0) { return solid(-46.5, GND, 74.0, 0.12, 3.7, 3.7, 35.0, 0.1, 3.0, 912.0); }
        if (k == 1) { return solid(-46.5, GND + 35.0, 74.0, 0.12, 4.3, 4.3, 0.5, 20.0, 5.0, 913.0); }
        if (k == 2) { return solid(-44.0, GND, 90.0, 0.12, 6.5, 13.0, 13.0, 10.0, 2.0, 911.0); }
        // the old gate tower on the right
        if (k == 3) { return solid(58.5, GND, 80.0, -0.2, 4.6, 4.6, 26.0, 0.1, 3.0, 921.0); }
        return solid(58.5, GND + 26.0, 80.0, -0.2, 5.3, 5.3, 0.8, 9.5, 5.0, 922.0);
    }
    let row = i / 12;
    let fi = f32(i) + 300.0;
    let r = f32(row);
    let sp = 12.4 + r * 1.3;
    var x = (f32(i % 12) - 5.5) * sp + (h1(fi, 1.0) - 0.5) * 2.6 + (r % 2.0) * 5.0;
    let z = 50.0 + r * 19.0 + (h1(fi, 2.0) - 0.5) * 4.0;
    let turn = select(0.0, 1.5708, h1(fi, 3.0) > 0.62);
    let yaw = turn + (h1(fi, 4.0) - 0.5) * 0.20;
    let hw = 4.9 + 0.9 * h1(fi, 5.0);
    let hz = 5.0 + 1.6 * h1(fi, 6.0);
    // the houses rise towards the sides: the town lies in the round like in a bowl
    let side = smoothstep(18.0, 55.0, abs(x));
    let h = 5.0 + 3.5 * h1(fi, 7.0) + 8.0 * side;
    let rh = 4.6 + 3.0 * h1(fi, 8.0);
    let kind = select(0.0, 1.0, h1(fi, 9.0) > 0.86);
    // the market square, the church, the gate
    if (abs(x - TREE.x) < 9.5 && abs(z - TREE.z) < 13.0) { x = 9000.0; }
    if (abs(x + 46.0) < 10.0 && z > 66.0) { x = 9000.0; }
    if (abs(x - 58.5) < 9.0 && abs(z - 80.0) < 9.0) { x = 9000.0; }
    return solid(x, GND, z, yaw, hw, hz, h, rh, kind, fi);
}
// one roof plane against the ray: narrows the span (x in, y out), z the face it came in through
fn plane(sp: vec3<f32>, num: f32, den0: f32, id: f32) -> vec3<f32> {
    let den = select(den0, -1e-6, abs(den0) < 1e-6);
    let tt = num / den;
    let into = den < 0.0;
    let new_ = into && tt > sp.x;
    return vec3<f32>(select(sp.x, tt, new_), select(min(sp.y, tt), sp.y, into), select(sp.z, id, new_));
}
// ray o + d*s against a convex solid: a box under a two- or four-sided roof
fn trace(o: vec3<f32>, d: vec3<f32>, hh: House) -> Hit {
    let cs = cos(hh.yaw);
    let sn = sin(hh.yaw);
    let r = o - hh.c;
    let lo = vec3<f32>(r.x * cs - r.z * sn, r.y, r.x * sn + r.z * cs);
    let ld0 = vec3<f32>(d.x * cs - d.z * sn, d.y, d.x * sn + d.z * cs);
    let ld = select(ld0, vec3<f32>(1e-5), abs(ld0) < vec3<f32>(1e-5));
    let top = hh.h + hh.rh;
    let inv = 1.0 / ld;
    let half = vec3<f32>(hh.hx, top * 0.5, hh.hz);
    let mid = (vec3<f32>(0.0, top * 0.5, 0.0) - lo) * inv;
    let ext = half * abs(inv);
    let t0 = mid - ext;
    let t1 = mid + ext;
    var sp = vec3<f32>(t0.x, min(t1.x, min(t1.y, t1.z)), 0.0);
    sp = vec3<f32>(max(sp.x, t0.z), sp.y, select(sp.z, 1.0, t0.z > sp.x));
    sp = vec3<f32>(max(sp.x, t0.y), sp.y, select(sp.z, 4.0, t0.y > sp.x));
    // roof planes: rh*|x| + hx*(y-h) <= hx*rh
    let cx = hh.hx * (top - lo.y);
    sp = plane(sp, cx - hh.rh * lo.x, hh.rh * ld.x + hh.hx * ld.y, 5.0);
    sp = plane(sp, cx + hh.rh * lo.x, -hh.rh * ld.x + hh.hx * ld.y, 6.0);
    let cz = hh.hz * (top - lo.y);
    let s2 = plane(plane(sp, cz - hh.rh * lo.z, hh.rh * ld.z + hh.hz * ld.y, 7.0), cz + hh.rh * lo.z, -hh.rh * ld.z + hh.hz * ld.y, 8.0);
    let pyr = hh.kind == 1.0 || hh.kind >= 3.0;
    sp = select(sp, s2, pyr);
    var res: Hit;
    res.s = select(sp.x, 1e9, sp.x > sp.y || sp.x < 0.0);
    res.f = i32(sp.z);
    res.l = lo + ld * sp.x;
    var ln = vec3<f32>(-sign(ld.x), 0.0, 0.0);
    ln = select(ln, vec3<f32>(0.0, 0.0, -sign(ld.z)), sp.z == 1.0);
    ln = select(ln, vec3<f32>(0.0, 1.0, 0.0), sp.z == 4.0);
    ln = select(ln, vec3<f32>(select(1.0, -1.0, sp.z == 6.0) * hh.rh, hh.hx, 0.0), sp.z == 5.0 || sp.z == 6.0);
    ln = select(ln, vec3<f32>(0.0, hh.hz, select(1.0, -1.0, sp.z == 8.0) * hh.rh), sp.z >= 7.0);
    ln = normalize(ln);
    res.n = vec3<f32>(ln.x * cs + ln.z * sn, ln.y, -ln.x * sn + ln.z * cs);
    return res;
}
fn lit(w: vec3<f32>, n: vec3<f32>, wrap: f32) -> vec3<f32> {
    var s = vec3<f32>(0.0);
    for (var i = 0; i < NL * ONE(); i++) {
        if (wl[i].e < 0.003) { continue; }
        let l = wl[i].w - w;
        let d2 = dot(l, l);
        let c = max((dot(n, l) / sqrt(d2) + wrap) / (1.0 + wrap), 0.0) + 0.25 * (0.35 + 0.65 * max(n.y, 0.0));
        s += pale(wl[i].col) * (wl[i].e * c * 1.25 / (1.0 + d2 / 4200.0));
    }
    return s;
}
// the same light in the air (or on a thing) at a screen point
fn scatter(p: vec2<f32>) -> vec3<f32> {
    var s = vec3<f32>(0.0);
    for (var i = 0; i < NL * ONE(); i++) {
        if (wl[i].e < 0.003) { continue; }
        let d = p - wl[i].s;
        let q = dot(d, d) / (wl[i].r * wl[i].r);
        s += wl[i].col * (wl[i].e / (1.0 + q * 2.2 + q * q * 0.5));
    }
    return s;
}
fn shade_house(hh: House, h: Hit, w: vec3<f32>, t: f32, li: vec3<f32>, pool: f32) -> vec3<f32> {
    let far = length(vec2<f32>(w.x, w.z * 0.7)) * 0.8;
    let hush = awake(t, far, 0.5);
    let stone = hh.kind >= 2.0;
    let up = w.y - GND;
    let rnd = h1(hh.id, 21.0);
    let street = AMBER * ((0.03 + 0.24 * pool) * exp(-max(up, 0.0) / 3.6) + 0.010) * (0.25 + 0.75 * hush);
    if (h.f >= 4) {
        // snow on tiles: thin near the ridge, thick at the eaves; courses of tiles where it slid off
        let along = select(h.l.z, h.l.x, h.f >= 7);
        let e = (h.l.y - hh.h) / max(hh.rh, 0.2);
        let fine = vnoise(vec2<f32>(along * 1.1, e * 4.0 + hh.id));
        let nz = vnoise(vec2<f32>(along * 0.42 + hh.id * 3.1, e * 1.9)) * 0.62 + fine * 0.16 + e * 0.36;
        let bare = smoothstep(0.60, 0.72, nz) * select(1.0, 0.25, stone);
        let course = 0.72 + 0.28 * smoothstep(0.15, 0.5, abs(fract(e * hh.rh * 1.5) - 0.5));
        let tile = mix(vec3<f32>(0.18, 0.075, 0.055), vec3<f32>(0.08, 0.085, 0.11), stp(0.5, rnd)) * course;
        var alb = mix(vec3<f32>(0.80, 0.86, 0.95) * (0.90 + 0.18 * fine), tile, bare * 0.9);
        if (hh.kind == 5.0) { alb = mix(vec3<f32>(0.10, 0.22, 0.20), vec3<f32>(0.75, 0.82, 0.92), smoothstep(0.34, 0.78, fine * 0.8 - 0.20 * e + 0.22 - 0.10 * along)); }
        let sky = AMB * (0.50 + 0.70 * h.n.y) * (0.75 + 0.25 * e);
        var c = alb * (sky * vec3<f32>(1.25, 1.20, 1.12) + li + street * 0.12);
        // the lip at the eaves, the worn ridge
        c += alb * AMB * (0.6 * smoothstep(0.14, 0.0, e) + 0.5 * smoothstep(0.93, 1.0, e));
        return c;
    }
    let u = select(h.l.z, h.l.x, h.f == 1);
    let hw = select(hh.hz, hh.hx, h.f == 1);
    let v = h.l.y;
    var alb = mix(vec3<f32>(0.20, 0.14, 0.09), vec3<f32>(0.18, 0.105, 0.09), rnd);
    if (rnd > 0.55) { alb = vec3<f32>(0.135, 0.14, 0.15); }
    if (rnd > 0.75) { alb = vec3<f32>(0.26, 0.23, 0.185); }
    if (stone) { alb = vec3<f32>(0.40, 0.32, 0.23) * (0.85 + 0.3 * vnoise(vec2<f32>(u * 1.4, v * 1.9))); }
    let occ = (0.40 + 0.60 * smoothstep(0.0, 2.6, hh.h - v)) * (0.55 + 0.45 * smoothstep(0.0, 1.6, hw - abs(u))) * (0.35 + 0.65 * smoothstep(0.0, 8.0, up));
    var c = alb * ((AMB * 0.62 + li * 0.62) * occ + street * 2.6);
    if (stone) {
        let fl = exp(-max(v, 0.0) / max(hh.h * 0.75, 4.0));
        let edge = 1.0 - 0.45 * smoothstep(0.55, 1.0, abs(u) / hw);
        c += alb * vec3<f32>(1.0, 0.62, 0.27) * (0.14 + 0.80 * fl) * edge * mix(occ, 1.0, 0.5) * (0.22 + 0.78 * hush);
        if (hh.id == 912.0 || hh.id == 921.0) {
            // belfry openings with a round head, string courses
            let oy = (fract(v / 8.6) - 0.50) * 8.6;
            let op = max(aa_box(vec2<f32>(u, oy), vec2<f32>(0.80, 1.7)), clamp(1.2 - length(vec2<f32>(u, oy - 1.7)) / 0.8 * 1.0, 0.0, 1.0));
            c = mix(c, vec3<f32>(0.9, 0.45, 0.13) * 0.75 * (0.15 + 0.85 * hush), op * stp(5.0, v));
            c *= 1.0 + 0.35 * smoothstep(0.45, 0.2, abs(fract(v / 8.6 + 0.02) - 0.5) * 0.0 + abs(fract(v / 8.6 + 0.5) - 0.5) * 8.6);
        }
        if (hh.id == 911.0) {
            let op = aa_box(vec2<f32>((fract(u / 4.6) - 0.5) * 4.6, v - hh.h * 0.48), vec2<f32>(0.7, hh.h * 0.26));
            c = mix(c, vec3<f32>(1.0, 0.50, 0.16) * (0.15 + 0.75 * hush), op);
        }
        return c;
    }
    // windows
    let spx = 2.5 + 0.5 * h1(hh.id, 22.0);
    let cnt = max(floor((2.0 * hw - 1.0) / spx), 1.0);
    let uu = (u / (2.0 * hw - 0.9) + 0.5) * cnt;
    let vv = (v - 1.2) / 3.0;
    let cell = vec2<f32>(floor(uu), floor(vv));
    let wq = vec2<f32>((fract(uu) - 0.5) * (2.0 * hw) / cnt, (fract(vv) - 0.48) * 3.0);
    let inside = stp(0.0, uu) * stp(uu, cnt) * stp(0.0, vv) * stp(v, hh.h + hh.rh * 0.45);
    let win = aa_box(wq, vec2<f32>(0.62, 0.92)) * inside;
    let who = hash(cell + vec2<f32>(hh.id * 13.7 + f32(h.f) * 5.0, hh.id * 3.3));
    let phase = floor(t / 40.0 + who * 9.0) % 102.0;
    let on = stp(0.45, hash(vec2<f32>(who * 91.0, phase))) * select(awake(t, far, fract(who * 5.3)), 1.0, who > 0.965);
    var warm = mix(vec3<f32>(1.0, 0.45, 0.12), vec3<f32>(1.0, 0.70, 0.38), fract(who * 17.0));
    if (fract(who * 31.0) < 0.08) { warm = vec3<f32>(0.42, 0.62, 0.95) * 0.75; }
    // the cross of the frame
    let bar = 1.0 - 0.35 * max(aa_box(wq, vec2<f32>(0.03, 1.0)), aa_box(wq - vec2<f32>(0.0, 0.25), vec2<f32>(1.0, 0.03)));
    c = mix(c, mix(vec3<f32>(0.006, 0.009, 0.02) + li * 0.10, warm * (0.35 + 0.85 * fract(who * 7.7)) * bar, on), win);
    c += warm * on * inside * 0.06 * exp(-length(wq) * 0.9);
    return c;
}
struct Sam { c: vec3<f32>, s: f32 }
fn town(o: vec3<f32>, d: vec3<f32>, t: f32) -> Sam {
    var best: Hit;
    best.s = 1e9;
    var bi = 0u;
    var chim = false;
    let n = min(atomicLoad(&hn), MAXH);
    for (var i = 0u; i < n * 2u; i++) {
        var hh = hs[i / 2u];
        let second = (i & 1u) == 1u;
        if (second) {
            if (hh.kind >= 2.0) { continue; }
            let cz = hh.hz * (0.55 - 1.1 * fract(hh.id * 0.37));
            let cxl = hh.hx * 0.34 * sign(fract(hh.id * 0.53) - 0.5);
            let cs = cos(hh.yaw);
            let sn = sin(hh.yaw);
            hh = House(hh.c + vec3<f32>(cxl * cs + cz * sn, hh.h + 0.4 * hh.rh, -cxl * sn + cz * cs), hh.yaw, 0.50, 0.50, 0.6 * hh.rh + 0.7, 0.25, 8.0, hh.id);
        }
        let h = trace(o, d, hh);
        if (h.s < best.s) { best = h; bi = i / 2u; chim = second; }
    }
    var r: Sam;
    // the street, white where nobody walked, amber under the lamps; its end is the quay
    var gs = 1e9;
    if (d.y < -0.01) { gs = (GND - o.y) / d.y; if (gs > QUAY) { gs = 1e9; } }
    r.s = min(best.s, gs);
    if (r.s > 1e8) { return r; }
    let w = o + d * r.s;
    let pool = smoothstep(0.30, 0.75, vnoise(vec2<f32>(w.x * 0.11 + 5.0, w.z * 0.08)));
    let li = lit(w, select(best.n, vec3<f32>(0.0, 1.0, 0.0), gs < best.s), 0.22);
    if (gs < best.s) {
        let far = length(vec2<f32>(w.x, w.z * 0.7)) * 0.8;
        let trod = 0.55 + 0.45 * vnoise(w.xz * vec2<f32>(0.9, 0.7));
        let td = length((w.xz - TREE.xz) / 7.0);
        r.c = vec3<f32>(0.70, 0.74, 0.80) * trod * (AMB * 0.7 + AMBER * (0.06 + 0.42 * pool + 0.75 * exp(-td * td)) * (0.2 + 0.8 * awake(t, far, 0.5)) + li * 0.7);
    } else if (chim) {
        let a = select(vec3<f32>(0.22, 0.11, 0.08), vec3<f32>(0.60, 0.65, 0.75), best.f >= 4);
        r.c = a * (AMB * 1.2 + li * 0.9);
    } else {
        r.c = shade_house(hs[bi], best, w, t, li, pool);
        if (hs[bi].kind < 2.0 && best.f >= 4) { r.c = knee(r.c, 0.10, 0.36); }
    }
    return r;
}

// ---------- the clock face from inside
// the ironwork: two rings, a rung each minute, a spear each hour. q from the centre, y down
fn iron(q: vec2<f32>) -> f32 {
    let r = length(q);
    let a = atan2(q.x, -q.y) / TAU;
    let m = (fract(a * 60.0 + 0.5) - 0.5) / 60.0 * TAU * r;
    let h = (fract(a * 12.0 + 0.5) - 0.5) / 12.0 * TAU * r;
    let quarter = stp(abs(fract(a * 4.0 + 0.5) - 0.5), 0.1);
    var d = abs(r - RIN) - 1.9;
    d = min(d, abs(r - ROUT) - 1.6);
    let slot = max(RIN - r, r - ROUT);
    d = smin(d, max(abs(m) - 0.55, slot), 1.1);
    d = smin(d, max(abs(h) - 1.45, slot), 1.1);
    // the spear: a collar, a waist, a leaf that ends in a point
    let v = RIN - 1.0 - r;
    let len = 11.0 + 4.0 * quarter;
    let x = clamp(v / len, 0.0, 1.0);
    let wd = mix(0.85, 0.35, x) + (2.1 + 0.7 * quarter) * smoothstep(0.18, 0.46, x) * (1.0 - smoothstep(0.46, 1.0, x));
    d = smin(d, max(abs(h) - wd, max(v - len, -v)), 1.2);
    // a small ring in the hour's collar
    let e = vec2<f32>(h, v - 1.8);
    return smin(d, length(e) - 1.9, 0.8);
}
// how a warm lamp below and the cold night above lie on polished old bronze
fn bronze(n: vec3<f32>, q: vec2<f32>, wear: f32, hush: f32, gloss: f32) -> vec3<f32> {
    let gild = mix(vec3<f32>(0.070, 0.060, 0.058), vec3<f32>(0.70, 0.41, 0.15), wear);
    let low = smoothstep(-110.0, 115.0, q.y);
    // the lamp of the clock room stands low on our left
    let ld = normalize(vec3<f32>(-0.45, 0.62, 0.64));
    let di = max(dot(n, ld), 0.0);
    let rf = 2.0 * n.z * n - vec3<f32>(0.0, 0.0, 1.0);
    let sp = pow(max(dot(rf, ld), 0.0), 10.0);
    var c = gild * AMBER * vec3<f32>(1.0, 1.15, 1.5) * (0.06 + 0.60 * di) * (0.10 + 0.80 * low * low) * hush;
    c += vec3<f32>(1.0, 0.66, 0.32) * sp * (0.14 + 0.60 * wear) * (0.12 + 0.88 * low * low) * hush * gloss;
    c += gild * AMB * (1.0 + 1.6 * max(-n.y, 0.0));
    c += vec3<f32>(0.10, 0.15, 0.28) * pow(max(dot(rf, normalize(vec3<f32>(0.25, -0.75, 0.6))), 0.0), 8.0) * (0.25 + 0.5 * wear);
    // the bursts come from behind the glass and run along every edge that faces them
    for (var k = 0; k < NL * ONE(); k++) {
        if (wl[k].e < 0.003) { continue; }
        let dv = wl[k].s - q;
        let dl = length(dv);
        let l3 = vec3<f32>(dv / max(dl, 1.0), 0.18);
        let g = max(dot(n, l3), 0.0);
        c += mix(pale(wl[k].col), wl[k].col, 0.4) * wl[k].e * (gild * 1.3 + 0.10) * (g * g * 1.7 + 0.05) / (1.0 + dl * dl / (wl[k].r * wl[k].r * 2.6));
    }
    return c;
}

// ---------- the cat of the clock room, from behind. v: from its seat, y up; look: -1..1 where the last burst is
struct Cat { d: f32, tail: f32, n: vec2<f32> }
// a tapering limb: (way out, distance); two of them grown together
fn limb(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32) -> vec3<f32> {
    let ba = b - a;
    let h = clamp(dot(p - a, ba) / max(dot(ba, ba), 0.001), 0.0, 1.0);
    let v = p - a - ba * h;
    let l = max(length(v), 0.001);
    return vec3<f32>(v / l, l - mix(ra, rb, h));
}
fn grow(a: vec3<f32>, b: vec3<f32>, k: f32) -> vec3<f32> {
    let h = clamp(0.5 + 0.5 * (b.z - a.z) / k, 0.0, 1.0);
    return mix(b, a, h) - vec3<f32>(0.0, 0.0, k * h * (1.0 - h));
}
fn cat(v0: vec2<f32>, look: f32, ear: f32, sw: f32, br: f32) -> Cat {
    let v = vec2<f32>(v0.x / br, v0.y);
    // a broad seat, a back that narrows to the shoulders
    var d = limb(v, vec2<f32>(0.0, 8.0), vec2<f32>(0.4, 21.5), 9.4, 5.8);
    d = grow(d, limb(vec2<f32>(abs(v.x), v.y), vec2<f32>(5.0, 5.2), vec2<f32>(6.4, 5.0), 6.3, 6.1) * vec3<f32>(sign(v.x), 1.0, 1.0), 3.0);
    // the head: wide, two cheeks, two ears that turn
    let hq = v - vec2<f32>(0.6 + 1.7 * look, 30.4 + 0.6 * ear);
    var h = limb(hq, vec2<f32>(-1.5, 0.0), vec2<f32>(1.5, 0.0), 5.5, 5.5);
    h = grow(h, limb(hq, vec2<f32>(3.4 * look, -1.8), vec2<f32>(3.8 * look, -2.0), 4.2, 4.0), 2.0);
    let sx = sign(hq.x - 0.8 * look);
    h = grow(h, limb(hq, vec2<f32>(sx * 3.7 + 0.8 * look, 2.6), vec2<f32>(sx * (5.2 + 0.5 * ear) + 1.5 * look, 8.6), 3.0, 0.5), 1.4);
    d = grow(d, h, 3.2);
    // the tail hangs over the ring, its tip never quite still: the nearest point of a curve, by steps from its chord
    let a = vec2<f32>(6.0, 2.2);
    let b = vec2<f32>(19.0, 3.5);
    let e = vec2<f32>(16.0 + 3.6 * sw, -15.0 + 0.8 * sw);
    var u = clamp(dot(v - a, e - a) / dot(e - a, e - a), 0.0, 1.0);
    for (var i = 0; i < 4 * ONE(); i++) {
        let p0 = mix(mix(a, b, u), mix(b, e, u), u) - v;
        let p1 = 2.0 * mix(b - a, e - b, u);
        u = clamp(u - dot(p0, p1) / (dot(p1, p1) + max(dot(p0, 2.0 * (e - 2.0 * b + a)), -0.6 * dot(p1, p1))), 0.0, 1.0);
    }
    let w = v - mix(mix(a, b, u), mix(b, e, u), u);
    let l = max(length(w), 0.001);
    let tl = vec3<f32>(w / l, l - 2.35 + 0.5 * u);
    let all_ = select(d, tl, tl.z < d.z);
    return Cat(all_.z, tl.z, all_.xy);
}

// the content's ground: never brighter than white digits can stand on (9 to 1), the hue kept
fn under_digits(c: vec3<f32>) -> vec3<f32> {
    let l = max(dot(c, vec3<f32>(0.299, 0.587, 0.114)), 0.0001);
    return c * (min(l, 0.026) + 0.018 * (1.0 - exp(-max(l - 0.026, 0.0) * 5.0))) / l;
}
// 1 where the content stands
fn middle(q: vec2<f32>) -> f32 {
    let e = (q - vec2<f32>(0.0, 4.5)) / vec2<f32>(97.0, 73.0);
    return 1.0 - smoothstep(0.52, 1.24, dot(e * e, e * e) + 0.25 * dot(e, e));
}

// this tile's shells, presses, then lights: the same in both programs
fn gather(i: i32, t: f32) {
    let n0 = floor(t / SLOT);
    if (i < 10) {
        let press_ = i >= NSHELL && i < 8;
        let pr = pressed(select(min(i, 2), i - NSHELL, press_));
        if (i < NPRESS) { wpr[i] = pr; }
        if (press_) { wsh[i] = press_shell(pr); }
        else { wsh[i] = shell(n0 - f32(select(i, i - 3, i >= 8)), t); }
    }
}
fn lamps(i: i32) {
    if (i < NL) {
        var l: Light;
        if (i < NSHELL) {
            let s = wsh[i];
            l.s = s.c + vec2<f32>(1.0 * s.age, 3.0 * s.age);
            if (s.kind == 6) { l.s = vec2<f32>(s.x0, FOOT - s.r * 0.6); }
            l.r = s.r * select(1.20, 0.70, s.kind == 6);
            l.e = envelope(s);
            l.col = mix(s.c1, s.c2, 0.15) * 1.7;
            if (s.kind == 2) { l.col = mix(s.c2, s.c1, 0.60) * 1.7; }
        } else if (i != 7) {
            let s = wsh[i];
            l.s = s.c + vec2<f32>(0.0, 4.0 * s.age);
            l.r = s.r * 1.45;
            l.e = envelope(s) * 1.15;
            l.col = mix(GOLD, s.c2, 0.80 * smoothstep(0.4, 1.2, s.age)) * 1.7;
        } else {
            // the climbing rocket's own light
            let pr = wpr[0];
            l.s = way(pr, clamp(pr.t / pr.rise, 0.0, 1.0));
            l.r = 17.0;
            l.e = pr.on * 1.0 * smoothstep(0.0, 0.1, pr.t) * (1.0 - smoothstep(pr.rise * 0.92, pr.rise + 0.25, pr.t));
            l.col = GOLD * 1.7;
        }
        l.w = vec3<f32>(l.s.x / FL * 84.0, EYE - (l.s.y - HOR) / FL * 84.0, 84.0);
        wl[i] = l;
    }
}
fn now_t() -> f32 {
    let ft = f.time + PHASE;
    return ft - floor(ft / DAY) * DAY;
}
fn tile(wg: vec2<u32>) -> Box { return Box(vec2<f32>(wg * 16u) - CEN, vec2<f32>(wg * 16u) + 16.0 - CEN); }
fn in_round(bx: Box) -> bool { return length(clamp(vec2<f32>(0.0), bx.lo, bx.hi)) < 121.0; }

// ================ what lies behind the glass, into the state
@compute @workgroup_size(16, 16)
fn step(@builtin(global_invocation_id) id: vec3<u32>, @builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let t = now_t();
    let i = i32(li);
    let bx = tile(wg.xy);
    let seen = in_round(bx);
    gather(i, t);
    workgroupBarrier();
    lamps(i);
    if (i < NPUFF) {
        var s: Shell;
        var pa = 1.0;
        if (i < NPUFF - 2) { s = wsh[select(i, i + 3, i >= NSHELL)]; }
        else { s = wsh[i - 2]; pa = (1.0 - smoothstep(2.6, 4.0, wpr[i - 7].t)) * wpr[i - 7].amp; }
        var q: Puff;
        let a = max(s.age, 0.0);
        q.c = s.c + vec2<f32>(3.0, -0.6) * a + vec2<f32>(0.0, min(a * 3.0, 9.0));
        q.r = s.r * (0.42 + 0.40 * (1.0 - exp(-a * 1.4))) + a * 2.0;
        if (s.kind == 6) { q.c = vec2<f32>(s.x0, FOOT - s.r * 0.55) + vec2<f32>(3.0, -0.6) * a; q.r = s.r * 0.45 + a * 2.0; }
        q.d = s.on * smoothstep(0.1, 1.5, a) * exp(-a / 9.0) * (1.0 - smoothstep(10.0, 15.0, a)) * pa;
        wp[i] = q;
    }
    if (seen) {
        if (i < NH) {
            let h = house(i);
            if (h.c.x < 5000.0) {
                let rad = length(vec2<f32>(h.hx, h.hz));
                let zn = h.c.z - rad;
                let zf = h.c.z + rad;
                let tp = EYE - (h.c.y + h.h + h.rh + 1.4);
                let y0 = HOR + FL * min(tp / zn, tp / zf);
                let y1 = HOR + FL * (EYE - h.c.y) / zn;
                let x0 = FL * min((h.c.x - rad) / zn, (h.c.x - rad) / zf);
                let x1 = FL * max((h.c.x + rad) / zn, (h.c.x + rad) / zf);
                if (bx.hi.x > x0 - 1.0 && bx.lo.x < x1 + 1.0 && bx.hi.y > y0 - 1.0 && bx.lo.y < y1 + 1.0) {
                    let k = atomicAdd(&hn, 1u);
                    if (k < MAXH) { hs[k] = h; }
                }
            }
        }
    }
    workgroupBarrier();

    let q = vec2<f32>(id.xy) + 0.5 - CEN;
    let r = length(q);
    if (r < RIN + 1.0) {
        let sc = scatter(q);
        var col = vec3<f32>(0.0);
        var depth = 1e9;
        let yfar = HOR + FL * EYE / FAR;     // the far bank's edge
        let edge_n = 0.8 * vnoise(vec2<f32>(q.x * 0.045 + 20.0, 4.0)) + 0.2 * vnoise(vec2<f32>(q.x * 0.2, 9.0)) - 0.5;
        // ---------- sky
        let u = clamp((HOR + 6.0 - q.y) / 140.0, 0.0, 1.0);
        var sky = mix(vec3<f32>(0.021, 0.036, 0.084), vec3<f32>(0.0035, 0.0080, 0.0260), pow(u, 0.62));
        let sg = floor(q / 6.0);
        let star = hash(sg + 47.0);
        if (star > 0.90) {
            let c = (sg + 0.25 + 0.5 * vec2<f32>(hash(sg + 3.3), hash(sg + 9.1))) * 6.0;
            sky += vec3<f32>(0.5, 0.6, 0.8) * exp(-dot(q - c, q - c) * 2.0) * (star - 0.90) * 6.0 * (0.8 + 0.2 * sin(t * 0.9 + star * 9000.0)) * smoothstep(HOR, HOR - 60.0, q.y);
        }
        sky += sc * 0.012;
        var to = vec2<f32>(0.35, -0.60);
        for (var k = 0; k < NL * ONE(); k++) {
            if (wl[k].e < 0.01) { continue; }
            let d = wl[k].s - q;
            to += d * (wl[k].e * 4.0 / (12.0 + length(d)) / (1.0 + dot(d, d) / (wl[k].r * wl[k].r * 2.0)));
        }
        var den = 0.0;
        var side = 0.0;
        for (var k = 0; k < 2 * ONE(); k++) {
            let sm = smoke(q + to / (length(to) + 0.001) * 7.0 * f32(k), t);
            side = den - sm;
            if (k == 0) { den = sm; }
        }
        let face = clamp(0.34 + 2.4 * side, 0.05, 1.5);
        let band = smoothstep(HOR - 80.0, HOR, q.y);
        let smc = vec3<f32>(0.014, 0.022, 0.046) * (0.6 + 1.2 * face) + AMBER * 0.026 * band * (1.3 - 0.6 * face) + sc * (0.36 * face + 0.03);
        col = mix(sky, smc, (1.0 - exp(-den * 1.25)) * 0.88);
        // paper lanterns, let go from the square
        for (var k = 0; k < 7 * ONE(); k++) {
            let l = lantern(k, t);
            let d = (q - l.xy) / l.z;
            let dd = dot(d, d);
            if (dd > 120.0) { continue; }
            let w = 0.82 + 0.20 * clamp(-d.y, -1.0, 1.0);
            let body = clamp(0.5 - max(abs(d.x) - w, abs(d.y) - 1.18) * l.z, 0.0, 1.0);
            col = mix(col, mix(vec3<f32>(1.0, 0.36, 0.09), vec3<f32>(1.0, 0.66, 0.28), smoothstep(-1.2, 1.1, d.y)) * (0.55 + 0.55 * smoothstep(-1.0, 1.1, d.y)), body * l.w);
            col += AMBER * 0.10 * l.w * exp(-sqrt(dd) / 2.4);
        }
        // the hills behind the far bank: snow fields and woods
        for (var k = 0; k < 2 * ONE(); k++) {
            let fk = f32(k);
            let ridge = vnoise(vec2<f32>(q.x * 0.055 + fk * 9.0, 6.0));
            let hy = HOR + 5.0 + fk * 6.0 - 13.0 * (0.62 * vnoise(vec2<f32>(q.x * (0.014 + 0.007 * fk) + fk * 31.0 + 7.0, 2.0)) + 0.22 * ridge - 0.30) * (2.0 - fk) - 1.3 * vnoise(vec2<f32>(q.x * 1.1, 3.0));
            let wd = smoothstep(0.46, 0.60, 0.30 + 0.5 * vnoise(vec2<f32>(q.x * 0.13, (q.y - hy) * 0.30 + fk * 9.0)) + (q.y - hy) * 0.006);
            col = mix(col, mix(vec3<f32>(0.028, 0.039, 0.082), vec3<f32>(0.014, 0.021, 0.046), wd) * (1.0 - 0.15 * fk) + sc * mix(0.10, 0.02, wd), smoothstep(hy - 0.7, hy + 0.7, q.y));
        }
        // ---------- the far bank with its crowd, small as sparks
        let yb = yfar + edge_n * 2.0;
        if (q.y > yfar - 7.0) {
            if (q.y < yb) {
                let sn = smoothstep(yfar - 6.0, yfar - 4.0, q.y + edge_n * 3.0);
                col = mix(col, vec3<f32>(0.80, 0.86, 0.96) * (AMB * 0.9 + AMBER * 0.10 * vnoise(vec2<f32>(q.x * 0.10, 3.0)) + sc * 0.30), sn);
                let cw = floor(q.x / 1.9);
                let cx = (cw + 0.3 + 0.4 * hash(vec2<f32>(cw, 5.0))) * 1.9;
                let cy = yfar - 1.6 - 1.8 * hash(vec2<f32>(cw, 8.0));
                if (hash(vec2<f32>(cw, 2.0)) > 0.34) {
                    let d = vec2<f32>(q.x - cx, q.y - cy);
                    col = mix(col, vec3<f32>(0.012, 0.012, 0.020), 0.85 * clamp(1.2 - max(abs(d.x) - 0.10, abs(d.y) - 0.7), 0.0, 1.0));
                    if (hash(vec2<f32>(cw, 21.0)) > 0.72) {
                        let tw = 0.6 + 0.4 * vnoise(vec2<f32>(t * 5.0, cw * 7.0));
                        let g = d + vec2<f32>(0.3, 1.5);
                        col += vec3<f32>(1.0, 0.62, 0.28) * tw * (0.9 * exp(-dot(g, g) * 1.6) + 0.10 * exp(-length(g) / 2.2));
                    }
                }
            } else {
                // ---------- the river
                let z = FL * EYE / max(q.y - HOR, 1.0);
                let run = q.y - yb;
                let nr = smoothstep(0.0, 26.0, run);
                let r1 = vnoise(vec2<f32>(q.x * 0.17 + t * 0.35, q.y * 1.05 - t * 0.70)) - 0.5;
                let r2 = vnoise(vec2<f32>(q.x * 0.07 - t * 0.22, q.y * 0.55 - t * 0.40 + 40.0)) - 0.5;
                let rr = mix(r1, r2, 0.25 + 0.45 * nr);
                var wc = mix(vec3<f32>(0.020, 0.030, 0.066), vec3<f32>(0.007, 0.013, 0.034), nr) * (1.0 + 0.9 * rr);
                // the bank's small fires on the water
                let bw = floor((q.x + r2 * 3.0) / 9.5);
                let bc = (bw + 0.2 + 0.6 * hash(vec2<f32>(bw, 77.0))) * 9.5;
                let bd = q.x + rr * 3.0 - bc;
                wc += AMBER * 0.42 * hash(vec2<f32>(bw, 78.0)) * exp(-bd * bd / (1.4 + run * 0.12)) * exp(-run / 8.0) * (0.3 + 1.1 * smoothstep(-0.15, 0.3, rr));
                for (var k = 0; k < NL * ONE(); k++) {
                    if (wl[k].e < 0.003) { continue; }
                    let dx = q.x - wl[k].s.x + r2 * 14.0;
                    let ww = wl[k].r * 0.26 + 3.0 + run * 0.12;
                    let m = exp(-dx * dx / (ww * ww));
                    let dash = smoothstep(0.72 - 0.42 * m, 0.92 - 0.44 * m, 0.5 + rr * 1.1);
                    wc += wl[k].col * wl[k].e * smoothstep(-1.0, 5.0, run) * (0.62 * m * dash + 0.09 * m + 0.05 * exp(-abs(dx) / 40.0) + 0.035);
                }
                col = mix(col, wc, smoothstep(0.0, 1.0, run));
                depth = z;
            }
        }
        {
            // the boat of the river, now from the other side; below her keel the same drawing upside down
            let bt = t - floor(t / (2.0 * ACT)) * 2.0 * ACT;
            let wayb = select(-1.0, 1.0, floor(t / (2.0 * ACT)) % 2.0 > 0.5);
            let trip = (bt - 4.0) / 62.0;
            let v = vec2<f32>(q.x - wayb * (trip - 0.5) * 230.0, HOR + 27.0 - q.y) / 0.44;
            if (trip > 0.0 && trip < 1.0 && abs(v.x) < 50.0 && v.y > -36.0 && v.y < 36.0) {
                let under_ = v.y < 0.0;
                let rip = vnoise(vec2<f32>(q.x * 0.17 + t * 0.35, q.y * 1.05 - t * 0.70)) - 0.5;
                let bo = boat(select(v, vec2<f32>(v.x + rip * 8.0, -v.y * 0.9 + rip * 5.0), under_), wayb, t);
                let k = select(vec2<f32>(1.0, 1.0), vec2<f32>(0.55, 0.7 * (1.0 - smoothstep(4.0, 34.0, -v.y))), under_);
                col = mix(col, (bo.rgb + sc * 0.05 * bo.a) * k.x, bo.a * k.y);
            }
        }
        // ---------- the roofs, four samples a pixel
        if (atomicLoad(&hn) > 0u || q.y > HOR + 20.0) {
            var acc = vec3<f32>(0.0);
            var cv = 0.0;
            var zs = 0.0;
            for (var k = 0; k < 4 * ONE(); k++) {
                var off = vec2<f32>(-0.125, -0.375);
                if (k == 1) { off = vec2<f32>(0.375, -0.125); }
                if (k == 2) { off = vec2<f32>(-0.375, 0.125); }
                if (k == 3) { off = vec2<f32>(0.125, 0.375); }
                let pp = q + off;
                let s = town(vec3<f32>(0.0, EYE, 0.0), vec3<f32>(pp.x / FL, -(pp.y - HOR) / FL, 1.0), t);
                if (s.s < 1e8) {
                    let fog = 1.0 - exp(-max(s.s - 40.0, 0.0) / 260.0);
                    acc += mix(s.c, vec3<f32>(0.040, 0.048, 0.10) + AMBER * 0.012 + sc * 0.045, fog);
                    cv += 1.0;
                    zs += s.s;
                }
            }
            if (cv > 0.0) {
                col = mix(col, acc / cv, cv / 4.0);
                if (cv > 1.5) { depth = zs / cv; }
            }
        }
        // ---------- the great fir on the square
        {
            let foot = vec2<f32>(TREE.x / TREE.z * FL, HOR + (EYE - GND) / TREE.z * FL);
            let v = vec2<f32>(q.x - foot.x, foot.y - q.y) / FL * TREE.z;
            if (abs(v.x) < 9.0 && v.y > -3.0 && v.y < 24.0 && depth > TREE.z - 5.0) {
                let on = 0.25 + 0.75 * awake(t, 10.0, 0.3);
                let u0 = clamp(v.y / TREE.y, 0.0, 1.0);
                let tier = fract(u0 * 5.0);
                let wd = (1.0 - u0) * 4.7 * (1.10 - 0.36 * tier) + 0.15 + 0.6 * (vnoise(v * 1.7) - 0.5);
                let d = max(abs(v.x) - wd, max(v.y - TREE.y, 0.8 - v.y)) / TREE.z * FL;
                let body = clamp(0.5 - d, 0.0, 1.0);
                let nx = v.x / max(wd, 0.2);
                var fc = vec3<f32>(0.020, 0.052, 0.034) * (0.4 + 0.9 * vnoise(v * vec2<f32>(2.2, 3.0))) * (1.0 - 0.5 * tier) + vec3<f32>(0.5, 0.56, 0.66) * AMB * smoothstep(0.35, 0.05, tier) * 1.2;
                fc += sc * 0.05 * (1.0 - tier) + AMBER * 0.05 * on;
                col = mix(col, fc, body);
                // its lights lie on garlands that sag from tier to tier
                let g = v.y * 0.72 + 0.35 * nx * nx;
                let row = floor(g);
                let ang = asin(clamp(nx, -1.0, 1.0)) * 2.4 + row * 1.3;
                let gc = vec2<f32>((fract(ang) - 0.5) * wd * 0.42, (fract(g) - 0.5) * 1.35) / TREE.z * FL;
                let who = hash(vec2<f32>(floor(ang) + 7.0, row));
                let blink = 0.72 + 0.28 * sin(t * (0.8 + who) + who * 40.0);
                col += mix(vec3<f32>(1.0, 0.60, 0.22), vec3<f32>(1.0, 0.25, 0.12), stp(0.72, who)) * exp(-dot(gc, gc) * 2.2) * body * blink * on * 1.2;
                let st = (v - vec2<f32>(0.0, TREE.y + 0.5)) / TREE.z * FL;
                let ray = exp(-abs(st.x) * 2.2 - abs(st.y) * 0.8) + exp(-abs(st.x) * 0.8 - abs(st.y) * 2.2);
                col += vec3<f32>(1.0, 0.78, 0.42) * on * (0.8 * ray + 0.12 * exp(-length(st) / 3.0));
                col += AMBER * on * 0.05 * exp(-max(d, 0.0) / 3.0);
            }
        }
        // smoke of the chimneys, leaning with the wind
        var ch = 0.0;
        for (var k = 0; k < 6 * ONE(); k++) {
            let fk = f32(k);
            let o = vec2<f32>((fk - 2.5) * 31.0 + 9.0 * sin(fk * 4.0), HOR + 44.0 - 0.0042 * (fk - 2.5) * (fk - 2.5) * 961.0);
            let up = o.y - q.y;
            if (up < 0.0 || up > 46.0) { continue; }
            let cx = o.x + up * 0.10 + up * up * 0.010 + 5.0 * (vnoise(vec2<f32>(up * 0.07 - t * 0.35, fk * 9.0)) - 0.5) * min(up * 0.12, 1.0);
            let ww = 1.4 + up * 0.26;
            ch += exp(-(q.x - cx) * (q.x - cx) / (ww * ww)) * smoothstep(0.0, 6.0, up) * (1.0 - smoothstep(8.0, 44.0, up)) * (0.25 + 0.9 * vnoise(vec2<f32>(q.x * 0.14, up * 0.12 - t * 0.55 + fk * 5.0)));
        }
        col = mix(col, vec3<f32>(0.060, 0.070, 0.125) + AMBER * 0.012 + sc * 0.22, clamp(ch * 0.30, 0.0, 0.4));
        // 12 bits a colour (its square root) and one bit: something stands before the sky
        let e = floor(sqrt(clamp(col, vec3<f32>(0.0), vec3<f32>(4.0)) * 0.25) * 4095.0 + 0.5);
        let c = cell(id.xy);
        next[c] = e.r * 4096.0 + e.g;
        next[c + 57600u] = e.b * 2.0 + select(0.0, 1.0, depth < 1e8);
    }
}
fn cell(p: vec2<u32>) -> u32 { return (p.y - 16u) * 240u + p.x - 120u; }

// ================ the fire, the clock face, the cat
@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>, @builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let t = now_t();
    let i = i32(li);
    let bx = tile(wg.xy);
    let seen = in_round(bx);
    gather(i, t);
    workgroupBarrier();
    lamps(i);
    if (seen) {
        for (var m = 0; m < 4 * ONE(); m++) {
            let g = i + m * 256;
            spark(bx, wsh[g / NSPARK], g % NSPARK);
        }
        let o = loose(i, t);
        push(bx, o.a, o.b, o.col, o.ia, o.ib, o.w, o.cls);
    }
    workgroupBarrier();

    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let q = vec2<f32>(id.xy) + 0.5 - CEN;
    let r = max(length(q), 0.01);
    if (r > 121.5) { put(id.xy, vec3<f32>(0.0)); return; }
    let sc = scatter(q);
    let hush = 0.30 + 0.70 * awake(t, 0.0, 0.0);
    let clear = r < RIN + 1.0;
    var col = vec3<f32>(0.0);
    var hidden = 0.0;
    if (clear) {
        let a = now[cell(id.xy)];
        let b = now[cell(id.xy) + 57600u];
        let rr = floor(a / 4096.0);
        let bb = floor(b / 2.0);
        hidden = b - bb * 2.0;
        let e = vec3<f32>(rr, a - rr * 4096.0, bb) / 4095.0;
        col = e * e * 4.0;
    }
    // ---------- snow in the air, three depths
    for (var k = 0; k < 3 * ONE(); k++) {
        let fk = f32(k);
        let cell = 22.0 + 13.0 * fk;
        let v = vec2<f32>(-3.0 - 2.0 * fk, -(6.0 + 5.0 * fk)) * t;
        let u = (q + 300.0 + v + vec2<f32>(5.0 * sin(t * 0.5 + q.y * 0.02 + fk), 0.0)) / cell;
        let c = floor(u);
        let rnd = hash(c + 17.0 * fk + 5.0);
        if (rnd > 0.55) { continue; }
        let o = (vec2<f32>(hash(c + 3.7 + fk), hash(c + 8.9 + fk)) * 0.7 + 0.15 - fract(u)) * cell;
        let sz = 0.55 + 0.32 * fk;
        col += (vec3<f32>(0.12, 0.14, 0.21) + sc * 0.30) * exp(-dot(o, o) / (sz * sz)) * (0.4 + rnd);
    }
    // ---------- fire
    let sn2 = min(atomicLoad(&segn), MAXSEG);
    var fire = vec3<f32>(0.0);
    for (var k = 0u; k < sn2; k++) {
        let s = segs[k];
        let c = unpack4x8unorm(s.z);
        let cw = c.w * 255.0;
        let cls = floor(cw / 64.0);
        if (cls == 0.0 && hidden > 0.5) { continue; }
        let w = (cw - cls * 64.0) / 16.0;
        let a = unpack2x16snorm(s.x) * 1024.0;
        let b = unpack2x16snorm(s.y) * 1024.0;
        let inten = unpack2x16float(s.w);
        let pa = q - a;
        let ba = b - a;
        let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-4), 0.0, 1.0);
        let dv = pa - ba * h;
        let d2 = dot(dv, dv);
        fire += c.rgb * mix(inten.x, inten.y, h) * (exp(-d2 / (w * w)) + 0.055 * exp(-d2 / 10.0));
    }
    let calm = middle(q);
    col += fire * pow(0.09, calm);

    // ---------- the content's place: what is bright there bows its head, hues stay
    col = mix(col, under_digits(col), calm);

    // ---------- the glass: frost grows in from the iron
    let pol = vec2<f32>(atan2(q.x, -q.y), r);
    if (clear && r > RIN - 26.0) {
        let up = RIN - r;
        var ice = 0.0;
        {
            let fk = 0.0;
            let cw = 0.150;                     // a fern each so many radians
            let cu = pol.x / cw + 0.37 * fk + 60.0;
            let id_ = floor(cu);
            let h1_ = hash(vec2<f32>(id_, 5.0 + fk));
            let h2_ = hash(vec2<f32>(id_, 9.0 + fk));
            let len = (5.0 + 17.0 * h1_ * h1_) * (0.50 + 0.50 * smoothstep(-60.0, 80.0, q.y));
            let x = clamp(up / len, 0.0, 1.0);
            let u = (fract(cu) - 0.5 - 0.3 * (h2_ - 0.5)) * cw * r - (h2_ - 0.5) * 7.0 * x * x;
            let wide = (1.0 - x) * (0.35 + 1.2 * x) * len * 0.42 + 0.3;
            let barb = abs(fract((up - abs(u) * 0.95) / 2.7 + h1_) - 0.5) * 2.0;
            let leaf = smoothstep(0.35, 0.95, barb) * (1.0 - smoothstep(wide * 0.75, wide, abs(u)));
            let stem = 1.0 - smoothstep(0.25, 0.85, abs(u));
            ice = max(ice, max(0.55 * leaf, 0.85 * stem) * (1.0 - smoothstep(0.80, 1.0, x)));
        }
        ice = max(ice, 0.45 * smoothstep(4.5, 0.0, up));
        let il = vec3<f32>(0.72, 0.84, 1.0) * (AMB * 1.5 + AMBER * 0.05 * smoothstep(0.0, 90.0, q.y) * hush) + sc * 0.42;
        col = mix(col, il, ice * 0.62);
    }

    // ---------- iron, opal panes, snow
    let shook = shake();
    let th0 = (1.3 + 2.2 * vnoise(q * 0.23 + 5.0) + 3.0 * smoothstep(0.80, 1.0, q.y / r)) * (1.0 - 0.75 * shook);
    var di = array<f32, 5>(9.0, 9.0, 9.0, 9.0, 9.0);
    if (r > RIN - 24.0 && r < ROUT + 4.0) {
        for (var k = 0; k < 5 * ONE(); k++) {
            var o = vec2<f32>(0.0);
            if (k == 1) { o = vec2<f32>(1.0, 0.0); }
            if (k == 2) { o = vec2<f32>(0.0, 1.0); }
            if (k == 3) { o = vec2<f32>(-0.9, 1.3); }
            if (k == 4) { o = vec2<f32>(0.0, th0); }
            di[k] = iron(q + o);
        }
    }
    let d0 = di[0];
    let grd = vec2<f32>(di[1] - d0, di[2] - d0);
    if (r > RIN && r < ROUT + 2.0) {
        // opal glass: each pane takes the light of the sky behind it as a whole
        let pn = floor(pol.x / TAU * 60.0);
        let pa = (pn + 0.5) / 60.0 * TAU;
        let pc = vec2<f32>(sin(pa), -cos(pa)) * (RIN + ROUT) * 0.5;
        let own = hash(vec2<f32>(pn + 90.0, 3.0));
        let low = smoothstep(-70.0, 110.0, pc.y);
        var g = vec3<f32>(0.017, 0.028, 0.066) * (0.8 + 0.5 * own) * (1.0 - 0.6 * low * low) + vec3<f32>(1.0, 0.50, 0.17) * (0.004 + 0.27 * low * low * low) * (0.7 + 0.6 * own) * hush;
        var burst = vec3<f32>(0.0);
        for (var k = 0; k < NL * ONE(); k++) {
            if (wl[k].e < 0.003) { continue; }
            let dv = mix(pc, q, 0.35) - wl[k].s;
            let rr = wl[k].r * 1.05;
            burst += mix(wl[k].col, pale(wl[k].col), 0.08) * wl[k].e / (1.0 + 2.6 * dot(dv, dv) / (rr * rr) + 1.6 * dot(dv, dv) * dot(dv, dv) / (rr * rr * rr * rr));
        }
        g += burst * 0.55;
        // thicker and darker to its leads, a cloud in the melt
        g *= (0.42 + 0.58 * smoothstep(0.0, 3.6, d0)) * (0.80 + 0.40 * vnoise(q * 0.42 + own * 40.0)) * (1.0 + 0.35 * dot(q - pc, vec2<f32>(-0.10, -0.12)));
        // snow has blown against the outside of the lower ones
        g += vec3<f32>(0.5, 0.6, 0.8) * AMB * 0.6 * smoothstep(0.2, 0.9, q.y / r) * smoothstep(3.0, 0.0, ROUT - r - 1.0);
        col = mix(col, g, smoothstep(RIN, RIN + 1.0, r));
    }
    // the iron's soft shade on what is behind, away from the lamp
    if (clear) { col *= 1.0 - 0.45 * (1.0 - smoothstep(0.0, 3.5, di[3])) * stp(0.0, d0); }
    // snow lies on every upper edge outside
    {
        let ds = di[4] + 0.4 * (vnoise(q * 0.9) - 0.5);
        let on = clamp(0.5 - ds, 0.0, 1.0) * smoothstep(-0.35, -0.75, grd.y) * stp(r, ROUT) ;
        let top = clamp(ds * 0.8 + 1.3, 0.0, 1.0);
        let sl = vec3<f32>(0.80, 0.87, 0.98) * (AMB * (0.9 + 1.3 * top) + AMBER * 0.10 * hush * (1.0 - top) + sc * (0.26 + 0.55 * top));
        col = mix(col, sl, on);
    }
    {
        var n = vec3<f32>(0.0, 0.0, 1.0);
        var wear = 0.0;
        var ao = 1.0;
        var mc = clamp(0.5 - d0, 0.0, 1.0);
        let old = vnoise(q * 0.21 + 70.0);
        let grit = vnoise(q * 1.3) - 0.5;
        if (r < ROUT + 0.9) {
            let th = clamp(-d0 / 1.7, 0.0, 1.0);
            n = normalize(vec3<f32>(grd * (1.0 - th) * 0.85, 0.75 + 0.6 * th));
            wear = 0.10 + 0.50 * smoothstep(0.40, 0.75, old) + 0.08 * grit;
        } else {
            // the outer moulding: a hollow, a round, a sharp lip; a domed rivet at each hour, a stud between
            let er = q / r;
            let et = vec2<f32>(-er.y, er.x);
            let s = r - ROUT;
            let slope = mix(0.95, clamp((s - 5.0) * 0.42, -1.1, 1.1), smoothstep(1.2, 3.0, s));
            n = normalize(vec3<f32>(er * slope, 0.72));
            ao = 0.30 + 0.70 * smoothstep(0.0, 1.5, abs(s - 2.2));
            wear = 0.14 + 0.40 * smoothstep(0.35, 0.8, old) + 0.30 * exp(-pow((s - 4.6) / 1.2, 2.0)) + 0.06 * grit;
            let hr = (fract(pol.x / TAU * 12.0 + 0.5) - 0.5) / 12.0 * TAU * r;
            let hd = vec2<f32>(hr, s - 4.6);
            let rv = length(hd) / 2.9;
            let dome = clamp((1.0 - rv) * 2.9 + 0.5, 0.0, 1.0);
            ao *= mix(0.40 + 0.60 * smoothstep(1.0, 1.5, rv), 1.0, dome);
            let nb = normalize(vec3<f32>((et * hd.x + er * hd.y) / 2.9, 0.35 + 0.65 * sqrt(max(1.0 - rv * rv, 0.0))));
            n = normalize(mix(n, nb, dome));
            wear = mix(wear, 0.72, dome);
            mc = smoothstep(ROUT + 0.6, ROUT + 1.4, r);
        }
        if (mc > 0.0) { col = mix(col, bronze(n, q, clamp(wear, 0.0, 1.0), hush, select(1.0, 0.45, r < ROUT + 0.9)) * ao, mc); }
        col *= 1.0 - 0.80 * smoothstep(118.4, 120.3, r);
    }

    // ---------- the cat
    let v = vec2<f32>(q.x - SEAT.x, SEAT.y - q.y);
    if (abs(v.x - 3.0) < 24.0 && v.y > -24.0 && v.y < 46.0) {
        // it looks where the light is
        var lk = 0.0;
        var le = 0.05;
        for (var k = 0; k < NL * ONE(); k++) { lk += wl[k].e * clamp((wl[k].s.x - SEAT.x) / 60.0, -1.0, 1.0); le += wl[k].e; }
        lk = lk / le;
        let pr = wpr[0];
        let ear = pr.on * smoothstep(0.0, 0.2, pr.t) * (1.0 - smoothstep(2.2, 3.2, pr.t));
        let tw = pow(max(sin(t * TAU / 8.5), 0.0), 40.0);
        let sw = 0.7 * sin(t * TAU / 6.8) + 0.3 * sin(t * TAU / 2.72) + ear * 0.8 * sin(t * TAU / 0.85);
        let br = 1.0 + 0.012 * sin(t * TAU / 3.4);
        let fur = 0.8 * (vnoise(v * vec2<f32>(1.5, 0.8) + 3.0) - 0.5);
        let c0 = cat(v, lk, ear + tw, sw, br);
        // its shade on glass and iron
        col *= 1.0 - 0.5 * (1.0 - smoothstep(-1.0, 4.5, c0.d));
        let d = c0.d + fur;
        let cv = clamp(0.5 - d * 0.9, 0.0, 1.0);
        if (cv > 0.0) {
            let g = c0.n;
            let istail = stp(c0.tail, c0.d + 0.01);
            let th = clamp(-d / mix(5.5, 2.2, istail), 0.0, 1.0);
            let n = normalize(vec3<f32>(g.x * (1.0 - th), -g.y * (1.0 - th), 0.2 + th));
            // tabby: bands across the back, rings on the tail
            let bandc = sin(v.y * 1.05 + 1.6 * abs(v.x) * 0.16 + 2.0 * vnoise(v * 0.3));
            let tl = sin((v.y - v.x * 0.4) * 1.5);
            var alb = vec3<f32>(0.075, 0.055, 0.044) * mix(0.62, 1.12, smoothstep(-0.2, 0.5, mix(bandc, tl, istail)));
            alb *= 0.75 + 0.5 * vnoise(v * vec2<f32>(2.6, 1.1));
            let ld = normalize(vec3<f32>(-0.45, 0.62, 0.64));
            var c = alb * (AMB * 1.4 + AMBER * vec3<f32>(1.0, 1.15, 1.5) * (0.10 + 0.95 * max(dot(n, vec3<f32>(-0.75, 0.10, 0.62)), 0.0)) * hush);
            c *= (0.50 + 0.50 * smoothstep(0.0, 0.75, th)) * (1.0 - 0.30 * (1.0 - istail) * exp(-pow((v.x - 0.3) / 1.5, 2.0)) * smoothstep(28.0, 22.0, v.y));
            let thin = (1.0 - th) * (1.0 - th);
            for (var k = 0; k < NL * ONE(); k++) {
                if (wl[k].e < 0.003) { continue; }
                let dv = wl[k].s - q;
                let dl = max(length(dv), 1.0);
                let g2 = max(dot(n.xy, dv / dl), 0.0);
                c += pale(wl[k].col) * wl[k].e * (thin * g2 * 0.80 + 0.025) / (1.0 + dl * dl / 9000.0);
            }
            // night light round the whole outline
            c += vec3<f32>(0.08, 0.12, 0.24) * thin * 0.30 * max(-n.y + 0.2, 0.0);
            col = mix(col, c, cv);
        }
    }

    // ---------- film response, as on the keys
    col = max(col, vec3<f32>(0.0)) * 1.28;
    col = clamp(col * (2.51 * col + 0.03) / (col * (2.43 * col + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
    col = pow(col, vec3<f32>(0.4545));
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(col, base, keep_bg(base)));
}
