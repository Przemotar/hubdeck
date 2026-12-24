// Fuji and sakura: the mirror lake at its deep hours. The horizon runs through the middle row of keys, so every
// window above it has its mirror below. The sun stands round one icon and the moon round another, the torii's
// posts to either side of a third; the cherry's flowers are balls of blossom, far ones soft, near ones sharp.
const T0: f32 = 0.0;      // seconds added to the clock (for looking at other hours)
const DAY: f32 = 900.0;   // a day, in seconds

var<private> T: f32;
var<private> Z: i32;             // always 0, but the D3D12 compiler cannot know it: it leaves the loops as loops
var<private> dusk: f32;
var<private> night: f32;
var<private> dawn: f32;
var<private> noon: f32;
var<private> c_zen: vec3<f32>;
var<private> c_mid: vec3<f32>;
var<private> c_hor: vec3<f32>;
var<private> c_lit: vec3<f32>;   // the light of the sun or the moon
var<private> c_amb: vec3<f32>;   // the sky's light, in the shadows
var<private> c_mist: vec3<f32>;
var<private> c_haze: vec3<f32>;
var<private> c_deep: vec3<f32>;  // the lake's own colour
var<private> c_fl: vec3<f32>;    // the light on blossom, and in its shade: white petals keep some of their own colour
var<private> c_fa: vec3<f32>;
var<private> lamp: f32;
var<private> Ld: f32;            // the side the light comes over: -1 the sun's, +1 the moon's
var<private> sun_up: f32;        // 1 up, 0 behind the land
var<private> moon_up: f32;

fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn aaw(d: f32, w: f32) -> f32 { return clamp(0.5 - d / w, 0.0, 1.0); }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn sat3(x: vec3<f32>) -> vec3<f32> { return clamp(x, vec3<f32>(0.0), vec3<f32>(1.0)); }
fn hex(v: u32) -> vec3<f32> {
    return vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}
fn bump(x: f32) -> f32 { return exp(-x * x); }
// value noise on whole numbers: the prelude's float hash can wrap along a cell's edge, a visible seam
fn vn(p: vec2<f32>) -> f32 {
    let fl = floor(p);
    let t = p - fl;
    let u = t * t * (3.0 - 2.0 * t);
    let x = i32(fl.x);
    let y = i32(fl.y);
    // the four corners at once: a quarter of the instructions
    var n = (bitcast<vec4<u32>>(vec4<i32>(x, x + 1, x, x + 1)) * 1597334677u) ^ (bitcast<vec4<u32>>(vec4<i32>(y, y, y + 1, y + 1)) * 3812015801u);
    n = (n ^ (n >> vec4<u32>(15u))) * 2246822519u;
    n = n ^ (n >> vec4<u32>(13u));
    let v = vec4<f32>(n & vec4<u32>(65535u)) / 65535.0;
    let e = mix(v.xz, v.yw, u.x);
    return mix(e.x, e.y, u.y);
}
fn fbm3(p: vec2<f32>) -> f32 {
    let q = vec2<f32>(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y) * 2.03 + 17.3;
    let r = vec2<f32>(0.8 * q.x - 0.6 * q.y, 0.6 * q.x + 0.8 * q.y) * 2.01 + 5.1;
    return vn(p) * 0.56 + vn(q) * 0.29 + vn(r) * 0.15;
}
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ta: f32, tb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ta, tb, h);
}
fn box(p: vec2<f32>, h: vec2<f32>) -> f32 {
    let d = abs(p) - h;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}

// the hours: an ember dusk, a moonlit night, a rose dawn, a soft noon
fn hour() {
    Z = min(i32(f.size.x), 0);
    let c = fract((T + T0) / DAY + 0.05);
    let k1 = smoothstep(0.18, 0.31, c);
    let k2 = smoothstep(0.52, 0.64, c);
    let k3 = smoothstep(0.72, 0.82, c);
    let k4 = smoothstep(0.88, 1.0, c);
    dusk = 1.0 - k1 + k4;
    night = k1 - k2;
    dawn = k2 - k3;
    noon = k3 - k4;
    c_zen = hex(0x241C55u) * dusk + hex(0x060A22u) * night + hex(0x34407Eu) * dawn + hex(0x1B5488u) * noon;
    c_mid = hex(0x963F58u) * dusk + hex(0x142350u) * night + hex(0x9A5C88u) * dawn + hex(0x4182AAu) * noon;
    c_hor = hex(0xF28542u) * dusk + hex(0x35508Au) * night + hex(0xEDA38Cu) * dawn + hex(0x9CC2C4u) * noon;
    c_lit = vec3<f32>(1.20, 0.62, 0.40) * dusk + vec3<f32>(0.46, 0.57, 0.86) * night + vec3<f32>(1.10, 0.76, 0.68) * dawn + vec3<f32>(0.98, 0.93, 0.82) * noon;
    c_amb = vec3<f32>(0.36, 0.28, 0.54) * dusk + vec3<f32>(0.15, 0.20, 0.40) * night + vec3<f32>(0.40, 0.42, 0.68) * dawn + vec3<f32>(0.40, 0.52, 0.72) * noon;
    c_mist = vec3<f32>(0.86, 0.46, 0.44) * dusk + vec3<f32>(0.25, 0.34, 0.56) * night + vec3<f32>(0.90, 0.66, 0.70) * dawn + vec3<f32>(0.66, 0.79, 0.82) * noon;
    c_deep = hex(0x24173Fu) * dusk + hex(0x050B20u) * night + hex(0x2A3666u) * dawn + hex(0x144668u) * noon;
    c_haze = mix(c_hor, c_mid, 0.55);
    c_fl = mix(c_lit, vec3<f32>(1.06, 0.90, 0.95) * dot(c_lit, vec3<f32>(0.4, 0.4, 0.2)) * (1.0 + 0.35 * night), 0.50);
    c_fa = c_amb * vec3<f32>(1.10, 0.92, 0.98) + vec3<f32>(0.07, 0.03, 0.05);
    lamp = 0.92 * dusk + 1.0 * night + 0.50 * dawn + 0.12 * noon;
    sun_up = 1.0 - smoothstep(0.12, 0.27, c) + smoothstep(0.57, 0.68, c);
    moon_up = smoothstep(0.20, 0.34, c) - smoothstep(0.50, 0.60, c);
    Ld = 2.0 * smoothstep(0.2, 0.8, night) - 1.0;
}

// one cherry flower over a picture: o from its centre, R its size, an its turn, n how it leans away (the ball's
// normal), li its light, th the light that comes through it, w how soft it is drawn
fn flower(c0: vec3<f32>, o: vec2<f32>, R: f32, an: f32, n: vec2<f32>, li: f32, th: f32, w: f32, shade: f32) -> vec3<f32> {
    let nl = max(length(n), 0.001);
    let nh = n / nl;
    let along = dot(o, nh);
    let o1 = o + nh * along * (1.0 / sqrt(max(1.0 - 0.72 * nl * nl, 0.2)) - 1.0);
    let cs = cos(an);
    let sn = sin(an);
    let e = vec2<f32>(cs * o1.x + sn * o1.y, -sn * o1.x + cs * o1.y);
    let r = length(e) / R;
    if (r > 1.6) { return c0; }
    let sg = 1.25664;
    let tt = atan2(e.y, e.x) / sg;
    let pid = floor(tt);
    let pa = (tt - pid - 0.5) * sg;
    let x = r * cos(pa);
    let y = r * sin(pa);
    // a petal: narrow at its claw, wide and notched at the tip
    let egg = length(vec2<f32>((x - 0.56) / 0.47, y / (0.27 + 0.21 * x))) - 1.0;
    let notch = 0.17 - abs(y) * 1.5 - (1.02 - x);
    let pd = max(egg * 0.40, notch) * R;
    var c = c0 * (1.0 - 0.42 * shade * sat((1.12 - length(o - vec2<f32>(0.9, 1.7)) / R) * 2.0));
    let turn = 0.5 + 0.5 * cos(pid * sg + an - 2.2);                        // each petal is cupped another way
    var pc = mix(hex(0xE07BA4u), hex(0xFFF0F1u), smoothstep(0.10, 0.72, x));
    pc *= 1.0 - 0.26 * smoothstep(0.60, 1.0, abs(y) / (0.24 + 0.25 * x));  // the fold where petals meet
    let l = li * (0.70 + 0.42 * turn);
    pc = pc * (c_fa * 0.74 + c_fl * 0.92 * l) + c_lit * vec3<f32>(0.42, 0.20, 0.20) * th * smoothstep(0.2, 1.0, x);
    c = mix(c, pc, aaw(pd, w));
    let sharp = 1.0 / w;
    c = mix(c, hex(0xB8386Au) * (c_fa * 0.6 + c_fl * 0.6), sat((0.17 - r) * R) * 0.75);
    // stamens
    let sf = abs(fract(tt * 2.0) - 0.5) * 0.628 * r * R;
    c = mix(c, hex(0xE0507Cu) * (c_amb * 0.6 + c_lit * 0.6), sat(0.75 - sf) * step(0.16, r) * step(r, 0.36) * 0.26 * sharp);
    c = mix(c, hex(0xFFD070u) * (c_fa * 0.5 + c_fl * 0.8), sat(1.0 - length(vec2<f32>(sf, (r - 0.37) * R))) * 0.60 * sharp);
    return c;
}
// a bud on its stalk, hanging from s to e
fn bud(c0: vec3<f32>, q: vec2<f32>, s: vec2<f32>, e: vec2<f32>, k: f32, li: f32) -> vec3<f32> {
    var c = mix(c0, hex(0x6E4A3Cu) * (c_amb * 0.6 + c_lit * 0.6), aa(seg(q, s, e, 0.5, 0.45)) * 0.9);
    let o = (q - e) / k;
    let bd = (length(vec2<f32>(o.x / max(2.3 - 0.22 * o.y, 0.6), (o.y - 2.6) / 3.5)) - 1.0) * 2.3 * k;
    c = mix(c, mix(hex(0xA02456u), hex(0xFF9CBCu), sat(0.5 + o.x * 0.22 * Ld - o.y * 0.04)) * (c_amb * 0.5 + c_lit * 0.75 * li), aa(bd));
    return mix(c, hex(0x7A3438u) * (c_amb * 0.6 + c_lit * 0.5), aa((length(o) - 1.3) * k));
}
// a loose petal: o from its centre
fn petal(o: vec2<f32>, an: f32, flip: f32, sz: f32) -> vec2<f32> {
    let e = vec2<f32>(cos(an) * o.x + sin(an) * o.y, (-sin(an) * o.x + cos(an) * o.y) / flip);
    let egg = length(vec2<f32>(e.x, e.y / (0.62 + 0.10 * e.x / sz))) - sz;
    let nt = sz * 0.34 - abs(e.y) * 1.3 - (sz - e.x);
    return vec2<f32>(max(egg, nt) * 0.8, e.x / sz);
}
// a paper lantern set afloat: u from its middle, v up from the water, s its size; glow comes in the alpha's place
fn afloat(c0: vec3<f32>, u: f32, v: f32, s: f32, fl: f32, on: f32) -> vec3<f32> {
    var c = c0;
    let g = vec2<f32>(u, v - 6.0 * s) / s;
    c += vec3<f32>(1.0, 0.44, 0.13) * on * 0.50 * fl * (exp(-length(g) / 7.0) - 0.02) * step(length(g), 27.0);
    let a = vec2<f32>(u, abs(v)) / s;
    if (abs(a.x) > 8.0 || a.y > 16.0) { return c; }
    let mir = select(1.0, 0.55, v < 0.0);
    let wd = 4.3 + 0.07 * a.y;
    let pap = max(abs(a.x) - wd, abs(a.y - 7.4) - 5.6) * s;
    let hot = exp(-length(vec2<f32>(a.x * 0.9, a.y - 5.4)) / 4.6);
    var pc = mix(vec3<f32>(0.90, 0.30, 0.09), vec3<f32>(1.0, 0.87, 0.55), sat(hot * 1.25)) * fl;
    pc = mix(pc, pc * 0.45, aa((min(abs(abs(a.x) - wd + 0.4), abs(a.x)) - 0.25) * s) * 0.8);
    c = mix(c, pc, aa(pap) * on * mir);
    let rim1 = min(box(vec2<f32>(a.x, a.y - 13.2), vec2<f32>(5.6, 0.55)), box(vec2<f32>(a.x, a.y - 1.0), vec2<f32>(6.6, 0.95))) * s;
    return mix(c, vec3<f32>(0.20, 0.10, 0.08) + c_amb * 0.12, aa(rim1) * on * mir);
}

