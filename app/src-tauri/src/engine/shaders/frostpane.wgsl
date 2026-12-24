// Frost Pane: a winter dusk through frosted panes.
// Two programs. `step` builds the land beyond the glass once (a marched valley, the hut, the trees, the ice that
// mirrors them), one jittered sample a frame, averaged in the scene's own store; after BUILD frames it only keeps it.
// `under` is the living part: weather, light that breathes, the frost on the fifteen panes, and what a finger does to it.
// Everything is placed in the 480 x 480 world square; x 190 lies between two columns lying and upright, so the hut
// stands there and shows a lit wall on either side of the grille's bar.

const TAU: f32 = 6.2831853;
const FOC: f32 = 420.0;
const HORIZ: f32 = 262.0;
const EYE: vec3<f32> = vec3<f32>(0.0, 3.0, 0.0);
const LM: vec3<f32> = vec3<f32>(0.8275, 0.4827, 0.2873);     // towards the moon, for all shading
const LV: vec3<f32> = vec3<f32>(0.780, 0.500, -0.376);       // and for the far peaks, more from the front: their faces show
const HUT: vec3<f32> = vec3<f32>(-4.45, 1.95, 37.0);
const BUILD: f32 = 72.0;
const META: u32 = 43290u;                                    // a cell behind the grille (90, 90): how far the building is
const MOON: vec2<f32> = vec2<f32>(366.0, 121.0);
const FIRE: vec3<f32> = vec3<f32>(1.0, 0.47, 0.13);

fn upto(n: i32) -> i32 { return min(n, i32(f.size.x)); }     // a loop bound the compilers do not unroll
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
fn sq(x: f32) -> f32 { return x * x; }
fn st(a: f32, b: f32) -> f32 { return select(0.0, 1.0, b >= a); }      // `step` is the name of the first program
fn fbm(p: vec2<f32>, oct: i32) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < upto(oct); i++) {
        v += a * vnoise(q);
        q = vec2<f32>(0.8 * q.x + 0.6 * q.y, -0.6 * q.x + 0.8 * q.y) * 2.03 + vec2<f32>(17.3, 9.1);
        a *= 0.5;
    }
    return v;
}
fn ridged(p: vec2<f32>, oct: i32) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    var w = 1.0;
    for (var i = 0; i < upto(oct); i++) {
        let n = 1.0 - abs(vnoise(q) * 2.0 - 1.0);
        v += a * n * n * w;
        w = clamp(n * 1.5, 0.2, 1.0);
        q = vec2<f32>(0.8 * q.x + 0.6 * q.y, -0.6 * q.x + 0.8 * q.y) * 2.07 + vec2<f32>(5.7, 13.9);
        a *= 0.5;
    }
    return v;
}
fn smax(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 - 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) + k * h * (1.0 - h);
}

// the store: 9 + 9 + 8 bits of colour, 3 of how much sky is seen; the top bits keep it an ordinary number
fn pack_c(c: vec3<f32>, sky: f32, r: f32) -> f32 {
    let v = vec4<u32>(clamp(vec4<f32>(c, sky) * vec4<f32>(511.0, 511.0, 255.0, 7.0) + r, vec4<f32>(0.0), vec4<f32>(511.0, 511.0, 255.0, 7.0)));
    return bitcast<f32>(0x40000000u | (v.x << 20u) | (v.y << 11u) | (v.z << 3u) | v.w);
}
fn unpack_c(s: f32) -> vec4<f32> {
    let u = bitcast<u32>(s);
    return vec4<f32>(f32((u >> 20u) & 511u) / 511.0, f32((u >> 11u) & 511u) / 511.0, f32((u >> 3u) & 255u) / 255.0, f32(u & 7u) / 7.0);
}

// ------------------------------------------------------------------ the land (only while it is being built)

fn cone(p: vec2<f32>, c: vec2<f32>, h: f32, r: f32) -> f32 { return h * (1.0 - length(p - c) / r); }
fn high(p: vec2<f32>) -> f32 {
    if (p.y < 74.0) { return 0.0; }
    let q = p + 22.0 * (vec2<f32>(vnoise(p * 0.043), vnoise(p * 0.043 + 7.7)) - 0.5) + 7.0 * (vec2<f32>(vnoise(p * 0.13 + 3.1), vnoise(p * 0.13 + 9.7)) - 0.5);
    var h = cone(q, vec2<f32>(8.0, 150.0), 47.0, 60.0);
    h = max(h, cone(q, vec2<f32>(-58.0, 140.0), 46.0, 56.0));
    h = max(h, cone(q, vec2<f32>(66.0, 138.0), 41.0, 50.0));
    h = max(h, cone(q, vec2<f32>(-31.0, 185.0), 46.0, 60.0));
    h = max(h, cone(q, vec2<f32>(46.0, 190.0), 34.0, 60.0));
    h = max(h, cone(q, vec2<f32>(-3.0, 108.0), 13.0, 30.0));
    h = max(h, 0.0);
    return h * (0.62 + 0.72 * ridged(p * 0.052, 5)) * smoothstep(74.0, 100.0, p.y);
}
fn shore(p: vec2<f32>) -> f32 {
    return length(vec2<f32>((p.x - 0.6) / 13.2, (p.y - 19.6) / 10.4)) - 1.0 + 0.17 * (vnoise(p * 0.17 + 3.0) - 0.5);
}
fn land(p: vec2<f32>) -> f32 {
    let e = shore(p);
    var h = 3.0 * e;
    if (e > 0.0) {
        h = 0.42 * (1.0 - exp(-e * 7.0)) + 1.15 * smoothstep(0.08, 1.2, e) * smoothstep(12.0, 28.0, p.y);
        h += smoothstep(0.0, 0.3, e) * (0.75 * (vnoise(p * vec2<f32>(0.16, 0.22) + 5.0) - 0.42) + 0.20 * (vnoise(p * 0.55 + 11.0) - 0.5));
        h += 0.75 * exp(-sq((p.x + 4.4) / 5.5) - sq((p.y - 38.0) / 5.0)) + 0.055 * max(p.y - 42.0, 0.0);
    }
    return h + high(p);
}

