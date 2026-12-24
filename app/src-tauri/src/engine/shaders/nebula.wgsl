// The ringed giant, against its sun. We hang on the night side, close by: the star stands right behind the
// limb, so the air burns in a thin crescent, the rings glow through from behind and the globe throws its
// shadow over the near part of them. Night side: heat glowing through gaps in the cloud, one great storm.
// Space: petrol blue and copper, the accent a rose (the ionised rims of the nebula, the probe's beacon).
// Real geometry: a pinhole camera, a sphere of radius 1 at the origin, a plane of rings through it.
// Light is linear until the last lines. A press (`aux[0..3]`: x, y, start, 1 when on): the jump.
const TAU: f32 = 6.2831853;
const D: f32 = 3.3;                       // the camera's distance, in radii

struct Hit { r: f32, fw: f32, p: vec3<f32>, t: f32 }
struct Wave { q: vec2<f32>, front: f32, after: f32, streak: vec3<f32>, near: f32 }

fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
fn g2(x: f32) -> f32 { return exp(-x * x); }
fn wrap(x: f32, n: f32) -> f32 { return x - n * floor(x / n); }
// a loop's bound the compilers cannot see through, so they do not unroll it (OpenGL took 45 s)
fn upto(n: u32) -> i32 { return i32(min(n, f.size.x)); }
fn upright() -> bool { return abs(f.down.x) > 0.5; }

// --- noise
fn fbm3(p: vec2<f32>) -> f32 {
    let rot = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    let a = rot * p * 2.02 + vec2<f32>(17.3, 9.1);
    let b = rot * a * 2.02 + vec2<f32>(17.3, 9.1);
    return vnoise(p) * 0.55 + vnoise(a) * 0.29 + vnoise(b) * 0.16;
}
fn fbm5(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    let rot = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    let last = upto(6u);
    for (var i = 0; i < last; i++) {
        v += a * vnoise(q);
        q = rot * q * 2.04 + vec2<f32>(17.3, 9.1);
        a *= 0.52;
    }
    return v;
}
fn n3(p: vec3<f32>) -> f32 {
    let z = floor(p.z);
    let t = p.z - z;
    let u = t * t * (3.0 - 2.0 * t);
    return mix(vnoise(p.xy + z * vec2<f32>(37.13, 17.71)), vnoise(p.xy + (z + 1.0) * vec2<f32>(37.13, 17.71)), u);
}
// smooth noise round a circle: x in turns, k cells a turn
fn ringnoise(x: f32, k: f32, row: f32) -> f32 {
    let a = fract(x) * k;
    let i = floor(a);
    let u = a - i;
    return mix(hash(vec2<f32>(i, row)), hash(vec2<f32>(wrap(i + 1.0, k), row)), u * u * (3.0 - 2.0 * u));
}

// --- the picture's own arrangement for each turn: the globe's centre (world square) and radius
fn globe() -> vec3<f32> {
    if (upright()) { return vec3<f32>(294.0, 290.0, 176.0); }
    return vec3<f32>(290.0, 286.0, 181.0);
}
fn pole() -> vec3<f32> {                  // the rings' axis, on our side of the plane
    let roll = select(0.21, 0.66, upright());
    let tilt = select(0.150, 0.170, upright());
    return vec3<f32>(sin(roll) * cos(tilt), -cos(roll) * cos(tilt), -sin(tilt));
}
fn sun(t: f32) -> vec3<f32> {
    let a = -2.07;
    let b = 0.3135 + 0.0050 * sin(t * TAU / 97.0);
    return vec3<f32>(cos(a) * sin(b), sin(a) * sin(b), cos(b));
}
fn ray(p: vec2<f32>, g: vec3<f32>) -> vec3<f32> {
    return normalize(vec3<f32>((p - g.xy) / g.z * (D / sqrt(D * D - 1.0)), D));
}
fn plane(rd: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    let t = D * n.z / dot(rd, n);
    return vec4<f32>(vec3<f32>(0.0, 0.0, -D) + rd * t, t);
}

