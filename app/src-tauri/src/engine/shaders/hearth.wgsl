// The hearth at night, a screensaver: a wide stone fireplace with a log fire, a copper kettle on its crane,
// a cat that watches the flames, a pile of split wood (and who lives in it). All of it is lit by the fire
// alone: three slow lights that swell and sink where the tongues stand. View coordinates (y down), one layout
// lying and one upright. Every phase is wrapped before it is used, so a day of running changes nothing.
const TAU: f32 = 6.2831853;

// --- layout: set once per pixel by `setup`
var<private> ONE: i32;           // always 1, but the compiler does not know: loops stay loops, D3D12 compiles in time
var<private> lying: bool;
var<private> C: vec2<f32>;       // the foot of the fire
var<private> S: f32;             // its scale
var<private> TALL: f32;          // how much higher the flames reach than lying
var<private> ARC: vec4<f32>;     // the arch: centre x, centre y, radius, half width of the opening
var<private> KET: vec2<f32>;     // the kettle's foot
var<private> CRANE: f32;         // the crane's height
var<private> CAT: vec2<f32>;
var<private> TOOLS: vec2<f32>;
var<private> BULBS: vec2<f32>;   // the string of onions
var<private> FALL: f32;          // how far the light carries
var<private> LAMP: array<vec4<f32>, 7>; // the fire's three lights: x, y, strength; then one for each press (w: how much tighter)
var<private> NL: i32;            // how many of them burn
const CALM_MAX: f32 = 0.92;
var<private> CALM: f32;          // 0 .. CALM_MAX behind an icon
// --- a press: a poke into the fire
var<private> NP: i32;
var<private> PR: array<vec4<f32>, 4>;   // where (view), its age, its own number
var<private> FLARE: f32;         // the whole fire swells
var<private> SWING: f32;         // the kettle on its chain
var<private> HOP: f32;           // its lid
var<private> PUFF: f32;          // its steam
var<private> EAR: f32;           // the cat
var<private> LOOK: f32;
var<private> WHIP: f32;
var<private> JOLT: f32;          // the upper logs
var<private> LEAP: f32;          // how far the flames leap above this pixel: a wave that runs out from the finger along the logs
var<private> STRUCK: f32;        // the finger's light on things that have no normal for it
var<private> FLASH: f32;         // the first blink round the finger, and a breath of heat that runs outward
var<private> DRAUGHT: f32;
var<private> GUST: f32;          // the body of the flame that bursts out under the finger, tears off and is gone

fn cyc(period: f32) -> f32 { return fract(f.time / period); }
fn sn(period: f32, o: f32) -> f32 { return sin(TAU * (fract(f.time / period) + o)); }
fn run(speed: f32, per: f32) -> f32 { return fract(f.time * (speed / per)) * per; }

fn setup(pp: vec2<f32>, p: vec2<f32>) {
    ONE = i32(min(f.size.y / 272u, 1u));
    lying = view_size().x > view_size().y;
    if (lying) {
        C = vec2<f32>(238.0, 257.0); S = 1.0; TALL = 1.0;
        ARC = vec4<f32>(240.0, 885.0, 859.0, 224.0);
        KET = vec2<f32>(346.0, 167.0); CRANE = 57.0;
        CAT = vec2<f32>(45.0, 271.0); TOOLS = vec2<f32>(50.0, 104.0);
        BULBS = vec2<f32>(431.0, 100.0); FALL = 10500.0;
    } else {
        C = vec2<f32>(158.0, 463.0); S = 0.80; TALL = 1.85;
        ARC = vec4<f32>(136.0, 170.0, 131.0, 131.0);
        KET = vec2<f32>(141.0, 172.0); CRANE = 66.0;
        CAT = vec2<f32>(43.0, 478.0); TOOLS = vec2<f32>(38.0, 108.0);
        BULBS = vec2<f32>(229.0, 104.0); FALL = 21000.0;
    }
    let a = 0.86 + 0.10 * sn(2.9, 0.1) + 0.07 * sn(4.7, 0.4);
    let b = 0.88 + 0.09 * sn(3.7, 0.7) + 0.06 * sn(7.9, 0.2);
    let c = 0.86 + 0.10 * sn(3.3, 0.5) + 0.07 * sn(5.9, 0.9);
    LAMP[0] = vec4<f32>(C + vec2<f32>(-82.0 + 9.0 * sn(5.3, 0.0), (-52.0 + 8.0 * sn(3.1, 0.3)) * TALL) * S, a, 0.0);
    LAMP[1] = vec4<f32>(C + vec2<f32>(-8.0 + 12.0 * sn(6.7, 0.4), (-78.0 + 11.0 * sn(4.1, 0.8)) * TALL) * S, b, 0.0);
    LAMP[2] = vec4<f32>(C + vec2<f32>(88.0 + 9.0 * sn(4.9, 0.6), (-42.0 + 7.0 * sn(3.5, 0.1)) * TALL) * S, c, 0.0);

    // --- calm behind an icon: the middle of a window that has one, soft to its edge
    let kc = clamp(floor(pp / vec2<f32>(100.0, 99.0)), vec2<f32>(0.0), vec2<f32>(4.0, 2.0)) * vec2<f32>(100.0, 99.0) + vec2<f32>(39.5, 37.5);
    CALM = CALM_MAX * filled(pp) * smoothstep(23.0, 9.0, length(max(abs(pp - kc) - 15.0, vec2<f32>(0.0))));
    // --- the presses
    NP = 0; NL = 3; FLARE = 0.0; SWING = 0.0; HOP = 0.0; PUFF = 0.0; EAR = 0.0; LOOK = 0.0; WHIP = 0.0; JOLT = 0.0; LEAP = 0.0; STRUCK = 0.0; FLASH = 0.0; GUST = -9.0;
    DRAUGHT = pn(vec2<f32>(p.x / 60.0, p.y / 48.0 + run(2.2, 256.0)), 256.0) - 0.5;
    for (var i = 0; i < 4 * ONE; i++) {
        let v = f.aux[i];
        let t = f.time - v.z;
        if (v.w < 0.5 || t < 0.0 || t > 4.0) { continue; }
        let P = to_view(v.xy);
        let end = smoothstep(4.0, 2.6, t);
        PR[NP] = vec4<f32>(P, t, floor(fract(v.z * 0.3719) * 811.0));
        // a light where the finger struck; it climbs with the flame
        let glow2 = smoothstep(0.0, 0.07, t) * exp(-t * 1.15) * end * (0.90 + 0.10 * sin(t * 31.0) * sin(t * 13.0));
        LAMP[NL] = vec4<f32>(P - vec2<f32>(0.0, 34.0 * (1.0 - exp(-t * 2.5))), 2.7 * glow2 * (1.0 - 0.45 * CALM), 1.6);
        NP += 1;
        NL += 1;
        FLARE += swell(t - 0.08);
        let o = p - P;
        let far1 = p - LAMP[NL - 1].xy;
        STRUCK += LAMP[NL - 1].z / (1.0 + dot(far1, far1) / 2600.0);
        let dx = p.x - clamp(P.x, C.x - 125.0 * S, C.x + 125.0 * S);
        LEAP += swell(t - 0.05 - abs(dx) / 480.0) * (0.36 + 0.64 * exp(-dx * dx / 6400.0));
        let ring1 = (length(o) - 24.0 - 190.0 * (1.0 - exp(-t * 2.6))) / (9.0 + 26.0 * t);
        FLASH += smoothstep(0.0, 0.04, t) * end * (0.85 * exp(-t * 5.0) * exp(-dot(o, o) / 3200.0) + 0.42 * exp(-t * 3.4) * exp(-ring1 * ring1));
        // the flame: a tongue from the finger up, its foot tears off and follows
        let y = 27.0 - o.y - 85.0 * pow(max(t - 0.30, 0.0), 1.35);
        let u = max(y / (58.0 + 105.0 * (1.0 - exp(-t * 4.5))), 0.0);
        let x = abs(o.x + DRAUGHT * clamp((27.0 - o.y) * 0.6, 0.0, 46.0)) / (43.0 * (1.0 - 0.35 * min(u, 1.0)));
        let live = smoothstep(-0.02, 0.07, t) * smoothstep(2.0, 0.55, t);
        GUST = max(GUST, (1.0 - u - pow(x, 1.6) * 0.75 - 1.7 * smoothstep(26.0 + 14.0 * x, -30.0, y)) * 0.95 - 1.9 * (1.0 - live));
        let near = 1.0 / (1.0 + dot(P - KET, P - KET) / 16000.0);
        SWING -= select(1.0, -1.0, KET.x < P.x) * (0.055 + 0.125 * near) * sin(TAU * t / 1.25) * exp(-t * 0.85) * end;
        HOP += (1.6 + 4.4 * near) * max(sin(TAU * t * 3.1), 0.0) * exp(-t * 1.7) * end;
        PUFF += (0.5 + 0.9 * near) * smoothstep(0.05, 0.4, t) * exp(-t * 0.8) * end;
        EAR += smoothstep(0.03, 0.14, t) * smoothstep(1.7, 1.1, t) * (0.72 + 0.28 * cos(t * 17.0));
        LOOK += smoothstep(0.12, 0.45, t) * smoothstep(3.3, 2.3, t);
        WHIP += 9.0 * sin(t * 6.5) * exp(-t * 0.9) * end;
        let far = (P - C - vec2<f32>(0.0, -30.0)) / S;
        JOLT += (4.0 + 7.0 / (1.0 + dot(far, far) / 14000.0)) * abs(sin(TAU * t * 1.15)) * exp(-t * 1.9) * end;
    }
    LEAP = min(LEAP, 1.4) * (1.0 - 0.6 * CALM);
    FLASH = min(FLASH, 1.0) * (1.0 - 0.5 * CALM);
    FLARE = FLARE / (1.0 + 0.25 * FLARE);
    SWING = clamp(SWING, -0.24, 0.24);
    EAR = min(EAR, 1.0);
    LOOK = min(LOOK, 1.0);
    HOP = min(HOP, 7.0);
    JOLT = min(JOLT, 12.0);
    for (var i = 0; i < 3 * ONE; i++) { LAMP[i].z = mix(LAMP[i].z, 0.87, CALM) * (1.0 + 0.62 * FLARE * (1.0 - 0.5 * CALM)); }
}
// quick up, slow down: how the fire takes a poke
fn swell(t: f32) -> f32 { return smoothstep(0.0, 0.24, t) * exp(-max(t - 0.24, 0.0) * 1.25) * smoothstep(3.9, 2.4, t); }
// its sparks: a fountain from the finger, and a little later a second one out of the coals
fn thrown(o: vec2<f32>, a: f32, r: vec4<f32>, bed: bool) -> vec2<f32> {
    let g = (r.x - 0.5) * select(3.7, 1.5, bed);
    let run1 = (1.0 - exp(-2.4 * a)) * select(24.0 + 88.0 * r.y, 40.0 + 110.0 * r.y, bed);
    return o + vec2<f32>(sin(g), -cos(g)) * run1 + vec2<f32>(sin(TAU * (r.z + a * (0.6 + 0.7 * r.w))) * 8.0 * a, -(30.0 + 62.0 * r.w) * a);
}
fn fountain(p: vec2<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    // one loop for all presses: D3D12 takes long over loops within loops
    for (var i = 0; i < NP * 46; i++) {
            let g = PR[i / 46];
            let fi = f32(i % 46);
            let bed = i % 46 >= 32;
            let r = vec4<f32>(hash(vec2<f32>(g.w, fi + 11.0)), hash(vec2<f32>(g.w + 3.0, fi + 47.0)), hash(vec2<f32>(g.w + 7.0, fi + 83.0)), hash(vec2<f32>(g.w + 1.0, fi + 129.0)));
            let a = g.z - select(0.34 * r.z * r.z, 0.22 + 0.45 * r.z, bed);
            let life = 0.9 + 1.9 * r.w;
            var o = g.xy;
            if (bed) { o = vec2<f32>(C.x + clamp(g.x - C.x, -120.0 * S, 120.0 * S) + (r.y - 0.5) * 60.0 * S, C.y - 26.0 * S); }
            var e = o;
            var b = o;
            for (var j = 0; j < 2 * ONE; j++) { b = e; e = thrown(o, max(a - 0.045 * f32(1 - j), 0.0), r, bed); }
            if (a > 0.0 && a < life && abs(p.x - e.x) < 15.0 && abs(p.y - e.y) < 15.0) {
            let size = 0.45 + 0.95 * r.y * r.z;
            let d = max(taper(p, e, b, size, size * 0.3), 0.0);
            let live = smoothstep(0.0, 0.05, a) * pow(1.0 - a / life, 0.75) * (0.82 + 0.18 * sin(TAU * (a * 5.0 + r.x)));
            c += mix(vec3<f32>(1.0, 0.26, 0.05), vec3<f32>(1.0, 0.80, 0.42), live) * live * (exp(-d * d * 1.7) + 0.26 * exp(-d * 0.38));
            }
    }
    return c;
}

