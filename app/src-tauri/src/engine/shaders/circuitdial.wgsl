// The great fan of the cyber rig from close by, on the round dial: 240 px round (240,136), always upright.
// Far to near: the shaft behind it, one of the robots at work there, the blades, the hub, the shroud, a glass ring
// the coolant runs in (cold on the left, warm on the right), the frame with its four lit screws.
// A press spins it up until the blades melt into the air, as a real fan's do, and one sees who stands behind.
const TAU: f32 = 6.2831853;
const ICE: vec3<f32> = vec3<f32>(0.40, 0.80, 1.0);
const COLD: vec3<f32> = vec3<f32>(0.004, 0.44, 0.74);
const HOT: vec3<f32> = vec3<f32>(0.92, 0.035, 0.36);
const AMBER: vec3<f32> = vec3<f32>(1.0, 0.36, 0.055);
var<private> T: f32;
fn upto(n: i32) -> i32 { return n + i32(f.size.x >> 20u); }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn sq(x: f32) -> f32 { return x * x; }
fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn vn(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let t = p - i;
    let u = t * t * (3.0 - 2.0 * t);
    let qx = fract((vec4<f32>(i.x) + vec4<f32>(0.0, 1.0, 0.0, 1.0)) * 0.1031);
    let qy = fract((vec4<f32>(i.y) + vec4<f32>(0.0, 0.0, 1.0, 1.0)) * 0.1030);
    let k = qx * (qy + 33.33) + qy * (qx + 33.33);
    let h = fract((qx + qy + 2.0 * k) * (qx + k));
    let m = mix(h.xz, h.yw, u.x);
    return mix(m.x, m.y, u.y);
}
fn turn(rate: f32) -> f32 { return TAU * fract(T * rate); }   // an angle, rate in turns a second
fn sd_box(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec2<f32>(r);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}
fn env(d: vec3<f32>) -> vec3<f32> {
    let q = vec4<f32>((d.y - 0.62) / 0.15, d.x / 0.5, (d.x + 0.74) / 0.17, (d.x - 0.74) / 0.17);
    let e = exp(-q * q);
    let s = smoothstep(vec3<f32>(-0.15, 0.0, 0.25), vec3<f32>(0.7, 0.4, 0.9), vec3<f32>(d.y, d.y, -d.y));
    return vec3<f32>(0.008, 0.012, 0.024) + vec3<f32>(0.027, 0.053, 0.106) * s.x + ICE * (e.x * (0.525 + 0.975 * e.y) + 0.10 * s.y)
        + COLD * 1.5 * e.z + HOT * 1.2 * e.w + AMBER * 0.30 * s.z;
}
fn bounce(n: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0, 0.0, 1.0) - 2.0 * n.z * n; }
// the robot of the keys: a solid, x right, y up, z into the picture
var<private> bYaw: vec2<f32>;   // cos, sin of the body's turn
var<private> hYaw: vec2<f32>;   // of the head's, on top of it
var<private> hTip: vec2<f32>;   // of its nod
var<private> haL: vec3<f32>;
var<private> haR: vec3<f32>;
var<private> stp: vec2<f32>;    // the lift of the left and right foot
var<private> rod: vec4<f32>;    // a tool's tip, and whether it is there
var<private> cub: vec4<f32>;    // the cube it carries: place, half its side
fn rot(p: vec2<f32>, a: vec2<f32>) -> vec2<f32> { return vec2<f32>(p.x * a.x - p.y * a.y, p.x * a.y + p.y * a.x); }
fn box3(p: vec3<f32>, h: vec3<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec3<f32>(r);
    return length(max(d, vec3<f32>(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0) - r;
}
fn cap3(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0)) - r;
}
fn body(p0: vec3<f32>) -> vec2<f32> {
    let xz = rot(p0.xz, bYaw);
    let p = vec3<f32>(xz.x, p0.y, xz.y);
    var m = vec2<f32>(box3(p - vec3<f32>(0.0, 0.345, 0.0), vec3<f32>(0.175 - 0.10 * (p.y - 0.345), 0.165, 0.135), 0.12), 1.0);
    // head
    var h = p - vec3<f32>(0.0, 0.60, 0.0);
    let hx = rot(h.xz, hYaw);
    let hy = rot(vec2<f32>(h.y, hx.y), hTip);
    h = vec3<f32>(hx.x, hy.x - 0.135, hy.y);
    let hd = box3(h, vec3<f32>(0.265, 0.185, 0.20), 0.165);
    let vis = max(hd, -max(-hd - 0.035, max(sd_box(h.xy + vec2<f32>(0.0, 0.012), vec2<f32>(0.215, 0.128), 0.105), h.z)));
    if (vis < m.x) { m = vec2<f32>(vis, 1.0); }
    let glass = hd + 0.018;
    if (glass < m.x && h.z < 0.0) { m = vec2<f32>(glass, 3.0); }
    let ear = max(length(vec2<f32>(h.y, h.z)) - 0.085, abs(abs(h.x) - 0.265) - 0.030);
    if (ear < m.x) { m = vec2<f32>(ear, select(6.0, 2.0, abs(length(h.yz) - 0.055) > 0.018)); }
    let stem = cap3(h, vec3<f32>(0.10, 0.17, 0.03), vec3<f32>(0.12, 0.30, 0.04), 0.014);
    if (stem < m.x) { m = vec2<f32>(stem, 2.0); }
    let bulb = length(h - vec3<f32>(0.12, 0.32, 0.04)) - 0.038;
    if (bulb < m.x) { m = vec2<f32>(bulb, 4.0); }
    // arms and boots, mirrored
    let sd = select(-1.0, 1.0, p.x > 0.0);
    let hand = select(haL, haR, p.x > 0.0);
    let arm = cap3(p, vec3<f32>(0.195 * sd, 0.42, 0.0), hand, 0.044);
    if (arm < m.x) { m = vec2<f32>(arm, 1.0); }
    let palm = length(p - hand) - 0.066;
    if (palm < m.x) { m = vec2<f32>(palm, 2.0); }
    let tool = cap3(p, haR, rod.xyz, 0.022);
    if (rod.w > 0.5 && tool < m.x) { m = vec2<f32>(tool, 2.0); }
    let up = select(stp.x, stp.y, p.x > 0.0);
    let boot = box3(p - vec3<f32>(0.095 * sd, 0.065 + up, -0.03), vec3<f32>(0.082, 0.065, 0.125), 0.055);
    if (boot < m.x) { m = vec2<f32>(boot, 2.0); }
    let leg = cap3(p, vec3<f32>(0.09 * sd, 0.09 + up, 0.0), vec3<f32>(0.08 * sd, 0.24, 0.0), 0.05);
    if (leg < m.x) { m = vec2<f32>(leg, 2.0); }
    let cb = box3(p - cub.xyz, vec3<f32>(cub.w), 0.02);
    if (cub.w > 0.01 && cb < m.x) { m = vec2<f32>(cb, 5.0); }
    return m;
}
const NB: f32 = 7.0;
const R: f32 = 90.0;       // the blades' tips
var<private> MID: f32;     // 1 where the content stands
var<private> SPIN: f32;    // blade steps run ahead
var<private> FAST: f32;    // steps a second
var<private> GLOW: f32;    // the lights' answer to a press
var<private> RUSH: f32;    // the coolant's way ahead, in turns
var<private> HOP: f32;
var<private> rA: vec4<f32>; // the robot: its lit colour, how much of the pixel it fills