var<private> V: vec2<f32>;
var<private> tall: bool;
var<private> hz: f32;       // horizon
var<private> fx: f32;       // Fuji's axis
var<private> pagx: f32;
var<private> calm: f32;     // 1 in the middle of a window, where the icon stands, 0 at its rim

fn press_at(i: i32) -> vec4<f32> { return f.aux[i]; }

// Fuji's gullies: a = the angle round the cone, v = the way down from the summit
fn gully(a0: f32, v: f32) -> f32 {
    let a = a0 + (vn(vec2<f32>(a0 * 5.0 + 20.0, v * 0.11)) - 0.5) * 0.085;
    let w = vn(vec2<f32>(a * 2.0 + 4.0, v * 0.035)) * 0.9;
    let n1 = 1.0 - abs(vn(vec2<f32>(a * 4.2 + w + 11.0, v * 0.012 + 3.0)) * 2.0 - 1.0);
    let n2 = 1.0 - abs(vn(vec2<f32>(a * 11.0 + w * 2.2, v * 0.030 + 9.0)) * 2.0 - 1.0);
    let n3 = 1.0 - abs(vn(vec2<f32>(a * 25.0 + w * 3.0, v * 0.070 + 1.0)) * 2.0 - 1.0);
    return n1 * 0.42 + n2 * 0.34 + n3 * 0.24;
}

// one ring of a firework's sparks: a their angle in turns, dl the way from the middle, R how far they have flown
fn sparks(a: f32, dl: f32, R: f32, n: f32, t: f32) -> f32 {
    let s = a * n;
    let off = (fract(s) - 0.5) * 6.2831853 / n * dl;
    let tail = smoothstep(R - 11.0, R, dl) * smoothstep(R + 1.4, R, dl);
    let tw = mix(1.0, max(0.35 + 0.65 * sin(T * 9.0 + floor(s) * 5.0), 0.0), smoothstep(1.4, 2.6, t));
    return tail * bump(off / (0.42 + 0.014 * dl)) * tw;
}
// a far firework, now and then in the night, where the sun stood; and its double in the lake
fn firework(x: f32, h: f32) -> vec3<f32> {
    let fc = T / 19.0;
    let fk = floor(fc);
    let t = (fc - fk) * 19.0 - 1.0;
    let r1 = hash(vec2<f32>(fk, 71.0));
    let ctr = vec2<f32>(-101.0 + (r1 - 0.5) * 8.0, 97.0);
    let hue = mix(vec3<f32>(1.0, 0.66, 0.30), mix(vec3<f32>(1.0, 0.36, 0.50), vec3<f32>(0.45, 0.70, 1.0), step(0.66, r1)), step(0.33, r1));
    let u = vec2<f32>(x - ctr.x - 2.0 * sin(t * 9.0), h - mix(30.0, ctr.y, 1.0 - t * t));
    let rise = vec3<f32>(1.0, 0.70, 0.40) * exp(-abs(u.x) / 0.8) * smoothstep(-14.0, 0.0, u.y) * step(u.y, 0.0) * step(t, 0.0);
    let d = vec2<f32>(x, h + t * t * 1.3) - ctr;
    let dl = length(d);
    let a = atan2(d.y, d.x + 0.001) / 6.2831853 + r1;
    let R = 38.0 * (1.0 - exp(-max(t, 0.0) * 2.3));
    let sp = max(sparks(a, dl, R, 27.0, t), sparks(a, dl, R * 0.58, 15.0, t));
    let open = mix(hue, vec3<f32>(1.0, 0.92, 0.80), sp * sp * 0.5) * sp * smoothstep(3.8, 1.2, t) * 1.15 + hue * 0.34 * exp(-dl / 26.0) * smoothstep(58.0, 24.0, dl) * exp(-max(t, 0.0) * 1.6) * smoothstep(3.8, 3.0, t);
    return (rise + open * step(0.0, t)) * night * step(t, 3.8);
}

// everything beyond the near water: x from Fuji's axis, h up from the horizon
fn backdrop(x: f32, h: f32, soft: f32) -> vec3<f32> {
    let sp = vec2<f32>(-100.0, mix(-46.0, 97.0, sun_up));
    let mp = vec2<f32>(100.0, mix(-50.0, 99.0, moon_up));
    let ds = length(vec2<f32>(x, h) - sp);
    let dm = length(vec2<f32>(x, h) - mp);
    // sky
    var c = mix(c_hor, c_mid, smoothstep(0.0, 74.0, h + x * 0.04));
    c = mix(c, c_zen, smoothstep(44.0, 165.0, h + x * 0.10));
    // stars
    if (night > 0.02 && h > 30.0) {
        let sg = vec2<f32>(x, h) / 11.0;
        let si = floor(sg);
        let so = (sg - si - 0.2 - 0.6 * vec2<f32>(hash(si + 3.0), hash(si + 19.0))) * 11.0;
        let sb = hash(si + 41.0);
        c += vec3<f32>(0.80, 0.86, 1.0) * night * step(0.45, sb) * (0.25 + 0.75 * sb * sb) * (0.72 + 0.28 * sin(T * (0.5 + sb) + sb * 60.0)) * sat(1.25 - length(so)) * smoothstep(30.0, 80.0, h) * smoothstep(34.0, 60.0, dm);
    }
    // the light spreads in the air
    let sg0 = smoothstep(0.0, 0.35, sun_up);
    c += c_lit * vec3<f32>(0.40, 0.25, 0.07) * exp(-max(ds - 34.0, 0.0) / 34.0) * sg0 * (1.0 - night) * (1.0 - 0.55 * noon);
    c += vec3<f32>(0.20, 0.27, 0.42) * exp(-max(dm - 30.0, 0.0) / 26.0) * night;
    // sun: gold above, blood red where the air is thick
    let disc = aaw(ds - 35.0, 1.0 + soft);
    let sy = sat((h - sp.y) / 70.0 + 0.5);
    let sc = mix(mix(vec3<f32>(0.80, 0.07, 0.10), vec3<f32>(0.97, 0.27, 0.13), sy), vec3<f32>(0.90, 0.24, 0.20), noon * 0.7);
    c = mix(c, sc + vec3<f32>(0.12, 0.10, 0.03) * smoothstep(26.0, 35.0, ds), disc);
    // moon
    let moon = aaw(dm - 30.0, 1.0 + soft);
    if (moon > 0.0) {
        let m = vec2<f32>(x, h) - mp;
        let sea = smoothstep(0.42, 0.66, fbm3(m * 0.055 + 6.4)) * 0.62;
        let mc = mix(vec3<f32>(0.95, 0.91, 0.82), vec3<f32>(0.60, 0.63, 0.70), sea) * (1.0 - 0.28 * smoothstep(16.0, 30.0, dm)) * (0.94 + 0.10 * vn(m * 0.4));
        c = mix(c, mc, moon);
    }
    // clouds: long bars, burning on the side of the light
    let cp = vec2<f32>(x * 0.0085 + h * 0.008 - T * 0.0040, h * 0.052 - x * 0.0030 + 2.0);
    let cw = vec2<f32>(vn(cp * 2.3 + 7.0) * 0.5, vn(cp * 1.7) * 0.7);
    let n = fbm3(cp + cw);
    let n2 = fbm3(cp + cw + vec2<f32>(0.05 * Ld, -0.17));
    let cl = smoothstep(0.46, 0.66, n) * smoothstep(20.0, 58.0, h);
    let cs = sat(0.38 + (n - n2) * 3.6);
    let near_l = max(exp(-ds / 95.0) * (1.0 - night), exp(-dm / 80.0) * night);
    let cc = mix(mix(c_zen, c_mid, 0.55), mix(c_mid, c_lit * vec3<f32>(0.90, 0.80, 0.74), 0.35 + 0.60 * near_l), cs);
    c = mix(c, cc, cl * (0.80 - 0.34 * max(disc, moon)));

    // Fuji
    let H = 129.0;
    let wd = select(138.0, 126.0, x < 0.0);
    let ax = abs(x + 1.0);
    let ph = H * exp(-max(ax - 8.5, 0.0) / wd) - 1.8 * bump((x - 1.0) / 4.5) + 0.9 * bump((x + 7.0) / 2.2)
        + 3.0 * bump((x - 62.0) / 9.0) + (vn(vec2<f32>(x * 0.13, 4.0)) - 0.5) * 2.0 + (vn(vec2<f32>(x * 0.5, 14.0)) - 0.5) * 0.9;
    let fin = aaw(h - ph, 1.2 + soft);
    if (fin > 0.0) {
        let v = H - h;
        let hw = 8.0 + wd * log(H / clamp(h, 2.0, H));
        let u = clamp(x / max(hw, 1.0), -0.98, 0.98);
        let a = asin(u * 0.84) * 1.2;
        let eu = u * u * u * u;
        let g = gully(a, v);
        let g2 = gully(a - 0.045 * Ld, v - 1.2);
        let slope = (g - g2) * 3.3 * (1.0 - 0.92 * smoothstep(0.35, 0.85, abs(u))) * (0.35 + 0.65 * smoothstep(4.0, 40.0, v)) / (1.0 + soft * 1.1);
        let li = smoothstep(0.08, 0.92, 0.46 + u * 0.72 * Ld + slope);
        let se = 0.10 + 0.25 * eu + 0.22 * soft;
        let brk = vn(vec2<f32>(a * 7.0 + 3.0, v * 0.10)) - 0.5;
        let sn = smoothstep(-se, se, (45.0 - v) / 24.0 + (g - 0.56) * (2.0 - 1.2 * eu) + brk * 0.9) * smoothstep(74.0, 54.0, v + 26.0 * u * u);
        var rock = mix(hex(0x514A72u), hex(0x3E5A78u), smoothstep(40.0, 112.0, v)) * (0.62 + 0.62 * mix(g, 0.5, smoothstep(0.5, 0.95, abs(u)) * 0.8));
        let wd1 = vn(vec2<f32>(x * 0.075, h * 0.16 + 30.0)) * 0.6 + vn(vec2<f32>(x * 0.24, h * 0.46)) * 0.4;
        rock = mix(rock, hex(0x243F55u), smoothstep(0.40, 0.62, wd1) * smoothstep(58.0, 88.0, v) * 0.7);
        let rl = rock * (c_amb * 0.95 + c_lit * li * 1.0);
        // snow: blue in the shade, the hour's own colour in the light
        let sl = mix(c_amb * vec3<f32>(0.98, 1.04, 1.14), c_lit * vec3<f32>(0.74, 0.86, 0.90) + vec3<f32>(0.10, 0.17, 0.29) * (1.0 - 0.5 * noon), li);
        var m = mix(rl, sl, sn);
        m = mix(m, c_haze, 0.06 + 0.70 * exp(-h / 24.0));
        c = mix(c, m, fin);
    }
    // a belt of cloud across the mountain's foot
    let bn = fbm3(vec2<f32>(x * 0.014 + T * 0.007, h * 0.075 - 3.0));
    let belt = smoothstep(0.40, 0.68, bn) * bump((h - 36.0) / 12.0);
    c = mix(c, mix(c_mist, c_mid, 0.30), belt * 0.70);

    // far hills, two ranges
    let h0 = 17.0 + 12.0 * vn(vec2<f32>(x * 0.018 + 3.0, 21.0)) + 3.0 * vn(vec2<f32>(x * 0.07, 25.0));
    c = mix(c, mix(hex(0x5A5C94u) * (c_amb + c_lit * 0.30), c_haze, 0.30 + 0.55 * exp(-h / 10.0)), aaw(h - h0, 1.2 + soft) * 0.9);
    let h1 = 8.0 + 13.0 * vn(vec2<f32>(x * 0.026 + 7.0, 1.0)) + 5.0 * vn(vec2<f32>(x * 0.085, 5.0)) + 1.8 * vn(vec2<f32>(x * 0.33, 6.0));
    let fs1 = vn(vec2<f32>(x * 0.085 + h * 0.10, h * 0.06)) - vn(vec2<f32>(x * 0.085 + h * 0.10 + 0.5, h * 0.06 + 0.1));
    let far = mix(hex(0x34486Eu) * (c_amb * 0.95 + c_lit * (0.24 + 0.50 * fs1)), c_haze, 0.10 + 0.62 * exp(-h / 7.0));
    c = mix(c, far, aaw(h - h1, 1.2 + soft));
    // the wooded shore, cherry trees among the pines
    let h2 = 5.0 + 3.0 * vn(vec2<f32>(x * 0.06, 2.0)) + 4.4 * vn(vec2<f32>(x * 0.27, 8.0)) + 2.0 * vn(vec2<f32>(x * 0.7, 18.0));
    let wi = aaw(h - h2, 1.2 + soft);
    if (wi > 0.0) {
        let tp = vec2<f32>(x * 0.30, h * 0.40);
        let l2 = sat(0.34 + (vn(tp) - vn(tp + vec2<f32>(-0.4 * Ld, -0.6))) * 1.4 + (h - h2) * 0.05);
        var w = mix(hex(0x1A2F3Cu), hex(0x5C7E54u), l2) * (c_amb * 0.8 + c_lit * 0.6 * l2);
        w = mix(w, hex(0xE58CAAu) * (c_amb * 0.62 + c_lit * 0.62 * (0.3 + l2)), smoothstep(0.50, 0.66, vn(vec2<f32>(x * 0.10 + 2.0, h * 0.10))) * 0.85);
        w = mix(w, c_haze, 0.10 + 0.40 * exp(-h / 3.0));
        c = mix(c, w, wi);
    }
    return c;
}

