// A clockwork: the inside of a fine watch from above, one round movement in the 480 world square.
// Planes, far to near: pearled plate, lower brass wheels, the great train, bridges, what stands on
// them, the case ring. Centres, tooth counts and phases come from tools/gen.py, which meshes them.
const TAU: f32 = 6.2831853;
const MOD: f32 = 2.5;               // pitch diameter / teeth, the same for the whole train
const L2: vec2<f32> = vec2<f32>(-0.6, -0.8);   // towards the lamp
const V: f32 = 1.3;                 // teeth a second at rest: the 78 teeth wheel turns once a minute
const QUART: f32 = 19.5;            // teeth in 15 s: the slow story's period, a tenth of the chapter ring
const HOP: f32 = 0.075;             // seconds from a wheel to the next one it touches

fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn soft(d: f32, w: f32) -> f32 { return 1.0 - smoothstep(-w, w, d); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
fn taper(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ta: f32, tb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ta, tb, h);
}

// 1 in the middle of a key window, 0 at its edges
fn middle(p: vec2<f32>) -> f32 {
    let z = abs(fract((p - vec2<f32>(40.0, 40.0)) / 100.0 + 0.5) - 0.5) * 100.0;
    return soft(max(z.x - 29.0, z.y - 29.0), 7.0);
}