// --- the robot behind the blades: s its height in pixels, o its feet
fn robot(p: vec2<f32>) {
    let s = 112.0;
    let o = vec2<f32>(27.0, 26.0);
    rA = vec4<f32>(0.0);
    let q0 = (p - o) / s;
    if (abs(q0.x) > 0.56 || q0.y < -1.45 || q0.y > 0.05) { return; }
    let glance = smoothstep(0.35, 0.75, sin(turn(0.037) + 2.0)) - smoothstep(0.35, 0.75, sin(turn(0.053)));
    let up = sat(HOP * 1.5);
    let yaw = 0.0;
    let hy = 0.42 * glance * (1.0 - up);
    let nod = 0.05 + 0.05 * sin(turn(0.19)) - 0.16 * up;
    // he waves at whoever looks in, now and then, and for sure after a press
    let wave = max(smoothstep(0.70, 0.90, sin(turn(0.041) + 4.0)), smoothstep(0.05, 0.5, FAST * 0.15));
    haL = mix(vec3<f32>(-0.265, 0.24, -0.04), vec3<f32>(-0.37 + 0.055 * sin(turn(1.25)), 0.80, -0.05), wave);
    haR = mix(vec3<f32>(0.265, 0.24, -0.04), vec3<f32>(0.36, 0.74, -0.03), up);
    stp = vec2<f32>(0.0);
    cub = vec4<f32>(0.0);
    rod = vec4<f32>(0.0);
    bYaw = vec2<f32>(cos(yaw), -sin(yaw));
    hYaw = vec2<f32>(cos(hy), -sin(hy));
    hTip = vec2<f32>(cos(nod), sin(nod));
    let rd = normalize(vec3<f32>(0.0, -0.22, 1.0));
    for (var j = 0; j < upto(3); j++) {
        let an = f32(j) * TAU / 3.0 + 0.3;
        let q = q0 + 0.33 / s * vec2<f32>(cos(an), sin(an));
        let ro = vec3<f32>(q.x, -q.y - HOP * 0.13 + 0.135, -0.6);
        var t = 0.0;
        var k = 0;
        var hp = ro;
        var part = 0.0;
        var nn = vec3<f32>(0.0);
        for (var i = 0; i < upto(44); i++) {
            var tap = vec3<f32>(0.0);
            if (k > 0) { tap = select(vec3<f32>(-1.0), vec3<f32>(1.0), vec3<bool>(k == 1 || k == 4, k == 2 || k == 4, k == 3 || k == 4)); }
            let m = body(select(ro + rd * t, hp + tap * 0.004, k > 0));
            if (k == 0) {
                if (m.x < 0.003) { k = 1; hp = ro + rd * t; part = m.y; } else { t += m.x * 0.95; }
                if (t > 1.6) { break; }
            } else {
                nn += tap * m.x;
                k += 1;
                if (k > 4) { break; }
            }
        }
        if (k == 0) { continue; }
        let n = normalize(nn);
        var a = vec3<f32>(0.62, 0.66, 0.72);
        var e = vec3<f32>(0.0);
        var g = 0.35;
        a *= 0.40 + 0.60 * smoothstep(0.0, 0.10, abs(hp.y - 0.525));
        if (part == 1.0 && hp.y < 0.51) {
            let ch = vec2<f32>(hp.x, hp.y - 0.39);
            if (abs(hp.x) < 0.17) { a = mix(a, vec3<f32>(0.60, 0.03, 0.22), sat(1.5 - abs(ch.y + 0.10) * 70.0)); }
            e += mix(COLD, ICE, 0.5) * 0.8 * (1.0 - smoothstep(0.024, 0.032, length(ch)));
        }
        if (part == 2.0) { a = vec3<f32>(0.030, 0.036, 0.050); }
        if (part == 3.0) {
            a = vec3<f32>(0.004, 0.007, 0.014);
            g = 0.7;
            let h = vec3<f32>(hp.x, hp.y - 0.60, hp.z);
            let hx = rot(h.xz, hYaw);
            let hv = rot(vec2<f32>(h.y, hx.y), hTip);
            let ey = vec2<f32>(abs(hx.x + 0.03 * glance) - 0.092, hv.x - 0.125);
            let blink = 1.0 - 0.92 * smoothstep(0.990, 0.996, sin(turn(0.151) + 1.0));
            let ed = length(ey / vec2<f32>(0.040, 0.062 * blink * (1.0 + 0.35 * up) + 0.004));
            // scan lines in the eyes, seen from close
            e += vec3<f32>(0.25, 1.0, 1.15) * (1.7 * (1.0 - smoothstep(0.80, 1.05, ed)) * (0.85 + 0.15 * cos(hv.x * 420.0)) + 0.12 * exp(-ed * 0.9));
        }
        if (part == 4.0) { e = AMBER * (1.1 + 0.9 * sin(turn(0.27))); }
        if (part == 6.0) { a = vec3<f32>(0.02); e = COLD * 0.9; }
        var c = a * (vec3<f32>(0.05, 0.07, 0.12) + vec3<f32>(0.75, 0.90, 1.0) * 0.75 * max(dot(n, vec3<f32>(-0.38, 0.72, -0.58)), 0.0));
        c += a * (COLD * 0.55 * max(-n.x - 0.15, 0.0) + HOT * 0.60 * max(n.x - 0.15, 0.0));
        c += env(bounce(n)) * g * (0.15 + a) + e;
        rA += vec4<f32>(c, 1.0);
    }
    rA = vec4<f32>(rA.rgb / max(rA.a, 1.0), rA.a / 3.0);
}