// --- the rings: how dense at the radius r (x) and how pale the ice there (y); `fw`: the radius a pixel spans
fn band(r: f32, a: f32, b: f32, w: f32) -> f32 { return smoothstep(a - w, a + w, r) * (1.0 - smoothstep(b - w, b + w, r)); }
fn rings(r: f32, fw: f32) -> vec2<f32> {
    let w = max(fw * 0.7, 0.002);
    let f1 = 1.0 - smoothstep(0.25, 0.9, fw * 30.0);
    let f2 = 1.0 - smoothstep(0.25, 0.9, fw * 85.0);
    let f3 = 1.0 - smoothstep(0.25, 0.9, fw * 210.0);
    let a = vnoise(vec2<f32>(r * 11.0, 3.5)) - 0.5;
    let b = (vnoise(vec2<f32>(r * 34.0, 7.5)) - 0.5) * f1;
    let c = (vnoise(vec2<f32>(r * 95.0, 11.5)) - 0.5) * f2;
    let e = (vnoise(vec2<f32>(r * 210.0, 15.5)) - 0.5) * f3 + (vnoise(vec2<f32>(r * 520.0, 19.5)) - 0.5) * (1.0 - smoothstep(0.25, 0.9, fw * 480.0));
    let fine = a * 0.45 + b * 1.25 + c * 1.15 + e * 0.7;
    var d = band(r, 1.235, 1.50, w) * (0.10 + 0.20 * smoothstep(1.25, 1.5, r) + max(fine, -0.3) * 0.45);
    d += band(r, 1.50, 1.855, w) * (0.84 + fine * 0.80);
    d += band(r, 1.875, 1.935, w) * (0.10 + 0.12 * b);
    d += band(r, 1.955, 2.21, w) * (0.62 + fine * 0.80);
    d *= 1.0 - 0.95 * band(r, 1.672, 1.690, w) * (1.0 - smoothstep(0.012, 0.05, fw) * 0.6);
    d *= 1.0 - 0.95 * band(r, 2.128, 2.144, w) * (1.0 - smoothstep(0.012, 0.05, fw) * 0.6);
    d += 0.35 * exp(-abs(r - 2.285) / max(0.006, fw * 0.8)) * min(0.008 / fw, 1.0);
    return vec2<f32>(clamp(d, 0.0, 1.0), sat(0.42 + a * 0.35 + b * 0.95 + c * 1.35 + e * 1.15));
}

// --- stars: one to a cell, kept off the cell's edge, so one look is enough
fn star_tint(h: f32) -> vec3<f32> {
    return mix(mix(vec3<f32>(1.0, 0.62, 0.36), vec3<f32>(1.0, 0.93, 0.84), smoothstep(0.0, 0.35, h)), vec3<f32>(0.62, 0.80, 1.0), smoothstep(0.45, 0.9, h));
}
fn stars(q: vec2<f32>, cell: f32, seed: f32, few: f32, size: f32, t: f32, sharp: f32) -> vec3<f32> {
    let u = q / cell;
    let i = floor(u);
    let id = vec2<f32>(wrap(i.x, 512.0), wrap(i.y, 512.0)) + seed;
    let h = hash(id);
    if (h < few) { return vec3<f32>(0.0); }
    let m = min(2.0 * size / cell, 0.45);
    let c = mix(vec2<f32>(m), vec2<f32>(1.0 - m), vec2<f32>(hash(id + 11.3), hash(id + 27.9)));
    let o = (u - i - c) * cell;
    let mag = pow((h - few) / (1.0 - few), 9.0);
    let r2 = dot(o, o) / (size * size * sharp);
    let tw = 0.80 + 0.20 * sin(t * (0.9 + 2.3 * hash(id + 5.1)) + h * 90.0);
    return star_tint(hash(id + 43.7)) * (0.015 + 0.11 * hash(id + 61.3) * hash(id + 83.9) + 1.9 * mag) * tw * exp(-r2);
}
fn great_stars(q: vec2<f32>, cell: f32, seed: f32, t: f32) -> vec3<f32> {
    let u = q / cell;
    let i = floor(u);
    let id = vec2<f32>(wrap(i.x, 512.0), wrap(i.y, 512.0)) + seed;
    let h = hash(id);
    if (h < 0.66) { return vec3<f32>(0.0); }
    let c = mix(vec2<f32>(0.24), vec2<f32>(0.76), vec2<f32>(hash(id + 11.3), hash(id + 27.9)));
    let o = (u - i - c) * cell;
    let r = length(o);
    let k = (h - 0.66) * 2.94;
    let e = 1.0 - smoothstep(cell * 0.14, cell * 0.235, r);
    let tw = 0.85 + 0.15 * sin(t * (0.7 + k * 1.7) + h * 70.0);
    let s = exp(-abs(o.x) * 1.7) * exp(-abs(o.y) / (2.0 + 3.0 * k)) + exp(-abs(o.y) * 1.7) * exp(-abs(o.x) / (2.0 + 3.0 * k));
    let l = 2.4 * exp(-r * r / 1.1) + 0.05 * exp(-r / 4.0) + s * 0.32 * k;
    return star_tint(hash(id + 43.7)) * l * e * tw * (0.25 + k * k);
}