// the three-storey pagoda: u from its axis, v up from its foot
fn pagoda(u: f32, v: f32) -> vec4<f32> {
    var c = vec4<f32>(0.0);
    if (abs(u) > 16.0 || v > 38.0 || v < -2.0) { return c; }
    let st = clamp(floor(v / 8.5), 0.0, 2.0);
    let lv = v - st * 8.5;
    let k = 1.0 - st * 0.14;
    let au = abs(u);
    let side = sat(0.55 + Ld * u / 12.0);
    let lt = c_amb * 0.70 + c_lit * 0.75 * side;
    let wall = box(vec2<f32>(u, lv - 2.0), vec2<f32>(5.8 * k, 3.0));
    let post = max(aa(abs(au - 5.2 * k) - 0.55), aa(abs(au - 2.0 * k) - 0.35));
    var wc = mix(hex(0xCDB49Cu), hex(0xB8321Eu), post) * lt;
    // the rooms are lit
    wc = mix(wc, mix(hex(0x3A2F3Au) * lt, vec3<f32>(1.0, 0.66, 0.28), lamp), aa(box(vec2<f32>(au * 0.92 - 1.8 * k, lv - 2.0), vec2<f32>(1.5, 1.5))) * (1.0 - 0.6 * post));
    wc = mix(wc, hex(0xA8301Eu) * lt, aa(abs(lv - 0.0) - 0.5));
    wc *= 1.0 - 0.45 * smoothstep(2.8, 4.6, lv);
    c = mix(c, vec4<f32>(wc, 1.0), aa(wall));
    let ru = au / (13.0 * k);
    let rtop = 9.2 - 4.6 * pow(sat(ru), 0.55) + 2.4 * ru * ru * ru;
    let rbot = 4.0 + 2.3 * ru * ru * ru;
    let roof = max(max(lv - rtop, rbot - lv), au - 13.0 * k);
    let tile = 0.86 + 0.14 * sin(u * 3.6);
    var rc = mix(hex(0x1D2438u), hex(0x6E7C94u), sat((lv - 4.6) / 4.0) * side) * tile * (lt + 0.05);
    rc += c_lit * 0.42 * smoothstep(-1.2, -0.2, lv - rtop) * side;
    rc = mix(rc, vec3<f32>(1.0, 0.52, 0.20) * 0.62, lamp * smoothstep(1.3, 0.2, lv - rbot) * (1.0 - ru * 0.7));    // light under the eaves
    c = mix(c, vec4<f32>(rc, 1.0), aa(roof));
    let fin = min(min(box(vec2<f32>(u, v - 30.0), vec2<f32>(0.5, 6.5)), box(vec2<f32>(u, v - 28.0), vec2<f32>(1.7, 0.7))), box(vec2<f32>(u, v - 31.0), vec2<f32>(1.3, 0.5)));
    return mix(c, vec4<f32>(hex(0xC49A4Cu) * (lt + 0.1), 1.0), aa(fin));
}

// the headland on the left with the pagoda in its trees: x from the left edge, v up from its waterline
fn headland(x: f32, v: f32) -> vec4<f32> {
    if (x > 112.0 || v > 50.0) { return vec4<f32>(0.0); }
    var c = pagoda((x - pagx) / 1.12, (v - 8.0) / 1.12);
    let edge = smoothstep(108.0, 74.0, x);
    let top = edge * (9.0 + 8.0 * vn(vec2<f32>(x * 0.10, 3.0)) + 6.0 * vn(vec2<f32>(x * 0.24, 7.0)) + 10.0 * bump((x - 30.0) / 22.0) - 6.0 * bump((x - pagx) / 9.0)) + 1.2 * vn(vec2<f32>(x * 0.7, 3.0)) - 1.0;
    let tp = vec2<f32>(x * 0.17, v * 0.21);
    let t0 = vn(tp) + 0.5 * vn(tp * 2.3 + 3.0);
    let t1 = vn(tp + vec2<f32>(0.30 * Ld, 0.42)) + 0.5 * vn(tp * 2.3 + 3.0 + vec2<f32>(0.6 * Ld, 0.9));
    let l = sat(0.32 + (t0 - t1) * 1.1 + 0.30 * exp((v - top) / 3.0));
    let sak = smoothstep(0.46, 0.56, vn(vec2<f32>(x * 0.075 + 4.0, v * 0.05 + 1.0)));
    var w = mix(hex(0x14262Eu), hex(0x54734Au), l) * (c_amb * 0.8 + c_lit * 0.7 * l);
    w = mix(w, mix(hex(0x8E3F68u), hex(0xFFB6CAu), l) * (c_amb * 0.62 + c_lit * 0.62 * (0.25 + l)), sak * 0.92);
    w = mix(w, hex(0x2A2630u) * (c_amb + c_lit * 0.3), smoothstep(2.4, 1.0, v + vn(vec2<f32>(x * 0.4, 1.0)) * 1.6));
    let a = aa(v - top) * step(-0.5, v);
    c = mix(c, vec4<f32>(w, 1.0), a);
    return c;
}

// the old pine on its rock at the right: x from the right edge, v up from the water
const PADS = array<vec3<f32>, 6>(vec3<f32>(68.0, 27.0, 12.0), vec3<f32>(9.0, 24.0, 11.0), vec3<f32>(47.0, 33.0, 14.0), vec3<f32>(4.0, 39.0, 13.0), vec3<f32>(30.0, 43.0, 12.0), vec3<f32>(17.0, 52.0, 13.0));
fn pine(x: f32, v: f32, sway: f32) -> vec4<f32> {
    if (x > 92.0 || v > 62.0) { return vec4<f32>(0.0); }
    var c = vec4<f32>(0.0);
    let rk = vn(vec2<f32>(x * 0.16, v * 0.22)) * 0.6 + vn(vec2<f32>(x * 0.45, v * 0.6)) * 0.4;
    let rtop = 11.0 * sqrt(max(0.0, 1.0 - pow(abs(x - 14.0) / 47.0, 2.0))) + (rk - 0.5) * 5.0;
    let rl = sat(0.25 + (v / 11.0) * 0.45 + (rk - 0.5) * 1.5 - Ld * (x - 30.0) * -0.004);
    c = mix(c, vec4<f32>(mix(hex(0x1C1E2Cu), hex(0x8A8078u), rl) * (c_amb * 0.75 + c_lit * 0.6 * rl), 1.0), aa(v - rtop) * step(-0.5, v));
    let p = vec2<f32>(x + sway * v * 0.02, v);
    var t = seg(p, vec2<f32>(14.0, 6.0), vec2<f32>(20.0, 22.0), 3.0, 2.3);
    t = min(t, seg(p, vec2<f32>(20.0, 22.0), vec2<f32>(12.0, 36.0), 2.3, 1.6));
    t = min(t, seg(p, vec2<f32>(12.0, 36.0), vec2<f32>(17.0, 50.0), 1.6, 0.8));
    t = min(t, seg(p, vec2<f32>(19.0, 21.0), vec2<f32>(48.0, 30.0), 1.7, 1.0));
    t = min(t, seg(p, vec2<f32>(48.0, 30.0), vec2<f32>(68.0, 25.0), 1.0, 0.6));
    c = mix(c, vec4<f32>(mix(hex(0x2A1C22u), hex(0x9A6248u), sat(0.4 + 0.5 * vn(p * vec2<f32>(0.7, 0.3)))) * (c_amb * 0.7 + c_lit * 0.6), 1.0), aa(t));
    // cushions of needles
    for (var i = 0; i < 6 + Z; i++) {
        let k = f32(i);
        let ct = vec2<f32>(PADS[i].x, PADS[i].y);
        let rr = vec2<f32>(PADS[i].z, 5.2);
        let e = (p - ct) / rr;
        if (dot(e, e) > 2.4) { continue; }
        let nn = vn(p * vec2<f32>(0.75, 0.55) + k * 9.0);
        let d = (length(vec2<f32>(e.x, e.y * select(1.0, 1.7, e.y < 0.0))) - 1.0) * 5.2 + (nn - 0.5) * 3.4;
        let l = sat(0.32 + e.y * 0.45 + (nn - 0.5) * 0.9 - Ld * e.x * 0.18);
        c = mix(c, vec4<f32>(mix(hex(0x142C30u), hex(0x8CA864u), l) * (c_amb * 0.95 + c_lit * 0.95 * l) + c_lit * 0.20 * smoothstep(0.3, 1.0, e.y), 1.0), aa(d));
    }
    return c;
}