// --- the train ---------------------------------------------------------------------------------
// the two wheels whose pitch circles are nearest: (distance, wheel, distance, wheel)
fn nearest(p: vec2<f32>) -> vec4<f32> {
    var w = vec4<f32>(999.0, 0.0, 999.0, 0.0);
    var d = 0.0;
    d = length(p - vec2<f32>(190.000, 190.000)) - 100.00; if (d < w.x) { w = vec4<f32>(d, 0.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 0.0; }
    d = length(p - vec2<f32>(190.000, 387.500)) - 97.50; if (d < w.x) { w = vec4<f32>(d, 1.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 1.0; }
    d = length(p - vec2<f32>(38.182, 277.042)) - 75.00; if (d < w.x) { w = vec4<f32>(d, 2.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 2.0; }
    d = length(p - vec2<f32>(184.170, 15.097)) - 75.00; if (d < w.x) { w = vec4<f32>(d, 3.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 3.0; }
    d = length(p - vec2<f32>(45.912, 140.050)) - 52.50; if (d < w.x) { w = vec4<f32>(d, 4.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 4.0; }
    d = length(p - vec2<f32>(308.912, 206.124)) - 20.00; if (d < w.x) { w = vec4<f32>(d, 5.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 5.0; }
    d = length(p - vec2<f32>(391.108, 290.088)) - 97.50; if (d < w.x) { w = vec4<f32>(d, 6.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 6.0; }
    d = length(p - vec2<f32>(393.955, 95.109)) - 97.50; if (d < w.x) { w = vec4<f32>(d, 7.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 7.0; }
    d = length(p - vec2<f32>(344.413, 432.635)) - 52.50; if (d < w.x) { w = vec4<f32>(d, 8.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 8.0; }
    d = length(p - vec2<f32>(266.071, 279.552)) - 17.50; if (d < w.x) { w = vec4<f32>(d, 9.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 9.0; }
    d = length(p - vec2<f32>(270.977, 47.047)) - 17.50; if (d < w.x) { w = vec4<f32>(d, 10.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 10.0; }
    d = length(p - vec2<f32>(308.135, 362.308)) - 12.50; if (d < w.x) { w = vec4<f32>(d, 11.0, w.x, w.y); } else if (d < w.z) { w.z = d; w.w = 11.0; }
    return w;
}
// centre, teeth, phase in teeth
fn wa(i: i32) -> vec4<f32> {
    switch (i) {
        case 0: { return vec4<f32>(190.0000, 190.0000, 80.0000, 0.0000); }
        case 1: { return vec4<f32>(190.0000, 387.5000, 78.0000, 0.0000); }
        case 2: { return vec4<f32>(38.1822, 277.0422, 60.0000, 0.9006); }
        case 3: { return vec4<f32>(184.1699, 15.0971, 60.0000, 0.7576); }
        case 4: { return vec4<f32>(45.9125, 140.0497, 42.0000, 0.9795); }
        case 5: { return vec4<f32>(308.9119, 206.1236, 16.0000, 0.5592); }
        case 6: { return vec4<f32>(391.1077, 290.0885, 78.0000, 0.8501); }
        case 7: { return vec4<f32>(393.9546, 95.1093, 78.0000, 0.0124); }
        case 8: { return vec4<f32>(344.4125, 432.6352, 42.0000, 0.6958); }
        case 9: { return vec4<f32>(266.0707, 279.5516, 14.0000, 0.4650); }
        case 10: { return vec4<f32>(270.9769, 47.0470, 14.0000, 0.8960); }
        case 11: { return vec4<f32>(308.1355, 362.3077, 10.0000, 0.6188); }
        default: { return vec4<f32>(0.0, 0.0, 10.0, 0.0); }
    }
}
// direction, place on the spine of the train, steps off it, branch
fn wb(i: i32) -> vec4<f32> {
    switch (i) {
        case 0: { return vec4<f32>(1.0000, 0.0000, 0.0000, 0.0000); }
        case 1: { return vec4<f32>(-1.0000, 0.0000, 1.0000, 1.0000); }
        case 2: { return vec4<f32>(-1.0000, 0.0000, 1.0000, 2.0000); }
        case 3: { return vec4<f32>(-1.0000, 0.0000, 1.0000, 3.0000); }
        case 4: { return vec4<f32>(-1.0000, 0.0000, 1.0000, 4.0000); }
        case 5: { return vec4<f32>(-1.0000, 1.0000, 0.0000, 5.0000); }
        case 6: { return vec4<f32>(1.0000, 2.0000, 0.0000, 6.0000); }
        case 7: { return vec4<f32>(-1.0000, 2.0000, 1.0000, 7.0000); }
        case 8: { return vec4<f32>(-1.0000, 2.0000, 1.0000, 8.0000); }
        case 9: { return vec4<f32>(-1.0000, 0.0000, 1.0000, 9.0000); }
        case 10: { return vec4<f32>(1.0000, 0.0000, 2.0000, 3.0000); }
        case 11: { return vec4<f32>(-1.0000, 2.0000, 1.0000, 10.0000); }
        default: { return vec4<f32>(1.0, 0.0, 0.0, 0.0); }
    }
}
// the wheel under a finger at q, as (spine, off, branch)
fn pressed(q: vec2<f32>) -> vec3<f32> {
    let c = floor(q / 100.0);
    if (c.x < 0.5) {
        if (c.y < 1.5) { return vec3<f32>(0.0, 1.0, 4.0); }
        return vec3<f32>(0.0, 1.0, 2.0);
    }
    if (c.x < 2.5) {
        if (c.y < 0.5) { return vec3<f32>(0.0, 1.0, 3.0); }
        if (c.y < 2.5) { return vec3<f32>(0.0, 0.0, 0.0); }
        return vec3<f32>(0.0, 1.0, 1.0);
    }
    if (c.y < 1.5) { return vec3<f32>(2.0, 1.0, 7.0); }
    if (c.y < 3.5) { return vec3<f32>(2.0, 0.0, 6.0); }
    return vec3<f32>(2.0, 1.0, 8.0);
}
// contacts between two wheels
fn hops(a: vec3<f32>, b: vec3<f32>) -> f32 {
    if (abs(a.z - b.z) < 0.5) { return abs(a.y - b.y); }
    return abs(a.x - b.x) + a.y + b.y;
}
// --- presses: each throws the train forward by a tooth, which the train then pays back by running slower.
// The lead is the LARGEST of what the presses give, never their sum, and it fades by at most one tooth a
// second, less than V: so no wheel turns back, however many presses come. (A fifth press pushes the first out
// of `aux`; by then a later one carries the same lead, up to 6 presses a second: tools/mono.py.)
const STEP: f32 = 0.05;             // seconds the push takes from a wheel to the next
fn push(t: f32) -> f32 {
    return smoothstep(0.0, 0.30, t) * exp(-clamp(t - 0.30, 0.0, 40.0));
}
// (teeth the wheel has turned, how hard it is being driven just now, how it rocks on its arbor)
fn drive(b: vec4<f32>) -> vec3<f32> {
    var s = 0.0;
    var e = 0.0;
    var tilt = 0.0;
    for (var k = 0; k < 4; k++) {
        let a = f.aux[k];
        if (a.w > 0.5) {
            let h = hops(pressed(world(a.xy)), b.yzw);
            let t = f.time - a.z - HOP * h;
            let near = select(0.75 / (1.0 + 0.25 * h), 1.6, h < 0.5);
            s = max(s, push(f.time - a.z - STEP * min(h, 3.0)));
            if (t > 0.0) { e += near * exp(-t * 2.0) * min(t * 12.0, 1.0); tilt += near * exp(-t * 1.9) * sin(t * 9.0); }
        }
    }
    return vec3<f32>((f.time * V + s) * b.x, min(e, 1.5), clamp(tilt, -1.5, 1.5));
}
// the ratchet on the barrel's arbor, in its own teeth: one a press, and three by itself every 15 s (the
// winding rotor is under the dial). Whole teeth look alike, so a forgotten press leaves nothing behind.
fn wound() -> f32 {
    var w = 0.0;
    for (var k = 0; k < 4; k++) {
        if (f.aux[k].w > 0.5) { w += smoothstep(0.0, 0.3, f.time - f.aux[k].z); }
    }
    let t = fract(f.time * V / QUART + 0.45) * 15.0;
    return w + smoothstep(0.0, 0.22, t) + smoothstep(0.34, 0.56, t) + smoothstep(0.68, 0.90, t);
}

struct Gear { d: f32, n: vec2<f32>, o: f32, r: f32, ang: f32 }
// spokes of each wheel: how many, half width, curve; none = a solid disc
fn spokes(i: i32) -> vec3<f32> {
    switch (i) {
        case 2: { return vec3<f32>(6.0, 4.2, 0.0); }
        case 3: { return vec3<f32>(5.0, 4.5, 0.5); }
        case 4: { return vec3<f32>(5.0, 3.6, 0.0); }
        case 6: { return vec3<f32>(5.0, 6.0, 0.7); }
        case 8: { return vec3<f32>(4.0, 4.0, 0.0); }
        default: { return vec3<f32>(0.0); }
    }
}
// distance to a toothed wheel, the direction its nearest edge faces, its windows
fn gear(q: vec2<f32>, n: f32, ph: f32, sp: vec3<f32>, m: f32) -> Gear {
    var g: Gear;
    let r = max(length(q), 0.001);
    let a = atan2(q.y, q.x);
    let er = q / r;
    let et = vec2<f32>(-er.y, er.x);
    let rp = n * m * 0.5;
    let rr = rp - 1.2 * m;
    let ra = rp + 0.95 * m;
    let x = (fract(a * n / TAU - ph + 0.5) - 0.5) * TAU / n * r;
    let t = clamp((r - rr) / (ra - rr), 0.0, 1.0);
    let hw = m * mix(0.95, 0.30, t * sqrt(t));
    let df = abs(x) - hw;
    let dt = max(df, r - ra);
    let d1 = r - rr;
    g.d = smin(d1, dt, 0.8);
    g.n = er;
    if (dt < d1 && df > r - ra) { g.n = et * sign(x) * 0.9 + er * 0.43; }
    g.o = 99.0;
    g.r = r;
    g.ang = a - ph * TAU / n;
    if (sp.x > 0.5) {
        let s = TAU / sp.x;
        let ri = rr - 5.5;
        let aa_s = g.ang + sp.z * r / rp;
        let w = sp.y * (1.0 + 0.5 * smoothstep(0.75, 1.0, r / ri) + 0.4 * smoothstep(0.45, 0.2, r / ri));
        let y = w - r * abs(sin((fract(aa_s / s + 0.5) - 0.5) * s));
        let ring = max(r - ri, rp * 0.27 - r);
        g.o = -smin(-ring, -y, 4.0);
        if (-g.o > g.d) {
            g.d = -g.o;
            if (ring > y) { g.n = select(er, -er, r < rp * 0.5); }
            else { g.n = -et * sign(fract(aa_s / s + 0.5) - 0.5); }
        }
    }
    return g;
}

// the fan of light on a disc brushed in circles: bright where the radius points at the lamp
fn fan(er: vec2<f32>, k: f32) -> f32 {
    let c = abs(dot(er, L2));
    return pow(c, k);
}
fn brass(l: f32) -> vec3<f32> {
    let s = clamp(l, 0.0, 1.4);
    return mix(mix(vec3<f32>(0.075, 0.048, 0.042), vec3<f32>(0.60, 0.44, 0.25), smoothstep(0.0, 0.66, s)), vec3<f32>(1.0, 0.91, 0.72), smoothstep(0.55, 1.25, s));
}
fn steel(l: f32) -> vec3<f32> {
    let s = clamp(l, 0.0, 1.4);
    return mix(mix(vec3<f32>(0.028, 0.034, 0.052), vec3<f32>(0.30, 0.33, 0.38), smoothstep(0.0, 0.7, s)), vec3<f32>(0.93, 0.93, 0.92), smoothstep(0.6, 1.4, s));
}

// not every wheel comes from the same bar: some are red gold
fn gild(i: i32) -> vec3<f32> {
    return select(vec3<f32>(1.0), vec3<f32>(0.97, 0.91, 0.89), i == 2 || i == 8 || i == 7 || i == 9);
}
fn glint(ang: f32, n: f32, er: vec2<f32>) -> f32 {
    let k = 0.5 + 0.5 * cos(ang * floor(n / 4.0));
    return k * k * k * (0.45 + 0.55 * dot(er, L2) * dot(er, L2));
}
// the faces of the great wheels, all dark: they carry the icons
fn wheel_face(i: i32, calm: f32, q: vec2<f32>, g: Gear, n: f32, e: f32, tilt: f32) -> vec3<f32> {
    let rp = n * MOD * 0.5;
    let rr = rp - 1.2 * MOD;
    let er = q / g.r;
    let r = g.r;
    let brush = 0.5;
    let er2 = er + vec2<f32>(-er.y, er.x) * tilt * 0.55;
    let f1 = fan(er2 / length(er2), 10.0) * (1.0 + 0.35 * e);
    let f2 = pow(abs(dot(er, vec2<f32>(0.94, -0.34))), 14.0);
    var c = steel(0.15 + 0.05 * brush + 0.23 * f1) + vec3<f32>(0.01, 0.022, 0.05) * f2;
    let rim = rr - 5.5;
    if (n < 20.0) {
        // an idler: all brass, a polished sink round its arbor
        c = brass(0.40 + 0.35 * f1 + 0.08 * brush);
        return c;
    }
    if (i == 0) {
        // the barrel: an open drum, the mainspring coiled in it
        let wt = fract(f.time * V / QUART + 0.45) * 15.0;
        let pit = 6.4 - 0.16 * smoothstep(0.0, 0.9, wt) * (1.0 - smoothstep(1.5, 9.0, wt)) - 0.45 * e + 0.16 * e * sin(r * 0.16 - f.time * 13.0);
        let s = fract(r / pit - g.ang / TAU);
        let coil = sin(s * 3.14159);
        let side = clamp(dot(er, L2) * (0.5 - s) * 2.6, -1.0, 1.0);
        let f3 = pow(abs(dot(er2 / length(er2), L2)), 3.0);
        var m = steel(0.04 + 0.12 * coil * coil + 0.15 * side * coil + 0.30 * f3 * coil * coil + 0.10 * f2 * coil) * mix(mix(vec3<f32>(0.98, 0.72, 1.36), vec3<f32>(0.60, 0.88, 1.42), smoothstep(34.0, 62.0, r)), vec3<f32>(1.02, 0.98, 1.02), clamp(0.6 * f3 * coil + 0.15 * smoothstep(76.0, 92.0, r), 0.0, 1.0));
        let run = 0.5 + 0.5 * cos(g.ang * 15.0 - atan2(q.y, q.x) * 12.0 + r * 0.04);
        m += vec3<f32>(0.25, 0.29, 0.42) * (1.0 - 0.85 * calm) * run * run * run * coil * coil * (0.35 + 0.65 * smoothstep(30.0, 90.0, r));
        m *= smoothstep(0.02, 0.2, s) * smoothstep(1.0, 0.86, s) * 0.62 + 0.36;
        m *= 1.0 - 0.6 * smoothstep(rim - 16.0, rim - 4.0, r) * clamp(0.55 + dot(er, L2) * 0.6, 0.0, 1.0);
        c = mix(m, c, aa(rim - 4.0 - r));
        c = mix(c, c * 0.5, aa(30.0 - r) * 0.0);
    }
    if (i == 1) {
        // the moon disc: blue enamel, gold stars, two moons that rise in turn
        let w = vec2<f32>(cos(g.ang), sin(g.ang)) * r;
        c = mix(vec3<f32>(0.018, 0.036, 0.105), vec3<f32>(0.05, 0.10, 0.25), 0.25 + 0.6 * f1 + 0.25 * vnoise(w * 0.05));
        let cell = floor(w / 15.0);
        let h = hash(cell + 3.0);
        let o = (w / 15.0 - cell - 0.5 - 0.55 * vec2<f32>(hash(cell) - 0.5, hash(cell + 9.1) - 0.5)) * 15.0;
        let st = exp(-dot(o, o) * mix(2.4, 0.9, h)) * step(0.35, h) * step(r, rim - 5.0);
        c += vec3<f32>(0.85, 0.62, 0.30) * st * (0.75 - 0.55 * calm + 1.6 * e * (0.5 + 0.5 * sin(f.time * 6.0 + h * 40.0)));
        c += vec3<f32>(0.9, 0.7, 0.4) * e * 0.10 * exp(-dot(o, o) * 0.07) * step(0.35, h);
        let mw = dot(w, vec2<f32>(0.5, 0.866)) - 14.0 + 9.0 * (vnoise(w * 0.035 + 3.0) - 0.5);
        c += vec3<f32>(0.050, 0.070, 0.125) * exp(-mw * mw / 420.0) * (0.35 + 0.9 * vnoise(w * 0.09));
        c = mix(c, brass(0.60 + 0.25 * f1), aa(abs(r - rim + 4.2) - 0.45) * 0.75);
        let mk = (abs(fract(g.ang / TAU * 59.0) - 0.5) / 59.0 * TAU * r);
        c = mix(c, brass(0.85 + 0.25 * f1), aa(mk - 1.0) * aa(abs(r - rim + 9.2) - 3.2) * (1.0 - 0.9 * calm));
        let mp = vec2<f32>(abs(w.x) - 43.0, w.y);
        let md = length(mp) - 12.5;
        var moon = vec3<f32>(0.80, 0.66, 0.42) * (0.62 + 0.25 * dot(normalize(q), L2) + 0.02 * (mp.x + mp.y)) * (0.82 + 0.3 * vnoise(mp * 0.28 + 4.0));
        let ey = vec2<f32>(mp.x - 2.0, abs(mp.y) - 4.6);
        let wake = smoothstep(0.12, 0.5, e);
        let lid = abs(length(ey - vec2<f32>(1.6, 0.0)) - 2.5) - 0.35;
        let shut = max(lid, ey.x - 0.6);
        let eye = mix(aa(shut), aa(length(ey) - 1.5), wake);
        let mouth = max(abs(length(mp - vec2<f32>(0.5, 0.0)) - 6.4) - 0.4, mp.x + 3.2);
        let cheek = exp(-dot(ey + vec2<f32>(4.2, -1.2), ey + vec2<f32>(4.2, -1.2)) * 0.22);
        moon = mix(moon, moon * vec3<f32>(1.06, 0.80, 0.68), cheek * 0.5);
        moon = mix(moon, vec3<f32>(0.20, 0.13, 0.09), max(eye, aa(mouth)) * 0.8);
        moon *= 1.0 - 0.45 * calm;
        c = mix(c, moon, aa(md));
        c += vec3<f32>(0.22, 0.2, 0.2) * exp(-max(md, 0.0) * 0.28) * 0.25;
    }
    if (i == 7) {
        // engine-turned waves
        let k = sin(g.ang * 36.0 + r * 0.16) * cos(r * 0.42);
        let deep = 0.36 + 0.12 * e + 0.50 * f1 + 0.30 * f2 + (0.16 - 0.12 * calm) * k * (0.6 + f1 + f2);
        c = mix(vec3<f32>(0.006, 0.035, 0.045), vec3<f32>(0.045, 0.245, 0.285), clamp(deep, 0.0, 1.0));
        c = mix(c, brass(0.62 + 0.2 * f1), aa(abs(r - rim + 4.4) - 0.5) * 0.8);
        let bd = vec2<f32>((fract(g.ang / TAU * 52.0) - 0.5) / 52.0 * TAU * r, r - rim + 9.4);
        c = mix(c, brass(0.95 - 0.16 * dot(bd, -L2)), aa(length(bd) - 2.3) * (1.0 - 0.7 * calm));
    }
    if (i == 1 || i == 0 || i == 7) {
        let b = abs(r - rim + 2.0) - 1.2;
        c = mix(c, c * 0.45, aa(b));
    }
    // the brass ring that carries the teeth
    let ringc = brass(0.36 + 0.05 * brush + 0.44 * f1 + 0.10 * f2 + 0.16 * dot(er, L2) + 0.26 * e);
    // facets cut in the rim: each flashes as the wheel carries it past the lamp
    c = mix(c, ringc * gild(i) * (0.82 + 1.15 * glint(g.ang, n, er)), aa(rim - r));
    return c;
}

// the plate: a sink turned on the lathe under every wheel (o: from its middle, rp: its radius), and a
// quiet row-by-row pearling on the land between them
fn plate(p: vec2<f32>, o: vec2<f32>, rp: f32) -> vec3<f32> {
    var l = 0.20;
    let r = max(length(o), 0.01);
    let n = o / r;
    let turned = 0.13 + 0.30 * fan(n, 9.0) + 0.12 * pow(abs(dot(n, vec2<f32>(0.94, -0.34))), 12.0) + 0.01;
    l = mix(l, turned, aa(r - rp - 5.5));
    // the lip of the sink and two turned steps in its floor
    l += 0.20 * dot(n, L2) * -exp(-pow((r - rp - 5.5) / 1.2, 2.0));
    l += 0.09 * dot(n, L2) * -(exp(-pow((r - rp * 0.62) / 1.1, 2.0)) + exp(-pow((r - rp * 0.40) / 1.1, 2.0)));
    // frosted gilding, dark with age
    return mix(vec3<f32>(0.030, 0.026, 0.032), vec3<f32>(0.62, 0.49, 0.33), clamp(l * 1.30 - 0.03, 0.0, 1.0));
}

// --- the bridges ---------------------------------------------------------------------------------
fn bridge(p: vec2<f32>) -> f32 {
    // the barrel bridge, from the top to the barrel's arbor
    var d = smin(taper(p, vec2<f32>(192.0, -20.0), vec2<f32>(188.0, 96.0), 27.0, 16.0), taper(p, vec2<f32>(188.0, 96.0), vec2<f32>(190.000, 190.000), 16.0, 17.0), 22.0);
    d = smin(d, length(p - vec2<f32>(190.000, 190.000)) - 33.0, 14.0);
    d = smin(d, length(p - vec2<f32>(216.0, 163.0)) - 12.0, 10.0);
    // the cock over the first idler
    d = min(d, smin(taper(p, vec2<f32>(292.0, -30.0), vec2<f32>(290.0, 120.0), 22.0, 13.0), taper(p, vec2<f32>(290.0, 120.0), vec2<f32>(308.912, 206.124), 13.0, 14.0), 24.0));
    d = smin(d, length(p - vec2<f32>(270.977, 47.047)) - 14.0, 12.0);
    // the train bridge: from the right edge over the great wheel's arbor
    var e = taper(p, vec2<f32>(500.0, 288.0), vec2<f32>(391.108, 290.088), 26.0, 18.0);
    e = smin(e, length(p - vec2<f32>(391.108, 290.088)) - 37.0, 14.0);
    e = smin(e, taper(p, vec2<f32>(391.108, 290.088) + vec2<f32>(-22.0, 24.0), vec2<f32>(391.108, 290.088) + vec2<f32>(-9.0, 72.0), 20.0, 13.0), 12.0);
    d = min(d, e);
    // the lower cock, with two fingers
    e = taper(p, vec2<f32>(286.0, 500.0), vec2<f32>(292.0, 350.0), 22.0, 13.0);
    e = smin(e, taper(p, vec2<f32>(292.0, 350.0), vec2<f32>(266.071, 279.552), 12.0, 13.0), 24.0);
    e = smin(e, length(p - vec2<f32>(308.135, 362.308)) - 13.0, 10.0);
    d = min(d, e);
    // the moon's cock and the one at the left
    e = smin(taper(p, vec2<f32>(188.0, 500.0), vec2<f32>(190.000, 387.500), 20.0, 14.0), length(p - vec2<f32>(190.000, 387.500)) - 25.0, 12.0);
    d = min(d, e);
    e = smin(taper(p, vec2<f32>(-20.0, 288.0), vec2<f32>(38.182, 277.042), 17.0, 13.0), length(p - vec2<f32>(38.182, 277.042)) - 23.0, 12.0);
    return min(d, e);
}
// the nearest of the jewels: offset to it, its radius
fn near_jewel(p: vec2<f32>) -> vec4<f32> {
    var b = vec4<f32>(99.0, 99.0, 1.0, 0.0);
    var o = vec2<f32>(0.0);
    o = p - vec2<f32>(308.912, 206.124); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec4<f32>(o, 6.0, 5.0); }
    o = p - vec2<f32>(266.071, 279.552); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec4<f32>(o, 6.0, 9.0); }
    o = p - vec2<f32>(270.977, 47.047); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec4<f32>(o, 5.5, 10.0); }
    o = p - vec2<f32>(308.135, 362.308); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec4<f32>(o, 5.0, 11.0); }
    o = p - vec2<f32>(190.000, 387.500); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec4<f32>(o, 8.0, 1.0); }
    o = p - vec2<f32>(38.182, 277.042); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec4<f32>(o, 8.0, 2.0); }
    o = p - vec2<f32>(184.170, 15.097); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec4<f32>(o, 6.0, 3.0); }
    o = p - vec2<f32>(45.912, 140.050); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec4<f32>(o, 3.0, 4.0); }
    o = p - vec2<f32>(344.413, 432.635); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec4<f32>(o, 3.0, 8.0); }
    o = p - vec2<f32>(110.0, 112.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec4<f32>(o, 3.4, 3.0); }
    o = p - vec2<f32>(268.0, 112.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec4<f32>(o, 3.4, 7.0); }
    return b;
}
// the nearest screw: offset to it, its number (the slot's angle)
fn near_screw(p: vec2<f32>) -> vec3<f32> {
    var b = vec3<f32>(99.0, 99.0, 1.0);
    var o = vec2<f32>(0.0);
    o = p - vec2<f32>(206.0, 60.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 0.0); }
    o = p - vec2<f32>(168.0, 60.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 1.0); }
    o = p - vec2<f32>(170.0, 118.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 2.0); }
    o = p - vec2<f32>(206.0, 118.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 3.0); }
    o = p - vec2<f32>(208.0, 404.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 4.0); }
    o = p - vec2<f32>(172.0, 404.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 5.0); }
    o = p - vec2<f32>(172.0, 374.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 6.0); }
    o = p - vec2<f32>(208.0, 374.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 7.0); }
    o = p - vec2<f32>(302.0, 90.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 8.0); }
    o = p - vec2<f32>(281.0, 90.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 9.0); }
    o = p - vec2<f32>(278.0, 320.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 10.0); }
    o = p - vec2<f32>(300.0, 410.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 11.0); }
    o = p - vec2<f32>(279.0, 410.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 12.0); }
    o = p - vec2<f32>(420.0, 278.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 13.0); }
    o = p - vec2<f32>(420.0, 304.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 14.0); }
    o = p - vec2<f32>(440.0, 300.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 15.0); }
    o = p - vec2<f32>(62.0, 278.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 16.0); }
    o = p - vec2<f32>(62.0, 300.0); if (dot(o, o) < dot(b.xy, b.xy)) { b = vec3<f32>(o, 17.0); }
    return b;
}
// a ruby in a gold setting
fn jewel(under: vec3<f32>, o: vec2<f32>, r: f32, e: f32) -> vec3<f32> {
    let l = max(length(o), 0.01);
    let n = o / l;
    let ro = r * 1.75;
    var c = under * (1.0 - 0.55 * soft(length(o - vec2<f32>(1.5, 2.0)) - ro, 2.0));
    let g = (l - r * 1.35) / (r * 0.4);
    c = mix(c, brass(0.55 - 0.65 * g * dot(n, L2) * -1.0 - 0.2 * g * g), aa(l - ro));
    // the stone: dark where the lamp goes in, glowing on the far side
    let t = clamp(0.5 - 0.5 * dot(o, L2) / r, 0.0, 1.0);
    var s = mix(vec3<f32>(0.22, 0.005, 0.035), vec3<f32>(0.86, 0.06, 0.16), t * t * (0.4 + 0.6 * l / r));
    s += vec3<f32>(1.0, 0.75, 0.75) * exp(-dot(o - L2 * r * 0.55, o - L2 * r * 0.55) / (r * r * 0.035)) * 0.8;
    s = mix(s, vec3<f32>(0.03, 0.01, 0.02), aa(l - r * 0.30));
    s = mix(s, vec3<f32>(0.75, 0.75, 0.78), aa(length(o - L2 * 0.3) - r * 0.13));
    s *= 1.0 + 0.8 * min(e, 1.0);
    c += vec3<f32>(0.85, 0.08, 0.16) * e * 0.55 * exp(-max(l - r, 0.0) / (r * 0.9));
    return mix(c, s, aa(l - r));
}
// a blued screw in its sink
fn screw(under: vec3<f32>, o: vec2<f32>, k: f32, r: f32) -> vec3<f32> {
    let l = max(length(o), 0.01);
    let n = o / l;
    var c = mix(under, under * 0.35 + vec3<f32>(0.5, 0.48, 0.45) * max(-dot(n, L2), 0.0) * 0.8, aa(l - r - 1.6));
    let f = fan(n, 4.0);
    var s = mix(vec3<f32>(0.035, 0.07, 0.24), vec3<f32>(0.24, 0.42, 0.95), 0.15 + 0.55 * f + 0.3 * dot(n, L2) * smoothstep(r - 2.0, r - 0.5, l));
    let a = k * 2.4 + 0.5;
    let sl = abs(dot(o, vec2<f32>(sin(a), -cos(a))));
    s = mix(s, vec3<f32>(0.01, 0.015, 0.05), aa(sl - 0.75));
    return mix(c, s, aa(l - r));
}