// --- the nebula, far behind: gas lit from the star's side, dark lanes in front of it, their rims ionised
fn nebula(p: vec2<f32>, star: vec2<f32>, t: f32, calm: f32) -> vec3<f32> {
    let q = p * 0.0125 + vec2<f32>(1.3, 5.4);
    let w = vec2<f32>(fbm3(q * 0.8 + vec2<f32>(2.1, 7.7)), fbm3(q * 0.8 + vec2<f32>(9.2, 1.3))) - 0.5;
    let s = q + w * 0.95;
    // the gas here and a step towards the star; dust: long torn lanes, and fine threads in them
    var v = vec4<f32>(0.0);
    let all = upto(4u);
    for (var i = 0; i < all; i++) {
        let k = vec4<f32>(vec4<i32>(i) == vec4<i32>(0, 1, 2, 3));
        v += k * fbm5(s * (vec2<f32>(1.5) + k.z * vec2<f32>(0.0, 0.8) + k.w * 1.2) + vec2<f32>(4.0, 1.0) + k.y * vec2<f32>(0.07, 0.10) + k.z * vec2<f32>(27.0, 11.0) + k.w * vec2<f32>(3.0, 51.0));
    }
    let n = v.x;
    let lit = v.y;
    let ln = v.z;
    let thread = 1.0 - abs(2.0 * v.w - 1.0);
    let up = select(150.0, 92.0, upright());
    let along = (p.y - up) * 0.93 + (p.x - 240.0) * select(-0.10, 0.22, upright()) + w.y * 120.0;
    let river = exp(-along * along / (78.0 * 78.0));
    let relief = clamp(0.70 + (n - lit) * 6.0, 0.06, 2.2);
    let gas = smoothstep(0.22, 0.90, n + river * 0.20);
    let warm = smoothstep(-0.10, 0.13, w.x * 0.9 + 0.115 - length(p - star) * 0.00105);
    let rose = smoothstep(0.02, 0.15, w.y) * smoothstep(0.35, 0.60, n);
    var c = mix(vec3<f32>(0.010, 0.150, 0.225), vec3<f32>(0.60, 0.200, 0.045), warm);
    c = mix(c, vec3<f32>(0.60, 0.060, 0.125), rose * 0.60);
    c *= gas * gas * relief * (0.05 + 1.30 * river) * 0.62;
    c += vec3<f32>(0.70, 0.42, 0.24) * pow(gas, 6.0) * relief * river * 0.30;
    let dust = smoothstep(0.42, 0.66, ln) + 0.75 * smoothstep(0.80, 0.99, thread) * smoothstep(0.30, 0.55, ln);
    c *= exp(-dust * vec3<f32>(2.3, 3.0, 3.6));
    // an echo of the star's light travels out through the gas
    let echo = 0.5 + 0.5 * sin(TAU * (length(p - star) * 0.0105 + w.x * 1.6 + n * 1.3 - fract(t * 0.21)));
    c *= mix(0.45 + 1.35 * echo * echo, 0.80, calm);
    return c + vec3<f32>(0.0010, 0.0026, 0.0052);
}

// --- the jump
fn jump(p: vec2<f32>) -> Wave {
    var w: Wave;
    w.q = p;
    for (var k = 0; k < upto(4u); k++) {
        let b = f.aux[k];
        let a = f.time - b.z;
        if (b.w < 0.5 || a < 0.0 || a > 3.6) { continue; }
        let o = world(b.xy);
        let v = p - o;
        let r = length(v) + 0.001;
        let run = smoothstep(0.0, 0.40, a) * (1.0 - smoothstep(0.95, 1.7, a));
        let reach = 1.0 - smoothstep(50.0, 175.0, r);
        // the stars themselves are drawn out along the way from the finger
        w.q -= v * (1.0 - 1.0 / (1.0 + 0.9 * run)) * reach;
        w.near = max(w.near, run * reach);
        // fine lines of light, each with its own start, pace and colour
        let ang = fract(atan2(v.y, v.x) / TAU + 0.5);
        for (var j = 0; j < upto(2u); j++) {
            let n = 97.0 + 74.0 * f32(j);
            let x = ang * n;
            let i = floor(x);
            let id = vec2<f32>(i, f32(j) * 7.0 + 3.0 + fract(b.z * 0.37) * 97.0);
            let h = hash(id);
            let h2 = hash(id + 19.7);
            let off = abs(x - i - 0.3 - 0.4 * h2) / n * TAU * r;
            let born = 0.06 + 0.55 * h;
            let u = clamp((a - born) / (0.62 + 0.4 * h2), 0.0, 1.0);
            let head = 12.0 + (70.0 + 100.0 * h2) * u * u * (1.6 - 0.6 * u);
            let tail = mix(12.0, head, 0.12 + 0.55 * h2 + (0.88 - 0.55 * h2) * u * u);
            let lit = smoothstep(tail - 1.0, head, r) * (1.0 - smoothstep(head - 1.0, head + 1.0, r));
            let l = lit * exp(-off * off * mix(7.0, 3.2, h2)) * smoothstep(0.0, 0.12, u) * (1.0 - smoothstep(0.75, 1.0, u)) * smoothstep(0.25, 0.5, h + 0.25);
            let tint = mix(vec3<f32>(0.12, 0.56, 0.95), vec3<f32>(1.0, 0.46, 0.13), smoothstep(0.55, 0.75, hash(id + 3.3)));
            w.streak += mix(tint, vec3<f32>(1.0), 0.75 * smoothstep(head - 7.0, head, r)) * l * (0.35 + 1.5 * h2 * h2);
        }
        // the wave that runs out through whatever is there
        let e = 178.0 * (1.0 - exp(-a * 1.25));
        let fade = (1.0 - smoothstep(1.2, 3.4, a)) * (1.0 - smoothstep(120.0, 185.0, r));
        w.front = max(w.front, g2((r - e) / 9.0) * fade * smoothstep(0.0, 0.15, a));
        w.after = max(w.after, smoothstep(0.0, 14.0, e - r) * exp(-max(e - r, 0.0) / 60.0) * fade);
    }
    return w;
}