// --- noise
// value noise whose lattice repeats every `per` in y: it can scroll for ever
fn pn(p: vec2<f32>, per: f32) -> f32 {
    let i = floor(p);
    let t = p - i;
    let u = t * t * (3.0 - 2.0 * t);
    let y0 = i.y - per * floor(i.y / per);
    let y1 = select(y0 + 1.0, 0.0, y0 + 1.5 > per);
    return mix(mix(hash(vec2<f32>(i.x, y0)), hash(vec2<f32>(i.x + 1.0, y0)), u.x), mix(hash(vec2<f32>(i.x, y1)), hash(vec2<f32>(i.x + 1.0, y1)), u.x), u.y);
}
fn fbp(p: vec2<f32>, per: f32, oct: i32) -> f32 {
    var v = 0.0;
    var a = 0.52;
    var q = p;
    var w = per;
    for (var i = 0; i < 5 * ONE; i++) {
        if (i >= oct) { break; }
        v += a * pn(q, w);
        q = q * 2.0 + vec2<f32>(17.3, 0.37);
        w *= 2.0;
        a *= 0.5;
    }
    return v;
}
// value noise and its slope; three octaves of it: a surface and its normal in one go
fn nd(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let t = p - i;
    let u = t * t * (3.0 - 2.0 * t);
    let du = 6.0 * t * (1.0 - t);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let k = a - b - c + hash(i + vec2<f32>(1.0, 1.0));
    return vec3<f32>(a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y, du * vec2<f32>(b - a + k * u.y, c - a + k * u.x));
}
fn relief(p: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(0.0);
    var k = 1.0;
    var a = 0.5;
    var o = vec2<f32>(0.0);
    for (var i = 0; i < 3 * ONE; i++) {
        let g = nd(p * k + o);
        v += vec3<f32>(g.x, g.yz * k) * a;
        k = select(4.3, 2.1, i == 0);
        a = select(0.15, 0.28, i == 0);
        o = select(vec2<f32>(1.9, 8.3), vec2<f32>(7.7, 3.1), i == 0);
    }
    return v;
}
// jittered cells: nearest, second nearest, the nearest one's number, and the way to its middle
struct Cell { a: f32, b: f32, id: f32, v: vec2<f32> }
fn cells2(p: vec2<f32>) -> Cell {
    let i = floor(p);
    var o: Cell;
    o.a = 9.0;
    o.b = 9.0;
    for (var k = 0; k < 9 * ONE; k++) {
        let c = i + vec2<f32>(f32(k % 3) - 1.0, f32(k / 3) - 1.0);
        let h1 = hash(c);
        let w = c + vec2<f32>(0.12) + 0.76 * vec2<f32>(h1, hash(c + 31.7)) - p;
        let d = length(w);
        if (d < o.a) { o.b = o.a; o.a = d; o.id = fract(h1 * 57.31); o.v = w; } else if (d < o.b) { o.b = d; }
    }
    return o;
}

// --- shapes
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn ell(p: vec2<f32>, r: vec2<f32>) -> f32 {
    let k = length(p / r);
    return (k - 1.0) * k * 1.0 / max(length(p / (r * r)), 0.0001);
}
fn taper(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ta: f32, tb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ta, tb, h);
}