// the balance: a gold rim on three arms, three weights, the blued hairspring breathing in it. It swings
// through its middle at every beat; what moves fast is smeared as an eye would see it
const AXIS: vec2<f32> = vec2<f32>(0.375, 0.927);     // from the escape wheel to the balance
fn balance(under: vec3<f32>, o: vec2<f32>, w: f32, par: f32) -> vec3<f32> {
    let r = max(length(o), 0.01);
    if (r > 40.0) { return under; }
    let n = o / r;
    let th = -1.15 * par * sin(w);
    let smear = 0.16 * abs(cos(w));
    let a = atan2(o.y, o.x) - th;
    var c = under * (1.0 - 0.55 * soft(abs(length(o - vec2<f32>(3.0, 4.5)) - 24.5) - 2.0, 3.0));
    // the hairspring, wound tighter and looser by the swing
    let turn = fract(r / (3.5 + 0.42 * par * sin(w)) - atan2(o.y, o.x) / TAU);
    c = mix(c, vec3<f32>(0.16, 0.27, 0.62) * (0.75 + 0.8 * fan(n, 3.0)), aa((abs(turn - 0.5) - 0.17) * 3.5) * aa(r - 16.0) * 0.9);
    let k = abs((fract(a / TAU * 3.0 + 0.5) - 0.5) * TAU / 3.0);
    let arm = clamp(0.5 - (k * r - 1.4) / (1.0 + smear * r), 0.0, 1.0) / (1.0 + smear * r * 0.25);
    c = mix(c, brass(0.62 + 0.3 * fan(n, 4.0)), arm * aa(r - 23.5));
    let wt = clamp(0.5 - (k * r - 4.0) / (1.0 + smear * r), 0.0, 1.0) * aa(abs(r - 26.8) - 2.0);
    c = mix(c, brass(0.80 + 0.35 * dot(n, L2)), wt);
    let rp = (r - 24.5) / 2.0;
    c = mix(c, brass(0.62 + 0.40 * dot(n, L2) * rp + 0.30 * fan(n, 6.0)), aa(abs(r - 24.5) - 2.0));
    c = mix(c, steel(0.65 + 0.5 * dot(n, L2)), aa(r - 4.2));
    return mix(c, vec3<f32>(0.75, 0.80, 0.90) * (0.7 + 0.4 * dot(n, L2)), aa(r - 2.2));
}