struct Tree { p: vec2<f32>, h: f32, s: f32 }
const TREES: i32 = 46;
fn tree(i: i32) -> Tree {
    let r = f32(i);
    let a = hash(vec2<f32>(r * 1.7 + 3.0, 8.3));
    let b = hash(vec2<f32>(r * 2.3 + 1.0, 21.9));
    let c = hash(vec2<f32>(r * 3.1 + 7.0, 40.7));
    var t: Tree;
    t.s = r;
    // the wood behind, then the big ones at the shore that frame the hut
    let sx = (r + 0.15 + 0.7 * a) / 38.0 * 560.0 - 40.0;
    var z = mix(43.0, 68.0, b);
    let hut = exp(-sq((sx - 192.0) / 34.0));
    z = mix(z, 60.0, st(0.4, hut));
    t.p = vec2<f32>((sx - 240.0) / FOC * z, z);
    t.h = mix(4.4, 8.4, c) * (1.0 - 0.42 * exp(-sq((sx - 275.0) / 42.0)));
    if (i == 38) { t.p = vec2<f32>(-15.1, 27.5); t.h = 7.4; }
    if (i == 39) { t.p = vec2<f32>(-12.6, 33.5); t.h = 6.0; }
    if (i == 40) { t.p = vec2<f32>(-10.4, 35.5); t.h = 6.9; }
    if (i == 41) { t.p = vec2<f32>(15.2, 28.5); t.h = 7.8; }
    if (i == 42) { t.p = vec2<f32>(11.9, 34.0); t.h = 6.2; }
    if (i == 43) { t.p = vec2<f32>(8.6, 36.0); t.h = 5.2; }
    if (i == 44) { t.p = vec2<f32>(13.2, 33.0); t.h = 4.0; }
    if (i == 45) { t.p = vec2<f32>(5.9, 39.0); t.h = 4.6; }
    return t;
}
// a spruce in its own plane (u across, v up, both in heights): x the tier's own height (0 top, 1 hem), y the angle
// round the trunk, z the tier; w > 0 inside
fn boughs(u: f32, v: f32, s: f32) -> vec4<f32> {
    if (v < 0.0 || v > 1.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let up = 1.0 - v;
    let full = 0.215 * pow(up, 0.82) + 0.006;
    let side = select(-1.0, 1.0, u > 0.0);
    let k = 8.0 + floor(hash(vec2<f32>(s, 5.5)) * 3.0);
    let w = pow(up, 0.86) * k - 0.75 * abs(u) / full + 0.22 * side * (hash(vec2<f32>(s, 2.0)) - 0.5) + 0.4;
    let j = floor(w);
    let t = w - j;
    let lean = hash(vec2<f32>(j * 3.7 + side, s)) ;
    let r = full * (0.50 + 0.52 * t) * (0.80 + 0.36 * lean);
    let a = asin(clamp(u / r, -1.0, 1.0));
    let jag = 0.10 * (hash(vec2<f32>(floor(v * 95.0), s + 9.0 + side)) - 0.4);
    return vec4<f32>(t, a, j, (r * (1.0 + jag) - abs(u)));
}
// how much moonlight the trees let through to a point
fn wood_shade(p: vec3<f32>) -> f32 {
    var l = 1.0;
    if (p.z > 80.0) { return l; }
    let dir = LM.xz / 0.876;
    for (var i = 0; i < upto(TREES); i++) {
        let t = tree(i);
        let d = t.p - p.xz;
        let s = dot(d, dir);
        if (s > 0.0 && s < 16.0) {
            let v = (p.y + s * 0.551 - land_low(t.p)) / t.h;
            let w = 0.2 * t.h * (1.0 - v);
            let o = abs(d.x * dir.y - d.y * dir.x);
            if (v < 1.0) { l = min(l, max(smoothstep(-0.10 - 0.03 * s, 0.10 + 0.04 * s, o - w * (0.85 + 0.25 * sin(v * 40.0))), smoothstep(9.0, 16.0, s))); }
        }
    }
    return l;
}
fn land_low(p: vec2<f32>) -> f32 { return 0.42 + 0.95 + 0.055 * max(p.y - 42.0, 0.0) + 0.3 * smoothstep(33.0, 42.0, p.y); }

// the hut, in its own axes: x along the ridge, z out of the back wall
fn to_hut(p: vec3<f32>) -> vec3<f32> {
    let q = p - HUT;
    return vec3<f32>(0.848 * q.x + 0.530 * q.z, q.y, -0.530 * q.x + 0.848 * q.z);
}
fn box3(p: vec3<f32>, h: vec3<f32>) -> f32 {
    let d = abs(p) - h;
    return length(max(d, vec3<f32>(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0);
}
fn hut(p: vec3<f32>) -> vec2<f32> {
    let az = abs(p.z);
    let roof = (p.y - 3.45 + az * 0.66) * 0.834;
    let round_log = 0.055 * abs(sin(p.y * 10.5));
    var d = smax(max(abs(p.x) - 2.5, az - 1.75), roof + 0.1, 0.03) - round_log;
    // log ends crossing at the corners
    d = min(d, max(box3(vec3<f32>(abs(p.x) - 2.35, p.y - 1.0, az - 1.75), vec3<f32>(0.10, 1.05, 0.30)), 0.0) + 0.05 - round_log);
    var m = 1.0;
    let timber = max(max(abs(roof + 0.02) - 0.07, abs(p.x) - 3.02), az - 2.42);
    if (timber < d) { d = timber; m = 2.0; }
    let sag = 0.07 * (vnoise(p.xz * 1.7 + 4.0) - 0.5) + 0.05 * sin(p.x * 2.3);
    let snow = smax(smax(abs(roof - 0.26) - 0.20 - sag, abs(p.x) - 3.05, 0.22), az - 2.50 - sag, 0.22);
    if (snow < d) { d = snow; m = 3.0; }
    let ch = box3(p - vec3<f32>(1.15, 3.55, 0.45), vec3<f32>(0.27, 0.85, 0.27));
    if (ch < d) { d = ch; m = 4.0; }
    let cap = length((p - vec3<f32>(1.15, 4.45, 0.45)) * vec3<f32>(1.0, 1.7, 1.0)) - 0.37;
    if (cap * 0.6 < d) { d = cap * 0.6; m = 3.0; }
    // icicles along the eaves
    let c = floor(p.x / 0.24);
    let il = 0.12 + 0.42 * hash(vec2<f32>(c, 3.0)) * st(abs(p.x), 2.9);
    let iy = 1.80 - p.y;
    let ice = max(length(vec2<f32>(p.x - (c + 0.5) * 0.24, az - 2.40)) - 0.055 * (1.0 - iy / il), max(-iy, iy - il));
    if (ice * 0.7 < d) { d = ice * 0.7; m = 5.0; }
    return vec2<f32>(d, m);
}
// a lit window's own face: x, y from its middle, half its size
fn pane_light(q: vec2<f32>, h: vec2<f32>) -> vec4<f32> {
    let a = abs(q) - h;
    let m = max(a.x, a.y);
    if (m > 0.13) { return vec4<f32>(0.0); }
    let bar = min(min(abs(q.x), abs(q.y + 0.10)), -m);
    let frame = 1.0 - st(0.045, bar);
    var g = mix(vec3<f32>(1.0, 0.40, 0.09), vec3<f32>(1.0, 0.72, 0.30), exp(-dot(q - vec2<f32>(0.08, -0.22), q - vec2<f32>(0.08, -0.22)) * 5.0)) * 2.5;
    g *= 1.0 - 0.55 * smoothstep(0.25, 0.42, abs(q.x) + 0.35 * max(q.y, 0.0));     // curtains
    if (m > 0.0) { return vec4<f32>(0.16, 0.10, 0.07, 0.4); }
    return vec4<f32>(mix(g, vec3<f32>(0.20, 0.07, 0.02), frame), 1.0);
}

// the snow lanterns on the ice (a heap of snowballs with a candle in it): where, and how large
fn lamp(i: i32) -> vec4<f32> {
    if (i == 0) { return vec4<f32>(-9.35, 0.0, 17.0, 1.0); }
    if (i == 1) { return vec4<f32>(-4.45, 0.0, 14.3, 1.0); }
    if (i == 2) { return vec4<f32>(1.32, 0.0, 19.5, 1.0); }
    if (i == 3) { return vec4<f32>(4.02, 0.0, 13.2, 1.0); }
    if (i == 4) { return vec4<f32>(8.55, 0.0, 15.8, 1.0); }
    return vec4<f32>(-1.10, 0.37, 6.8, 0.74);
}
// the warm light at a point with this normal: the hut's windows and the lanterns
fn warm(p: vec3<f32>, n: vec3<f32>, r: f32) -> vec3<f32> {
    var e = 0.0;
    let a = HUT + vec3<f32>(0.35 + r * 1.4, 1.15, -2.75);
    var d = a - p;
    var q = dot(d, d);
    e += 15.0 * max(dot(n, d) / sqrt(q) + 0.12, 0.0) * max(d.z / sqrt(q) * 0.85 - d.x / sqrt(q) * 0.35 + 0.12, 0.0) / (q + 0.8);
    d = HUT + vec3<f32>(-3.4, 1.25, -1.4 + r * 0.5) - p;
    q = dot(d, d);
    e += 8.0 * max(dot(n, d) / sqrt(q) + 0.12, 0.0) * max(d.x / sqrt(q) + 0.35, 0.0) / (q + 0.6);
    for (var i = 0; i < upto(6); i++) {
        d = lamp(i).xyz + vec3<f32>(0.0, 0.30, 0.0) - p;
        q = dot(d, d);
        e += 0.34 * (0.25 + max(dot(n, d) / sqrt(q), 0.0)) / (q + 0.22);
    }
    return FIRE * e;
}

fn heaven(rd: vec3<f32>) -> vec3<f32> {
    let y = max(rd.y, 0.0) / max(rd.z, 0.2);
    let x = rd.x / max(rd.z, 0.2);
    var c = mix(vec3<f32>(0.050, 0.095, 0.200), vec3<f32>(0.011, 0.020, 0.062), smoothstep(0.02, 0.42, y));
    c = mix(c, vec3<f32>(0.005, 0.008, 0.028), smoothstep(0.35, 0.68, y));
    // what is left of the day, low on the left
    let day = exp(-sq((x + 0.24) / 0.30));
    c += vec3<f32>(0.34, 0.105, 0.075) * day * exp(-y / 0.075) + vec3<f32>(0.085, 0.030, 0.080) * exp(-sq((x + 0.2) / 0.5)) * exp(-y / 0.16);
    // the moon and the light around it
    let m = vec2<f32>(x - (MOON.x - 240.0) / FOC, y - (HORIZ - MOON.y) / FOC) * FOC;
    let d = length(m);
    c += vec3<f32>(0.10, 0.17, 0.30) * (0.62 * exp(-d / 20.0) + 0.30 * exp(-d / 85.0));
    c += vec3<f32>(0.040, 0.060, 0.095) * exp(-sq((d - 88.0) / 5.0)) * 0.55;
    if (d < 13.5) {
        let b = m / 13.5;
        let z = sqrt(max(1.0 - dot(b, b), 0.0));
        var g = 0.80 + 0.20 * z;
        let sea = fbm(b * 1.25 + vec2<f32>(4.1, 1.7), 4);
        g *= 1.0 - 0.50 * smoothstep(0.44, 0.60, sea) * smoothstep(1.0, 0.7, length(b + vec2<f32>(0.10, -0.08)));
        g += 0.25 * exp(-dot(b - vec2<f32>(0.12, -0.62), b - vec2<f32>(0.12, -0.62)) * 40.0);
        g *= 0.35 + 0.65 * smoothstep(-0.62, 0.05, b.x * 0.8 + b.y * 0.25 + z * 0.55);
        c = mix(c, vec3<f32>(0.95, 0.93, 0.80) * g * 1.15, smoothstep(13.5, 12.9, d));
    }
    return c;
}

// one ray through the land; w: how much of it saw the sky. Each thing is asked for its shape in ONE place, in a loop
// that marches, closes in and then feels for the slope: DirectX copies a function into every place that calls it.
fn trace(ro0: vec3<f32>, rd0: vec3<f32>, rnd: vec4<f32>) -> vec4<f32> {
    var ro = ro0;
    var rd = rd0;
    var thr = vec3<f32>(1.0);
    var col = vec3<f32>(0.0);
    var sky = 0.0;
    for (var b = 0; b < upto(2); b++) {
        // --- the ground: 0 marching, 1 closing in, 2 the slope, 3 is the moon hidden behind a ridge
        var t = select(0.02, 3.5, b == 0);
        var last = t;
        var ph = 0;
        var k = 0;
        var hit = 0.0;                              // 1 snow or rock, 2 ice, 3 tree, 4 lantern, 5.. the hut's parts
        var h3 = vec3<f32>(0.0);
        var gp = vec3<f32>(0.0);
        var moon = 1.0;
        var s = 0.0;
        var eps = 0.0;
        for (var i = 0; i < upto(230); i++) {
            var q = ro + rd * t;
            if (ph == 1) { q = ro + rd * (0.5 * (last + t)); }
            if (ph == 2) { q = gp + vec3<f32>(select(0.0, eps, k == 1), 0.0, select(0.0, eps, k == 2)); }
            if (ph == 3) { q = gp + (LV + 0.03 * (rnd.xyz - 0.5)) * s; }
            let g = land(q.xz);
            if (ph == 0) {
                let gap = q.y - max(g, 0.0);
                if (gap < 0.0012 * t) { hit = 1.0; ph = 1; if (b == 1) { k = 3; } continue; }
                last = t;
                t += clamp(gap * 0.45, 0.010 * t + 0.01, 6.0);
                if (t > 290.0 || q.y > 58.0) { break; }
            } else if (ph == 1) {
                if (q.y < max(g, 0.0)) { t = 0.5 * (last + t); } else { last = 0.5 * (last + t); }
                k += 1;
                if (k > 6) {
                    ph = 2; k = 0;
                    if (g < 0.0 && rd.y < 0.0) { t = -ro.y / rd.y; hit = 2.0; break; }
                    gp = ro + rd * t;
                    eps = 0.02 + 0.0035 * t;
                }
            } else if (ph == 2) {
                if (k == 0) { h3.x = g; } else if (k == 1) { h3.y = g; } else { h3.z = g; ph = 3; s = 0.02 * t + 0.1; }
                k += 1;
            } else {
                moon = min(moon, clamp(0.5 + 9.0 * (q.y - g) / s, 0.0, 1.0));
                s *= 1.32;
                if (moon < 0.01 || q.y > 58.0) { break; }
            }
        }
        if (hit < 0.5) { t = 1e4; }
        var n = normalize(vec3<f32>(h3.x - h3.y, eps + 0.00001, h3.x - h3.z));
        // --- the hut: the same way, 0 marching, 1 the slope
        let hc = HUT + vec3<f32>(0.0, 2.1, 0.0) - ro;
        let near = dot(hc, rd);
        if (dot(hc, hc) - near * near < 17.0 && near > 0.0) {
            s = near - 4.3;
            ph = 0;
            var g = vec3<f32>(0.0);
            var e = vec3<f32>(0.0);
            for (var i = 0; i < upto(64); i++) {
                let q = hut(to_hut(ro + rd * s) + e * 0.02);
                if (ph == 0) {
                    if (q.x < 0.006) {
                        if (s > t) { break; }
                        t = s; hit = 4.0 + q.y; ph = 1; moon = 1.0;
                    } else {
                        s += max(q.x * 0.8, 0.006);
                        if (s > near + 4.3) { break; }
                        continue;
                    }
                } else {
                    g += e * q.x;
                    ph += 1;
                    if (ph > 4) { n = normalize(vec3<f32>(0.848 * g.x - 0.530 * g.z, g.y, 0.530 * g.x + 0.848 * g.z)); break; }
                }
                e = vec3<f32>(f32(((ph + 2) >> 1u) & 1), f32(((ph - 1) >> 1u) & 1), f32((ph - 1) & 1)) * 2.0 - 1.0;
            }
        }
        // --- the trees, and the moonlight they take from what stands behind them
        var tb = vec4<f32>(0.0);
        var tw = Tree(vec2<f32>(0.0), 1.0, 0.0);
        for (var i = 0; i < upto(TREES); i++) {
            let kt = tree(i);
            s = (kt.p.y - ro.z) / rd.z;
            if (s > 0.0 && s < t) {
                let p = ro + rd * s;
                let u = (p.x - kt.p.x) / kt.h;
                if (abs(u) < 0.27) {
                    let g = boughs(u, (p.y - land_low(kt.p) + 0.25) / kt.h, kt.s);
                    if (g.w > 0.0) { t = s; hit = 3.0; tb = vec4<f32>(g.xyz, u); tw = kt; moon = 1.0; }
                }
            }
        }
        var ln = vec3<f32>(0.0);
        for (var i = 0; i < upto(6); i++) {
            let kl = lamp(i);
            s = (kl.z - ro.z) / rd.z;
            if (s > 0.0 && s < t) {
                let q = (ro + rd * s - kl.xyz).xy / (0.108 * kl.w);
                let row = floor(q.y / 1.62);
                if (abs(q.x) < 5.0 && row >= 0.0 && row < 4.0) {
                    let m = 3.0 - row;                                      // balls in this row, less one
                    let bx = 2.0 * clamp(round(q.x * 0.5 + m * 0.5), 0.0, m) - m;
                    let o = vec2<f32>(q.x - bx, q.y - row * 1.62 - 0.85);
                    let e = 1.0 - dot(o, o);
                    if (e > 0.0) { t = s; hit = 4.0; ln = vec3<f32>(o.x, o.y, -sqrt(e)); tw.s = row; moon = 1.0; }
                    else if (abs(q.x) < m + 0.3) { t = s; hit = 4.0; ln = vec3<f32>(0.0); moon = 1.0; }
                }
            }
        }
        // dry grass that stands out of the snow at the near shore, bent under what lies on it
        var blade = vec2<f32>(0.0);
        for (var i = 0; i < upto(26); i++) {
            let r = f32(i);
            let far = i < 13;
            let h1 = hash(vec2<f32>(r, 71.0));
            let gz = select(6.9, 11.3, far) + 0.3 * h1;
            s = (gz - ro.z) / rd.z;
            if (s > 0.0 && s < t && b == 0) {
                let q = ro + rd * s;
                let hh = (0.42 + 0.55 * hash(vec2<f32>(r, 5.0))) * select(1.0, 0.95, far);
                let y = (q.y - select(0.12, 0.0, far)) / hh;
                let bend = (hash(vec2<f32>(r, 33.0)) - 0.42) * 0.62 * hh;
                let gx = select(1.72, -0.70, far) + select(0.34, 0.24, far) * (h1 - 0.5) + bend * (0.35 * y + y * y);
                let thick = select(0.0055, 0.0075, far) * (1.25 - y) + select(0.0, select(0.020, 0.026, far) * smoothstep(0.62, 0.74, y) * smoothstep(1.02, 0.86, y), h1 > 0.35);
                if (y > 0.0 && y < 1.0 && abs(q.x - gx) < thick) { t = s; hit = 3.8; blade = vec2<f32>(y, (q.x - gx) / thick); moon = 1.0; }
            }
        }
        if (hit < 0.5) {
            col += thr * heaven(rd);
            if (b == 0) { sky = 1.0; }
            break;
        }
        // --- what it is made of: the colour of its skin, its own light, how open it lies, how much fire reaches it
        let p = ro + rd * t;
        var skin = vec3<f32>(0.92);
        var own = vec3<f32>(0.0);
        var open = 1.0;
        var fire = 1.0;
        var mirror = 0.0;
        var lift = vec3<f32>(0.0);
        if (hit < 1.5) {
            if (p.z > 76.0) {
                let bare = smoothstep(0.58, 0.40, n.y + 0.18 * (vnoise(p.xz * 0.4) + 0.5 * vnoise(p.xz * 1.1) - 0.7));
                skin = mix(vec3<f32>(0.95), vec3<f32>(0.17, 0.17, 0.20), bare);
            }
            // a hamlet far down the valley, its lights only
            let vc = floor(p.xz / vec2<f32>(1.5, 3.0));
            if (b == 0 && p.z > 58.0 && p.z < 84.0 && abs(p.x - 29.0) < 15.0 && hash(vc + 3.0) > 0.72) {
                let vo = (p.xz / vec2<f32>(1.5, 3.0) - vc - 0.5) * vec2<f32>(1.5, 0.9);
                own = vec3<f32>(1.0, 0.52, 0.16) * (1.6 * exp(-dot(vo, vo) / 0.035) + 0.16 * exp(-length(vo) / 0.35)) * (0.5 + hash(vc + 8.0));
            }
        } else if (hit < 2.5) {
            // black ice: snow blown into streaks, cracks, the marks of skates; what stands above it, mirrored
            let q = p.xz;
            let n1 = vnoise(q * 0.36 + 31.0);
            let n2 = vnoise(q * vec2<f32>(0.75, 1.3) + 9.0);
            let blown = vec2<f32>(q.x * 0.17 + q.y * 0.05, q.y * 0.42) + 2.0;
            let drift = smoothstep(0.52, 0.74, 0.6 * vnoise(blown) + 0.27 * vnoise(blown * 2.3 + 5.0) + 0.13 * n2);
            let edge = smoothstep(-0.09, 0.0, shore(q) + 0.04 * (n2 - 0.3));
            let wid = 0.0035 + 0.0006 * t;
            let crack = max(exp(-sq((vnoise(q * 0.38 + 0.9 * n1) - 0.5) / wid)), 0.55 * exp(-sq((vnoise(q * 0.7 + 0.8 * n2 + 57.0) - 0.5) / wid / 1.3)));
            let k1 = length((q - vec2<f32>(2.3, 16.6)) * vec2<f32>(0.75, 1.0));
            let k2 = length((q - vec2<f32>(-3.6, 19.0)) * vec2<f32>(0.8, 1.0));
            let ws = 0.012 + 0.0016 * t;
            let skate = exp(-sq((k1 - 2.2) / ws)) + exp(-sq((k1 - 2.36 - 0.12 * sin(q.x)) / ws)) + exp(-sq((k2 - 2.9) / ws)) + 0.7 * exp(-sq((k2 - 1.7 + 0.1 * q.x) / ws));
            let rime = clamp(max(drift * 0.80, edge) + 0.42 * crack + 0.30 * skate * smoothstep(0.35, 0.55, n1), 0.0, 1.0);
            n = normalize(vec3<f32>(0.25 * (n1 - 0.5), 1.0, 0.25 * (n2 - 0.5)));
            skin = vec3<f32>(mix(0.05, 0.66, rime));
            own = vec3<f32>(0.004, 0.012, 0.022) * (1.0 - rime);
            mirror = 1.0 - 0.90 * rime;
        } else if (hit > 3.7 && hit < 3.9) {
            n = normalize(vec3<f32>(blade.y, 0.35, -0.6));
            skin = mix(vec3<f32>(0.42, 0.29, 0.15), vec3<f32>(0.9), smoothstep(0.60, 0.75, blade.x) * st(-0.2, blade.y));
        } else if (hit < 3.5) {
            // a snow-laden spruce: each tier a skirt of boughs, snow on their backs, dark under the hem
            let bi = tb.y * 3.0 + 0.5 * hash(vec2<f32>(tb.z, tw.s));
            let bough = fract(bi) - 0.5;
            let id = hash(vec2<f32>(floor(bi) + 7.0 * tb.z, tw.s));
            let load = smoothstep(0.92 - 0.34 * id, 0.64 - 0.34 * id, tb.x + 1.7 * bough * bough + 0.22 * (vnoise(p.xy * 4.0 + tw.s) - 0.5)) * smoothstep(0.02, 0.16, tb.x);
            n = normalize(vec3<f32>(sin(tb.y) + 1.2 * bough, 0.50 + 0.4 * load - 0.5 * tb.x, -0.75 * cos(tb.y)));
            open = mix(1.0, 0.25, smoothstep(0.60, 1.0, tb.x)) * (0.35 + 0.65 * smoothstep(0.0, 0.22, tb.x));
            skin = mix(vec3<f32>(0.060, 0.115, 0.100), vec3<f32>(0.90), load);
            lift = vec3<f32>(LM.x, 0.0, LM.z) * 0.24 * tw.h;
        } else if (hit < 4.5) {
            // snowballs; the candle shines out between them and a little through them
            fire = 0.05;
            if (dot(ln, ln) < 0.1) { own = vec3<f32>(1.0, 0.50, 0.13) * 2.2; skin = vec3<f32>(0.0); }
            else { n = normalize(ln + 0.5 * (vec3<f32>(vnoise(p.xy * 26.0), vnoise(p.xy * 26.0 + 9.0), 0.5) - 0.5)); own = vec3<f32>(1.0, 0.34, 0.07) * (0.060 + 0.75 * pow(1.0 + ln.z, 2.6) + 0.10 * max(-ln.y, 0.0)) * (1.0 - 0.18 * tw.s); }
        } else {
            let q = to_hut(p);
            lift = LM * 0.5;
            if (hit < 5.5) {
                let front = q.z < -1.6 && abs(q.x) < 2.45;
                let grain = 0.7 + 0.5 * vnoise(vec2<f32>((q.x + q.z) * 1.5, floor(q.y * 3.34) * 5.0 + q.y * 2.0));
                skin = vec3<f32>(0.34, 0.20, 0.12) * grain * (0.45 + 0.55 * abs(sin(q.y * 10.5)));
                own = vec3<f32>(0.10, 0.035, 0.010) * smoothstep(0.3, 1.8, q.y) * select(0.4, 1.0, front) * grain;
                // its windows: two in the long wall, one in the gable and a small one under the ridge
                var wq = q.xy - vec2<f32>(select(-1.55, 1.42, q.x > 0.0), 1.12);
                var wh = vec2<f32>(0.44, 0.44);
                if (!front) { wq = q.zy - vec2<f32>(-0.05, select(1.12, 2.42, q.y > 1.9)); wh = select(vec2<f32>(0.50, 0.46), vec2<f32>(0.20, 0.22), q.y > 1.9); }
                if (front || q.x < -2.3) {
                    let w = pane_light(wq, wh);
                    if (w.w > 0.9) { own = w.rgb; skin = vec3<f32>(0.0); } else if (w.w > 0.1) { skin = w.rgb * 3.0; }
                    let dr = abs(q.xy - vec2<f32>(-0.10, 0.85)) - vec2<f32>(0.42, 0.88);
                    if (front && max(dr.x, dr.y) < 0.0) { skin = vec3<f32>(0.30, 0.10, 0.06) * (0.7 + 0.3 * st(0.1, fract(q.x * 5.0))); }
                }
            } else if (hit < 6.5) { skin = vec3<f32>(0.22, 0.14, 0.09); own = vec3<f32>(0.05, 0.017, 0.004) * st(n.y, 0.0); }
            else if (hit < 7.5) { skin = vec3<f32>(0.92); }
            else if (hit < 8.5) { skin = vec3<f32>(0.20, 0.17, 0.16) * (0.6 + 0.5 * st(0.12, fract(q.y * 5.5))); }
            else { skin = vec3<f32>(0.7); own = vec3<f32>(0.10, 0.06, 0.04); }
        }
        // --- the light: the moon past the trees, the evening sky, the day's last red from the left, the fire
        moon *= wood_shade(p + lift);
        let side = select(LM, LV, p.z > 76.0 || (hit > 3.7 && hit < 4.5));
        var c = vec3<f32>(0.36, 0.60, 0.95) * select(0.46, 0.60, p.z > 76.0) * max(dot(n, side), 0.0) * moon;
        c += vec3<f32>(0.018, 0.038, 0.105) * (0.55 + 0.45 * n.y);
        c += vec3<f32>(0.056, 0.022, 0.036) * smoothstep(9.0, 16.0, p.z) * max(dot(n, vec3<f32>(-0.72, 0.32, -0.60)), 0.0);
        if (hit > 3.9 && hit < 4.5) { c = c * 1.0 + vec3<f32>(0.02, 0.035, 0.08); }
        c = (c + warm(p, n, rnd.x) * fire) * skin * open + own;
        // the air: a cold haze in the valley, taking the day's last colour on the left
        let x = rd.x / max(rd.z, 0.2);
        let air = mix(vec3<f32>(0.018, 0.048, 0.120), vec3<f32>(0.100, 0.050, 0.085), exp(-sq((x + 0.24) / 0.28)));
        c = mix(c, air, 1.0 - exp(-max(t - 30.0, 0.0) * (0.0016 + 0.0070 * exp(-max(p.y - 1.0, 0.0) / 6.0))));
        col += thr * c;
        if (mirror < 0.02 || b == 1) { break; }
        thr *= (0.05 + 0.95 * pow(clamp(1.0 + rd.y, 0.0, 1.0), 5.0)) * mirror * vec3<f32>(0.90, 0.97, 1.0);
        ro = vec3<f32>(p.x, 0.004, p.z);
        rd = normalize(vec3<f32>(rd.x + 0.012 * (rnd.x - 0.5), max(-rd.y + 0.042 * (rnd.y + rnd.z - 1.0) + 0.004, 0.002), rd.z));
    }
    return vec4<f32>(col, sky);
}

@compute @workgroup_size(16, 16)
fn step(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let i = id.y * f.size.x + id.x;
    let code = select(select(select(4.0, 3.0, f.down.y > 0.5), 2.0, f.down.x < -0.5), 1.0, f.down.x > 0.5);
    let m = now[META];
    var n = 0.0;
    if (floor(m / 1000.0) == code) { n = m - code * 1000.0; }
    if (i == META) { next[i] = code * 1000.0 + min(n + 1.0, BUILD); return; }
    if (n >= BUILD) { next[i] = now[i]; return; }
    let s = vec2<f32>(id.xy);
    let r = vec4<f32>(hash(s + n * 17.31), hash(s.yx + n * 29.17 + 5.0), hash(s + n * 41.73 + 91.0), hash(s.yx + n * 7.77 + 33.0));
    // the sample's place in the pixel, evenly over the frames
    let j = fract(vec2<f32>(0.7548777, 0.5698403) * n + 0.5);
    let w = world(s + j);
    let rd = normalize(vec3<f32>((w.x - 240.0) / FOC, (HORIZ - w.y) / FOC, 1.0));
    let c = trace(EYE, rd, r);
    let d = pow(1.0 - exp(-c.rgb * 1.15), vec3<f32>(0.4545));
    next[i] = pack_c(mix(unpack_c(now[i]).rgb, d, 1.0 / (n + 1.0)), mix(unpack_c(now[i]).w, c.w, 1.0 / (n + 1.0)), hash(s * 1.31 + n * 3.7));
}

// ------------------------------------------------------------------ the living part

fn t0() -> f32 { let s = f.time * select(1.0, f.speed, f.speed > 0.05); return s - 1200.0 * floor(s / 1200.0); }
// a sine of about this period that is whole again when the clock is cut at 1200 s
fn osc(t: f32, per: f32, ph: f32) -> f32 { return sin(TAU * (fract(t * round(1200.0 / per) / 1200.0) + ph)); }

// the land at a point of the picture, between the pixels
fn cell(p: vec2<f32>) -> vec4<f32> {
    let q = vec2<u32>(clamp(p, vec2<f32>(0.0), vec2<f32>(479.0, 271.0)));
    var i = q.y * 480u + q.x;
    if (i == META) { i += 1u; }
    return unpack_c(now[i]);
}
fn seen(v: vec2<f32>) -> vec4<f32> {
    let p = from_view(v) - 0.5;
    let a = floor(p);
    let b = p - a;
    return mix(mix(cell(a), cell(a + vec2<f32>(1.0, 0.0)), b.x), mix(cell(a + vec2<f32>(0.0, 1.0)), cell(a + vec2<f32>(1.0, 1.0)), b.x), b.y);
}

// the flames, where the picture has them: x, y, strength
fn flame(i: i32) -> vec3<f32> {
    if (i == 0) { return vec3<f32>(170.0, 258.0, 1.0); }
    if (i == 1) { return vec3<f32>(209.0, 258.0, 1.0); }
    if (i == 2) { return vec3<f32>(9.0, 329.0, 0.6); }
    if (i == 3) { return vec3<f32>(109.0, 342.0, 0.75); }
    if (i == 4) { return vec3<f32>(268.0, 319.0, 0.6); }
    if (i == 5) { return vec3<f32>(368.0, 349.0, 0.75); }
    if (i == 6) { return vec3<f32>(467.0, 334.0, 0.65); }
    return vec3<f32>(171.0, 414.0, 0.9);
}

// One frost fern, in a corner's own axes: a bowed stem and feathered plumes, each plume a blade with a rib and two
// slopes. Out: x height 0..1, yz the way the slope leans, w the plume's number. `grown` 0..1: how far it has grown.
fn fern(q: vec2<f32>, ang: f32, bow: f32, len: f32, wid: f32, grown: f32, s: f32) -> vec4<f32> {
    let r = length(q);
    let end = len * grown;
    if (r > end + 1.0) { return vec4<f32>(0.0); }
    let a = atan2(q.y, q.x) - ang - bow * r;
    if (abs(a) > 1.45) { return vec4<f32>(0.0); }
    let x = r * cos(a);
    let v = r * sin(a);
    let k = 1.0 - x / end;
    if (k < 0.0) { return vec4<f32>(0.0); }
    let th = ang + 1.8 * bow * r;
    let along = vec2<f32>(cos(th), sin(th));
    let sd = select(0.0, 1.0, v > 0.0);
    let out = vec2<f32>(-along.y, along.x) * (2.0 * sd - 1.0);
    let av = abs(v);
    // plumes, close to each other, bowed towards the tip
    let u = (x - av * (0.62 + 0.030 * av)) / 6.2 + sd * 0.45 + s;
    let j = floor(u);
    let id = hash(vec2<f32>(j + 31.0 * sd, s * 7.0));
    let pb = (u - j - 0.5) * 5.2;
    let l = av * 1.18;
    let reach = wid * min(1.0, 2.3 * k) * (0.45 + 0.55 * smoothstep(1.0, 0.70, k)) * (0.62 + 0.50 * id) + 1.0;
    let kl = 1.0 - l / reach;
    var best = vec4<f32>(0.0);
    if (kl > -0.05) {
        let bd = along * 0.60 + out * 0.80;
        let bo = along * 0.80 - out * 0.60;
        let ap = abs(pb);
        // the blade's edge is cut into barbs
        let z = fract((l - ap * 0.9) / 2.6 + id * 3.0);
        let hw = (0.75 + 2.15 * pow(clamp(kl, 0.0, 1.0), 0.7)) * (0.80 + 0.42 * abs(2.0 * z - 1.0));
        let blade = smoothstep(hw + 0.55, hw - 0.55, ap);
        let rib = smoothstep(1.25, 0.2, ap);
        let lift = blade * (0.34 + 0.22 * (1.0 - ap / hw) + 0.44 * rib) * smoothstep(-0.05, 0.12, kl);
        best = vec4<f32>(lift, bo * sign(pb) * smoothstep(0.0, 1.0, ap) + bd * 0.35 * (2.0 * z - 1.0), id);
    }
    // the stem, thick at its root
    let w0 = 0.8 + 1.0 * k;
    let h0 = smoothstep(w0 + 0.5, w0 - 0.6, av) * smoothstep(0.0, 0.06, k);
    if (h0 > best.x) { best = vec4<f32>(h0, out * smoothstep(0.1, w0, av) + 0.0 * along, 0.31); }
    return best;
}

// the ferns of one corner of a pane: one climbs the side, one runs along the edge, a small one between; no two alike
fn corner_ice(q: vec2<f32>, len: f32, grown: f32, seed: f32) -> vec4<f32> {
    let r1 = hash(vec2<f32>(seed, 2.0));
    let r2 = hash(vec2<f32>(seed, 3.0));
    let r3 = hash(vec2<f32>(seed, 4.0));
    var ice = fern(q + vec2<f32>(4.0 - 5.0 * r3, 8.0), 1.46 - 0.16 * r1, (r2 - 0.72) * 0.011, min(50.0 * len, 42.0), 9.5 + 4.0 * r2, grown, seed + 0.1);
    var o = fern(q + vec2<f32>(10.0, 4.0 - 4.0 * r1), 0.06 + 0.16 * r2, (r3 - 0.35) * 0.012, min((28.0 + 13.0 * r3) * len, 44.0), 7.5 + 3.0 * r1, grown, seed + 0.4);
    if (o.x > ice.x) { ice = o; }
    if (r3 > 0.35) {
        o = fern(q + vec2<f32>(4.0, 4.0), 0.62 + 0.40 * r2, 0.020 * (r1 - 0.5), (17.0 + 12.0 * r3) * len, 7.0, grown, seed + 0.7);
        if (o.x > ice.x) { ice = o; }
    }
    return ice;
}

fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ra, rb, h);
}
fn smin(a: f32, b: f32, k: f32) -> f32 { return -smax(-a, -b, k); }
// a fox at a trot, to the left; p from the ground under it, y up, in pixels of a fox 17 long; x cover, y 1 on white fur, z 1 on dark legs
fn fox(p: vec2<f32>, st0: f32) -> vec3<f32> {
    let bob = 0.35 * abs(sin(st0 * TAU));
    let q = p - vec2<f32>(0.0, bob);
    var d = smin(seg(q, vec2<f32>(-4.2, 6.7), vec2<f32>(4.4, 6.5), 2.0, 1.75), seg(q, vec2<f32>(-4.5, 7.0), vec2<f32>(-7.4, 9.0), 1.7, 1.25), 1.2);
    let head = smin(length((q - vec2<f32>(-8.2, 9.3)) * vec2<f32>(0.9, 1.0)) - 1.55, seg(q, vec2<f32>(-8.8, 9.1), vec2<f32>(-11.4, 8.3), 0.95, 0.28), 0.7);
    let ears = min(seg(q, vec2<f32>(-7.6, 10.3), vec2<f32>(-7.1, 12.6), 0.75, 0.10), seg(q, vec2<f32>(-8.5, 10.4), vec2<f32>(-8.4, 12.5), 0.65, 0.10));
    d = min(min(d, head), ears);
    let sw = 0.9 * sin(st0 * TAU + 0.8);
    let tail = smin(seg(q, vec2<f32>(5.2, 6.6), vec2<f32>(9.0, 5.6 + 0.4 * sw), 0.8, 1.7), seg(q, vec2<f32>(9.0, 5.6 + 0.4 * sw), vec2<f32>(13.2, 6.0 + sw), 1.7, 0.25), 0.6);
    d = min(d, tail);
    let a = sin(st0 * TAU);
    let c = cos(st0 * TAU);
    var l = min(seg(p, vec2<f32>(-4.4, 5.6), vec2<f32>(-4.9 - 2.1 * a, max(c, 0.0) * 1.3 + 0.4), 0.85, 0.42), seg(p, vec2<f32>(-3.6, 5.6), vec2<f32>(-4.1 + 2.1 * a, max(-c, 0.0) * 1.3 + 0.4), 0.85, 0.42));
    l = min(l, min(seg(p, vec2<f32>(4.2, 5.8), vec2<f32>(4.4 + 2.1 * a, max(-c, 0.0) * 1.3 + 0.4), 1.05, 0.42), seg(p, vec2<f32>(3.6, 5.8), vec2<f32>(3.6 - 2.1 * a, max(c, 0.0) * 1.3 + 0.4), 1.05, 0.42)));
    let fur = max(smoothstep(11.2, 12.2, q.x), smoothstep(0.5, 0.0, abs(q.y - 8.1 + 0.15 * q.x + 1.2) - 0.3) * st(q.x, -7.0));
    return vec3<f32>(clamp(0.5 - min(d, l), 0.0, 1.0), fur, clamp(0.6 - l, 0.0, 1.0) * smoothstep(4.0, 2.0, p.y));
}

fn flakes(w: vec2<f32>, t: f32, size: f32, fall: f32, drift: f32, rad: f32, keep: f32, soft: f32, s: f32) -> f32 {
    // the rows go round after a whole number of cells, so the wrap of the clock is not seen
    let rows = round(fall * 1200.0 / size);
    let cols = round(drift * 1200.0 / size);
    let y = w.y / size - fract(t / 1200.0) * rows;
    let x = (w.x + 7.0 * osc(t, 11.0 + s, w.y * 0.004)) / size - fract(t / 1200.0) * cols;
    let g = floor(vec2<f32>(x, y));
    let i = vec2<f32>(g.x - floor(g.x / cols) * cols, g.y - floor(g.y / rows) * rows) + s * 17.0;
    if (hash(i + 3.7) > keep) { return 0.0; }
    let o = vec2<f32>(0.3 + 0.4 * hash(i + 17.1), 0.3 + 0.4 * hash(i + 41.7));
    let d = length((vec2<f32>(x, y) - g - o) * size);
    let r = rad * (0.65 + 0.6 * hash(i + 53.2));
    return smoothstep(r, r * (1.0 - soft), d) * (0.6 + 0.4 * hash(i + 9.9));
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let pp = vec2<f32>(id.xy) + 0.5;
    let v = to_view(pp);
    let shift = (vec2<f32>(480.0) - view_size()) * 0.5;
    let w = v + shift;
    let t = t0();

    // --- which pane, and where in it
    let gx = clamp(floor((pp.x + 10.5) / 100.0), 0.0, 4.0);
    let gy = clamp(floor((pp.y + 12.0) / 99.0), 0.0, 2.0);
    let k = i32(gy) * 5 + i32(gx);
    let vr = view_rect(keys[k]);
    let hf = max(vr.zw * 0.5, vec2<f32>(10.0));
    let rel = v - vr.xy - hf;
    let sg = vec2<f32>(select(-1.0, 1.0, rel.x > 0.0), select(-1.0, 1.0, rel.y > 0.0));
    let q = hf - abs(rel);                                 // from the pane's nearest corner, inward
    let corner = v - rel + sg * hf + shift;
    let seed = f32(k) * 3.0 + sg.x + 2.0 * sg.y + 5.0;

    // --- what the fingers have melted
    var melt = 0.0;
    var grown = 1.0;
    var gold = 0.0;
    var hot = 0.0;
    var lip = vec2<f32>(0.0);
    let wob = 13.0 * (vnoise(w * 0.075 + 3.0) - 0.5) + 5.0 * (vnoise(w * 0.24 + 8.0) - 0.5);
    for (var j = 0; j < upto(4); j++) {
        let a = f.aux[j];
        let age = f.time - a.z;
        if (a.w < 0.5 || age < 0.0 || age > 4.6) { continue; }
        let dv = v - to_view(a.xy);
        let d = length(dv);
        let rr = 68.0 * (1.0 - exp(-3.6 * age)) + 4.0;
        let e = d + wob - rr;
        let m = smoothstep(2.5, -2.5, e) * smoothstep(0.0, 0.06, age);
        let back = smoothstep(1.5, 4.4, age + 0.5 * (vnoise(w * 0.05 + a.z) - 0.5));
        melt = max(melt, m * (1.0 - smoothstep(0.35, 1.0, back)));
        grown = min(grown, mix(1.0, back, m));
        let life = smoothstep(0.0, 0.08, age) * exp(-age * 0.85) * (1.0 - smoothstep(2.4, 3.4, age));
        let ring = exp(-sq(e / 3.2)) * life;
        gold = max(gold, ring);
        lip += dv / max(d, 1.0) * ring;
        hot = max(hot, exp(-max(e + 24.0, 0.0) / 16.0) * (0.35 + 0.65 * smoothstep(50.0, 0.0, -e)) * life);
    }

    // --- the frost: ferns out of the pane's corners
    var len = mix(0.42, 1.22, hash(vec2<f32>(seed, 1.0)));
    len *= 1.0 - 0.45 * exp(-dot(corner - vec2<f32>(190.0, 268.0), corner - vec2<f32>(190.0, 268.0)) / 900.0);
    len *= 1.0 - 0.50 * exp(-dot(corner - MOON, corner - MOON) / 900.0);
    for (var i = 2; i < upto(8); i++) {
        let fm = corner - flame(i).xy;
        len *= 1.0 - 0.60 * exp(-dot(fm, fm) / 1500.0);
    }
    let br = 1.0 + 0.05 * osc(t, 37.0, seed * 0.13);
    var ice = vec4<f32>(0.0);
    if (min(q.x, q.y) < 25.0 && min(q.x, q.y) > -10.0) {
        // four looks inside the pixel: the barbs are finer than it
        for (var i = 0; i < upto(4); i++) {
            let o = vec2<f32>(f32(i & 1) - 0.5, f32(i >> 1u) - 0.5) * vec2<f32>(0.5, 0.5) + vec2<f32>(0.12, -0.12) * (f32(i >> 1u) * 2.0 - 1.0);
            let e = corner_ice(q + o, len * br, grown, seed);
            ice += vec4<f32>(e.x, e.yz * e.x, 0.0) * 0.25;
            if (i == 0 || e.x > 0.5) { ice.w = e.w; }
        }
    }
    ice = vec4<f32>(ice.x, ice.yz * -sg / max(ice.x, 0.02), ice.w);

    // a skin of rime between them, thick at the pane's edge
    let edge = min(q.x, q.y + 0.0);
    let away = length(max(vec2<f32>(20.0) - q, vec2<f32>(0.0))) / 20.0;
    let n1 = vnoise(w * 0.11 + 20.0);
    let n2 = 0.62 * vnoise(vec2<f32>(0.8 * w.x + 0.6 * w.y, 0.8 * w.y - 0.6 * w.x) * 0.15 + 50.0) + 0.38 * vnoise(vec2<f32>(0.5 * w.x - 0.86 * w.y, 0.5 * w.y + 0.86 * w.x) * 0.29 + 80.0);
    var rime = 0.8 * smoothstep(0.62, 1.55, away * 1.08 + 0.55 * (n1 - 0.5) + 0.12 * (n2 - 0.5));
    rime = max(rime, 0.75 * smoothstep(4.0 + 3.0 * (n2 - 0.5), 0.0, edge) * smoothstep(0.36, 0.62, n1) * smoothstep(-11.0, -4.0, edge)) * (1.0 - melt);

    // --- the land through the glass: bent by the ice, blurred by the rime, clear where a finger was
    let bend = ice.yz * ice.x * 5.0 + lip * 7.0;
    var c = seen(v + bend).rgb;
    let sky = cell(pp - 0.5).w;
    let well = filled(pp) * smoothstep(29.0, 10.0, length(vec2<f32>(max(abs(rel.x) - 6.0, 0.0), max(abs(rel.y + 2.0) - 6.0, 0.0))));
    let blur = max(5.0 * rime, 1.35 * well);
    if (blur > 0.12) {
        let s = blur;
        var m = c * 0.16;
        for (var i = 0; i < upto(8); i++) {
            let a = f32(i) * 2.4;
            m += seen(v + bend + vec2<f32>(cos(a), sin(a)) * s * sqrt((f32(i) + 0.7) / 8.0)).rgb * 0.105;
        }
        c = m;
    }

    // --- light that breathes: everything the fire touches does, each place in its own time
    let glowing = max(c.r - c.b * 1.05, 0.0);
    let fl = 0.55 * osc(t, 2.9, w.x * 0.008) * osc(t, 7.3, w.x * 0.013) + 0.30 * osc(t, 1.3, w.x * 0.011) + 0.25 * osc(t, 0.71, w.x * 0.017 + 0.3) * osc(t, 5.1, 0.2);
    c += glowing * vec3<f32>(0.42, 0.24, 0.06) * fl;

    // --- the sky's own life
    let md = length(w - MOON);
    if (sky > 0.05) {
        let way = TAU * fract(t / 1200.0);
        let cq = vec2<f32>(w.x * 0.011 + w.y * 0.006, w.y * 0.034) + vec2<f32>(4.6 * cos(way), 4.6 * sin(way));
        let veil = smoothstep(0.42, 0.78, 0.62 * vnoise(cq) + 0.38 * vnoise(cq * 2.3 + 7.0)) * sky * smoothstep(262.0, 190.0, w.y);
        c = mix(c, vec3<f32>(0.24, 0.31, 0.47) * (0.42 + 1.25 * exp(-md / 38.0)), veil * 0.42);
        let sc = floor(w / 19.0);
        let sh = hash(sc + 4.0);
        if (sh > 0.45) {
            let so = w - (sc + 0.2 + 0.6 * vec2<f32>(hash(sc + 9.0), hash(sc + 14.0))) * 19.0;
            let tw = 0.62 + 0.38 * osc(t, 2.2 + 5.0 * sh, sh * 7.0);
            let sz = 0.55 + 0.75 * sq(sq(hash(sc + 21.0)));
            c += vec3<f32>(0.78, 0.86, 1.0) * exp(-dot(so, so) / sq(sz)) * tw * sky * (1.0 - veil) * smoothstep(235.0, 150.0, w.y) * smoothstep(22.0, 60.0, md) * 0.85;
        }
    }
    // a star falls, now and then, each time somewhere else
    let nth = floor(t / 40.0);
    let sa = t - nth * 40.0 - 6.0 - 20.0 * hash(vec2<f32>(nth, 7.0));
    if (sa > 0.0 && sa < 1.1 && sky > 0.05) {
        let from_x = shift.x + view_size().x * (0.12 + 0.62 * hash(vec2<f32>(nth, 19.0)));
        let dir = vec2<f32>(0.905, 0.425) * vec2<f32>(select(-1.0, 1.0, hash(vec2<f32>(nth, 23.0)) > 0.5), 1.0);
        let o = w - vec2<f32>(from_x, shift.y + 6.0 + 16.0 * hash(vec2<f32>(nth, 29.0))) - dir * sa * 105.0;
        let back = -dot(o, dir);
        let off = abs(o.x * dir.y - o.y * dir.x);
        let streak = smoothstep(-1.5, 0.5, back) * exp(-max(back, 0.0) / 15.0) * smoothstep(1.3, 0.2, off) + 0.7 * exp(-dot(o, o) / 2.4);
        c += vec3<f32>(0.86, 0.92, 1.0) * streak * smoothstep(0.0, 0.15, sa) * smoothstep(1.1, 0.6, sa) * sky;
    }
    // a fox crosses the ice, its picture under it
    let fw = fract(t / 75.0 + 0.30) * 75.0;
    let fx = vec2<f32>(w.x - 520.0 + fw * 17.0, 322.0 + 5.0 * sin(fw * 0.11) - w.y);
    if (abs(fx.x) < 18.0 && abs(fx.y) < 16.0) {
        let k0 = fox(vec2<f32>(fx.x, abs(fx.y)), fract(fw * 1.7));
        let lit = 0.55 + 0.45 * smoothstep(3.0, 9.0, abs(fx.y));
        var fc = mix(vec3<f32>(0.60, 0.27, 0.10), vec3<f32>(0.80, 0.78, 0.76), k0.y) * lit;
        fc = mix(fc, vec3<f32>(0.09, 0.07, 0.08), k0.z * 0.8);
        c = mix(c, fc, k0.x * select(0.26, 1.0, fx.y > 0.0));
    }
    // smoke from the chimney: warm at its foot, then the moon has it
    let sy = 223.0 - w.y;
    if (sy > 0.0 && sy < 118.0) {
        let sx = w.x - 199.0 - 0.20 * sy - 0.0016 * sy * sy - (1.0 + 0.055 * sy) * osc(t, 6.1, -sy * 0.011) - 0.03 * sy * osc(t, 13.0, sy * 0.004);
        let sw = 1.7 + 0.115 * sy;
        let puff = 0.55 + 0.45 * vnoise(vec2<f32>(sx / sw * 1.4 + 9.0, sy * 0.075 - fract(t / 1200.0) * 0.0) + 3.0 * vec2<f32>(osc(t, 41.0, 0.0), osc(t, 41.0, 0.25)));
        let sm = exp(-sq(sx / sw)) * puff * smoothstep(0.0, 4.0, sy) * smoothstep(118.0, 25.0, sy);
        c = mix(c, mix(vec3<f32>(0.30, 0.34, 0.47), vec3<f32>(0.52, 0.36, 0.28), exp(-sy / 9.0)) + 0.12 * clamp(sx / sw, -1.0, 1.0), 0.62 * sm);
    }

    // --- the fire's reach on the glass, for ice and flakes
    var fire = vec2<f32>(0.0);
    var near = 0.0;
    for (var i = 0; i < upto(8); i++) {
        let fm = flame(i);
        let d = fm.xy - w;
        let l = length(d) + 1.0;
        let a = fm.z * (exp(-l / 26.0) + 0.16 * exp(-l / 80.0)) * (1.0 + 0.14 * osc(t, 1.9 + 0.23 * f32(i), f32(i) * 0.37) + 0.10 * osc(t, 0.83, f32(i) * 0.61));
        fire += d / l * a;
        near += a;
    }

    // --- snow, three depths
    let warmth = min(near, 1.0);
    let cold = vec3<f32>(0.62, 0.74, 0.96) * (0.55 + 0.45 * exp(-md / 160.0));
    let tint = mix(cold, vec3<f32>(1.0, 0.70, 0.40), 0.75 * smoothstep(0.15, 0.9, warmth));
    let s1 = flakes(w, t, 15.0, 11.0, 2.5, 0.95, 0.60, 0.8, 1.0);
    let s2 = flakes(w, t, 27.0, 19.0, 5.0, 1.65, 0.55, 0.7, 4.0);
    let s3 = flakes(w, t, 61.0, 34.0, 11.0, 4.6, 0.36, 0.9, 9.0);
    let open = 1.0 - 0.75 * rime;
    c += tint * (0.38 * s1 + 0.62 * s2 + 0.22 * s3) * open * (1.0 - 0.45 * well);

    // --- frost over it, in two lights: the moon's from its own side, the fire's from the nearest flame
    let to_moon = (MOON - w) / max(md, 1.0);
    // thin cloud before the moon: its light wanders over the panes in broad, slow waves
    let wave = 0.62 * osc(t, 3.3, w.x * 0.0052 + w.y * 0.0031) + 0.38 * osc(t, 5.3, w.x * -0.0037 + w.y * 0.0060);
    let moonly = (0.42 + 0.58 * exp(-md / 190.0)) * (1.0 + 0.42 * wave);
    let skin = vec3<f32>(0.20, 0.27, 0.40) * moonly + vec3<f32>(0.62, 0.27, 0.08) * min(near, 1.2) * 0.62;
    c = mix(c, c * 0.55 + skin * (0.72 + 0.5 * n2), rime * 0.72);
    let fh = ice.x;
    if (fh > 0.01) {
        let m1 = dot(ice.yz, to_moon);
        let f1 = dot(ice.yz, fire);
        let body = smoothstep(0.0, 0.35, fh);
        var g = c * 0.62 + vec3<f32>(0.10, 0.145, 0.23) * moonly * (0.6 + 0.7 * fh);
        g += vec3<f32>(0.42, 0.55, 0.80) * moonly * max(m1, 0.0) * 0.62;
        g *= 1.0 - 0.45 * max(-m1, 0.0) * (1.0 - warmth);
        g += vec3<f32>(1.05, 0.52, 0.17) * (max(f1, 0.0) * 1.05 + 0.24 * near * fh);
        // a facet flashes when the light, always a little on its way, finds it
        c = mix(c, g, body * 0.94);
    }
    // a facet flashes when the light, always a little on its way, finds it
    let gc = floor(w / 6.0);
    let on = hash(gc + 77.0);
    if (on > 0.45 && fh > 0.15) {
        let go = w - (gc + 0.2 + 0.6 * vec2<f32>(hash(gc + 5.0), hash(gc + 61.0))) * 6.0;
        let fl2 = pow(max(osc(t, 4.0 + 9.0 * fract(on * 13.0), on * 9.0), 0.0), 9.0);
        let star = exp(-dot(go, go) / 0.7) + 0.30 * exp(-abs(go.x) / 1.1 - abs(go.y) / 0.3) + 0.30 * exp(-abs(go.y) / 1.1 - abs(go.x) / 0.3);
        c += (vec3<f32>(0.80, 0.92, 1.0) * moonly + vec3<f32>(0.9, 0.45, 0.12) * near) * fl2 * star * 1.1;
    }

    // --- the thaw: a golden lip of water runs outwards, the pane behind it stands wet and clear
    if (hot + gold > 0.003) {
        c = c * (1.0 + hot * vec3<f32>(0.75, 0.30, -0.12)) + vec3<f32>(0.200, 0.075, 0.012) * hot;
        let wet = 0.45 + 0.75 * smoothstep(0.35, 0.8, n2) ;
        c += (vec3<f32>(1.0, 0.60, 0.20) * wet + vec3<f32>(0.25, 0.22, 0.16) * smoothstep(0.6, 1.0, gold)) * gold * 0.72;
    }

    // what has melted gathers and runs down beside the icon, in fits and starts; each drop holds the land upside down
    let da = f.aux[0];
    let dage = f.time - da.z;
    if (da.w > 0.5 && dage > 0.25 && dage < 4.2) {
        let dc = v - to_view(da.xy);
        if (abs(dc.x) < 44.0 && abs(dc.y) < 46.0) {
            for (var i = 0; i < upto(7); i++) {
                let h1 = hash(vec2<f32>(f32(i) + 2.0, da.x + 1.3 * da.y));
                let h2 = hash(vec2<f32>(f32(i) + 31.0, da.y + 0.7 * da.x));
                let a = max(dage - 0.35 - 0.7 * h1, 0.0);
                let fall = (13.0 + 12.0 * h2) * (a + 0.16 * sin(a * (5.0 + 3.0 * h1)));
                let y0 = -34.0 + 36.0 * h2;
                let at = vec2<f32>((21.0 + 14.0 * h1) * select(-1.0, 1.0, (i & 1) == 1) + 0.8 * sin((y0 + fall) * 0.21 + h1 * 9.0), y0 + fall);
                let r = (1.7 + 1.1 * h1) * smoothstep(0.0, 0.5, dage - 0.25 - 0.5 * h1) * smoothstep(4.2, 3.4, dage);
                let o = (dc - at) * vec2<f32>(1.0, select(0.58, 1.0, dc.y > at.y));
                let l = length(o);
                let tr = smoothstep(1.0, 0.2, abs(dc.x - (21.0 + 14.0 * h1) * select(-1.0, 1.0, (i & 1) == 1) - 0.8 * sin(dc.y * 0.21 + h1 * 9.0))) * st(y0, dc.y) * st(dc.y, at.y) * smoothstep(26.0, 0.0, at.y - dc.y) * smoothstep(0.3, 1.0, r);
                c = c * (1.0 + 0.22 * tr) + vec3<f32>(0.10, 0.09, 0.08) * tr;
                if (r > 0.3 && l < r + 0.7) {
                    let e = o / r;
                    var g = mix(c, seen(v - o * 3.0).rgb, 0.7) * (0.80 + 0.42 * smoothstep(-0.6, 0.8, e.y));
                    g += vec3<f32>(0.62, 0.68, 0.76) * exp(-dot(e - vec2<f32>(0.30, -0.40), e - vec2<f32>(0.30, -0.40)) * 14.0);
                    g += vec3<f32>(0.42, 0.24, 0.10) * smoothstep(0.45, 1.0, length(e)) * smoothstep(0.0, 0.8, e.y) * (0.35 + near);
                    c = mix(c, g, clamp(r - l + 0.5, 0.0, 1.0));
                }
            }
        }
    }

    // --- behind an icon the pane is clear and the evening deeper
    let label = filled(pp) * smoothstep(37.0, 27.0, abs(rel.x)) * smoothstep(14.0, 23.0, rel.y) * smoothstep(48.0, 38.0, rel.y);
    c *= 1.05 - 0.36 * max(well * (1.0 - 0.35 * melt), label);
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    c = mix(c, c * c * (3.0 - 2.0 * c), 0.55) * vec3<f32>(0.98, 1.0, 1.05);
    let l = luma(c);
    c *= min(1.0, (0.50 + (max(l, 0.50) - 0.50) * 0.62) / max(l, 0.50));
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(max(c, vec3<f32>(0.0)), base, keep_bg(base)));
}