// --- a small probe that passes now and then: dish, bus, boom and two blue wings, u its own px (x ahead)
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, w: f32) -> f32 {
    let h = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return clamp(0.5 - (length(p - a - (b - a) * h) - w), 0.0, 1.0);
}
fn probe(col: vec3<f32>, u: vec2<f32>, t: f32) -> vec3<f32> {
    var c = col;
    if (abs(u.y) < 3.0 && u.x < 0.0) {
        c += vec3<f32>(0.16, 0.55, 0.75) * exp(-u.y * u.y / 0.7) * exp((u.x + 5.0) / 16.0) * smoothstep(-4.0, -7.0, u.x) * 0.8;
    }
    if (max(abs(u.x), abs(u.y)) > 17.0) { return c; }
    let wing = max(seg(u, vec2<f32>(-0.6, 4.5), vec2<f32>(-1.8, 12.0), 1.7), seg(u, vec2<f32>(-0.6, -4.5), vec2<f32>(0.6, -12.0), 1.7));
    let cellx = 0.75 + 0.25 * smoothstep(0.1, 0.3, abs(fract(u.y / 2.5) - 0.5));
    c = mix(c, mix(vec3<f32>(0.02, 0.06, 0.13), vec3<f32>(0.16, 0.38, 0.55), smoothstep(-13.0, 6.0, -u.y)) * cellx, wing);
    c = mix(c, vec3<f32>(0.10, 0.07, 0.04), seg(u, vec2<f32>(-0.5, -5.0), vec2<f32>(-0.5, 5.0), 0.4));
    let gold = 0.18 + 0.75 * sat(0.5 - u.y * 0.28 - u.x * 0.1);
    c = mix(c, vec3<f32>(0.95, 0.56, 0.20) * gold, seg(u, vec2<f32>(-3.4, 0.0), vec2<f32>(1.4, 0.0), 1.9));
    let dish = u - vec2<f32>(4.0, 0.0);
    let e = length(dish / vec2<f32>(1.7, 4.0));
    c = mix(c, mix(vec3<f32>(0.10, 0.10, 0.12), vec3<f32>(1.0, 0.92, 0.80), sat(0.45 - u.y * 0.16)), clamp((1.0 - e) * 2.4 + 0.5, 0.0, 1.0));
    c = mix(c, vec3<f32>(0.6), seg(u, vec2<f32>(5.0, 0.0), vec2<f32>(7.0, 0.0), 0.2));
    let blink = pow(0.5 + 0.5 * sin(t * 3.1), 6.0);
    c += vec3<f32>(1.0, 0.18, 0.26) * exp(-dot(u + vec2<f32>(4.5, 0.0), u + vec2<f32>(4.5, 0.0)) / 3.0) * blink * 1.6;
    return c;
}