// --- light
// what the fire gives a face at p with the normal n (y down, z to the room)
fn lit(p: vec2<f32>, n: vec3<f32>, z: f32) -> f32 {
    var e = 0.0;
    for (var i = 0; i < NL; i++) {
        let v = vec3<f32>(LAMP[i].xy - p, z);
        let d2 = dot(v, v);
        e += LAMP[i].z * max(dot(n, v) / sqrt(d2), 0.0) / (1.0 + d2 / FALL * (1.0 + LAMP[i].w * 1.5));
    }
    return e;
}
// linear light to the screen
fn show(c: vec3<f32>) -> vec3<f32> { return pow(max(c / (1.0 + 0.55 * c), vec3<f32>(0.0)), vec3<f32>(0.56)); }
fn screen(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> { return 1.0 - (1.0 - min(a, vec3<f32>(1.0))) * (1.0 - clamp(b, vec3<f32>(0.0), vec3<f32>(1.0))); }
const WARM: vec3<f32> = vec3<f32>(1.08, 0.40, 0.125);
const NIGHT: vec3<f32> = vec3<f32>(0.010, 0.014, 0.026);

// the glow of something hot: dark red, red, orange, yellow, near white
fn ramp(x: f32) -> vec3<f32> {
    let c1 = vec3<f32>(0.42, 0.045, 0.012);
    let c2 = vec3<f32>(0.95, 0.27, 0.04);
    let c3 = vec3<f32>(1.0, 0.63, 0.13);
    let c4 = vec3<f32>(1.0, 0.93, 0.64);
    var c = mix(vec3<f32>(0.0), c1, smoothstep(0.0, 0.26, x));
    c = mix(c, c2, smoothstep(0.18, 0.50, x));
    c = mix(c, c3, smoothstep(0.46, 0.78, x));
    return mix(c, c4, smoothstep(0.74, 1.05, x));
}

// --- the flames: tongues with a place, a width and a height of their own that grow and sink, torn by
// noise that rises. q: from the foot of the fire, y up; layer 0 behind the logs, 1 in front of them
fn flame(q: vec2<f32>, layer: i32) -> f32 {
    var tg = array<vec4<f32>, 14>(
        vec4<f32>(-132.0, 30.0, 84.0, 0.13), vec4<f32>(-88.0, 38.0, 138.0, 0.57), vec4<f32>(-40.0, 40.0, 178.0, 0.31),
        vec4<f32>(6.0, 36.0, 146.0, 0.83), vec4<f32>(50.0, 37.0, 168.0, 0.07), vec4<f32>(98.0, 40.0, 100.0, 0.69), vec4<f32>(140.0, 27.0, 84.0, 0.45),
        vec4<f32>(-118.0, 24.0, 58.0, 0.21), vec4<f32>(-66.0, 15.0, 34.0, 0.77), vec4<f32>(-37.0, 27.0, 74.0, 0.49),
        vec4<f32>(20.0, 19.0, 46.0, 0.03), vec4<f32>(47.0, 26.0, 66.0, 0.91), vec4<f32>(97.0, 17.0, 36.0, 0.37), vec4<f32>(126.0, 25.0, 60.0, 0.61));
    let small = f32(layer);
    let k = mix(1.0, 1.7, small);
    let up = max(q.y, 0.0);
    // the whole sways, more the higher
    let bend = (pn(vec2<f32>(q.x / 74.0 + small * 9.0, q.y / 62.0 - run(0.85, 64.0)), 64.0) - 0.5) * min(up * 0.42, 34.0) * (1.0 - CALM);
    let still = 1.0 - CALM;
    var v = -1.0;
    for (var i = 0; i < 7 * ONE; i++) {
        let g = tg[i + layer * 7];
        let h = g.z * mix(TALL, 1.0, small) * (0.80 + still * (0.17 * sn(3.4 + 4.0 * g.w, g.w) + 0.10 * sn(2.1 + 1.3 * g.w, g.w * 3.0)) + 0.62 * LEAP);
        let x = abs(q.x + bend - g.x - 6.0 * still * sn(6.1 + 3.0 * g.w, g.w * 5.0)) / g.y;
        v = -smin(-v, -(1.0 - q.y / h - pow(x, 1.4) * 0.78), 0.16);
    }
    if (v < -0.62) { return 0.0; }
    let r = vec2<f32>((q.x + bend * 0.5) / 31.0, -q.y / 40.0) * k + vec2<f32>(small * 40.0, run(1.5 + 0.3 * small, 128.0));
    var w = vec3<f32>(0.0);
    for (var i = 0; i < 3 * ONE; i++) {
        var o = vec2<f32>(0.0, run(0.42, 128.0));
        if (i == 1) { o = vec2<f32>(5.2, 1.3 + run(0.29, 128.0)); }
        if (i == 2) { o = w.xy * vec2<f32>(1.5, 1.7); }
        let v1 = fbp(r + o, 128.0, select(4, 5, i == 2));
        if (i == 0) { w.x = v1; } else if (i == 1) { w.y = v1; } else { w.z = v1; }
    }
    let n = mix(w.z, 0.47, CALM);
    let hotter = 0.13 * LEAP;
    let heat = hotter + v * mix(0.98, 0.80, small) + (n - 0.5) * (1.30 + 0.35 * min(up / 150.0, 1.0)) + mix(0.17, 0.06, small);
    // each part of the front row starts at a height of its own
    let foot = small * (26.0 * pn(vec2<f32>(q.x / 27.0 + 3.0, 0.5), 8.0) - 6.0);
    return clamp(heat, 0.0, 1.12) * smoothstep(foot - 9.0, foot + mix(8.0, 20.0, small), q.y);
}

// --- dressed stone and brick: one shading for every wall
fn stone(p: vec2<f32>, b0: vec2<f32>, h: vec2<f32>, ax: vec2<f32>, id: f32, tone: vec3<f32>, z: f32, tilt: vec3<f32>, rough: f32) -> vec3<f32> {
    var m = vec3<f32>(0.0);
    var fine = m;
    for (var i = 0; i < 2 * ONE; i++) {
        fine = m;
        m = relief(select(p * 0.31 + id * 7.0, p * 0.085 + id * 19.0, i == 1));
    }
    // (the first turn's went on to `fine`)
    let b = b0 + m.yz * 0.9;
    let r = 3.0;
    let q = abs(b) - h + r;
    let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
    var g = select(vec2<f32>(0.0, sign(b.y)), vec2<f32>(sign(b.x), 0.0), q.x > q.y);
    if (q.x > 0.0 && q.y > 0.0) { g = normalize(q) * sign(b); }
    let round = smoothstep(-4.0, 0.3, d);
    let e = ax * g.x + vec2<f32>(-ax.y, ax.x) * g.y;
    let n = normalize(tilt + vec3<f32>(e * round * 0.95 - m.yz * 0.21 * rough - fine.yz * 0.13 * rough, 0.0));
    let pit = smoothstep(0.30, 0.20, fine.x) * 0.45;
    let face = (0.62 + 0.70 * m.x) * (0.66 + 0.6 * fract(id * 7.13)) * (0.82 + 0.34 * fine.x) * (1.0 - pit);
    let joint = smoothstep(-0.4, 1.1, d);
    let l = lit(p, n, z);
    let c = tone * mix(vec3<f32>(1.0), vec3<f32>(1.12, 0.94, 0.86), fract(id * 3.7)) * face;
    return mix(c, tone * 0.30, joint) * (WARM * l + NIGHT * (0.7 + 0.5 * max(-n.y, 0.0)));
}

// --- iron: the crane, its scroll, the chain; the tools on the left
fn iron(p: vec2<f32>) -> f32 {
    let j = ARC.x + ARC.w - 4.0;
    let q = p - vec2<f32>(j, CRANE);
    var d = max(abs(q.y) - 2.5, max(q.x, KET.x - 9.0 - j - q.x));
    let v = q - vec2<f32>(-64.0, 64.0);
    d = min(d, max(abs(length(v) - 64.0) - 1.9, max(-v.x, v.y)));
    d = min(d, abs(length(q - vec2<f32>(-14.0, 13.0)) - 7.5) - 1.4);
    let curl = p - vec2<f32>(KET.x - 9.0, CRANE - 5.0);
    d = min(d, max(abs(length(curl) - 5.0) - 1.7, curl.x - 1.0));
    // the chain, links by turns from the front and from the side
    let hang = KET.y - 53.0;
    if (p.y > CRANE + 1.0 && p.y < hang + 2.0 * step(0.001, abs(SWING))) {
        let cx = p.x - KET.x + SWING * (p.y - CRANE);
        let s = (p.y - CRANE - 1.0) / 10.0;
        let a = vec2<f32>(cx, (fract(s) - 0.5) * 10.0);
        let b = vec2<f32>(cx, (fract(s + 0.5) - 0.5) * 10.0);
        d = min(d, min(abs(ell(a, vec2<f32>(2.6, 4.3))) - 0.75, taper(b, vec2<f32>(0.0, -2.6), vec2<f32>(0.0, 2.6), 0.9, 0.9)));
    }
    // a rail with a poker and a ladle
    let t = p - TOOLS;
    d = min(d, taper(t, vec2<f32>(-40.0, 0.0), vec2<f32>(24.0, 0.0), 1.5, 1.5));
    d = min(d, abs(ell(t - vec2<f32>(-8.0, 5.0), vec2<f32>(3.2, 5.0))) - 0.9);
    d = min(d, taper(t, vec2<f32>(-8.0, 10.0), vec2<f32>(-8.4, 61.0), 1.7, 1.2));
    d = min(d, taper(t, vec2<f32>(-8.4, 55.0), vec2<f32>(-14.0, 50.0), 1.3, 0.8));
    d = min(d, taper(t, vec2<f32>(13.0, 1.0), vec2<f32>(12.6, 46.0), 1.0, 1.6));
    return min(d, ell(t - vec2<f32>(12.4, 52.0), vec2<f32>(9.0, 7.6)));
}

// --- the copper kettle; q from the middle of its foot, y up. Gives colour and cover
fn belly(y: f32) -> f32 {
    let v = y / 33.0;
    let k = select((0.40 - v) / 0.52, (v - 0.40) / 0.64, v > 0.40);
    return 22.5 * sqrt(max(1.0 - pow(max(k, 0.0), 2.2), 0.0));
}
fn spout(q: vec2<f32>) -> f32 {
    return smin(taper(q, vec2<f32>(-17.0, 12.0), vec2<f32>(-27.0, 19.0), 6.0, 3.8), taper(q, vec2<f32>(-27.0, 19.0), vec2<f32>(-33.0, 32.0), 3.7, 2.5), 3.0);
}
fn kettle(p: vec2<f32>) -> vec4<f32> {
    let top = vec2<f32>(KET.x, CRANE);
    let sway = (0.022 * sn(5.7, 0.0) + 0.008 * sn(9.1, 0.3)) * (1.0 - 0.8 * filled(from_view(KET - vec2<f32>(0.0, 25.0)))) + SWING;
    let r = p - top;
    let o = vec2<f32>(r.x + sway * r.y, r.y - sway * r.x) + top - KET;
    let q = vec2<f32>(o.x, -o.y);
    if (abs(q.x) > 44.0 || q.y < -3.0 || q.y > 62.0) { return vec4<f32>(0.0); }
    let ly = q.y - HOP;     // the lid jumps
    // body, lid, knob: turned on a lathe, so the normal follows from the outline
    var w = belly(q.y);
    var slope = (belly(q.y + 0.6) - belly(q.y - 0.6)) / 1.2;
    var d = max(abs(q.x) - w, max(-q.y, q.y - 30.5));
    if (ly > 29.5) {
        let u = (ly - 29.5) / 7.5;
        w = 12.5 * sqrt(max(1.0 - u * u, 0.0));
        slope = -1.67 * u / sqrt(max(1.0 - u * u, 0.05));
        d = abs(q.x) - w;
        let kn = length(vec2<f32>(q.x, ly - 38.6)) - 3.0;
        if (kn < d) { d = kn; w = 3.0; slope = (38.6 - ly) * 0.6; }
    }
    let nx = clamp(q.x / max(w, 0.5), -1.0, 1.0);
    var n3 = normalize(vec3<f32>(nx, clamp(-slope, -3.0, 3.0), sqrt(max(1.0 - nx * nx, 0.0)) + 0.02));
    var kind = 0.0;
    var s3 = vec3<f32>(0.0);
    for (var i = 0; i < 3 * ONE; i++) {
        let v = spout(q + 0.7 * vec2<f32>(f32(i & 1), f32(i >> 1u)));
        if (i == 0) { s3.x = v; } else if (i == 1) { s3.y = v; } else { s3.z = v; }
    }
    let sp = s3.x;
    if (sp < d) {
        d = sp;
        let g = (s3.yz - sp) / 0.7;
        let e = clamp(1.0 + sp / 3.6, 0.0, 1.0);
        n3 = normalize(vec3<f32>(g * e, sqrt(max(1.0 - e * e, 0.05))));
    }
    let ba = max(abs(ell(q - vec2<f32>(0.0, 25.0), vec2<f32>(18.0, 25.5))) - 1.35, 25.0 - q.y);
    let ho = max(abs(length(q - vec2<f32>(0.0, 53.5)) - 3.2) - 1.0, -q.x - 2.4);
    if (min(ba, ho) < min(d, 0.6)) { d = min(ba, ho); kind = 1.0; n3 = normalize(vec3<f32>(-0.5, -0.4, 0.75)); }
    let cv = aa(d);
    if (cv <= 0.0) { return vec4<f32>(0.0); }
    // hammered: each blow left a shallow facet
    let ham = nd(q * vec2<f32>(0.30, 0.33) + 3.0).yz * 0.10 * (1.0 - kind);
    let nn = normalize(vec3<f32>(n3.x + ham.x, -(n3.y + ham.y), n3.z));
    let l = lit(p, nn, 46.0);
    // the flames mirrored in the lower half, drawn out along the curve; the dark room in the upper
    let rf = reflect(vec3<f32>(0.0, 0.0, -1.0), nn);
    let lick = fbp(vec2<f32>(rf.x * 2.1 + 4.0, rf.y * 1.1 + run(0.45, 64.0)), 64.0, 3);
    let mir = smoothstep(-0.15, 1.05, rf.y * 0.85 - 0.38 * rf.x + (lick - 0.45) * 0.75 * (1.0 - CALM) + 0.16 * FLARE);
    let soot = smoothstep(13.0, 0.0, q.y + (vnoise(q * 0.16 + 9.0) - 0.5) * 11.0) * (1.0 - kind) * step(-19.0, q.x);
    let copper = vec3<f32>(1.0, 0.39, 0.175);
    var c = copper * (WARM * l * 0.85 + vec3<f32>(1.0, 0.60, 0.26) * mir * mir * 0.95 + vec3<f32>(0.060, 0.044, 0.042));
    c = mix(c, vec3<f32>(0.022, 0.013, 0.010) + WARM * l * 0.10, soot * 0.72);
    c += vec3<f32>(1.0, 0.66, 0.32) * pow(clamp(dot(nn, normalize(vec3<f32>(-0.80, 0.22, 0.52))), 0.0, 1.0), 14.0) * 1.0 * LAMP[1].z * (1.0 - 0.6 * soot);
    // the last of the evening in a window behind us
    c += vec3<f32>(0.42, 0.46, 0.54) * pow(clamp(dot(nn, normalize(vec3<f32>(0.34, -0.50, 0.80))), 0.0, 1.0), 70.0) * 0.30 * (1.0 - kind);
    c *= 1.0 - 0.72 * smoothstep(1.2, 0.2, abs(ly - 30.0 + 0.004 * q.x * q.x)) * step(kind, 0.5) * step(abs(q.x), 14.0) * step(q.y, 33.0);
    c = mix(c, vec3<f32>(0.05, 0.03, 0.02) + WARM * l * 0.55, kind);
    return vec4<f32>(show(c), cv);
}

// --- the cat, from behind, its face to the fire. q from the middle of its foot, y up
fn cat_d(q0: vec2<f32>) -> f32 {
    let breath = sn(4.3, 0.0);
    let q = vec2<f32>(q0.x * (1.0 - 0.012 * breath), q0.y - 0.35 * breath * smoothstep(12.0, 40.0, q0.y));
    // looks up now and then, slowly
    let look = smoothstep(0.55, 0.62, cyc(37.0)) - smoothstep(0.78, 0.86, cyc(37.0));
    let up1 = max(look, LOOK);
    let twitch = max(0.0, sin(TAU * clamp((cyc(17.0) - 0.4) * 26.0, 0.0, 1.0)));
    var d = ell(q - vec2<f32>(-1.0, 14.5), vec2<f32>(20.5, 15.5));
    d = smin(d, taper(q, vec2<f32>(1.0, 20.0), vec2<f32>(5.0, 40.0), 14.5, 8.0), 6.0);
    d = smin(d, ell(q - vec2<f32>(15.0, 3.2), vec2<f32>(7.5, 3.4)), 3.0);
    // the head: tilts round the neck
    let a = 0.03 * sn(11.0, 0.2) + 0.20 * up1;
    let r = q - vec2<f32>(5.5, 44.0);
    let h = vec2<f32>(r.x + a * r.y * -1.0, r.y - a * r.x) - vec2<f32>(1.2, 6.5);
    var e = ell(h, vec2<f32>(11.6, 9.9));
    e = smin(e, ell(h - vec2<f32>(8.6, -2.6), vec2<f32>(4.3, 3.9)), 5.0);
    // ears: a point with one straight and one hollow side
    e = smin(e, taper(h, vec2<f32>(-5.0, 4.2), vec2<f32>(-8.0 - twitch * 1.4 - 5.5 * EAR, 14.6 - 3.6 * EAR), 6.0, 0.5), 0.8);
    e = smin(e, taper(h, vec2<f32>(5.0, 4.0), vec2<f32>(7.8 + 2.4 * EAR, 14.6 + 1.2 * EAR), 5.8, 0.5), 0.8);
    return smin(d, e, 4.0);
}
fn tail_d(q: vec2<f32>) -> f32 {
    let s = 3.2 * sn(5.1, 0.0) + 1.6 * sn(3.2, 0.4) + WHIP;
    let a = vec2<f32>(-13.0, 4.5);
    let b = vec2<f32>(-39.0, -1.0);
    let c = vec2<f32>(-33.0 + s, 23.0);
    var d = 99.0;
    var last = a;
    for (var i = 1; i <= 7 * ONE; i++) {
        let k = f32(i) / 7.0;
        let v = mix(mix(a, b, k), mix(b, c, k), k);
        d = min(d, taper(q, last, v, 3.7 - 0.9 * (k - 0.14), 3.7 - 0.9 * k));
        last = v;
    }
    return d;
}
fn cat(p: vec2<f32>) -> vec4<f32> {
    let q = vec2<f32>(p.x - CAT.x, CAT.y - p.y);
    if (abs(q.x) > 44.0 || q.y < -4.0 || q.y > 74.0) { return vec4<f32>(0.0); }
    // hair: fine strokes that fall outward from the spine
    let hair = nd(vec2<f32>(q.x * 0.62 + (q.x - 3.0) * q.y * 0.004, q.y * 0.19 + abs(q.x - 3.0) * 0.16));
    let fur = nd(vec2<f32>(q.x * 1.25 + q.y * 0.35, q.y * 0.42 - q.x * 0.1) + 40.0);
    let rough = (fur.x - 0.5) * 1.1;
    var ts = vec3<f32>(0.0);
    var bs = vec3<f32>(0.0);
    for (var i = 0; i < 3 * ONE; i++) {
        let o = q + vec2<f32>(f32(i & 1), f32(i >> 1u));
        let tv = tail_d(o);
        let bv = cat_d(o);
        if (i == 0) { ts.x = tv; bs.x = bv; } else if (i == 1) { ts.y = tv; bs.y = bv; } else { ts.z = tv; bs.z = bv; }
    }
    let t = ts.x;
    let b = bs.x;
    let d = min(t, b) + rough;
    let cv = aa(d);
    if (cv <= 0.0) { return vec4<f32>(0.0); }
    var g = bs.yz - b;
    var deep = clamp(-b / 13.0, 0.0, 1.0);
    if (t < b) { g = ts.yz - t; deep = clamp(-t / 4.0, 0.0, 1.0); }
    let e = 1.0 - deep;
    let n = normalize(vec3<f32>(g.x * e + hair.y * 0.10, -(g.y * e) + hair.z * 0.05, 0.22 + deep));
    // the fire stands to the right, a little behind it: a burning edge, then a quick fall into the dark
    let side = clamp(dot(n, normalize(vec3<f32>(0.90, -0.26, 0.16))), 0.0, 1.0);
    let halo = pow(clamp(g.x * 0.88 + g.y * 0.44, 0.0, 1.0), 1.3);
    let bars = smoothstep(0.1, 0.9, sin(q.y * 0.52 + abs(q.x - 3.0) * 0.30 + hair.x * 2.6)) * smoothstep(58.0, 38.0, q.y) * smoothstep(2.0, 7.0, abs(q.x - 3.0));
    let coat = mix(vec3<f32>(0.200, 0.135, 0.100), vec3<f32>(0.100, 0.066, 0.050), bars * 0.6) * (0.62 + 0.5 * fur.x + 0.35 * hair.x);
    let l = LAMP[0].z + 0.9 * STRUCK;
    var c = coat * (WARM * (0.04 + 0.85 * side * side) * l + vec3<f32>(0.050, 0.060, 0.085));
    c += vec3<f32>(1.15, 0.36, 0.070) * halo * (0.45 + 0.75 * fur.x) * (0.95 * smoothstep(-2.6, 0.0, d) + 0.22 * smoothstep(-8.0, 0.0, d)) * 1.25 * l;
    // the spine
    c *= 1.0 - 0.22 * exp(-pow((q.x - 2.0 - q.y * 0.05) / 1.6, 2.0)) * smoothstep(8.0, 20.0, q.y) * smoothstep(42.0, 34.0, q.y);
    return vec4<f32>(show(c), cv);
}

// --- the wood pile, seen on its sawn ends; q from the middle of its foot, y up
fn pile(p: vec2<f32>, q: vec2<f32>) -> vec4<f32> {
    if (abs(q.x) > 52.0 || q.y > 78.0) { return vec4<f32>(0.0); }
    var lg = array<vec4<f32>, 9>(
        vec4<f32>(-29.0, 12.5, 13.2, 0.0), vec4<f32>(-3.0, 11.5, 12.6, 1.0), vec4<f32>(24.0, 13.0, 14.0, 0.0), vec4<f32>(50.0, 12.0, 13.0, 0.0),
        vec4<f32>(-18.0, 34.5, 12.4, 2.0), vec4<f32>(8.0, 35.5, 13.2, 0.0), vec4<f32>(35.0, 37.0, 13.0, 1.0),
        vec4<f32>(-6.0, 56.5, 10.4, 0.0), vec4<f32>(39.0, 59.0, 10.0, 2.0));
    var best = 9.0;
    var at = 0;
    var v = vec2<f32>(0.0);
    for (var i = 0; i < 9 * ONE; i++) {
        let g = lg[i];
        let o = q - g.xy;
        let an = atan2(o.y, o.x);
        var k = length(o) / (g.z * (1.0 + 0.045 * sin(an * 3.0 + g.x) + 0.03 * sin(an * 5.0 + g.y)));
        // some are split: a flat side
        if (g.w > 0.5) { let s = select(vec2<f32>(0.42, 0.907), vec2<f32>(-0.80, 0.60), g.w > 1.5); k = max(k, 0.94 + dot(o, s) / g.z - 0.28); }
        if (k < best) { best = k; at = i; v = o; }
    }
    let g = lg[at];
    let fi = f32(at);
    let fade = 0.62 + 0.38 * smoothstep(40.0, -40.0, q.x);
    let l = (LAMP[2].z + 0.9 * STRUCK) * fade;
    let rr = length(v) / g.z;
    let cv = aa((best - 1.0) * g.z);
    let deep = smoothstep(0.0, 1.0, 1.0 - (best - 1.0) * 3.0);
    // in the gaps one sees a little of the bark behind
    let hull = min(max(q.y - 25.0, -30.0 - q.x), max(q.y - 41.0, -12.0 - q.x));
    let gap = aa(max(min(hull, max(q.y - 37.0, -20.0 - q.x)), (best - 1.25) * 11.0));
    if (cv <= 0.0) { return vec4<f32>(show(vec3<f32>(0.030, 0.016, 0.010) * l * deep), gap); }
    let m = relief(q * 0.16 + fi * 5.0);
    let ring = sin((rr + (m.x - 0.45) * 0.20 + fi) * g.z * 2.35);
    let an = atan2(v.y, v.x);
    // drying checks: some thin, one deep, all wandering out from the heart
    let wob = (m.x - 0.4) * 0.9;
    let ca = abs(fract((an + fi * 1.9 + wob) / TAU + 0.5) - 0.5) * TAU * length(v);
    let cb = abs(fract((an + fi * 3.3 + wob) * 5.0 / TAU + 0.5) - 0.5) * TAU * length(v) / 5.0;
    let crack = max(smoothstep(0.25 + rr, 0.0, ca) * smoothstep(0.96, 0.85, rr) * 0.9, smoothstep(0.65, 0.05, cb) * smoothstep(0.80, 0.55, rr) * smoothstep(0.1, 0.3, rr) * 0.42 * step(0.42, fract(fi * 0.37 + floor((an + fi * 3.3 + wob) * 5.0 / TAU + 0.5) * 0.43)));
    var wood = mix(vec3<f32>(0.60, 0.34, 0.16), vec3<f32>(0.40, 0.20, 0.085), smoothstep(-0.5, 0.8, ring) * 0.62);
    wood = mix(wood, vec3<f32>(0.36, 0.16, 0.07), smoothstep(0.45, 0.0, rr) * 0.6) * (0.65 + 0.7 * m.x);
    wood *= 1.0 - 0.80 * crack;
    let bark = smoothstep(0.84, 0.91, best) * step(best - rr, 0.12);
    let edge = normalize(v + 0.001);
    let turned = clamp(dot(edge, normalize(vec2<f32>(-0.94, 0.25))), 0.0, 1.0);
    var c = wood * WARM * l * (0.66 + 0.16 * m.y - 0.22 * dot(v / g.z, vec2<f32>(0.9, -0.3)));
    c = mix(c, vec3<f32>(0.20, 0.115, 0.07) * (0.5 + m.x) * WARM * l * (0.10 + 2.3 * turned), bark);
    c *= 0.55 + 0.45 * smoothstep(1.02, 0.80, best);
    c += wood * NIGHT * 1.5;
    return vec4<f32>(show(c), max(cv, gap));
}
// who lives in it: looks out over the top log for a while, sniffs, and is gone
fn mouse(q0: vec2<f32>) -> vec4<f32> {
    let u = cyc(53.0) * 53.0;
    let out = smoothstep(20.0, 21.4, u) - smoothstep(30.5, 31.0, u);
    if (out <= 0.001) { return vec4<f32>(0.0); }
    let turn = 1.3 * sn(3.9, 0.0);
    let q = q0 - vec2<f32>(17.0 + turn * 0.4, 38.0 + 15.0 * out);
    if (abs(q.x) > 16.0 || abs(q.y) > 16.0) { return vec4<f32>(0.0); }
    var d = smin(ell(q, vec2<f32>(7.2, 6.4)), ell(q - vec2<f32>(-5.6 + 0.3 * sn(0.9, 0.0), -1.6), vec2<f32>(4.2, 3.1)), 2.5);
    d = smin(d, ell(q - vec2<f32>(2.0, -9.0), vec2<f32>(8.0, 7.5)), 3.0);
    let e1 = length(q - vec2<f32>(-1.6, 7.0)) - 4.0;
    let e2 = length(q - vec2<f32>(6.4, 6.0)) - 4.2;
    let ear = min(e1, e2);
    let cv = aa(min(d, ear));
    let l = LAMP[2].z;
    var c = vec3<f32>(0.34, 0.31, 0.33) * WARM * l * (0.45 + 0.75 * smoothstep(5.0, -8.0, q.x + q.y * 0.2));
    if (ear < d) { c = mix(vec3<f32>(0.34, 0.20, 0.14), vec3<f32>(0.62, 0.27, 0.20), smoothstep(-1.0, -1.8, ear)) * WARM * l * 0.8; }
    c = mix(c, vec3<f32>(0.55, 0.22, 0.18) * l, aa(length(q - vec2<f32>(-9.4 + 0.3 * sn(0.9, 0.0), -1.3)) - 1.0));
    let ey = q - vec2<f32>(-2.7, 1.3);
    c = mix(c, vec3<f32>(0.004), aa(length(ey) - 1.55));
    c += vec3<f32>(1.0, 0.75, 0.45) * aa(length(ey - vec2<f32>(-0.6, 0.6)) - 0.35) * l;
    return vec4<f32>(show(c), cv);
}

// --- a string of onions on a nail: bulbs with a dry, streaked skin, by turns left and right of the braid
fn onions(p: vec2<f32>) -> vec4<f32> {
    let sw = 0.012 * sn(6.3, 0.1) + 0.45 * SWING;
    let q = vec2<f32>(p.x - BULBS.x + sw * (p.y - BULBS.y), p.y - BULBS.y);
    if (abs(q.x) > 19.0 || q.y < -4.0 || q.y > 74.0) { return vec4<f32>(0.0); }
    var c = vec3<f32>(0.0);
    let cord = abs(q.x + 1.3 * sin(q.y * 0.75)) - 1.7;
    var a = aa(max(cord, max(-q.y, q.y - 56.0)));
    let l0 = lit(p, normalize(vec3<f32>(-0.4, 0.2, 0.9)), 46.0);
    c = vec3<f32>(0.42, 0.29, 0.15) * WARM * l0 * (0.6 + 0.4 * sin(q.y * 1.5 + q.x));
    for (var i = 0; i < 8 * ONE; i++) {
        let fi = f32(i);
        let h = hash(vec2<f32>(fi, 61.0));
        let side = select(-1.0, 1.0, i % 2 == 0);
        let r = 8.6 - 0.24 * fi + 1.6 * h;
        let o = q - vec2<f32>(side * (6.6 - 0.45 * fi), 11.0 + 6.9 * fi + 2.0 * h);
        // leans to the braid with its neck
        let v = vec2<f32>(o.x + side * o.y * 0.35 , o.y);
        let k = length(v / vec2<f32>(r, r * 0.93));
        let neck = taper(o, vec2<f32>(0.0, -r * 0.7), vec2<f32>(-side * 4.0, -r - 4.0), 2.6, 0.8);
        let d = min((k - 1.0) * r * 0.93, neck);
        let cv = aa(d);
        if (cv <= 0.0) { c *= 1.0 - 0.45 * smoothstep(3.5, 0.0, d); continue; }
        let z = sqrt(max(1.0 - min(k * k, 1.0), 0.0));
        let n = normalize(vec3<f32>(v / r, z + 0.08));
        // the veins run from neck to root
        let vein = 0.5 + 0.5 * sin(v.x / max(sqrt(max(r * r - v.y * v.y, 1.0)), 1.0) * 7.5 + fi * 2.0);
        let tone = mix(vec3<f32>(0.66, 0.33, 0.12), vec3<f32>(0.40, 0.13, 0.085), fract(h * 7.0) * 0.8) * (0.72 + 0.35 * vein);
        let l = lit(p, n, 46.0);
        var b = tone * (WARM * vec3<f32>(1.0, 1.25, 1.2) * l * 2.3 + NIGHT * 2.0);
        b += vec3<f32>(1.0, 0.6, 0.28) * pow(max(dot(n, normalize(vec3<f32>(-0.62, 0.30, 0.72))), 0.0), 30.0) * 0.30 * LAMP[2].z;
        c = mix(c, b, cv);
        a = max(a, cv);
    }
    return vec4<f32>(show(c), a);
}

// --- logs, coals, ash. q: from the foot of the fire, y down
struct Hot { c: vec3<f32>, a: f32 }
fn hearth(q: vec2<f32>, p: vec2<f32>) -> Hot {
    var o: Hot;
    o.c = vec3<f32>(0.0);
    o.a = 0.0;
    // a, b, and radius with the sign of the end one sees: + at b, - at a
    var la = array<vec4<f32>, 6>(
        vec4<f32>(124.0, -27.0, -72.0, -36.0), vec4<f32>(-151.0, -10.0, 62.0, -16.0), vec4<f32>(153.0, -11.0, 24.0, -9.0),
        vec4<f32>(31.0, -57.0, -96.0, -17.0), vec4<f32>(62.0, -55.0, 118.0, -14.0), vec4<f32>(-93.0, -33.0, -46.0, -2.0));
    var lr = array<f32, 6>(13.0, 14.5, 13.5, 11.5, 9.5, 6.5);
    var behind = false;
    var skin = 1.0;
    var hit = -1;
    var uv = vec2<f32>(0.0);
    var nv = vec2<f32>(0.0);
    var ax = vec2<f32>(0.0);
    var cap = 9.0;
    var rad = 1.0;
    var len = 1.0;
    let lump = vnoise(q * 0.11 + 4.0) - 0.5;
    for (var i = 0; i < 6 * ONE; i++) {
        var g = la[i];
        if (i >= 3) { g.y -= JOLT * select(0.55, 1.0, i == 4); g.w -= JOLT * select(1.0, 0.45, i == 4); }
        let ba = g.zw - g.xy;
        let ln = length(ba);
        let x = ba / ln;
        let r = lr[i] * (1.0 + 0.24 * lump);
        let u = dot(q - g.xy, x);
        let v = dot(q - g.xy, vec2<f32>(-x.y, x.x)) + 1.6 * sin(u * 0.045 + f32(i) * 2.0);
        let w = abs(v) / r;
        if (w < 1.0) {
            let e = 0.42 * r * sqrt(1.0 - w * w);
            if (u > -e && u < ln + e * 0.8) {
                behind = behind || hit >= 0;
                skin = clamp((1.0 - w) * r + 0.3, 0.0, 1.0);
                hit = i;
                uv = vec2<f32>(u, v);
                nv = vec2<f32>(v / r, r);
                ax = x;
                cap = length(vec2<f32>(u / (0.42 * r), v / r));
                rad = r;
                len = ln;
            }
        }
    }
    // the bed: a low heap
    let heap = -15.0 * max(1.0 - (q.x / 168.0) * (q.x / 168.0), 0.0) + (vnoise(vec2<f32>(q.x * 0.075, 3.0)) - 0.5) * 9.0 + 5.0;
    let bed = q.y > heap;
    let onlog = hit >= 0 && !(bed && q.y > 1.0 + lump * 7.0);
    let fi = f32(hit);
    let roll = asin(clamp(nv.x, -0.99, 0.99)) * nv.y;
    let at = select(vec2<f32>(q.x / 9.5, q.y / 6.6 + q.x * 0.01), vec2<f32>(uv.x / 14.0 + fi * 13.0, roll / 6.6 + fi * 5.0), onlog);
    let k = cells2(at + (vec2<f32>(vnoise(at * 2.1), vnoise(at * 2.1 + 9.0)) - 0.5) * 0.62);
    // not every crack is open to the fire
    let open = smoothstep(0.36, 0.66, vnoise(at * 0.62 + 21.0) * 0.72 + vnoise(at * 1.9 + 5.0) * 0.28);
    let gap = k.b - k.a;
    let m = relief(p * 0.14);
    // the draught wanders over the embers: they brighten and dim, each at its own pace
    let air = mix(fbp(vec2<f32>(q.x / 44.0 + fi * 0.7, q.y / 40.0 + run(0.20, 32.0)), 32.0, 3), 0.45, CALM) + 0.42 * LEAP;
    let own = 0.5 + 0.5 * (1.0 - CALM) * sin(TAU * (cyc(3.0 + floor(k.id * 5.0)) + k.id * 7.0));
    let mid = clamp(1.0 - abs(q.x) / 158.0, 0.0, 1.0);
    let sawn = onlog && cap < 1.0;
    let n2 = vec2<f32>(-ax.y, ax.x) * nv.x;
    var nn = vec3<f32>(-k.v * 1.1 + m.yz * 0.2, 0.7);
    if (onlog) { nn = vec3<f32>(n2 + ax * m.y * 0.16 + (k.v * vec2<f32>(0.3, 0.45)), sqrt(max(1.0 - nv.x * nv.x, 0.03))); }
    if (sawn) { nn = vec3<f32>(-ax * 0.8, 0.6); }
    let l = lit(p, normalize(nn), select(select(30.0, 26.0, onlog), 60.0, sawn));
    if (onlog) {
        let burnt = smoothstep(0.10, 0.42, mid + (m.x - 0.45) * 0.55);
        // char with a dull sheen, bark at the ends the fire has not reached, ash on the upper side
        let bark = vec3<f32>(0.17, 0.095, 0.055) * (0.45 + 1.1 * vnoise(vec2<f32>(uv.x * 0.10, roll * 0.75) + fi));
        var c = mix(bark, vec3<f32>(0.036, 0.029, 0.027) * (0.5 + m.x), burnt) * (WARM * l * 1.35 + NIGHT);
        let ash = smoothstep(0.35, 0.85, -n2.y + (m.x - 0.5) * 1.3) * burnt * smoothstep(0.02, 0.2, gap);
        c = mix(c, vec3<f32>(0.30, 0.26, 0.24) * (WARM * l * 0.9 + 0.01), ash * 0.62);
        c = show(c);
        // cracks, and the whole underside where it lies in the coals
        let burnt2 = burnt * select(1.0, 0.45, hit == 5);
        let heat = burnt2 * clamp(air * 1.25 - 0.20 + 0.35 * max(n2.y, 0.0), 0.0, 1.0);
        c *= 1.0 - 0.72 * smoothstep(0.20, 0.03, gap) * burnt;
        let crack = smoothstep(0.21, 0.02, gap) * open;
        let soft1 = smoothstep(0.55, 0.0, gap) * open;
        c = screen(c, ramp(crack * (0.30 + 0.62 * heat) * burnt2) + ramp(0.44 * heat * soft1) * 0.55);
        c = screen(c, vec3<f32>(0.85, 0.19, 0.025) * smoothstep(0.30, 1.0, n2.y) * heat * 0.80);
        // the upper edge against the flames
        c = screen(c, vec3<f32>(0.95, 0.40, 0.10) * smoothstep(0.62, 1.0, -n2.y) * (0.25 + 0.55 * mid) * LAMP[1].z * 0.62);
        if (sawn) {
            // the sawn end
            let wood = mix(vec3<f32>(0.42, 0.24, 0.12), vec3<f32>(0.25, 0.13, 0.06), 0.5 + 0.5 * sin(cap * rad * 2.0 + m.x * 4.0));
            let rim1 = smoothstep(0.72, 0.95, cap);
            let sun = l + 0.16 * LAMP[select(0, 2, q.x > 0.0)].z;
            c = show(mix(wood, vec3<f32>(0.05, 0.03, 0.022), max(rim1, burnt * 0.55)) * WARM * sun);
            c = screen(c, ramp(0.62 * smoothstep(0.17, 0.0, abs(cap - 0.86)) * smoothstep(0.3, 0.75, air + 0.1 * own)));
        }
        o.c = c;
        o.a = select(skin, 1.0, behind || bed);
    } else if (bed) {
    // coals: lumps with a skin of ash, fire between them; to the front only ash with a few sparks alive
    let front = smoothstep(1.0, 13.0, q.y + (m.x - 0.5) * 9.0 + abs(q.x) * 0.02);
    let edge = smoothstep(0.02, 0.24, mid + (m.x - 0.5) * 0.2);
    let hot = clamp((0.42 + 0.62 * air + 0.24 * (own - 0.5) + 0.20 * k.id) * edge - front * 0.62, 0.0, 1.05);
    let dome = clamp(1.0 - k.a * 1.15, 0.0, 1.0);
    var c = show(mix(vec3<f32>(0.10, 0.075, 0.065), vec3<f32>(0.34, 0.29, 0.265), front * 0.8 + 0.2 * k.id) * (0.4 + 0.8 * m.x) * (WARM * l * 0.62 + NIGHT));
    let between = smoothstep(0.42, 0.0, gap) * (0.30 + 0.70 * open);
    let crust = smoothstep(0.40, 0.62, m.x + 0.25 * k.id) * dome;
    c = screen(c * (0.40 + 0.60 * dome), ramp(hot * (0.50 + 0.46 * between + 0.12 * open)) * (1.0 - 0.55 * crust * (1.0 - between)) * (0.60 + 0.40 * max(between, smoothstep(0.45, 0.95, hot))));
    o.c = c;
    o.a = smoothstep(0.0, 1.6, q.y - heap);
    }
    return o;
}

// --- sparks: some rise one by one, a dozen fly up together when a log settles
fn fly(a: f32, r: vec4<f32>, x0: f32) -> vec2<f32> {
    let up = 1.0 - pow(1.0 - a, 1.5);
    return vec2<f32>(C.x + x0 * S + ((r.z - 0.5) * 84.0 * a + sin(TAU * (r.w + a * (1.1 + 1.6 * r.y))) * 13.0 * a) * S,
        C.y - (24.0 + (140.0 + 170.0 * r.y) * mix(1.0, TALL, 0.8) * up) * S);
}
fn sparks(p: vec2<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    for (var i = 0; i < 44 * ONE; i++) {
        let fi = f32(i);
        let burst = i < 13;
        let h1 = hash(vec2<f32>(fi, 5.0));
        let per = select(3.6 + 4.4 * h1, 14.0, burst);
        let tt = f.time / per + select(h1 * 7.0, 0.35, burst);
        var no = floor(tt);
        no = no - 911.0 * floor(no / 911.0);
        var a = fract(tt);
        if (burst) { a = (a * 14.0 - 0.5 * h1) / (2.4 + 2.2 * h1); }
        if (a > 0.0 && a < 1.0) {
        let r = vec4<f32>(hash(vec2<f32>(no, fi + 11.0)), hash(vec2<f32>(no + 3.0, fi + 47.0)), hash(vec2<f32>(no + 7.0, fi + 83.0)), hash(vec2<f32>(no + 1.0, fi + 129.0)));
        let x0 = select((r.x - 0.5) * 250.0, (hash(vec2<f32>(no, 3.0)) - 0.5) * 170.0 + (r.x - 0.5) * 34.0, burst);
        let e = fly(a, r, x0);
        if (abs(p.x - e.x) < 14.0 && abs(p.y - e.y) < 14.0) {
        let b = fly(max(a - 0.007, 0.0), r, x0);
        let size = 0.28 + 0.62 * r.w * r.w;
        let d = max(taper(p, e, b, size, size * 0.4), 0.0);
        let live = smoothstep(0.0, 0.06, a) * pow(1.0 - a, 0.7) * (0.80 + 0.20 * sin(TAU * (a * 5.0 + r.x)));
        c += mix(vec3<f32>(1.0, 0.26, 0.05), vec3<f32>(1.0, 0.74, 0.34), live) * live * (exp(-d * d * 2.4) + 0.17 * exp(-d * 0.45));
        }
        }
    }
    return c;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    setup(vec2<f32>(f32(id.x), f32(id.y)) + 0.5, to_view(vec2<f32>(f32(id.x), f32(id.y)) + 0.5));
    let p = to_view(vec2<f32>(f32(id.x), f32(id.y)) + 0.5);
    let q = (p - C) / S;
    var c = vec3<f32>(0.0);

    // what stands before all the rest comes first: whatever it hides is not drawn at all
    let k = cat(p);
    let sh = ell(p - CAT - vec2<f32>(-14.0, -1.0), vec2<f32>(38.0, 6.5));
    let shade = 1.0 - 0.62 * smoothstep(3.0, -5.0, sh);
    var wd = vec4<f32>(0.0);
    let corner = lying && p.x > 385.0 && p.y > 185.0;
    if (corner) {
        wd = pile(p, vec2<f32>(p.x - 439.0, 273.0 - p.y));
    }
    var hh: Hot;
    hh.a = 0.0;
    if (q.y >= -66.0 - JOLT && abs(q.x) <= 178.0 && max(k.a, wd.a) < 1.0) { hh = hearth(q, p); }
    let open_to = max(hh.a, max(k.a, wd.a)) < 1.0;

    // where in the fireplace: outside the opening the front of dressed stone, a strip of its thickness, inside
    let av = p - ARC.xy;
    let ar = length(av);
    let over_spring = av.y < 0.0;
    let dr = select(-99.0, ar - ARC.z, over_spring);
    let dj = abs(av.x) - ARC.w;
    let op = max(dr, dj);
    let floor_y = C.y + 3.0 * S;
    let deep = 11.0;

    // --- all masonry: the front of dressed stone, or the back of fire brick, black with soot over the flames
    let front = op > -deep;
    let inner = op < 0.0;
    let see = inner && open_to && !(front && p.y < floor_y - 1.0);     // the room behind the logs
    var b = vec2<f32>(0.0);
    var hs = vec2<f32>(14.7, 6.3);
    var axis = vec2<f32>(1.0, 0.0);
    var sid = 0.0;
    var tilt = vec3<f32>(0.0, 0.0, 1.0);
    var tone = vec3<f32>(0.42, 0.33, 0.27);
    if (front) {
        let band = 45.0;
        let ang = atan2(av.x, -av.y);
        let step_a = select(0.0, 1.0, over_spring && dr > -deep && dr >= dj - 6.0 && ar < ARC.z + band);
        if (step_a > 0.5) {
            // the arch: wedges, the keystone in the middle
            let per = select(37.0, 48.0, lying) / ARC.z;
            let k = floor(ang / per + 0.5);
            b = vec2<f32>((ang - k * per) * ar, ar - ARC.z - band * 0.5 + 0.5);
            hs = vec2<f32>(per * ar * 0.5 - 1.0, band * 0.5 - 0.6);
            sid = hash(vec2<f32>(k, 77.0));
            axis = vec2<f32>(-av.y, av.x) / ar;
        } else {
            let row = floor((p.y + 9.0) / 37.0);
            let x = p.x / 58.0 + 0.5 * (row - 2.0 * floor(row / 2.0)) + 0.31;
            b = vec2<f32>((fract(x) - 0.5) * 58.0, (fract((p.y + 9.0) / 37.0) - 0.5) * 37.0);
            hs = vec2<f32>(28.0, 17.5);
            sid = hash(vec2<f32>(floor(x), row + 40.0));
        }
        // the thickness of the wall: looks at the fire
        if (inner) {
            let down1 = -av / ar;
            tilt = select(vec3<f32>(-sign(av.x) * 0.95, 0.0, 0.32), vec3<f32>(down1 * 0.95, 0.32), dr > dj);
            if (dr > dj) { b.y = 0.0; } else { b.x = 0.0; }
        }
    } else {
        let row = floor(p.y / 14.0);
        let x = p.x / 31.0 + 0.5 * (row - 2.0 * floor(row / 2.0)) + 0.13;
        b = vec2<f32>((fract(x) - 0.5) * 31.0, (fract(p.y / 14.0) - 0.5) * 14.0);
        sid = hash(vec2<f32>(floor(x), row));
        let plume = exp(-pow(abs(q.x + 8.0) / 92.0, 2.0)) * smoothstep(-40.0, -190.0 * TALL, q.y);
        tone = mix(vec3<f32>(0.40, 0.235, 0.165), vec3<f32>(0.15, 0.115, 0.10), 0.72 * plume);
    }
    var wall = vec3<f32>(0.0);
    if (open_to && p.y < floor_y + 4.0) {
        var st = stone(p, b, hs, axis, sid, tone, select(38.0, select(74.0, 26.0, inner), front), tilt, select(0.9, 1.0, front));
        if (front) {
            st *= select(1.0, 0.80 * smoothstep(-deep - 5.0, -1.0, op), inner);
            // the arris: worn round, catches the fire
            st += WARM * vec3<f32>(0.42, 0.33, 0.27) * exp(-abs(op) * 0.9) * lit(p, vec3<f32>(0.0, 0.8, 0.6), 30.0) * 0.8;
            wall = show(st * select(1.45, 1.30, inner));
        } else { wall = show(st * 1.05) * (0.62 + 0.38 * smoothstep(0.0, 26.0, -op - deep)); }
    }
    let low = select(-78.0, -165.0, NP > 0);     // the front row leaps higher when poked
    var fl = vec2<f32>(0.0);
    for (var i = 0; i < 2 * ONE; i++) {
        if ((i == 0 && see) || (i == 1 && q.y > low)) {
            let v = flame(vec2<f32>(q.x, -q.y - select(10.0, 5.0, i == 1)), i);
            if (i == 0) { fl.x = v; } else { fl.y = v; }
        }
    }
    var smoke_n = 0.0;
    if (see) {
        c = wall;
        // --- smoke, lit from below, and the kettle's steam from the same draught
        let rise = max(-q.y, 0.0) / TALL;
        let sw = pn(vec2<f32>(p.x / 80.0, p.y / 70.0 + run(0.22, 32.0)), 32.0) - 0.5;
        smoke_n = fbp(vec2<f32>(p.x / 47.0 + sw * 1.9, p.y / 52.0 + run(0.36, 64.0)), 64.0, 5);
        smoke_n = mix(smoke_n, 0.47, CALM);
        let sm = smoothstep(0.34, 0.70, smoke_n) * smoothstep(75.0, 160.0, rise) * exp(-pow(abs(q.x) / 175.0, 4.0));
        let glow1 = LAMP[1].z * exp(-max(rise - 90.0, 0.0) / 85.0);
        c = mix(c, vec3<f32>(0.20, 0.155, 0.15) + vec3<f32>(0.52, 0.21, 0.07) * glow1, sm * 0.66);
        // --- the big flames, and the air round them
        let h = fl.x;
        c = screen(c * (1.0 - 0.75 * smoothstep(0.05, 0.5, h)), ramp(h));
    }
    let halo = LAMP[0].z * exp(-length((p - LAMP[0].xy) / vec2<f32>(80.0, 88.0 * TALL))) + LAMP[1].z * exp(-length((p - LAMP[1].xy) / vec2<f32>(84.0, 96.0 * TALL))) + LAMP[2].z * exp(-length((p - LAMP[2].xy) / vec2<f32>(80.0, 80.0 * TALL)));
    c = screen(c, vec3<f32>(0.34, 0.10, 0.022) * halo * 0.50);

    if (see) {
        // --- iron and copper in front of the flames
        var d = 99.0;
        var e = 99.0;
        for (var i = 0; i < 2 * ONE; i++) {
            let v = iron(p + select(vec2<f32>(0.0), vec2<f32>(sign(LAMP[1].x - p.x) * 0.9, 1.5), i == 1));
            if (i == 0) { d = v; } else { e = v; }
        }
        if (d < 1.0) {
            let face = clamp((e - d) / 1.7, 0.0, 1.0);
            let ladle = smoothstep(43.0, 46.0, p.y - TOOLS.y) * step(4.0, p.x - TOOLS.x) * step(p.x, TOOLS.x + 26.0);
            let l = lit(p, normalize(vec3<f32>(0.0, 0.35, 0.9)), 40.0);
            var m = vec3<f32>(0.060, 0.034, 0.022) * (0.25 + l) + WARM * face * face * l * mix(1.15, 0.5, ladle);
            let bow = (p - TOOLS - vec2<f32>(12.4, 52.0)) / vec2<f32>(9.0, 7.6);
            // the ladle hangs with its hollow to the room: a bright lip, the far wall of the bowl lit, the near one dark
            let br = length(bow);
            let hollow = smoothstep(0.86, 0.74, br);
            m += vec3<f32>(1.0, 0.46, 0.22) * WARM * ladle * l * mix(0.55 + 1.5 * clamp(bow.x * 0.8 + bow.y * 0.5, 0.0, 1.0), 0.10 + 0.85 * pow(clamp(0.5 - 0.62 * bow.x - 0.25 * bow.y, 0.0, 1.0), 2.0), hollow);
            c = mix(c, show(m), aa(d));
        }
        let on = onions(p);
        c = mix(c, on.rgb, on.a);
        let kt = kettle(p);
        c = mix(c, kt.rgb, kt.a);
        let s = p - (KET + vec2<f32>(-34.0, -33.0) + SWING * vec2<f32>(33.0 + CRANE - KET.y, -34.0));
        let up = -s.y;
        if (up > -2.0) {
            let wide = 2.6 + up * (0.20 + 0.10 * PUFF);
            let off = s.x + up * 0.10 + (smoke_n - 0.45) * min(up, 40.0) * 0.9;
            let st = exp(-off * off / (wide * wide)) * smoothstep(-2.0, 5.0, up) * smoothstep(100.0, 20.0, up) * (0.45 + 1.0 * smoothstep(0.3, 0.7, smoke_n));
            c = screen(c, vec3<f32>(0.62, 0.45, 0.36) * st * min(0.52 + 0.42 * PUFF, 1.1));
        }
    }

    // --- the floor before the fire: worn slabs with the light lying on them
    if (open_to && p.y > floor_y - 2.0) {
        let m = relief(p * vec2<f32>(0.06, 0.16));
        let n = normalize(vec3<f32>(-m.y * 0.4, -0.75 - m.z * 0.3, 0.6));
        let near = lit(p, n, 24.0);
        let seam = smoothstep(1.2, 0.2, abs(fract((p.x + (p.y - 240.0) * (p.x - C.x) * 0.004) / 74.0) - 0.5) * 74.0);
        let fl = show(vec3<f32>(0.33, 0.24, 0.19) * (0.5 + 0.9 * m.x) * (1.0 - 0.6 * seam) * (WARM * near * 1.15 + NIGHT));
        c = mix(c, fl, smoothstep(-2.0, 1.0, p.y - floor_y));
    }

    // --- the stone front, over the fire and beside it
    if (front) { c = mix(c, wall, 1.0 - smoothstep(-1.0, 1.0, p.y - floor_y)); }

    // --- logs and coals, then the small flames that lick over them
    c = mix(c, hh.c, hh.a);
    if (q.y > low) {
        let h1 = fl.y;
        c = screen(c * (1.0 - 0.5 * smoothstep(0.1, 0.6, h1)), ramp(h1) * 0.96);
        // gas over the coals burns blue at its foot
        c = screen(c, vec3<f32>(0.01, 0.05, 0.16) * smoothstep(0.02, 0.16, h1) * smoothstep(0.30, 0.16, h1) * smoothstep(-16.0, -4.0, q.y) * (1.0 - hh.a * 0.5));
    }

    // --- sparks; the stone hides most of those that pass behind it
    c = screen(c, sparks(p) * select(1.0, 0.30, op > -2.0) * (1.0 - CALM));
    // --- the press: the air lights up, a flame bursts out under the finger, sparks climb from it
    if (NP > 0) {
        c = screen(c, vec3<f32>(0.62, 0.20, 0.045) * min(STRUCK * 0.26, 0.9));
        c = screen(c, vec3<f32>(1.0, 0.46, 0.12) * FLASH);
        var g = 0.0;
        if (GUST > -0.95) {
            let r = vec2<f32>((p.x + DRAUGHT * 20.0) / 25.0, p.y / 33.0 + run(2.7, 256.0));
            var w = 0.0;
            for (var i = 0; i < 2 * ONE; i++) { w = fbp(r + select(vec2<f32>(5.2, 0.0), w * vec2<f32>(1.5, 1.7), i == 1), 256.0, select(2, 4, i == 1)); }
            g = clamp(GUST + (w - 0.5) * 1.55 + 0.18, 0.0, 1.10) * (1.0 - 0.38 * CALM);
        }
        c = screen(c * (1.0 - 0.6 * smoothstep(0.40, 0.80, g)), ramp(g));
        c = screen(c, fountain(p) * (1.0 - 0.75 * CALM));
    }

    // --- before it all: the wood pile and its lodger, the cat
    if (corner) {
        let w = vec2<f32>(p.x - 439.0, 273.0 - p.y);
        let mo = mouse(w);
        c = mix(c, mo.rgb, mo.a);
        c = mix(c, wd.rgb, wd.a);
    }
    c *= shade;
    c = mix(c, k.rgb, k.a);
    put(id.xy, c);
}