fn village(c0: vec3<f32>, u: f32, h: f32) -> vec3<f32> {
    if (u < -10.0 || u > 66.0 || h > 60.0) { return c0; }
    var c = c0;
    // smoke from one hearth, leaning with the wind
    let sh = h - 10.0;
    if (sh > 0.0) {
        let sxo = u - 27.0 - sh * 0.22 - sin(sh * 0.15 - T * 0.35) * (0.5 + sh * 0.11);
        let sm = bump(sxo / (1.0 + sh * 0.085)) * smoothstep(0.0, 5.0, sh) * smoothstep(44.0, 8.0, sh) * (0.65 + 0.5 * vn(vec2<f32>(u * 0.2, sh * 0.16 - T * 0.5)));
        c = mix(c, c_mist, sm * 0.50);
    }
    let id = clamp(floor(u / 15.0), 0.0, 3.0);
    let r = fract(id * 0.618 + 0.37);
    let s = 0.92 + 0.46 * r;
    let x = (u - id * 15.0 - 7.5 + (r - 0.5) * 3.0) / s;
    let y = (h - 0.4 - fract(id * 0.43) * 4.0) / s;
    let li = sat(0.60 - x * 0.07);
    let lt = c_amb * 0.55 + c_lit * 0.60 * li;
    let wall = box(vec2<f32>(x, y - 1.6), vec2<f32>(4.1, 2.4));
    var w = hex(0xE6D6C0u) * lt * (1.0 - 0.35 * smoothstep(2.0, 4.0, y));
    w = mix(w, mix(hex(0x4A3A3Cu) * lt, vec3<f32>(1.0, 0.74, 0.36), 0.15 + 0.85 * lamp), aa(box(vec2<f32>(abs(x) - 1.8, y - 1.7), vec2<f32>(0.8, 1.0))));
    c = mix(c, w, aa(wall * s));
    let roof = max(max(3.2 - y, (y - 8.8) * 0.75 + max(abs(x) - 1.8 - r, 0.0) * 0.78), y - 8.2);
    c = mix(c, mix(hex(0x5D4A48u), hex(0xB99A6Au), sat(li * 0.6 + (y - 4.0) * 0.10)) * lt, aa(roof * s));
    return c;
}


// the gate, whole in one key window, a post on either side of its icon: u from its axis, v up from the water
fn torii(u: f32, v: f32) -> vec4<f32> {
    var c = vec4<f32>(0.0);
    if (abs(u) > 44.0 || v > 72.0) { return c; }
    let red = hex(0xE8391Eu);
    let au = abs(u);
    let s = sign(u);
    // weather: the lacquer is worn in streaks
    let worn = 0.86 + 0.20 * vn(vec2<f32>(u * 0.9, v * 0.10)) + 0.06 * vn(vec2<f32>(u * 0.2, v * 0.9));
    // the four outrigger legs and their ties
    let lx = min(abs(au - 17.5), abs(au - 34.5));
    let legs = max(lx - 1.7, v - 27.0);
    let ties = min(box(vec2<f32>(au - 26.0, v - 21.5), vec2<f32>(11.5, 1.3)), box(vec2<f32>(au - 26.0, v - 11.0), vec2<f32>(10.5, 1.1)));
    let lc = red * worn * (c_amb * 0.55 + c_lit * 0.36);
    c = mix(c, vec4<f32>(lc * 0.80, 1.0), aa(min(legs, ties)));
    c = mix(c, vec4<f32>(hex(0x2A2534u) * (c_amb + 0.3), 1.0), aa(box(vec2<f32>(lx, v - 27.6), vec2<f32>(2.7, 1.0))));
    // the two great posts, leaning in a little
    let px0 = 26.5 - v * 0.040;
    let hw = 4.3 - v * 0.012;
    let pu = (au - px0) * s;
    let post = max(abs(pu) - hw, v - 57.0);
    let nu = clamp(pu / hw, -1.0, 1.0);
    let ny = sat(0.5 + 0.62 * nu * Ld);
    var lit = 0.14 + 0.95 * ny * ny;
    lit *= 1.0 - 0.50 * smoothstep(46.0, 56.0, v);
    lit *= 1.0 - 0.35 * bump((v - 40.0) / 3.0);
    var pc = red * worn * (c_amb * 0.62 + c_lit * lit) + c_mid * 0.30 * smoothstep(0.62, 1.0, -nu * Ld);
    pc += c_lit * 0.34 * bump((nu - 0.52 * Ld) / 0.16) * smoothstep(56.0, 40.0, v);
    pc = mix(pc, hex(0x221E2Cu) * (c_amb + 0.6 * lit), smoothstep(7.6, 6.6, v));
    c = mix(c, vec4<f32>(pc, 1.0), aa(post));
    // nuki, the lower beam, its wedges
    let nk = box(vec2<f32>(u, v - 45.5), vec2<f32>(34.0, 2.6));
    c = mix(c, vec4<f32>(red * worn * (c_amb * 0.55 + c_lit * mix(0.22, 0.88, smoothstep(43.0, 48.0, v))), 1.0), aa(nk));
    c = mix(c, vec4<f32>(hex(0x7A1A12u) * (c_amb + c_lit * 0.4), 1.0), aa(box(vec2<f32>(au - 31.6, v - 45.5), vec2<f32>(1.0, 3.6))));
    // the tablet
    let tb = box(vec2<f32>(u, v - 52.0), vec2<f32>(3.6, 4.6));
    c = mix(c, vec4<f32>(hex(0xD9A646u) * (c_amb * 0.5 + c_lit * 0.65), 1.0), aa(tb));
    c = mix(c, vec4<f32>(hex(0x1B2B38u), 1.0), aa(tb + 1.1));
    // shimaki and kasagi, rising to the ends
    let lift = 5.0 * pow(au / 40.0, 2.4);
    let kv = v - 56.5 - lift;
    let shi = max(abs(kv - 1.6) - 2.1, au - 36.0 - kv * 0.4);
    c = mix(c, vec4<f32>(red * worn * (c_amb * 0.55 + c_lit * mix(0.16, 0.95, sat(kv / 3.4))), 1.0), aa(shi));
    let kas = max(abs(kv - 5.3) - 2.0, au - 38.2 - kv * 0.30);
    c = mix(c, vec4<f32>(mix(hex(0x17161Fu), hex(0x6E7086u), smoothstep(4.0, 7.2, kv)) * (c_amb * 0.8 + c_lit * 0.6) + c_lit * 0.36 * smoothstep(6.2, 7.0, kv), 1.0), aa(kas));
    return c;
}

// the boat, bow to the right: u along it, v up from the water
fn boat(u: f32, v: f32) -> vec4<f32> {
    var c = vec4<f32>(0.0);
    if (abs(u) > 46.0 || v > 42.0) { return c; }
    let wood = hex(0x7A4A30u);
    let um = u + 3.5;                 // the man and his pole, clear of the icon
    let uv = vec2<f32>(um, v);
    // the lantern at the bow lights what is turned to it
    let warm = vec3<f32>(1.0, 0.50, 0.18) * lamp;
    let sw = sin(T * 0.55) * 2.0;
    let pa0 = vec2<f32>(-39.0 - sw, 0.0);
    let pa1 = vec2<f32>(-25.0 + sw * 0.5, 38.0);
    let pole = seg(uv, pa0, pa1, 0.95, 0.80);
    let mu = um + 19.0 + (v - 8.0) * 0.10;
    let wa = (v - 15.0) / 9.0;
    let bw = 3.1 + 1.9 * wa * wa - 2.6 * smoothstep(21.5, 24.5, v);
    let body = max(abs(mu) - bw, max(v - 24.6, 5.0 - v)) * 0.9;
    let ml = sat(0.5 + Ld * mu / 7.0);
    let wl = warm * sat(0.35 + mu / 6.0) * 0.42;
    let fold = 1.0 - 0.30 * step(0.0, 14.0 - v) * bump((mu + 0.5) / 0.8) - 0.18 * bump((mu - 1.8 + (v - 18.0) * 0.3) / 0.8);
    c = mix(c, vec4<f32>(hex(0x35508Cu) * fold * (c_amb * 0.70 + c_lit * 0.85 * ml + wl * 1.6), 1.0), aa(body));
    c = mix(c, vec4<f32>(hex(0xC8402Eu) * (c_amb * 0.6 + c_lit * 0.5 + wl), 1.0), aa(max(abs(mu) - bw, abs(v - 14.8) - 1.0)));
    c = mix(c, vec4<f32>(hex(0xB88A50u) * (c_amb * 0.6 + c_lit * 0.55), 1.0), aa(pole));
    let ha = mix(pa0, pa1, 0.62);
    let hb = mix(pa0, pa1, 0.42);
    let arm = min(seg(uv, vec2<f32>(-20.6, 21.8), ha + vec2<f32>(2.2, -0.4), 2.0, 1.5), seg(uv, vec2<f32>(-19.6, 20.0), hb + vec2<f32>(2.2, 0.6), 1.9, 1.6));
    c = mix(c, vec4<f32>(hex(0x5470A8u) * (c_amb * 0.70 + c_lit * 0.75 * ml + wl), 1.0), aa(arm));
    let hands = min(length(uv - ha), length(uv - hb)) - 1.35;
    let head = length(vec2<f32>(mu + 0.9, v - 26.6)) - 2.7;
    c = mix(c, vec4<f32>(hex(0xE3AE88u) * (c_amb * 0.5 + c_lit * 0.55 + wl), 1.0), aa(min(head, hands)));
    let hat = max(27.2 - v + abs(mu + 0.8) * 0.10, (v - 33.0) * 0.82 + abs(mu + 0.8) * 0.60);
    c = mix(c, vec4<f32>(hex(0xE0BE7Au) * (0.88 + 0.12 * sin((v + abs(mu) * 0.6) * 3.0)) * (c_amb * 0.5 + c_lit * (0.20 + 0.75 * ml) + wl * 0.8), 1.0), aa(hat));
    // the cabin: a bent-bamboo roof, lit from inside
    let cu = (u - 1.5) / 14.0;
    let arch = 6.0 + 14.0 * sqrt(max(0.0, 1.0 - pow(abs(cu), 2.7)));
    let cab = max(max(v - arch, abs(u - 1.5) - 14.0), 5.0 - v);
    let weave = 0.82 + 0.18 * sin(u * 2.1) * sin(v * 2.1);
    let cl = sat(0.42 + Ld * cu * 0.45 + (v - 13.0) * 0.055);
    c = mix(c, vec4<f32>(hex(0xB2844Cu) * weave * (c_amb * 0.52 + c_lit * 0.80 * cl + warm * 0.30 * sat(cu)), 1.0), aa(cab));
    c = mix(c, vec4<f32>(hex(0x5A3820u) * (c_amb * 0.6 + c_lit * 0.6 * cl), 1.0), aa(max(abs(abs(u - 1.5) - 8.5) - 0.6, cab)));
    let win = max(box(vec2<f32>(u - 1.5, v - 11.5), vec2<f32>(6.0, 3.6)), cab);
    let shoji = 0.62 + 0.38 * step(0.22, abs(fract((u - 1.5) / 4.0) - 0.5) * 2.0);
    c = mix(c, vec4<f32>(mix(hex(0xB9A58Cu) * c_amb, vec3<f32>(1.0, 0.66, 0.30), 0.2 + 0.7 * lamp) * shoji, 1.0), aa(win));
    // hull: low amidships, a long raised bow; planks, a wet dark foot
    let t = clamp((u + 34.0) / 70.0, 0.0, 1.0);
    let sheer = 6.2 + 13.0 * pow(t, 5.0) + 4.5 * pow(1.0 - t, 4.0);
    let ends = max(u - 26.0 - v * 0.75, -u - 32.5 - v * 0.28);
    let hull = max(max(v - sheer, ends), -v - 0.5);
    let hl = 0.30 + 0.70 * sat(v / sheer);
    var hc = wood * (0.85 + 0.25 * vn(vec2<f32>(u * 0.18, v * 1.6))) * (c_amb * 0.65 + c_lit * 0.62 * hl + warm * 0.5 * smoothstep(5.0, 32.0, u));
    hc *= 1.0 - 0.35 * bump((v - sheer * 0.52) / 0.6);
    hc = mix(hc, hex(0xC89860u) * (c_amb * 0.5 + c_lit * 0.70 + warm * 0.4 * smoothstep(5.0, 32.0, u)), smoothstep(-2.1, -1.5, v - sheer));
    c = mix(c, vec4<f32>(hc, 1.0), aa(hull));
    // lantern on a bent rod at the bow
    let uw = vec2<f32>(u, v);
    let rod = min(seg(uw, vec2<f32>(24.0, 8.0), vec2<f32>(24.5, 28.0), 0.6, 0.5), seg(uw, vec2<f32>(24.5, 28.0), vec2<f32>(31.0, 29.5), 0.5, 0.4));
    c = mix(c, vec4<f32>(hex(0x3A2820u), 1.0), aa(rod));
    let lp = vec2<f32>(u - 31.0, v - 22.0);
    let ln = length(lp / vec2<f32>(4.6, 5.8)) - 1.0;
    let lcx = mix(vec3<f32>(0.92, 0.34, 0.12), vec3<f32>(1.0, 0.88, 0.58), sat(-ln * 1.3)) * (0.62 + 0.42 * lamp) * (0.90 + 0.10 * step(0.4, fract(lp.y * 0.5)));
    c = mix(c, vec4<f32>(lcx, 1.0), aa(ln * 4.6));
    c = mix(c, vec4<f32>(hex(0x2A1C1Au), 1.0), aa(box(vec2<f32>(lp.x, abs(lp.y) - 5.8), vec2<f32>(2.2, 0.8))));
    return c;
}