// the light at one point of the panel, ready for the screen
fn look(pp: vec2<f32>) -> vec3<f32> {
    let p = world(pp);
    let t = wrap(f.time * f.speed, 86400.0);
    let g = globe();
    let N = pole();
    let S = sun(t);
    let w = jump(p);

    // how near the middle of a key: there things are calm
    let kc = vec2<f32>(wrap(pp.x + 10.5, 100.0) - 50.0, wrap(pp.y + 12.0, 99.0) - 49.5);
    let k4 = kc * kc * kc * kc;
    let calm = exp(-(k4.x + k4.y) / 500000.0) * filled(pp);

    // where this pixel looks
    let rd = ray(p, g);
    let o = vec3<f32>(0.0, 0.0, -D);
    let b = -dot(o, rd);
    let miss = length(o + rd * b);
    let q = (p - g.xy) / g.z;
    let ql = length(q);
    let sxy = normalize(S.xy);
    let toward = dot(q / max(ql, 0.001), sxy);
    let inside = clamp((1.0 - ql) * g.z + 0.5, 0.0, 1.0);

    // --- space
    var c = vec3<f32>(0.0);
    let sunpos = g.xy + g.z * S.xy / S.z * sqrt(D * D - 1.0);
    if (inside < 1.0) {
        c = nebula(p, sunpos, t, calm);
        let veil = 1.0 - 0.7 * sat(luma(c) * 9.0);
        let sharp = 1.0 / (1.0 + w.near * 0.5);
        let gain = (1.0 + w.near * 1.6) * (1.0 - 0.72 * calm);
        c += stars(w.q + vec2<f32>(wrap(t * 1.3, 4608.0), 0.0), 9.0, 3.0, 0.38, 0.55, t, sharp) * 0.80 * veil * gain;
        c += stars(w.q + vec2<f32>(wrap(t * 3.2, 7680.0), wrap(t * 0.4, 7680.0)), 15.0, 71.0, 0.45, 0.72, t, sharp) * 1.3 * (0.4 + 0.6 * veil) * gain;
        c += great_stars(w.q + vec2<f32>(wrap(t * 7.0, 30720.0), wrap(t * 0.55, 30720.0)), 60.0, 151.0, t) * gain * (1.0 - 0.8 * w.near);
    }

    // --- the globe
    if (inside > 0.0) {
        let h = b - sqrt(max(1.0 - miss * miss, 0.0));
        let n = normalize(o + rd * h);
        let lat = dot(n, N);
        let e1 = normalize(vec3<f32>(-N.y, N.x, 0.0));
        let e2 = cross(N, e1);
        let spin = fract(t / 480.0) * TAU;
        let cs = vec2<f32>(cos(spin), sin(spin));
        let l0 = vec2<f32>(dot(n, e1), dot(n, e2));
        var u3 = vec3<f32>(l0.x * cs.x + l0.y * cs.y, -l0.x * cs.y + l0.y * cs.x, lat);
        // great storms: the cloud wound up round an eye
        var eye = 0.0;
        for (var k = 0; k < upto(4u); k++) {
            let fk = f32(k);
            let la0 = array<f32, 4>(0.36, -0.20, 0.10, -0.30)[k];
            let lo = fk * 1.72 + 0.35;
            let ax = vec3<f32>(vec2<f32>(cos(lo), sin(lo)) * sqrt(1.0 - la0 * la0), la0);
            let dv = (u3 - ax) * vec3<f32>(1.0, 1.0, 1.7);
            let rr = dot(dv, dv) / (0.040 + 0.016 * fract(fk * 0.63));
            if (rr > 7.0) { continue; }
            let an = 3.1 * exp(-rr * 1.0);
            u3 = u3 * cos(an) + cross(ax, u3) * sin(an) + ax * dot(ax, u3) * (1.0 - cos(an));
            eye = max(eye, exp(-pow(sqrt(rr) - 1.0, 2.0) * 9.0));
        }
        let m = u3.xy;
        let la = u3.z;
        // clouds in belts, torn at their borders
        let rough = n3(vec3<f32>(m * 4.0, la * 11.0));
        let curl = n3(vec3<f32>(m * 10.0 + 7.0, la * 27.0 + rough * 3.0));
        let l2 = la + (rough - 0.5) * 0.075 + (curl - 0.5) * 0.040;
        let belts = vnoise(vec2<f32>(l2 * 9.5, 5.5));
        let thin = vnoise(vec2<f32>(l2 * 34.0, 9.5));
        let wisp = n3(vec3<f32>(m * 11.0 + curl, l2 * 44.0));
        let fleck = n3(vec3<f32>(m * 34.0 + 3.0 + wisp * 1.5, l2 * 70.0));
        let cloud = belts * 0.46 + thin * 0.24 + wisp * 0.18 + fleck * 0.12 - eye * 0.10;
        // the heat of the deep, seen where the cloud is thin: a dull glow, and fine bright seams in it
        let gap = smoothstep(0.455, 0.23, cloud);
        let face = sat(-dot(n, rd));
        let seam = pow(1.0 - abs(2.0 * wisp - 1.0), 5.0) * (0.10 + 2.0 * fleck * fleck) + 0.55 * pow(1.0 - abs(2.0 * fleck - 1.0), 6.0);
        // the heat runs through the seams, round the icons only
        let beat = 0.5 + 0.5 * sin(TAU * (rough * 2.6 + curl * 2.0 + m.x * 1.5 - fract(t * 0.43)));
        let run = mix(0.12 + 2.9 * beat * beat, 0.30, calm);
        let sheen = 0.5 + 0.5 * sin(TAU * (rough * 1.7 + n.x * 1.1 - n.y * 0.7 - fract(t * 0.31)));
        var night = vec3<f32>(0.115, 0.020, 0.0045) * gap * (0.3 + wisp) * face * (0.55 + 0.45 * run);
        night += vec3<f32>(1.05, 0.34, 0.070) * gap * gap * seam * face * smoothstep(0.12, 0.42, face) * 1.35 * run;
        // light from the rings on the cloud tops, starlight on the rest
        let shine = exp(-abs(lat - 0.10) * 3.2) * smoothstep(-0.25, 0.75, dot(normalize(n - N * lat), -normalize(S - N * dot(S, N))) * -1.0 + 0.55);
        night += mix(vec3<f32>(0.0008, 0.0026, 0.0050), vec3<f32>(0.0085, 0.0300, 0.0420), pow(smoothstep(0.36, 0.76, cloud + (wisp - 0.5) * 0.14 + (fleck - 0.5) * 0.12), 1.6)) * (0.25 + 0.75 * face) * mix(0.22 + 2.25 * sheen * sheen, 0.70, calm);
        night += vec3<f32>(0.060, 0.036, 0.018) * (cloud * cloud * 1.6) * shine;
        // sheet lightning, far down in the cloud
        for (var k = 0; k < upto(2u); k++) {
            let tt = t / (3.7 + 1.9 * f32(k)) + f32(k) * 0.37;
            let i = wrap(floor(tt), 997.0) + 13.0 * f32(k);
            let u = fract(tt);
            let at = (vec2<f32>(hash(vec2<f32>(i, 3.0)), hash(vec2<f32>(i, 8.0))) - 0.5) * vec2<f32>(1.5, 1.1);
            let fl = exp(-pow((u - 0.25) / 0.07, 2.0)) + 0.7 * exp(-pow((u - 0.42) / 0.05, 2.0));
            let dd = q - at;
            night += vec3<f32>(0.16, 0.42, 0.60) * fl * exp(-dot(dd, dd) / 0.010) * smoothstep(0.30, 0.75, cloud) * mix(0.75, 0.10, calm);
        }
        // the wave wakes the storms
        night += vec3<f32>(0.12, 0.50, 0.70) * w.front * (0.30 * cloud * cloud * cloud + 1.5 * pow(1.0 - abs(2.0 * fleck - 1.0), 7.0) * (0.2 + wisp)) + night * w.after * 1.6;
        // day: the thin sickle, the rings' shadow ruled over it
        let mu = dot(n, S);
        let toRing = -dot(n, N) / dot(S, N);
        var shade = 1.0;
        if (toRing > 0.0) {
            shade = 1.0 - 0.93 * rings(length(n + S * toRing), 0.006).x;
        }
        let warmth = smoothstep(0.0, 0.17, mu);
        let day = mix(vec3<f32>(0.95, 0.22, 0.04), vec3<f32>(1.0, 0.83, 0.58), warmth) * (0.6 + 0.6 * cloud) * smoothstep(-0.05, 0.16, mu) * 3.2;
        c = mix(c, night + day * shade, inside);
        // air in front of the limb
        let deep = (1.0 - ql) * g.z;
        let arc = exp((toward - 1.0) * 2.7);
        c += vec3<f32>(0.10, 0.34, 0.46) * exp(-deep / 7.0) * (0.035 + 0.42 * arc) * mix(1.0, shade, 0.5) * inside;
        c += vec3<f32>(1.0, 0.40, 0.10) * exp(-deep / 3.0) * arc * arc * 3.6 * mix(1.0, shade, 0.6) * inside * (1.0 + 1.5 * w.front);
    }
    // air above the limb: fire at the bottom, white, then blue
    if (ql > 0.99) {
        let up = max((ql - 1.0) * g.z, 0.0);
        let arc = exp((toward - 1.0) * 2.7);
        let hot = exp((toward - 1.0) * 9.0);
        let out = (1.0 - inside) * (1.0 + 1.5 * w.front);
        c += (vec3<f32>(1.0, 0.72, 0.42) * exp(-up / 1.3) * 3.4 + vec3<f32>(1.0, 0.36, 0.085) * exp(-up / 3.6) * 1.5) * (0.012 + arc * arc) * out;
        c += vec3<f32>(0.16, 0.50, 0.66) * exp(-up / 5.0) * (0.03 + 0.42 * arc) * out;
        c += vec3<f32>(0.55, 0.26, 0.11) * exp(-up / 26.0) * hot * 0.30 * out;
    }

    // --- the star itself, breaking over the edge
    let so = p - sunpos;
    let sr = length(so);
    let seen = smoothstep(-2.5, 3.5, (length(sunpos - g.xy) - g.z));
    let sa = atan2(so.y, so.x);
    let rays = pow(abs(cos(sa * 3.0 + 0.5)), 90.0) + 0.5 * pow(abs(cos(sa * 2.0 - 0.6)), 160.0);
    var star = vec3<f32>(1.0, 0.93, 0.82) * exp(-sr * sr / 9.0) * 5.0 + vec3<f32>(1.0, 0.70, 0.40) * 0.9 * exp(-sr / 7.0);
    star += vec3<f32>(1.0, 0.62, 0.32) * rays * 0.55 * exp(-sr / 17.0) + vec3<f32>(0.9, 0.42, 0.18) * 0.09 * exp(-sr / 42.0);
    c += star * (0.35 + 0.65 * seen) * mix(1.0, 0.55, inside);

    // --- the rings
    let hit = plane(rd, N);
    if (hit.w > 0.0 && hit.w < 40.0) {
        let r = length(hit.xyz);
        if (r > 1.2 && r < 2.45) {
            let hx = plane(ray(p + vec2<f32>(1.0, 0.0), g), N).xyz;
            let hy = plane(ray(p + vec2<f32>(0.0, 1.0), g), N).xyz;
            let fw = max(length(vec2<f32>(length(hx) - r, length(hy) - r)), 0.0008);
            let front = hit.z < 0.0 || inside <= 0.0;
            let e1 = normalize(vec3<f32>(-N.y, N.x, 0.0));
            let e2 = cross(N, e1);
            let turn = atan2(dot(hit.xyz, e2), dot(hit.xyz, e1)) / TAU;
            let prof = rings(r, fw);
            // each ringlet keeps its own pace: clumps stream along it
            let row = r * 46.0;
            let i0 = floor(row);
            // one pace for the whole ringlet: with the pixel's own radius the clumps wind up into noise in an hour
            let pace = 0.0210 * pow(vec2<f32>(1.6 * 46.0) / vec2<f32>(i0 + 0.5, i0 + 1.5), vec2<f32>(1.5));
            let s0 = ringnoise(turn + fract(t * (pace.x + 0.0011 * hash(vec2<f32>(i0, 1.0)))), 46.0, i0);
            let s1 = ringnoise(turn + fract(t * (pace.y + 0.0011 * hash(vec2<f32>(i0 + 1.0, 1.0)))), 46.0, i0 + 1.0);
            let clump = mix(s0, s1, smoothstep(0.2, 0.8, row - i0));
            // the globe's shadow, reddened at its border by the air
            let al = dot(hit.xyz, S);
            let pr = length(hit.xyz - S * al);
            let open = select(smoothstep(0.990, 1.020, pr), 1.0, al > 0.0);
            let blush = select(g2((pr - 1.004) / 0.016), 0.0, al > 0.0);
            // light that comes through: strongest looking towards the star
            let ct = dot(rd, S);
            let through = 0.105 + 1.30 * pow(max(ct, 0.0), 60.0) + 0.30 * pow(max(ct, 0.0), 9.0);
            let ice = mix(vec3<f32>(0.40, 0.135, 0.040), vec3<f32>(1.0, 0.70, 0.38), smoothstep(0.1, 0.8, prof.y));
            let tau = prof.x;
            var lit = ice * (tau * (1.25 - 0.55 * tau)) * through * mix(0.10 + 1.95 * clump, 0.90, calm) * (0.16 + 1.9 * prof.y * prof.y + 0.3 * prof.y) * open;
            lit += vec3<f32>(0.9, 0.24, 0.07) * blush * tau * 0.13 * (0.3 + prof.y);
            lit += mix(vec3<f32>(0.0070, 0.0036, 0.0020), vec3<f32>(0.0200, 0.0500, 0.0620), prof.y * prof.y) * tau * mix(0.25 + 1.6 * clump, 0.92, calm);
            // grains that catch the light, more where the ring is near
            let gr = floor(r * 70.0);
            let gn = 420.0;
            let ga = fract(turn + fract(t * (0.0105 * pow(1.6 * 70.0 / (gr + 0.5), 1.5) + 0.002 * hash(vec2<f32>(gr, 9.0))))) * gn;
            let gi = floor(ga);
            let gh = hash(vec2<f32>(gi, gr + 211.0));
            let across = length(hx - hit.xyz) + length(hy - hit.xyz);
            let gx = (ga - gi - 0.5) / gn * TAU * r / (across * 0.55);
            let gy = (r * 70.0 - gr - 0.5) / 70.0 / fw;
            let grain = exp(-(gx * gx + gy * gy) * 0.9) * tau;
            let wake = w.front * 2.6 + w.after * 1.0;
            lit += vec3<f32>(1.0, 0.86, 0.66) * grain * pow(gh, 90.0) * (0.10 + through) * open * 3.0 * (1.0 - 0.7 * calm);
            lit += mix(vec3<f32>(1.0, 0.62, 0.30), vec3<f32>(0.35, 0.85, 1.0), w.front) * wake * tau * (0.10 + 0.9 * grain * smoothstep(0.35, 0.9, gh) + 0.18 * clump);
            let hide = 1.0 - sat(tau * 1.12) * 0.97;
            if (front) { c = c * hide + lit; } else { c = mix(c * hide + lit, c, inside); }
        }
    }

    // --- moons: small worlds with the same light on them
    for (var k = 0; k < upto(3u); k++) {
        let fk = f32(k);
        let a = TAU * fract(t / (410.0 + 170.0 * fk) + 0.61 + 0.27 * fk);
        let rad = 2.75 + 0.42 * fk;
        let e1 = normalize(vec3<f32>(-N.y, N.x, 0.0));
        let e2 = normalize(cross(N, e1) + N * (0.10 + 0.10 * fk));
        let m = (e1 * cos(a) + e2 * sin(a)) * rad;
        let depth = m.z + D;
        if (depth < 0.8) { continue; }
        let mp = g.xy + g.z * m.xy / depth * sqrt(D * D - 1.0);
        let mr = (0.066 - 0.016 * fk) * g.z * D / depth;
        let v = p - mp;
        if (dot(v, v) > (mr + 2.0) * (mr + 2.0)) { continue; }
        if (m.z > 0.0 && inside > 0.0) { continue; }
        let vl = length(v) / mr;
        let mn = vec3<f32>(v / mr, -sqrt(max(1.0 - vl * vl, 0.0)));
        let light = normalize(vec3<f32>(S.xy * 1.9, S.z * 0.35));
        let rock = 0.55 + 0.75 * fbm3(mn.xy * 4.0 + fk * 9.0);
        let mc = vec3<f32>(1.0, 0.82, 0.62) * rock * smoothstep(-0.05, 0.75, dot(mn, light)) * 0.75 + vec3<f32>(0.010, 0.022, 0.030) * rock;
        c = mix(c, mc, clamp((1.0 - vl) * mr + 0.5, 0.0, 1.0));
    }

    // --- the probe, every 41 s on another way
    let pt = t / 41.0;
    let trip = wrap(floor(pt), 4.0);
    let pu = fract(pt);
    if (pu < 0.42) {
        let s = pu / 0.42;
        var a0 = vec2<f32>(-40.0, 214.0);
        var a1 = vec2<f32>(520.0, 164.0);
        if (trip == 1.0) { a0 = vec2<f32>(520.0, 300.0); a1 = vec2<f32>(-40.0, 210.0); }
        if (trip == 2.0) { a0 = vec2<f32>(90.0, -30.0); a1 = vec2<f32>(400.0, 510.0); }
        if (trip == 3.0) { a0 = vec2<f32>(-40.0, 380.0); a1 = vec2<f32>(520.0, 190.0); }
        let dir = normalize(a1 - a0);
        let at = mix(a0, a1, s) + vec2<f32>(-dir.y, dir.x) * 16.0 * sin(s * 3.14159);
        let v = p - at;
        if (dot(v, v) < 4900.0) {
            c = probe(c, vec2<f32>(dot(v, dir), dot(v, vec2<f32>(-dir.y, dir.x))), t);
        }
    }

    c += w.streak * (1.0 - 0.45 * inside);

    // --- to the screen: under an icon the bright is held down, the dark stays as it is
    let L = luma(c);
    c *= 1.0 / (1.0 + L * mix(0.12, 13.0, calm));
    c = vec3<f32>(1.0) - exp(-c * 1.7);
    c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return mix(c, c * c * (3.0 - 2.0 * c), 0.45);
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    // four looks into every pixel: the finest seams and ringlets stay lines, not dots
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < upto(4u); i++) {
        let k = f32(i);
        sum += look(vec2<f32>(f32(id.x), f32(id.y)) + 0.5 + vec2<f32>((k - 1.5) * 0.25, (fract(k * 0.5 + 0.25) - 0.5) * 0.75 + (floor(k * 0.5) - 0.5) * 0.25));
    }
    let c = sum * 0.25;
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(base, c, clamp(f.strength / 0.6 * 0.97, 0.0, 1.0) * (1.0 - keep_bg(base))));
}