fn scene(q: vec2<f32>) -> vec3<f32> {
    let r = max(length(q), 0.01);
    let er = q / r;
    let th = atan2(q.y, q.x);
    let two = smoothstep(-0.55, 0.55, er.x);                 // the cold side, the warm side
    let hue = mix(COLD, HOT, two);
    var c = vec3<f32>(0.0);
    if (r < R + 3.0) {
        // the shaft: rings of steel going away, a lamp behind every joint
        let z = R / max(r, 14.0);
        let zi = (z - 1.0) * 3.2;
        let zf = fract(zi);
        let seg = fract(th / TAU * 16.0 + 0.5 * floor(zi)) - 0.5;
        let dark = exp(-(z - 1.0) * 0.55);
        c = vec3<f32>(0.012, 0.022, 0.044) * (0.6 + 0.8 * zf) * dark;
        c += (hue * 0.30 + ICE * 0.10) * dark * exp(-zf * 9.0);
        c *= 0.55 + 0.45 * smoothstep(0.0, 0.05, 0.5 - abs(seg));
        c += mix(vec3<f32>(0.01, 0.16, 0.42), ICE * 0.65, exp(-sq(r / 46.0))) * (0.55 + 0.5 * GLOW);
        // who stands there
        c = mix(c * (1.0 - 0.55 * exp(-sq(length((q - vec2<f32>(27.0, -38.0)) / vec2<f32>(52.0, 60.0))))), rA.rgb, rA.a);

        // --- the blades
        let k = r / R;
        let u = (th - turn(0.070) - SPIN * TAU / NB + 0.95 * k) * NB / TAU;
        let wd = 0.66;
        let l = fract(u - 0.5 * wd + 0.5) - 0.5;
        let smear = 0.030 * (0.070 * NB + FAST) + 0.004 * MID;
        let bw = NB / (TAU * max(k, 0.2) * R) * 1.1 + smear;
        let melt = max(smoothstep(0.10, 0.34, smear), 0.04 * MID);              // the blades go, their light stays as a sheen
        let cov = mix(sat((wd * 0.5 - abs(l)) / bw + 0.5), wd, melt);
        let lead = mix(sat(0.5 - l / wd), 0.55, melt);
        let tn = vec2<f32>(-er.y, er.x);
        let tw = mix(0.95, -0.25, lead);
        let bn = normalize(vec3<f32>(tn.x * tw - er.x * 0.20, -tn.y * tw + er.y * 0.20, -1.0));
        var b = env(bounce(bn)) * 0.26 + vec3<f32>(0.004, 0.007, 0.014);
        b += (vec3<f32>(0.020, 0.038, 0.070) + hue * 0.03) * max(dot(bn, vec3<f32>(-0.40, 0.75, -0.52)), 0.0);
        // moulded lines along the blade, a thicker rib at the tip
        let mould = exp(-sq((fract(lead * 5.0) - 0.5) / 0.10)) * smoothstep(0.42, 0.55, k) * (1.0 - smoothstep(0.90, 0.93, k)) * (1.0 - melt);
        b *= 1.0 - 0.38 * mould;
        b += (hue * 0.8 + ICE * 0.15) * (0.55 * pow(k, 12.0) + 0.5 * exp(-sq((k - 0.955) / 0.008)) * (1.0 - melt)) * (0.3 + 0.7 * lead) * (1.0 + GLOW);
        b *= 0.35 + 0.65 * smoothstep(0.0, 0.45, lead);
        b += (ICE * 0.7 + vec3<f32>(0.2)) * 0.80 * smoothstep(0.945, 0.99, lead) * smoothstep(0.40, 0.9, k) * (1.0 - melt);
        // each blade shades what is just behind its edge
        let sh = sat((wd * 0.5 + 0.10 - abs(l + 0.05)) / 0.12) * (1.0 - melt);
        c *= 1.0 - 0.45 * sh;
        c = mix(c, b, cov * mix(0.90, 0.30, melt));
        c *= 0.25 + 0.75 * smoothstep(0.0, 5.0, R - r);

        // --- the hub, turned on a lathe: it spins, its light does not
        let hd = r - 33.0;
        if (hd < 7.0) {
            c *= 1.0 - 0.65 * (1.0 - smoothstep(0.0, 7.0, hd));
            let fl = pow(abs(dot(er, vec2<f32>(-0.55, -0.83))), 8.0);
            let edge = smoothstep(-5.0, -1.0, hd);
            var h = vec3<f32>(0.018, 0.026, 0.044) * (1.0 + 2.8 * fl) * (0.90 + 0.20 * vn(vec2<f32>(r * 1.6, 3.0)));
            h = mix(h, env(bounce(normalize(vec3<f32>(er.x * edge, -er.y * edge, -1.0)))) * 0.8 + vec3<f32>(0.01), edge);
            h *= 1.0 - 0.6 * exp(-sq((r - 24.5) / 0.7));
            h += hue * 0.55 * exp(-sq((r - 22.5) / 0.9));
            c = mix(c, h, aa(hd));
        }
    }
    // --- the shroud
    if (r > R + 0.5) {
        let sr = clamp((r - 93.5) / 3.2, -1.0, 1.0);
        let sn = normalize(vec3<f32>(er.x * sr * 1.3, -er.y * sr * 1.3, -1.0));
        let s1 = vec3<f32>(0.045, 0.058, 0.085) * (0.5 + 0.9 * max(dot(sn, vec3<f32>(-0.40, 0.75, -0.52)), 0.0)) + env(bounce(sn)) * 0.55;
        c = mix(c, s1, sat(r - R - 0.5));
    }
    // --- the frame: dark cast metal, brushed round, ribs, four screws in lit sockets
    if (r > 96.5) {
        let fl = pow(abs(dot(er, vec2<f32>(-0.62, -0.78))), 7.0);
        var m = vec3<f32>(0.026, 0.033, 0.050) * (0.7 + 2.4 * fl) * (0.88 + 0.24 * vn(vec2<f32>(r * 1.7, 8.0)));
        let step1 = clamp((r - 114.0) / 1.6, -1.0, 1.0);
        let en = normalize(vec3<f32>(er.x * (1.0 - abs(step1)) * 0.9, -er.y * (1.0 - abs(step1)) * 0.9, -1.0));
        m += env(bounce(en)) * 0.35 * (1.0 - abs(step1));
        // the outer rim is milled for the fingers
        let kn = abs(fract(th / TAU * 90.0) - 0.5) * 2.0;
        if (r > 115.4) {
            let rn = normalize(vec3<f32>(er.x * 0.7 + tnx(er, kn).x, -er.y * 0.7 + tnx(er, kn).y, -1.0));
            m = vec3<f32>(0.018, 0.024, 0.038) + env(bounce(rn)) * 0.30;
            m *= 0.45 + 0.55 * smoothstep(0.05, 0.60, kn);
        }
        // sockets at the diagonals
        let d4 = abs(q) - vec2<f32>(77.2);
        let l4 = length(d4) * 0.82;
        let hs = mix(COLD * 0.9 + vec3<f32>(0.02, 0.06, 0.05), HOT, step(0.0, q.x));
        m += hs * 0.30 * exp(-max(l4 - 7.5, 0.0) / 4.0) * (0.8 + GLOW);
        m = mix(m, vec3<f32>(0.004), aa(l4 - 7.8));
        m += hs * (1.5 + 1.6 * GLOW) * exp(-sq((l4 - 6.6) / 0.75));
        let sf = aa(l4 - 5.2);
        let so = d4 * sign(q) / 5.2;
        let scn = normalize(vec3<f32>(so.x * 0.75, -so.y * 0.75, -1.0));
        var sc = vec3<f32>(0.20, 0.23, 0.29) * (0.25 + 0.9 * max(dot(scn, vec3<f32>(-0.42, 0.72, -0.55)), 0.0)) + env(bounce(scn)) * 0.5;
        // a hex socket in the head
        let hx = abs(d4 * sign(q)) * 0.82;
        let hex6 = max(hx.x * 0.866 + hx.y * 0.5, hx.y) - 2.1;
        sc = mix(sc, vec3<f32>(0.006, 0.008, 0.014), aa(hex6));
        m = mix(m, sc, sf);
        c = mix(c, m, sat(r - 96.5));
    }
    // --- the glass ring with the coolant in it
    let tw0 = 5.0;
    let td = r - 103.0;
    let tq = td / tw0;
    // it stops at the four sockets: a nickel clamp holds it there
    c *= 1.0 - 0.5 * sat(1.0 - (abs(td) - tw0) / 2.5) * step(tw0, abs(td));
    c += hue * 0.16 * exp(-max(abs(td) - tw0, 0.0) / 5.0) * step(tw0, abs(td)) * (1.0 + GLOW) * (1.0 - 0.6 * MID);
    if (abs(tq) < 1.1) {
        let nz = sqrt(max(1.0 - tq * tq, 0.0));
        let gn = vec3<f32>(er.x * tq, -er.y * tq, -nz);
        // the flow: noise on a circle, so it has no seam; two speeds
        let fa = th - turn(0.052) - RUSH * TAU;
        let fb = th - turn(0.031) - RUSH * TAU;
        let st = vn(vec2<f32>(cos(fa), sin(fa)) * 4.6 + 20.0) * 0.6 + vn(vec2<f32>(cos(fb), sin(fb)) * 9.0 + vec2<f32>(40.0, 20.0 + tq * 0.4)) * 0.4;
        let bore = tq / 0.76;
        let fill = hue + ICE * 0.55 * exp(-sq(er.x / 0.16)) ;
        var g = c * 0.2 + hue * 0.04;
        let core = fill * (0.22 + 2.6 * st * st * st + 1.4 * GLOW) * (0.35 + 0.65 * sqrt(max(1.0 - bore * bore, 0.0))) + vec3<f32>(0.25) * pow(st, 5.0);
        g = mix(g, core, aa((abs(bore) - 1.0) * tw0 * 0.76));
        // bubbles ride along
        let bt = (fract(fa / TAU) * 23.0);
        let bh = hash(vec2<f32>(floor(bt) + 3.0, 8.0));
        let bl = length(vec2<f32>((fract(bt) - 0.5) * TAU / 23.0 * 103.0, td - (bh - 0.5) * 4.0)) / (1.0 + bh);
        g += (hue + vec3<f32>(0.4)) * step(0.45, bh) * (0.35 * exp(-sq((bl - 0.9) / 0.35)) + 0.3 * exp(-bl * bl * 4.0));
        g += env(bounce(gn)) * (0.20 + 0.70 * sq(1.0 - nz));
        g += vec3<f32>(0.85, 0.95, 1.0) * 0.60 * exp(-sq((dot(gn, vec3<f32>(-0.43, 0.70, -0.57)) - 1.0) / 0.05));
        c = mix(c, g, aa(abs(td) - tw0));
    }
    // clamps over the ring at top, bottom and the sides
    let q4 = select(vec2<f32>(q.y, abs(q.x)), vec2<f32>(q.x, abs(q.y)), abs(q.y) > abs(q.x));
    let cl = sd_box(q4 - vec2<f32>(0.0, 103.0), vec2<f32>(6.5, 7.4), 1.6);
    c *= 1.0 - 0.6 * (1.0 - smoothstep(0.0, 2.5, cl)) * step(0.0, cl);
    if (cl < 0.5) {
        let ny = (q4.y - 103.0) / 7.4;
        let kn = (fract(q4.x / 3.25 + 0.5) - 0.5) * 2.0 * step(abs(q4.x), 4.8);
        let side = select(vec2<f32>(sign(q.x), 0.0), vec2<f32>(0.0, sign(q.y)), abs(q.y) > abs(q.x));
        let across = vec2<f32>(side.y, side.x) * 1.0;
        let nn2 = side * ny * 1.1 + abs(across) * kn * 0.6;
        let cn = normalize(vec3<f32>(nn2.x, -nn2.y, -1.0));
        let ms = vec3<f32>(0.10, 0.12, 0.16) * (0.3 + 0.9 * max(dot(cn, vec3<f32>(-0.42, 0.72, -0.55)), 0.0)) + env(bounce(cn)) * 0.80;
        c = mix(c, ms * (1.0 - 0.55 * smoothstep(0.70, 1.0, abs(kn))), aa(cl));
    }
    return c;
}
fn tnx(er: vec2<f32>, kn: f32) -> vec2<f32> { return vec2<f32>(-er.y, -er.x) * (kn - 0.5) * 0.7; }

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let q = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    if (dot(q, q) > 122.0 * 122.0) { put(id.xy, vec3<f32>(0.0)); return; }
    T = f.time;
    MID = 1.0 - smoothstep(-16.0, 12.0, sd_box(q - vec2<f32>(0.0, 9.0), vec2<f32>(83.0, 57.0), 40.0));
    SPIN = 0.0;
    FAST = 0.0;
    GLOW = 0.0;
    RUSH = 0.0;
    HOP = 0.0;
    for (var i = 0; i < upto(4); i++) {
        let a = f.aux[i];
        let t = f.time - a.z - 0.30;                         // the surge comes over from the keys
        if (a.w < 0.5 || t < 0.0 || t > 4.7) { continue; }
        let w = t / 4.7;
        let rest = 1.0 - w;
        // whole steps in the end, so nothing jumps when it is over
        SPIN += 14.0 * (1.0 - rest * rest * rest);
        FAST += 42.0 / 4.7 * rest * rest * smoothstep(0.0, 0.18, t);
        RUSH += 1.0 - rest * rest * rest;
        GLOW += smoothstep(0.0, 0.10, t) * exp(-t * 1.5) * (1.0 - smoothstep(3.6, 4.7, t));
        let j1 = sat((t - 0.15) / 0.50);
        let j2 = sat((t - 0.70) / 0.28);
        HOP += 4.0 * j1 * (1.0 - j1) + 1.2 * j2 * (1.0 - j2);
    }
    FAST = min(FAST, 13.0);
    GLOW = min(GLOW, 1.3);
    HOP = min(HOP, 1.0);
    robot(q);
    var c = vec3<f32>(0.0);
    for (var i = 0; i < upto(4); i++) {
        let a = f32(i) * TAU / 4.0 + 0.46;
        c += min(scene(q + 0.36 * vec2<f32>(cos(a), sin(a))), vec3<f32>(3.0));
    }
    c *= 0.25;
    // calm under the content: what is bright there bows, its colour stays
    let lu = max(dot(c, vec3<f32>(0.25, 0.65, 0.10)), 0.0001);
    let low = min(lu, 0.017 + max(lu - 0.017, 0.0) * 0.15);
    c = mix(c, c * low / lu, MID);
    c = 0.62 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.12));
    c = c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14);
    c = pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(c, base, keep_bg(base)));
}