// the cherry wood, in corner coordinates (x from the side edge, y down): the distance to it
const BOUGH = array<vec4<f32>, 9>(vec4<f32>(-12.0, 36.0, 22.0, 18.0), vec4<f32>(22.0, 18.0, 56.0, 9.0), vec4<f32>(56.0, 9.0, 90.0, 13.0), vec4<f32>(90.0, 13.0, 124.0, 29.0), vec4<f32>(22.0, 18.0, 38.0, -6.0), vec4<f32>(96.0, 15.0, 106.0, 44.0), vec4<f32>(-2.0, 31.0, 7.0, 58.0), vec4<f32>(7.0, 58.0, 5.0, 96.0), vec4<f32>(48.0, 11.0, 68.0, 33.0));
const THICK = array<vec2<f32>, 9>(vec2<f32>(5.4, 4.0), vec2<f32>(4.6, 3.4), vec2<f32>(3.4, 2.4), vec2<f32>(2.4, 0.9), vec2<f32>(2.4, 1.6), vec2<f32>(1.3, 0.5), vec2<f32>(2.8, 1.7), vec2<f32>(1.7, 0.6), vec2<f32>(1.4, 0.5));
fn wood_d(p: vec2<f32>) -> f32 {
    var d = 1e4;
    for (var i = 0; i < 9 + Z; i++) {
        let b = BOUGH[i];
        d = min(d, seg(p, b.xy, b.zw, THICK[i].x, THICK[i].y));
    }
    return d;
}

// a ball of blossom by its number: corner x, y, size, nearness; far ones first
const BALLS = array<vec4<f32>, 20>(
        vec4<f32>(36.0, 0.0, 17.0, 0.10), vec4<f32>(74.0, 21.0, 11.0, 0.10), vec4<f32>(-1.0, 70.0, 15.0, 0.15), vec4<f32>(112.0, 14.0, 12.0, 0.15), vec4<f32>(86.0, 0.0, 14.0, 0.20),
        vec4<f32>(20.0, 32.0, 8.0, 0.25), vec4<f32>(4.0, 28.0, 17.0, 0.50), vec4<f32>(46.0, 20.0, 9.0, 0.55), vec4<f32>(91.0, 2.0, 12.0, 0.55), vec4<f32>(6.0, 95.0, 10.0, 0.55),
        vec4<f32>(125.0, 30.0, 9.5, 0.60), vec4<f32>(69.0, 34.0, 8.0, 0.70), vec4<f32>(106.0, 45.0, 8.5, 0.70), vec4<f32>(27.0, 9.0, 16.0, 0.80), vec4<f32>(67.0, 5.0, 15.0, 0.85),
        vec4<f32>(1.0, 53.0, 14.0, 0.90), vec4<f32>(8.0, 7.0, 20.0, 1.0), vec4<f32>(104.0, 21.0, 11.0, 1.0), vec4<f32>(5.0, 79.0, 11.0, 0.95), vec4<f32>(48.0, -1.0, 12.0, 1.0));
fn ball(k: i32) -> vec4<f32> { return BALLS[k]; }

fn cherry(c0: vec3<f32>, q: vec2<f32>, gust: vec2<f32>) -> vec3<f32> {
    var c = c0;
    let left = q.x < V.x * 0.5;
    let sg = select(-1.0, 1.0, left);
    let ex = select(V.x - q.x, q.x, left);
    let reach = sat(ex / 120.0 + q.y / 200.0);
    let sway = vec2<f32>(sin(T * 0.47 + q.y * 0.012 + sg), cos(T * 0.61 + ex * 0.02 + sg)) * (2.1 - 1.7 * calm) * (0.25 + 0.75 * reach);
    let g2 = vec2<f32>(gust.x * sg, gust.y) * reach;
    var cp = vec2<f32>(ex, q.y) + sway + g2;
    if (!left) { cp = vec2<f32>(cp.x * 0.93 + cp.y * 0.10 - 1.0, cp.y * 1.06 - cp.x * 0.09 + 5.0); }
    if (cp.y > 122.0 || cp.x > 148.0) { return c; }
    let lpos = mix(vec2<f32>(fx - 100.0, hz - 97.0), vec2<f32>(fx + 100.0, hz - 99.0), sat(Ld * 0.5 + 0.5));
    // the bark, light along the upper edge and on the sun's side
    let d0 = wood_d(cp);
    if (d0 < 1.5) {
        let up = wood_d(cp + vec2<f32>(1.0 * Ld * sg, -1.7));
        let wt = vn(cp * vec2<f32>(0.30, 1.0) + 3.0);
        let wl = sat(0.25 + (up - d0) * 0.36 + (wt - 0.5) * 0.7);
        c = mix(c, mix(hex(0x1E1218u), hex(0x9A6A52u), wl) * (c_amb * 0.75 + c_lit * 0.75 * wl), aa(d0));
    }
    // the balls, eleven things to each: nine flowers, two buds
    var i = 0;
    loop {
        if (i >= 220 + Z) { break; }
        let k = i / 11;
        let b = ball(k);
        let kf = f32(k) + select(40.0, 0.0, left);
        let jt = vec2<f32>(hash(vec2<f32>(kf, 2.0)), hash(vec2<f32>(kf, 5.0))) - 0.5;
        let ct = b.xy + jt * 5.0 + vec2<f32>(sin(T * 0.83 + kf * 1.9), cos(T * 0.69 + kf * 2.3)) * (0.5 + 0.7 * b.w) * (1.0 - 0.8 * calm);
        let br = b.z * (0.94 + 0.16 * hash(vec2<f32>(kf, 8.0)));
        let dc = cp - ct;
        if (dot(dc, dc) > (br + 15.0) * (br + 15.0)) { i += 11; continue; }
        // where it stands against the light
        let vc = vec2<f32>(select(V.x - ct.x, ct.x, left), ct.y);
        let tl = lpos - vc;
        let tn = normalize(tl) * vec2<f32>(sg, 1.0);
        let thr = exp(-length(tl) / 75.0) * (0.35 + 0.65 * max(sun_up, night * 0.7));
        let far = 1.0 - b.w;
        let j = i - k * 11;
        if (j == 0) {
            // the dark inside of the ball
            let nn = vn(cp * 0.30 + kf);
            let ms = smoothstep(2.0 + 3.0 * far, -3.0 - 2.0 * far, length(dc) - br * 0.92 + (nn - 0.5) * 9.0);
            let mc = hex(0xB04E7Cu) * (c_fa * 0.62 + c_fl * 0.30 * sat(0.5 + 0.5 * dot(dc, tn) / br));
            c = mix(c, mix(mc, c_mid, far * 0.30), ms * 0.90);
        }
        let fj = f32(8 - j);
        let r1 = hash(vec2<f32>(kf, f32(j) + 11.0));
        let r2 = hash(vec2<f32>(kf, f32(j) + 31.0));
        if (j < 9) {
            let rad = sqrt((fj + 0.35) / 9.0) * 0.90;
            let an = fj * 2.39996 + kf * 1.3 + (r1 - 0.5) * 0.5;
            let nr = vec2<f32>(cos(an), sin(an)) * rad;
            let o = dc - nr * br;
            let R = min(br * (0.46 + 0.12 * r2), 9.2);
            if (dot(o, o) < R * R * 2.4) {
                let li = sat(0.40 + 0.62 * dot(nr, tn) - 0.20 * nr.y + (r2 - 0.5) * 0.25) * (0.72 + 0.32 * b.w);
                var fc = flower(c, o, R, r1 * 6.283 + kf, nr, li, thr * (0.35 + 0.9 * sat(dot(nr, tn) + 0.3)), 1.0 + 2.6 * far * far, 1.0);
                c = mix(c, fc, 1.0 - 0.34 * far);
            }
        } else if (b.w > 0.4) {
            let s = vec2<f32>((r1 - 0.5) * br * 1.3, br * 0.55);
            let e = s + vec2<f32>((r2 - 0.5) * 5.0, br * (0.55 + 0.35 * r2) + 2.0 * sin(T * 0.9 + kf + f32(j)) * 0.2);
            c = bud(c, dc, s, e, 0.80 + 0.25 * b.w, 0.8);
        }
        i++;
    }
    return c;
}

// paper lanterns on a cord from the left branch: o from the middle of one
fn hung(c0: vec3<f32>, o: vec2<f32>, s: f32) -> vec3<f32> {
    var c = c0;
    c += vec3<f32>(1.0, 0.36, 0.12) * lamp * 0.42 * (exp(-length(o) / (11.0 * s)) - 0.03) * step(length(o), 38.0 * s);
    c = mix(c, vec3<f32>(0.10, 0.06, 0.08), aa(max(abs(o.x) - 0.5, max(o.y, -o.y - 46.0))) * 0.9);
    let e = o / s;
    if (abs(e.x) > 12.0 || abs(e.y) > 20.0) { return c; }
    let d = (length(vec2<f32>(e.x / 8.6, e.y / 10.6)) - 1.0) * 8.6 * s;
    let rib = 0.5 + 0.5 * cos(e.y * 2.25);
    let nx = e.x / (8.6 * sqrt(max(1.0 - e.y * e.y / 112.0, 0.05)));
    let hot = exp(-dot(e * vec2<f32>(0.14, 0.11), e * vec2<f32>(0.14, 0.11)) * 1.5);
    var lc = mix(vec3<f32>(0.42, 0.05, 0.05), vec3<f32>(0.98, 0.34, 0.12), hot * lamp + 0.10);
    lc = mix(lc, vec3<f32>(1.0, 0.70, 0.36), smoothstep(0.55, 1.0, hot) * lamp * 0.8) * (0.80 + 0.20 * rib);
    lc += c_lit * 0.22 * sat(nx * Ld - 0.3) + c_amb * 0.12;
    c = mix(c, lc, aa(d));
    let cap = min(box(vec2<f32>(e.x, abs(e.y) - 10.4), vec2<f32>(4.6, 1.1)), max(abs(e.x) - 0.8, abs(e.y - 14.0) - 3.0)) * s;
    return mix(c, vec3<f32>(0.11, 0.07, 0.09) + c_lit * 0.10, aa(cap));
}