// everything that stands above the train
fn upper(p: vec2<f32>, below: vec3<f32>) -> vec3<f32> {
    var c = below;
    let d = bridge(p);
    if (d < 24.0) {
        c *= 1.0 - 0.66 * soft(bridge(p - vec2<f32>(8.0, 11.0)), 8.0);
        let wall = bridge(p - vec2<f32>(0.0, 4.0));
        c = mix(c, steel(0.12) * vec3<f32>(0.9, 0.95, 1.1), aa(wall));
        let n = vec2<f32>(bridge(p + vec2<f32>(0.7, 0.0)) - d, bridge(p + vec2<f32>(0.0, 0.7)) - d) / 0.7;
        // Geneva stripes: each a shallow trough, so the lamp runs across it
        let u = fract(dot(p, vec2<f32>(0.80, 0.60)) / 13.0);
        let tr = u * smoothstep(1.0, 0.86, u);
        let sheen = exp(-pow(abs(dot(p - vec2<f32>(170.0, 150.0), vec2<f32>(0.5, 0.866))) / 75.0, 2.0));
        var t = steel(0.34 + 0.11 * tr + 0.16 * sheen) * mix(vec3<f32>(0.96, 0.98, 1.04), vec3<f32>(1.10, 1.0, 0.88), sheen);
        let lb = dot(n, L2);
        let bv = steel(0.42 + 0.78 * lb) + vec3<f32>(0.02, 0.04, 0.09) * max(-lb, 0.0);
        t = mix(t, t * 0.6, soft(abs(d + 3.4) - 0.3, 0.6) * 0.7);
        let gleam = 0.5 + 0.5 * cos(TAU * (dot(p, vec2<f32>(0.35, 0.94)) / 52.0 - fract(f.time * V * 0.2)));
        t = mix(t, bv * (0.66 + 1.0 * gleam * gleam * gleam), aa(-(d + 2.9)));
        c = mix(c, t, aa(d));
    }
    // --- what stands on the bridges
    let bp = wa(6);
    let ap = wa(0);
    let eb = drive(wb(6));
    let ea = drive(wb(0));
    // the ratchet on the barrel's arbor: one click a press
    let ro = p - ap.xy;
    let rl = max(length(ro), 0.01);
    if (rl < 46.0) {
        let wind = wound();
        let ra = fract((atan2(ro.y, ro.x) / TAU) * 36.0 - wind);
        let rd = rl - (23.5 + 3.2 * ra);
        c *= 1.0 - 0.5 * soft(length(ro - vec2<f32>(3.0, 4.0)) - 26.0, 4.0);
        let rf = fan(ro / rl, 8.0);
        var m = steel(0.22 + 0.62 * rf + 0.03 * sin(rl * 1.6));
        m = mix(m, steel(0.55 + 0.6 * dot(ro / rl, L2)), smoothstep(-2.0, -0.4, rd));
        m = mix(m, m * 0.5, aa(abs(rl - 16.0) - 0.6));
        c = mix(c, m, aa(rd));
        c = screw(c, ro, 1.0, 9.0);
        // its click
        let hop = 3.0 * fract(wind + 0.001);
        let piv = vec2<f32>(26.0, -27.0);
        let ck = vec2<f32>(ro.x - piv.x, ro.y - piv.y);
        let nose = vec2<f32>(-19.5, 1.5 - hop);
        var cd = min(taper(ck, vec2<f32>(0.0), nose * 0.6, 5.2, 3.2), taper(ck, nose * 0.6, nose + vec2<f32>(0.0, 4.0), 3.2, 0.9));
        c *= 1.0 - 0.5 * soft(min(length(ck - vec2<f32>(1.5, 2.0)) - 5.5, cd), 2.5) * step(0.0, cd);
        c = mix(c, steel(0.92 + 0.12 * cd - 0.02 * (ck.x + ck.y)), aa(cd));
        c = screw(c, ck, 0.4, 2.8);
    }
    // the wheel on the great arbor, the escape wheel it drives, the fork
    let uo = p - bp.xy;
    if (dot(uo, uo) < 112.0 * 112.0) {
        let g = gear(uo, 40.0, eb.x * 40.0 / bp.z, vec3<f32>(0.0), 1.5);
        c *= 1.0 - 0.5 * soft(length(uo - vec2<f32>(3.0, 4.0)) - 30.0, 4.0);
        let gf = fan(uo / g.r, 8.0);
        var m = steel(0.20 + 0.60 * gf + 0.03 * sin(g.r * 1.5));
        m = mix(m, steel(0.66 + 0.45 * dot(g.n, L2)), smoothstep(-4.4, -3.4, g.d));
        m = mix(m, m * 0.5, aa(abs(g.r - 18.0) - 0.6));
        c = mix(c, m, aa(g.d));
        c = screw(c, uo, 2.0, 9.0);
        // the escape wheel steps (a spring between it and its pinion of 8, which runs on smoothly): 15
        // teeth, two beats a tooth, 150 beats a turn of the great wheel = 2.5 a second
        let x = eb.x * 150.0 / bp.z;
        let beat = fract(x);
        let snap = smoothstep(0.0, 0.30, beat);
        let par = (floor(x) - 2.0 * floor(floor(x) * 0.5)) * 2.0 - 1.0;
        let st = floor(x) + snap;
        let eo = uo - vec2<f32>(-25.0, 26.0);
        let er = max(length(eo), 0.01);
        let en = eo / er;
        let ea2 = atan2(eo.y, eo.x) + fract(st / 30.0) * TAU;
        let tt = fract(ea2 / TAU * 15.0);
        let sp = er * abs(sin((fract(ea2 / TAU * 3.0 + 0.5) - 0.5) * TAU / 3.0)) - 1.1;
        let body = max(er - 12.2, -max(max(er - 9.8, 3.2 - er), -sp));
        let ed = min(body, max(max(er - 16.6, 11.0 - er), (abs(tt - 0.5 + (er - 12.0) * 0.055) - 0.30 + (er - 12.0) * 0.048) * 5.6));
        c *= 1.0 - 0.5 * soft(length(eo - vec2<f32>(2.5, 3.5)) - 14.0, 4.0);
        c = mix(c, brass(0.55 + 0.35 * fan(en, 6.0) + 0.25 * dot(en, L2)), aa(ed));
        // the fork rocks from one ruby pallet to the other
        let ro2 = 0.19 * par * (2.0 * snap - 1.0);
        let fo0 = vec2<f32>(eo.x * AXIS.y - eo.y * AXIS.x, dot(eo, AXIS)) - vec2<f32>(0.0, 23.0);
        let fo = vec2<f32>(fo0.x + ro2 * fo0.y, fo0.y - ro2 * fo0.x);
        let ab = vec2<f32>(abs(fo.x), fo.y);
        var fd = taper(ab, vec2<f32>(0.0), vec2<f32>(9.5, -5.0), 2.6, 1.7);
        fd = min(fd, taper(fo, vec2<f32>(0.0), vec2<f32>(0.0, 15.0), 2.3, 1.2));
        fd = min(fd, taper(ab, vec2<f32>(0.0, 15.0), vec2<f32>(2.8, 18.5), 1.2, 0.8));
        c *= 1.0 - 0.45 * soft(fd - 1.0, 2.5) * step(0.5, fd);
        c = mix(c, steel(0.98 + 0.08 * fd - 0.012 * (fo.x + fo.y)), aa(fd));
        let pd = taper(ab, vec2<f32>(9.8, -5.0), vec2<f32>(8.8, -9.5), 1.7, 1.6);
        c = mix(c, vec3<f32>(0.88, 0.10, 0.20) + 0.25 * aa(pd + 1.3), aa(pd));
        c = mix(c, vec3<f32>(0.80, 0.08, 0.18), aa(length(fo) - 1.5));
        c = balance(c, eo - AXIS * 54.0, 3.14159 * (beat - 0.15), par);
        // the running seconds, on the arbor of the wheel that turns once a minute
        let ha = fract(eb.x / bp.z) * TAU;
        let hd = vec2<f32>(cos(ha), sin(ha));
        let ht = taper(uo, hd * -11.0, hd * 37.0, 2.3, 0.7);
        c *= 1.0 - 0.5 * soft(taper(uo - vec2<f32>(2.0, 3.0), hd * -11.0, hd * 37.0, 2.3, 0.7), 2.0) * step(0.0, ht);
        c = mix(c, brass(0.95 + 0.25 * sign(dot(uo, vec2<f32>(-hd.y, hd.x))) * dot(vec2<f32>(-hd.y, hd.x), L2)), aa(ht));
        c = screw(c, uo, 2.0, 4.6);
    }
    // the fly on the lower cock: two vanes, half a turn a tooth
    let fl = p - vec2<f32>(289.0, 390.0);
    if (dot(fl, fl) < 900.0) {
        let fa = fract(drive(wb(11)).x * 0.5) * TAU;
        let fx = vec2<f32>(cos(fa), sin(fa));
        let fq = vec2<f32>(dot(fl, fx), dot(fl, vec2<f32>(-fx.y, fx.x)));
        let fs = vec2<f32>(abs(fq.x), fq.y * sign(fq.x));
        let vb = abs(vec2<f32>(fs.x - 15.8, fs.y)) - vec2<f32>(5.4, 2.0);
        let vd = length(max(vb, vec2<f32>(0.0))) + min(max(vb.x, vb.y), 0.0) - 1.6;
        let ad = min(vd, max(fs.x - 10.0, abs(fs.y) - 1.1));
        let so = fl - vec2<f32>(3.0, 4.5);
        let sq = vec2<f32>(abs(dot(so, fx)), dot(so, vec2<f32>(-fx.y, fx.x)));
        c *= 1.0 - 0.5 * soft(max(sq.x - 22.0, abs(sq.y) - 3.5), 2.5);
        let face = abs(dot(fx, vec2<f32>(0.8, -0.6)));
        let up = dot(vec2<f32>(-fx.y, fx.x), L2) * sign(fq.y);
        c = mix(c, mix(brass(0.42 + 0.50 * face * face), brass(0.62 + 0.55 * up), smoothstep(-1.7, -0.7, ad)), aa(ad));
        c = screw(c, fl, 2.0, 3.6);
    }
    let sc = near_screw(p);
    if (dot(sc.xy, sc.xy) < 64.0) { c = screw(c, sc.xy, sc.z, 3.6); }
    let jw = near_jewel(p);
    if (dot(jw.xy, jw.xy) < 900.0) { c = jewel(c, jw.xy, jw.z, drive(wb(i32(jw.w))).y); }
    return c;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let p = world(vec2<f32>(id.xy) + 0.5);
    let base = px(i32(id.x), i32(id.y)).rgb;

    // --- far: the plate and the lower wheels
    let w = nearest(p);
    let i1 = i32(w.y);
    let i2 = i32(w.w);
    let a1 = wa(i1);
    var c = plate(p, p - a1.xy, a1.z * MOD * 0.5);
    let lp1 = wa(5);
    let lp2 = wa(9);
    let d1 = length(p - lp1.xy) - 40.0;
    let d2 = length(p - lp2.xy) - 38.0;
    let d3 = length(p - vec2<f32>(378.687, 211.734)) - 30.0;
    let dl1 = drive(wb(5)).x;
    var lc3 = vec4<f32>(lp1.xy, 40.0, (dl1 + lp1.w) * 40.0 / lp1.z);
    if (d2 < d1 && d2 < d3) { lc3 = vec4<f32>(lp2.xy, 38.0, (drive(wb(9)).x + lp2.w) * 38.0 / lp2.z); }
    // the third wheel meshes with the first one's brass
    let third = d3 < d1 && d3 < d2;
    if (third) { lc3 = vec4<f32>(vec2<f32>(378.687, 211.734), 30.0, 0.9959 - dl1 * 40.0 / lp1.z); }
    let lo = p - lc3.xy;
    let so = p - vec2<f32>(4.0, 6.0);
    c *= 1.0 - 0.6 * soft(min(min(length(so - lp1.xy) - 40.0, length(so - lp2.xy) - 38.0), length(so - vec2<f32>(378.687, 211.734)) - 30.0), 6.0);
    if (dot(lo, lo) < 3600.0) {
        let lr = lc3.z;
        let lg = gear(lo, lr, lc3.w, vec3<f32>(5.0, 2.6, 0.0), 2.0);
        let lf = fan(lo / lg.r, 6.0);
        var lc = brass(0.30 + 0.26 * lf);
        lc = mix(lc, brass(0.33 + 0.26 * dot(lg.n, L2)), smoothstep(-1.6, -0.4, lg.d));
        c = mix(c, lc * vec3<f32>(0.80, 0.85, 0.98), aa(lg.d));
        if (third) { c = jewel(c, lo, 3.4, 0.0); }
    }
    // --- the great train
    let b1 = wb(i1);
    let e1 = drive(b1);
    let a2 = wa(i2);
    let e2 = drive(wb(i2));
    let sp1 = spokes(i1);
    let q1 = p - a1.xy;
    let ph1 = a1.w + e1.x;
    let sh = gear(q1 - vec2<f32>(6.0, 8.0), a1.z, ph1, sp1, MOD);
    c *= 1.0 - 0.72 * soft(sh.d, 5.0);
    let wall = gear(q1 - vec2<f32>(0.0, 3.0), a1.z, ph1, sp1, MOD);
    var wc = brass(0.16 + 0.14 * max(-wall.n.y, 0.0));
    if (a1.z > 20.0) { wc = mix(wc, steel(0.07), aa(wall.r - a1.z * MOD * 0.5 + 1.2 * MOD + 6.5)); }
    c = mix(c, wc, aa(wall.d));
    if (w.z < 6.0) {
        let g2 = gear(p - a2.xy, a2.z, a2.w + e2.x, vec3<f32>(0.0), MOD);
        let l2 = dot(g2.n, L2);
        c = mix(c, brass(0.42 + 0.5 * l2 + 0.18 * e2.y) * gild(i2), aa(g2.d));
    }
    let g1 = gear(q1, a1.z, ph1, sp1, MOD);
    var fc = wheel_face(i1, middle(p), q1, g1, a1.z, e1.y, e1.z);
    // the bevel: one polished line where the edge turns to the lamp
    let bev = smoothstep(-2.0, -0.6, g1.d);
    let lb = dot(g1.n, L2);
    let dark = select(0.0, aa(g1.r - a1.z * MOD * 0.5 + 1.2 * MOD + 6.2), a1.z > 20.0);
    let bc = mix(brass(0.40 + 0.75 * lb + 0.32 * e1.y) * gild(i1), steel(0.24 + 0.46 * lb), dark);
    fc = mix(fc, bc, bev * 0.85);
    c = mix(c, fc, aa(g1.d));

    c = upper(p, c);

    // --- the case ring, its gong, the minute track
    let co = p - vec2<f32>(240.0);
    let cr = length(co);
    let cn = co / cr;
    if (cr > 205.0) {
        c *= 1.0 - 0.6 * smoothstep(222.0, 243.0, cr + dot(cn, vec2<f32>(-0.5, -0.8)) * 8.0);
        // the chapter ring turns: 195 teeth inside, driven from under the case; a pin every 19.5 teeth lifts
        // the hammer and lets it fall on the gong (the pins stand for the hammer this turn of the deck shows)
        let rt = drive(vec4<f32>(1.0, 0.0, 1.0, 1.0)).x;
        let pa = atan2(cn.y, cn.x) / TAU;
        let ra = pa - fract(rt / 195.0);
        let story = fract(rt / QUART) ;
        let st = story * 15.0;
        var hum = 0.60 * exp(-st * 0.9) * smoothstep(0.0, 0.05, st);
        var hp = vec2<f32>(99.0);
        var lift = 0.8 * smoothstep(0.70, 0.97, story) * (1.0 - smoothstep(0.988, 1.0, story));
        for (var k = 0; k < 4; k++) {
            let a = f.aux[k];
            if (a.w > 0.5) {
                let t = f.time - a.z;
                lift = max(lift, smoothstep(0.15, 0.62, t) * (1.0 - smoothstep(0.66, 0.74, t)));
                if (t > 0.72) { hum += exp(-(t - 0.72) * 1.5); }
            }
        }
        hum = min(hum, 1.3);
        let gr = 235.0 + 1.5 * hum * sin(f.time * 41.0) * sin(atan2(cn.y, cn.x) * 7.0);
        let gd = abs(cr - gr) - 1.1 - 0.5 * hum;
        c = mix(c, c * 0.4, soft(abs(cr - 231.5) - 1.0, 2.0) * 0.5);
        c = mix(c, mix(vec3<f32>(0.07, 0.12, 0.30), vec3<f32>(0.42, 0.54, 0.86), clamp(0.35 + 0.3 * fan(cn, 6.0) + (cr - gr) * 0.3 * dot(cn, L2) + 0.5 * hum, 0.0, 1.0)), aa(gd));
        let gw = 0.5 + 0.5 * cos(TAU * (pa * 20.0 - fract(rt * 0.2)));
        let from_h = abs(fract(pa - select(-0.4206, -0.3294, abs(f.down.x) > 0.5) + 0.5) - 0.5) * TAU;
        let front = (from_h - st * 1.9) / 0.20;
        c += vec3<f32>(0.75, 0.85, 1.00) * exp(-front * front) * exp(-st * 0.55) * exp(-max(gd, 0.0) * 0.45);
        c += vec3<f32>(0.60, 0.70, 0.82) * gw * gw * gw * gw * aa(gd);
        c += vec3<f32>(0.25, 0.38, 0.85) * hum * 0.22 * exp(-abs(cr - gr) / 5.0);
        // one hammer for each turn, both in the upper left: the diagonal mirrors one onto the other
        hp = vec2<f32>(max(-co.x, -co.y), min(-co.x, -co.y)) - vec2<f32>(222.0, 121.0);
        var rc = steel(0.24 + 0.5 * pow(abs(dot(cn, normalize(vec2<f32>(-0.8, -0.6)))), 12.0));
        let m = fract(ra) * 120.0;
        let tick = (abs(fract(m) - 0.5) - 0.42) * -12.0;
        let five = fract((m - 0.5) / 5.0 + 0.5 + 0.1) ;
        let long = step(abs(five - 0.5 - 0.1), 0.1);
        rc = mix(rc, brass(0.80 + 0.15 * long), aa(tick - 0.7 * long) * aa(abs(cr - 253.0 - 1.5 * long) - 3.5 - 1.5 * long));
        rc += vec3<f32>(0.20, 0.20, 0.20) * dot(cn, L2) * (exp(-pow((cr - 264.0) / 1.0, 2.0)) - exp(-pow((cr - 266.0) / 1.0, 2.0)));
        // its teeth, gold, and the ten pins
        let tx = (abs(fract(ra * 195.0) - 0.5) - 0.25) * 7.9 + (245.0 - cr) * 0.35;
        let td = max(tx, 241.0 - cr);
        c = mix(c, brass(0.50 + 0.45 * dot(cn, -L2) + 0.25 * glint(ra * TAU, 195.0, cn)), aa(td) * aa(cr - 247.5));
        rc = mix(rc, brass(0.46 + 0.40 * dot(cn, -L2) + 0.45 * glint(ra * TAU, 195.0, cn)), aa(cr - 248.5));
        let side = select(0.0, 0.089, abs(f.down.x) > 0.5);
        let pk = (fract(ra * 10.0 + 0.2 + side) - 0.5) / 10.0 * TAU * cr;
        let po = length(vec2<f32>(pk, cr - 259.5));
        rc = mix(rc * (1.0 - 0.5 * soft(po - 2.5, 1.5)), steel(1.0 - 0.10 * po), aa(po - 2.2));
        c = mix(c, rc, aa(245.0 - cr));
        if (dot(hp, hp) < 1600.0) {
            let ha = -0.46 * lift;
            let hq = vec2<f32>(hp.x * cos(ha) - hp.y * sin(ha), hp.x * sin(ha) + hp.y * cos(ha));
            let hd = min(taper(hq, vec2<f32>(0.0), vec2<f32>(-10.0, 17.0), 3.4, 2.0), taper(hq, vec2<f32>(-9.0, 18.0), vec2<f32>(-15.0, 15.5), 3.4, 2.8));
            c *= 1.0 - 0.5 * soft(hd - 1.0, 3.0);
            c = mix(c, brass(0.82 + 0.10 * hd + 0.012 * (hq.x + hq.y)), aa(hd));
            c = screw(c, hp, 3.0, 3.4);
        }
    }

    // the lamp's pool and the cool window
    let lamp = 1.92 - 0.95 * smoothstep(20.0, 360.0, length(p - vec2<f32>(140.0, 110.0)));
    c = c * lamp * mix(vec3<f32>(1.07, 1.0, 0.90), vec3<f32>(0.98, 1.08, 1.30), smoothstep(130.0, 430.0, p.x * 0.7 + p.y * 0.3));
    c = c + vec3<f32>(0.020, 0.018, 0.016) * (lamp - 0.7);
    c = select(c, 1.0 - exp(-(c - 0.6) / 0.4) * 0.4, c > vec3<f32>(0.6));
    // calm under the icons: in the middle of a key the bright things bow their heads
    let calm = middle(p);
    let lu = max(luma(c), 0.001);
    // what turns there keeps its hue and loses its contrast; the still barrel keeps more
    let hush = select(0.86, 0.72, i1 == 0);
    let low = min(lu, 0.20 + (max(lu, 0.20) - 0.20) * 0.14);
    c = mix(c, c * mix(low, 0.115, hush) / lu, calm);
    // and a soft shade round the icon and its label themselves
    let ip = vec2<i32>(id.xy);
    let cv = max(max(max(cover(ip.x - 3, ip.y), cover(ip.x + 3, ip.y)), max(cover(ip.x, ip.y - 3), cover(ip.x, ip.y + 3))), max(max(cover(ip.x - 2, ip.y - 2), cover(ip.x + 2, ip.y - 2)), max(cover(ip.x - 2, ip.y + 2), cover(ip.x + 2, ip.y + 2))));
    let cf = 0.25 * (cover(ip.x - 6, ip.y) + cover(ip.x + 6, ip.y) + cover(ip.x, ip.y - 6) + cover(ip.x, ip.y + 6));
    c *= 1.0 - 0.38 * cv - 0.22 * cf;
    put(id.xy, mix(c, base, keep_bg(base)));
}