fn stone(c0: vec3<f32>, u: f32, v: f32) -> vec3<f32> {
    var c = c0;
    c += vec3<f32>(0.95, 0.50, 0.16) * 0.62 * lamp * max(exp(-length(vec2<f32>(u, v - 24.0)) / 12.0) - 0.07, 0.0);
    if (abs(u) > 22.0 || v > 48.0 || v < -3.0) { return c; }
    let au = abs(u);
    var d = box(vec2<f32>(u, v - 1.5), vec2<f32>(9.0, 2.5));
    d = min(d, max(au - 3.8 - 0.03 * (v - 10.0) * (v - 10.0), abs(v - 9.0) - 7.0));
    d = min(d, box(vec2<f32>(u, v - 17.0), vec2<f32>(8.2, 1.9)));
    d = min(d, box(vec2<f32>(u, v - 24.0), vec2<f32>(6.0, 5.6)));
    let ru = au / 14.5;
    let roof = max(v - (40.0 - 10.5 * pow(sat(ru), 0.6) + 1.8 * ru * ru), 28.6 + 1.9 * ru * ru - v);
    d = min(d, max(roof, au - 14.5));
    d = min(d, length(vec2<f32>(u, (v - 41.6) * 0.8)) - 2.5);
    let tx = vn(vec2<f32>(u * 0.7, v * 0.7)) * 0.6 + vn(vec2<f32>(u * 0.22 + 5.0, v * 0.22)) * 0.4;
    let li = sat(0.50 + u * 0.045 + (tx - 0.5) * 0.7);
    var s = mix(hex(0x5E6470u), hex(0xB4B0A8u), li) * (c_amb * 0.55 + c_lit * 0.52 * li);
    s = mix(s, hex(0x6E8644u) * (c_amb * 0.5 + c_lit * 0.5), smoothstep(0.50, 0.66, tx) * smoothstep(26.0, 36.0, v) * 0.75);
    s *= 1.0 - 0.45 * bump((v - 27.6) / 1.6) - 0.35 * bump((v - 14.4) / 1.4);
    c = mix(c, s, aa(d));
    let w = box(vec2<f32>(u, v - 23.6), vec2<f32>(3.4, 3.9));
    let wc = mix(hex(0xA5805Au) * c_amb, vec3<f32>(1.0, 0.80, 0.42), 0.30 + 0.70 * lamp);
    c = mix(c, wc * (1.0 - 0.45 * aa(min(abs(u) - 0.5, abs(v - 23.6) - 0.5))), aa(w));
    return c;
}


fn setup() {
    T = f.time * f.speed;
    V = view_size();
    tall = V.y > V.x;
    hz = select(136.0, 240.0, tall);
    fx = select(240.0, 136.0, tall);
    hour();
    pagx = 67.0;
}
// 1 in the middle of a window, 0 at its rim
fn calm_at(pp: vec2<f32>) -> f32 {
    let wc = abs(fract((pp - vec2<f32>(40.0, 37.5)) / vec2<f32>(100.0, 99.0) + 0.5) - 0.5) * vec2<f32>(100.0, 99.0);
    return filled(pp) * smoothstep(36.0, 14.0, length(max(wc - vec2<f32>(8.0), vec2<f32>(0.0))) + 8.0);
}
// the finish: the user's strength, a soft shoulder, the middle of each window quieter than its rim
fn tone(c0: vec3<f32>, q: vec2<f32>) -> vec3<f32> {
    var c = c0;
    c = c * (0.74 + 0.43 * f.strength) * (1.0 - 0.09 * noon - 0.04 * dawn);
    let sh = length((q - V * 0.5) / (V * 0.5));
    c *= 1.0 - 0.18 * smoothstep(0.85, 1.42, sh);
    let cs1 = sat3(c);
    c = mix(c, cs1 * cs1 * (3.0 - 2.0 * cs1), 0.42);
    let lu = dot(c, vec3<f32>(0.299, 0.587, 0.114));
    c = c * select(1.0, (0.62 + (lu - 0.62) * 0.55) / max(lu, 0.01), lu > 0.62);
    let lc2 = dot(c, vec3<f32>(0.299, 0.587, 0.114));
    c = mix(c, c * 0.78 / (1.0 + 0.8 * max(lc2 - 0.30, 0.0)), calm);
    return c;
}
// a soft shade gathers behind the icons and labels
fn ink_shade(id: vec2<u32>) -> vec3<f32> {
    var near_ink = 0.0;
    for (var i = 0; i < 25 + Z; i++) {
        let ox = (i % 5 - 2) * 4;
        let oy = (i / 5 - 2) * 4;
        near_ink += cover(i32(id.x) + ox, i32(id.y) + oy) * exp(-f32(ox * ox + oy * oy) / 40.0);
    }
    let shade = 1.0 - exp(-near_ink / 1.9);
    return vec3<f32>(1.0) - vec3<f32>(0.58, 0.56, 0.48) * shade * 0.85;
}
// about what stood there before `tone`; what is wrong in it falls out again in `over`
fn untone(y0: vec3<f32>, q: vec2<f32>) -> vec3<f32> {
    let y = y0 / (1.0 - 0.24 * calm);
    var x = y;
    x -= (x * 0.58 + 0.42 * x * x * (3.0 - 2.0 * x) - y) / (0.58 + 2.52 * x * (1.0 - x));
    x -= (x * 0.58 + 0.42 * x * x * (3.0 - 2.0 * x) - y) / (0.58 + 2.52 * x * (1.0 - x));
    let sh = length((q - V * 0.5) / (V * 0.5));
    return max(x, vec3<f32>(0.0)) / ((0.74 + 0.43 * f.strength) * (1.0 - 0.09 * noon - 0.04 * dawn) * (1.0 - 0.18 * smoothstep(0.85, 1.42, sh)));
}
// a press's gust through all that hangs, grows and floats
fn gust_at(q: vec2<f32>) -> vec2<f32> {
    var g = vec2<f32>(0.0);
    for (var i = 0; i < 4 + Z; i++) {
        let pr = press_at(i);
        let age = f.time - pr.z;
        if (pr.w < 0.5 || age < 0.0 || age > 4.0) { continue; }
        let away = q - to_view(pr.xy);
        g += (vec2<f32>(0.5, 0.9) * sin(age * 9.0) + away * 0.012 * exp(-age * 2.0)) * exp(-age * 1.35) * smoothstep(0.0, 0.10, age) * 5.5 * exp(-dot(away, away) / 8500.0);
    }
    return g;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u32(f.size.x) || id.y >= u32(f.size.y)) { return; }
    let pp = vec2<f32>(f32(id.x) + 0.5, f32(id.y) + 0.5);
    setup();
    let q = to_view(pp);
    let light_x = fx + select(-100.0, 100.0, Ld > 0.0);
    let light_on = max(smoothstep(0.1, 0.8, sun_up) * (1.0 - night), smoothstep(0.1, 0.8, moon_up) * night);
    calm = calm_at(pp);

    // a press: rings on the water, a gust through all that hangs, grows and floats
    let dy = q.y - hz;
    var ringl = 0.0;
    var gust = vec2<f32>(0.0);
    for (var i = 0; i < 4 + Z; i++) {
        let pr = press_at(i);
        let age = f.time - pr.z;
        if (pr.w < 0.5 || age < 0.0 || age > 4.0) { continue; }
        var o = to_view(pr.xy);
        let away = q - o;
        gust += (vec2<f32>(0.5, 0.9) * sin(age * 9.0) + away * 0.012 * exp(-age * 2.0)) * exp(-age * 1.35) * smoothstep(0.0, 0.10, age) * 5.5 * exp(-dot(away, away) / 8500.0);
        if (dy > 0.0 && o.y > hz - 10.0) {
            o.y = max(o.y, hz + 14.0);
            let rr = length((q - o) * vec2<f32>(1.0, 1.7));
            let x1 = rr - age * 34.0;
            ringl += sin(x1 * 0.55) * exp(-x1 * x1 / 90.0) * exp(-age * 0.95) * smoothstep(0.0, 0.15, age);
        }
    }

    // --- the water bends what it mirrors
    var sx = q.x;
    var h = -dy;
    var soft = 0.0;
    var wave = 0.0;
    if (dy > 0.0) {
        let rows = 15.0 * log(1.0 + dy / 11.0);
        let w1 = vn(vec2<f32>(q.x * 0.024 + rows * 0.4 + T * 0.07, rows * 1.25 - T * 0.30)) - 0.5;
        let w2 = vn(vec2<f32>(q.x * 0.070 - T * 0.11, rows * 2.7 + T * 0.30)) - 0.5;
        wave = (w1 * 0.74 + w2 * 0.48) * (1.0 - 0.45 * calm);
        // a fish comes up now and then
        let fc = T / 9.0;
        let ff = floor(fc);
        let fa = fract(fc) * 9.0;
        let fp = vec2<f32>(hash(vec2<f32>(ff, 3.0)) * V.x, hz + 30.0 + hash(vec2<f32>(ff, 6.0)) * (V.y - hz - 48.0));
        let fr = length((q - fp) * vec2<f32>(1.0, 2.0));
        ringl += 0.40 * sin((fr - fa * 7.5) * 1.1) * bump((fr - fa * 7.5) / 4.5) * smoothstep(3.6, 0.6, fa);
        h = max(dy + wave * (2.0 + min(dy, 130.0) * 0.075) + ringl * 6.0, 0.0);
        sx = q.x + w2 * (0.8 + min(dy, 130.0) * 0.024) + w1 * 2.4 + ringl * 3.0;
        soft = 0.6 + dy * 0.010;
    }
    var c = backdrop(sx - fx, h, soft);
    if (night > 0.3 && q.x < fx - 40.0 && h > 30.0) { c += firework(sx - fx, h); }
    c = village(c, sx - select(100.0, 90.0, tall), h);

    if (dy > 0.0) {
        // the lake's own colour, deeper towards us; the sky lies on the crests
        let near_w = smoothstep(0.0, 140.0, dy);
        c = mix(c * vec3<f32>(0.80, 0.82, 0.88), c_deep, 0.10 + 0.46 * near_w);
        c = mix(c, mix(c_mid, c_hor, 0.35), smoothstep(0.12, 0.40, wave) * 0.26);
        c *= 1.0 - 0.24 * smoothstep(-0.10, -0.38, wave);
        // the light's path, broken by the waves
        let pcol = mix(vec3<f32>(1.0, 0.34, 0.16), vec3<f32>(0.72, 0.80, 0.92), night);
        let pw = 14.0 + dy * 0.13;
        let path = bump((q.x - light_x) / pw) * smoothstep(0.02, 0.24, wave) * light_on;
        c = mix(c, pcol, path * mix(0.78, 0.62, night));
        c = mix(c, vec3<f32>(1.0, 0.80, 0.56) * (1.0 - night) + vec3<f32>(0.92, 0.95, 1.0) * night, bump((q.x - light_x) / (pw * 0.6)) * smoothstep(0.24, 0.40, wave) * light_on * 0.8);
        c += c_hor * ringl * 0.36;
        c = mix(c, c_hor, bump((dy - 1.0) / 1.3) * 0.35);
    }
    // mist on the lake, two banks that pass each other
    let mn = fbm3(vec2<f32>(q.x * 0.011 - T * 0.030, dy * 0.045 + T * 0.004));
    let mn2 = fbm3(vec2<f32>(q.x * 0.017 + T * 0.042 + 9.0, dy * 0.06));
    c = mix(c, c_mist, smoothstep(0.26, 0.62, mn) * bump((dy - 1.0) / 13.0) * 0.80);

    // --- the headland with the pagoda, the pine on its rock; each with its double
    let hv = hz + 13.0 - q.y;
    let hr = hv < 0.0;
    if (q.x < 116.0 && abs(hv) < 54.0) {
        let b1 = select(0.0, wave * (1.8 - hv * 0.06) + ringl * 2.0, hr);
        let hd = headland(q.x + b1, abs(hv) + select(0.0, b1 * 0.6, hr));
        c = mix(c, select(hd.rgb, mix(hd.rgb * 0.62, c_deep, 0.18), hr), hd.a * select(1.0, 0.82, hr));
        c = mix(c, c_hor, bump((hv + 0.4) / 0.8) * smoothstep(104.0, 84.0, q.x) * 0.35);
    }
    let pv = hz + 26.0 - q.y;
    let prf = pv < 0.0;
    if (q.x > V.x - 94.0 && abs(pv) < 64.0) {
        let b2 = select(0.0, wave * (1.8 - pv * 0.06) + ringl * 2.0, prf);
        let pn = pine(V.x - q.x + b2, abs(pv) + select(0.0, b2 * 0.6, prf), sin(T * 0.7) + gust.x * 2.0);
        c = mix(c, select(pn.rgb, mix(pn.rgb * 0.62, c_deep, 0.18), prf), pn.a * select(1.0, 0.82, prf));
        c = mix(c, c_hor, bump((pv + 0.4) / 0.8) * smoothstep(64.0, 52.0, V.x - q.x) * 0.35);
    }
    c = mix(c, c_mist, smoothstep(0.34, 0.66, mn2) * bump((dy - 15.0) / 11.0) * 0.66);

    // --- a far sail, crossing as slowly as a cloud
    let fs = vec2<f32>(q.x - (fx + 18.0 * sin(T * 0.013 + 1.4)), abs(q.y - hz - 8.0));
    if (abs(fs.x) < 13.0 && fs.y < 24.0) {
        let sref = select(1.0, 0.50, q.y > hz + 8.0);
        let sx1 = fs.x + 0.4 - wave;
        let sail = box(vec2<f32>(sx1 - 0.6 * sin(fs.y * 0.22), fs.y - 11.5), vec2<f32>(6.0 - 0.07 * fs.y, 8.0));
        let sl = c_amb * 0.60 + c_lit * (0.52 + 0.07 * fs.x * Ld);
        c = mix(c, vec3<f32>(0.92, 0.86, 0.78) * sl * (0.84 + 0.16 * step(0.3, fract(fs.x * 0.36))), aa(sail) * sref);
        let hu = max(abs(fs.x - wave) - 7.4 - fs.y * 0.8, fs.y - 2.6 - 0.02 * fs.x * fs.x);
        c = mix(c, hex(0x3A2630u) * (c_amb + 0.25 * c_lit), aa(hu) * sref);
        c += vec3<f32>(1.0, 0.55, 0.20) * lamp * exp(-length(vec2<f32>(fs.x - 7.0, fs.y - 5.0)) / 1.9) * sref;
    }

    // --- the gate
    let tb = select(vec2<f32>(340.0, 170.0), vec2<f32>(235.0, 371.0), tall);
    let tv = tb.y - q.y;
    let refl = tv < 0.0;
    if (abs(q.x - tb.x) < 50.0 && abs(tv) < 76.0) {
        let bend = select(0.0, wave * (2.0 - tv * 0.07) + ringl * 3.0, refl);
        let to = torii(q.x - tb.x + bend, abs(tv) + select(0.0, bend * 0.6, refl));
        c = mix(c, select(to.rgb, mix(to.rgb * 0.66, c, 0.12), refl), to.a * select(1.0, 0.84, refl));
        let ft = abs(abs(q.x - tb.x) - 26.0);
        c = mix(c, c_hor, bump((tv + 0.5) / 1.1) * smoothstep(13.0, 3.0, ft) * 0.6);
    }

    // --- lanterns set afloat: they come with the dusk, drift all night, and go out at noon
    let fon = sat(dusk + night + dawn * 0.75);
    if (dy > 6.0 && fon > 0.02) {
        for (var i = 0; i < 9 + Z; i++) {
            let k = f32(i);
            let lane = i % 3;
            let r1 = hash(vec2<f32>(k, 61.0));
            let s = array<f32, 3>(0.46, 0.80, 1.12)[lane] * (0.9 + 0.25 * r1);
            let ly = select(array<f32, 3>(168.0, 212.0, 252.0)[lane], array<f32, 3>(277.0, 415.0, 454.0)[lane], tall) + sin(T * (0.6 + 0.3 * r1) + k) * 0.7 * s + (r1 - 0.5) * 5.0;
            let span = V.x + 70.0;
            let lx = fract(k * 0.3819 + 0.12 + T * array<f32, 3>(1.3, 2.3, 3.1)[lane] / span) * span - 35.0;
            let o = vec2<f32>(q.x - lx - gust.x * 0.8, ly - q.y);
            if (abs(o.x) > 30.0 || abs(o.y) > 40.0) { continue; }
            let fl = (0.90 + 0.07 * sin(T * (2.1 + r1) + k * 9.0) + 0.05 * sin(T * (5.3 + r1) + k * 4.0)) * (1.0 - 0.35 * calm);
            let bnd = select(0.0, wave * (1.4 - o.y * 0.12), o.y < 0.0);
            c = afloat(c, o.x + bnd, o.y - gust.y * 0.4 * step(0.0, o.y), s, fl, fon);
            // its light down the water
            c += vec3<f32>(1.0, 0.40, 0.11) * 0.55 * fon * fl * bump((o.x + bnd * 1.6) / (3.8 * s)) * smoothstep(-34.0 * s, -8.0 * s, o.y) * step(o.y, 0.0) * smoothstep(-0.12, 0.22, wave);
        }
    }

    // --- petals lying on the water, drifting in rafts
    if (dy > 14.0) {
        let cw2 = vec2<f32>(16.0, 8.5);
        let g = vec2<f32>(q.x - T * 1.6 + wave * 3.0, dy) / cw2;
        for (var i = 0; i < 9 + Z; i++) {
            let ci = floor(g) + vec2<f32>(f32(i % 3) - 1.0, f32(i / 3) - 1.0);
            let h1 = hash(ci + 5.0);
            let raft = vn(ci * vec2<f32>(0.21, 0.34) + 8.0);
            if (h1 > smoothstep(0.56, 0.76, raft)) { continue; }
            let h2 = hash(ci + 55.0);
            let o = (g - ci - vec2<f32>(0.2 + 0.6 * h2, 0.2 + 0.6 * hash(ci + 77.0))) * cw2;
            let h4 = hash(ci + 23.0);
            let sz = (0.85 + 0.017 * min(dy, 130.0)) * (0.9 + 0.9 * h4 * h4);
            let ta = h2 * 6.283 + sin(T * 0.21 + h1 * 9.0) * 0.5;
            let oo = vec2<f32>(o.x, o.y * 2.0);
            let e = vec2<f32>(cos(ta) * oo.x + sin(ta) * oo.y, (cos(ta) * oo.y - sin(ta) * oo.x) * 1.45) / sz;
            let dd = max(length(e) - 1.0, 0.30 - abs(e.y) * 1.2 - (1.0 - e.x)) * sz * 0.62;
            c = mix(c, c * 0.66, 0.6 * sat(0.8 - (length((oo - vec2<f32>(0.4, 2.0)) / sz) - 1.0) * sz * 0.5));
            let tone = mix(hex(0xDE7098u), hex(0xFFDCE4u), sat(0.45 + 0.35 * e.x + (h4 - 0.5) * 0.6));
            c = mix(c, tone * (c_fa * 0.62 + c_fl * 0.60), aa(dd) * (1.0 - 0.65 * calm));
        }
    }

    c = tone(c, q) * ink_shade(id.xy);
    let base = px(i32(id.x), i32(id.y)).rgb;
    c = mix(sat3(c), base, keep_bg(base));
    put(id.xy, c);
}

// the near things, in a program of their own (one long program took the D3D12 compiler twice as long): they stand
// before the landscape and behind the icons, so the icons' own pixels are left as they are
@compute @workgroup_size(16, 16)
fn over(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u32(f.size.x) || id.y >= u32(f.size.y)) { return; }
    let pp = vec2<f32>(f32(id.x) + 0.5, f32(id.y) + 0.5);
    let had = px(i32(id.x), i32(id.y)).rgb;
    setup();
    hour();
    calm = calm_at(pp);
    let q = to_view(pp);
    let dy = q.y - hz;
    let gust = gust_at(q);
    let ink = ink_shade(id.xy);
    let c0 = untone(had / ink, q);
    var c = c0;

    // --- the boat: poled from window to window, resting in each
    let leg = T / 46.0 + 2.15;
    let cols = select(6.0, 4.0, tall);
    let lf = fract(leg);
    let bx0 = (floor(leg) % cols) + smoothstep(0.60, 1.0, lf);
    let under_way = smoothstep(0.60, 0.72, lf) * smoothstep(1.0, 0.88, lf);
    let bb = vec2<f32>(bx0 * select(100.0, 99.0, tall) - select(61.0, 63.0, tall) + sin(lf * 6.283) * 2.0, V.y - 33.0 + sin(T * 0.8) * 0.5);
    let bv = bb.y - q.y;
    let brf = bv < 0.0;
    if (abs(q.x - bb.x) < 62.0 && bv < 60.0) {
        let rows = 15.0 * log(1.0 + max(dy, 0.0) / 11.0);
        let wave = ((vn(vec2<f32>(q.x * 0.024 + rows * 0.4 + T * 0.07, rows * 1.25 - T * 0.30)) - 0.5) * 0.74 + (vn(vec2<f32>(q.x * 0.070 - T * 0.11, rows * 2.7 + T * 0.30)) - 0.5) * 0.48) * (1.0 - 0.45 * calm);
        let bbend = select(0.0, wave * (2.0 - bv * 0.09), brf);
        let rock = sin(T * 0.63) * 0.018 + gust.y * 0.012;
        let bu = q.x - bb.x + bbend;
        let bo = boat((bu + bv * rock) / 1.12, (abs(bv) * select(1.0, 1.12, brf) + bu * rock * select(-1.0, 1.0, brf)) / 1.12);
        c = mix(c, c * 0.55, 0.6 * bump((bv + 2.0) / 3.0) * smoothstep(40.0, 26.0, abs(bu)));
        c = mix(c, select(bo.rgb, mix(bo.rgb * 0.62, c, 0.20), brf), bo.a * select(1.0, 0.80, brf));
        let wk = vec2<f32>(q.x - bb.x + 30.0, q.y - bb.y);
        let wv = abs(abs(wk.y - 1.0) + wk.x * 0.16) - 0.7;
        c = mix(c, c_hor, under_way * 0.42 * aa(wv) * smoothstep(-46.0, 0.0, wk.x) * step(wk.x, 34.0) * (0.5 + 0.5 * smoothstep(-0.2, 0.2, wave)));
        let lq = q - vec2<f32>(bb.x + 34.7, bb.y - 24.6);
        c += vec3<f32>(1.0, 0.46, 0.15) * (0.08 + 0.52 * lamp) * exp(-length(lq) / 11.0);
        let lw = q - vec2<f32>(bb.x + 34.7, bb.y + 18.0);
        c += vec3<f32>(1.0, 0.46, 0.15) * (0.08 + 0.55 * lamp) * bump(lw.x / 5.0) * bump(lw.y / 15.0) * smoothstep(-0.10, 0.30, wave);
    }

    // --- the near bank, lower left and lower right
    let left = q.x < V.x * 0.5;
    let ex = select(V.x - q.x, q.x, left);
    let gv = V.y - q.y;
    if (ex < 92.0 && gv < 70.0) {
        let gw = ex / select(62.0, 74.0, left);
        let gh = select(17.0, 24.0, left) * sqrt(max(0.0, 1.0 - gw * gw)) + 2.0 * vn(vec2<f32>(q.x * 0.2, 3.0));
        let there = step(gw, 1.0);
        let gt = vn(q * vec2<f32>(0.5, 0.7)) * 0.6 + vn(q * 0.21) * 0.4;
        let gl1 = sat(0.05 + gt * 0.7 + 0.45 * exp(min(gv - gh, 0.0) / 5.0));
        let gc = mix(hex(0x142820u), hex(0x7A9448u), gl1) * (c_amb * 0.7 + c_lit * 0.55);
        c = mix(c, c * 0.55, 0.6 * sat(1.0 - abs(gv - gh + 1.0) / 4.0) * there);
        c = mix(c, gc, aa(gv - gh) * there);
        for (var i = 0; i < 4 + Z; i++) {
            let k = f32(i);
            let rc = vec2<f32>(select(62.0, 74.0, left) - k * 9.5 + 2.0 * sin(k * 5.0), 1.0 + k * 2.6);
            let rr = vec2<f32>(7.6 - k * 0.8 + 1.5 * sin(k * 3.7 + select(0.0, 2.0, left)), 5.4 - k * 0.5);
            let e = (vec2<f32>(ex, gv) - rc) / rr;
            let dd = (length(e) - 1.0 + (gt - 0.5) * 0.25) * rr.y;
            let sl = sat(0.36 + e.y * 0.42 + (gt - 0.5) * 0.7);
            let scc = mix(hex(0x1C2030u), hex(0x99948Fu), sl) * (c_amb * 0.75 + c_lit * 0.5);
            c = mix(c, c * 0.6, 0.6 * sat(0.6 - dd * 0.3));
            c = mix(c, mix(scc, gc, smoothstep(0.35, 0.95, e.y + (gt - 0.5))), aa(dd));
        }
        let pc0 = floor(vec2<f32>(ex, gv) / 7.0);
        let po = vec2<f32>(ex, gv) - (pc0 + 0.25 + 0.5 * vec2<f32>(hash(pc0 + 3.0), hash(pc0 + 9.0))) * 7.0;
        c = mix(c, hex(0xF6A9BFu) * (c_amb * 0.6 + c_lit * 0.5), aa(length(po * vec2<f32>(0.7, 1.2)) - 1.2) * step(0.60, hash(pc0 + 31.0)) * step(gv, gh - 2.0) * there);
        if (left) { c = stone(c, q.x - 15.0, gv - 17.0); }
        for (var i = 0; i < 7 + Z; i++) {
            let gi = floor(ex / 5.0) + f32(i) - 3.0;
            let g1 = hash(vec2<f32>(gi, select(3.0, 9.0, left)));
            let gg2 = hash(vec2<f32>(gi, 21.0));
            let rootx = (gi + 0.5) * 5.0;
            if (rootx < 0.0 || rootx > select(56.0, 70.0, left)) { continue; }
            let len = (10.0 + 24.0 * g1 * g1) * select(1.0, 0.55, left);
            let t = (gv - gh * 0.55) / len;
            if (t < 0.0 || t > 1.0) { continue; }
            let lean = (gg2 - 0.35) * 16.0 + sin(T * 0.9 + gi * 0.7) * 1.3 + gust.x * 1.5;
            let bd = abs(ex - rootx - lean * t * t) - 1.3 * (1.0 - t);
            c = mix(c, mix(hex(0x1C3A2Au), hex(0x94AC54u), t * 0.8 + g1 * 0.2) * (c_amb * 0.65 + c_lit * 0.6), aa(bd));
        }
        if (!left) {
            // irises
            for (var i = 0; i < 3 + Z; i++) {
                let k = f32(i);
                let sway = sin(T * 0.8 + k * 1.7) * 1.2 + gust.x * 1.4;
                let top = vec2<f32>(9.0 + k * 10.0 + sway, 43.0 - 9.0 * k + 15.0 * step(0.5, k) * step(k, 1.5));
                let e0 = vec2<f32>(ex, gv);
                c = mix(c, hex(0x4A7440u) * (c_amb * 0.65 + c_lit * 0.55), aa(seg(e0, vec2<f32>(14.0 + k * 8.0, 6.0), top - vec2<f32>(0.0, 3.0), 1.0, 0.7)));
                let o = e0 - top;
                let ox = abs(o.x);
                let fall = (length(vec2<f32>(ox * 0.80 - o.y * 0.60 - 3.6, ox * 0.60 + o.y * 0.80 - 0.4) / vec2<f32>(4.2, 2.3)) - 1.0) * 2.3;
                let fallb = (length((o - vec2<f32>(0.0, -3.6)) / vec2<f32>(2.5, 4.2)) - 1.0) * 2.3;
                let stand = (length((vec2<f32>(ox, o.y) - vec2<f32>(1.5, 3.8)) / vec2<f32>(2.0, 4.2)) - 1.0) * 2.0;
                let lt = c_amb * 0.80 + c_lit * (0.50 + 0.04 * o.x);
                c = mix(c, mix(hex(0x6A50C4u), hex(0xBCA8F4u), sat(o.y * 0.12)) * lt, aa(stand));
                c = mix(c, mix(hex(0xA48CF0u), hex(0x4A30A4u), sat(ox * 0.17)) * lt, aa(fall));
                c = mix(c, mix(hex(0xB39CF4u), hex(0x5038ACu), sat(-o.y * 0.13)) * lt, aa(fallb));
                c = mix(c, hex(0xFFD75Eu) * lt, aa(length((o - vec2<f32>(0.0, -1.6)) / vec2<f32>(0.8, 1.8)) - 0.9));
            }
        }
    }

    // --- two paper lanterns under the left branch
    if ((!tall && q.x < 62.0 && q.y > 60.0 && q.y < 190.0) || (tall && abs(q.x - 166.0) < 48.0 && q.y < 115.0)) {
        let a1 = sin(T * 0.71) * 0.035 + gust.x * 0.045;
        let l1 = vec2<f32>(q.x - 10.5, q.y - 121.0);
        if (!tall) { c = hung(c, vec2<f32>(l1.x + a1 * (l1.y + 46.0), l1.y), 1.0); }
        else {
            let l2 = vec2<f32>(q.x - 166.0, q.y - 61.0);
            c = hung(c, vec2<f32>(l2.x + a1 * (l2.y + 46.0), l2.y), 0.95);
        }
    }

    // --- the cherry, both upper corners
    if (q.y < 126.0) { c = cherry(c, q, gust); }

    // --- petals in the air: the wind's own, then a press's
    let banky = step(gv, select(17.0, 24.0, left) * sqrt(max(0.0, 1.0 - pow(min(ex / select(62.0, 74.0, left), 1.0), 2.0))));
    for (var i = 0; i < 98 + Z; i++) {
        if (i >= 18 && press_at((i - 18) / 20).w < 0.5) { continue; }
        // a press's petals are told apart by its moment, not its slot: a newer press moves it one slot on
        var fi = f32(i);
        if (i >= 18) { fi = f32((i - 18) % 20) + 100.0 + floor(fract(press_at((i - 18) / 20).z * 0.731) * 900.0); }
        let r1 = hash(vec2<f32>(fi, 1.7));
        let r2 = hash(vec2<f32>(fi, 8.3));
        let r3 = hash(vec2<f32>(fi, 15.1));
        var pos = vec2<f32>(0.0);
        var lying = 0.0;
        var alpha = 1.0;
        var ring = -1.0;
        var big = 1.0;
        var age = T + r1 * 40.0;
        if (i < 18) {
            let per = 12.0 + r2 * 9.0;
            let cyc = age / per;
            let s = fract(cyc);
            let r4 = hash(vec2<f32>(fi, floor(cyc)));
            pos = vec2<f32>(r4 * (V.x + 40.0) - 50.0 + s * 70.0 + sin(age * 1.3 + fi) * 7.0, mix(-8.0, mix(hz + 24.0, V.y - 4.0, r3), s)) + gust * 2.0;
            alpha = smoothstep(1.0, 0.97, s);
            big = 0.85 + 0.75 * r3;
        } else {
            let pr = press_at((i - 18) / 20);
            age = f.time - pr.z;
            if (pr.w < 0.5 || age < 0.0 || age > 18.0) { continue; }
            let o = to_view(pr.xy);
            let yl = mix(max(o.y - 26.0, hz + 22.0), min(max(o.y + 34.0, hz + 80.0), V.y - 5.0), r3);
            let tau = 1.3 + 0.011 * abs(yl - o.y) + r2 * 0.9;
            let s = min(age / tau, 1.0);
            let ang = r1 * 6.283;
            let burst = 1.0 - exp(-age * 4.0);
            pos.x = o.x + cos(ang) * (18.0 + 36.0 * r2) * burst + sin(age * 3.1 + fi) * 12.0 * s * (1.0 - s);
            pos.y = mix(o.y, yl, s * s * (1.6 - 0.6 * s)) + (sin(ang) * 22.0 - 16.0) * burst * (1.0 - s * s);
            big = mix(1.75, 0.95, s);
            let la = max(age - tau, 0.0);
            pos.x -= la * (1.0 + r1);
            lying = smoothstep(0.0, 0.2, la);
            ring = select(-1.0, la, la > 0.0);
            alpha = smoothstep(18.0, 13.0, age) * smoothstep(0.0, 0.06, age);
        }
        let o2 = q - pos;
        if (dot(o2, o2) > 260.0) { continue; }
        if (ring > 0.0 && ring < 1.6) {
            let rr = length(o2 * vec2<f32>(1.0, 2.2)) - ring * 9.0;
            c += c_hor * 0.36 * bump(rr / 1.3) * (1.0 - ring / 1.6) * (1.0 - banky);
        }
        let an = r3 * 6.283 + age * (0.6 + r1) * (1.0 - lying);
        let flip = mix(0.35 + 0.65 * abs(sin(age * (1.6 + r2 * 1.4) + fi)), 0.9, lying);
        let sz = (3.0 + 1.5 * r2) * big;
        let pd = petal(o2 * vec2<f32>(1.0, 1.0 + lying), an, flip, sz);
        c = mix(c, c * 0.68, lying * alpha * 0.6 * sat(0.5 - (length(o2 * vec2<f32>(1.0, 2.0) - vec2<f32>(0.6, 2.4)) - sz) * 0.5));
        let pc = mix(hex(0xD8648Eu), hex(0xFFE2E8u), sat(0.55 + pd.y * 0.5)) * (c_fa * 0.70 + c_fl * (0.34 + 0.45 * flip));
        c = mix(c, pc, aa(pd.x) * alpha * (1.0 - 0.55 * calm * step(f32(i), 17.5)));
    }


    let d = abs(c - c0);
    if (max(d.x, max(d.y, d.z)) < 0.0005) { dst[id.y * f.size.x + id.x] = src[id.y * f.size.x + id.x]; return; }
    let drawn = had + (tone(c, q) - tone(c0, q)) * ink;
    put(id.xy, mix(sat3(drawn), had, cover(i32(id.x), i32(id.y))));
}
