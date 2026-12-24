// The round window on the lake: Fuji stands before the sun (at night the moon), its body dark and calm behind the
// digits; the cherry leans in over the cedar frame, lanterns drift by, petals gather on the sill.
const T0: f32 = 0.0;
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


fn gully(a0: f32, v: f32) -> f32 {
    let a = a0 + (vn(vec2<f32>(a0 * 5.0 + 20.0, v * 0.13)) - 0.5) * 0.10;
    let w = vn(vec2<f32>(a * 2.0 + 4.0, v * 0.035)) * 0.9;
    let n1 = 1.0 - abs(vn(vec2<f32>(a * 4.2 + w + 11.0, v * 0.014 + 3.0)) * 2.0 - 1.0);
    let n2 = 1.0 - abs(vn(vec2<f32>(a * 11.0 + w * 2.2, v * 0.034 + 9.0)) * 2.0 - 1.0);
    let n3 = 1.0 - abs(vn(vec2<f32>(a * 24.0 + w * 3.0, v * 0.080 + 1.0)) * 2.0 - 1.0);
    return n1 * 0.44 + n2 * 0.34 + n3 * 0.22;
}
const SKY: f32 = 128.0;      // the sun's height over the lake

// all beyond the lake: x from the middle, h up from the horizon
fn beyond(x: f32, h: f32, soft: f32) -> vec3<f32> {
    let sp = vec2<f32>(0.0, mix(20.0, SKY, sun_up));
    let mp = vec2<f32>(0.0, mix(20.0, SKY + 2.0, moon_up));
    let ds = length(vec2<f32>(x, h) - sp);
    let dm = length(vec2<f32>(x, h) - mp);
    var c = mix(c_hor * 0.80, c_mid * 0.82, smoothstep(0.0, 70.0, h));
    c = mix(c, c_zen, smoothstep(50.0, 170.0, h));
    if (night > 0.02 && h > 60.0) {
        let g = vec2<f32>(x, h) / 13.0;
        let si = floor(g);
        let so = (g - si - 0.2 - 0.6 * vec2<f32>(hash(si + 3.0), hash(si + 19.0))) * 13.0;
        let sb = hash(si + 41.0);
        c += vec3<f32>(0.80, 0.86, 1.0) * night * step(0.4, sb) * sb * (0.7 + 0.3 * sin(T * (0.6 + sb) + sb * 60.0)) * sat(1.3 - length(so)) * smoothstep(34.0, 50.0, dm);
    }
    c += c_lit * vec3<f32>(0.42, 0.24, 0.08) * exp(-max(ds - 34.0, 0.0) / 24.0) * smoothstep(0.0, 0.35, sun_up) * (1.0 - night) * (1.0 - 0.5 * noon);
    c += vec3<f32>(0.20, 0.27, 0.42) * exp(-max(dm - 32.0, 0.0) / 22.0) * night;
    let sy = sat((h - sp.y) / 70.0 + 0.5);
    let disc = aaw(ds - 35.0, 1.0 + soft);
    c = mix(c, mix(mix(vec3<f32>(0.80, 0.07, 0.09), vec3<f32>(0.98, 0.30, 0.13), sy), vec3<f32>(0.90, 0.24, 0.20), noon * 0.7) + vec3<f32>(0.12, 0.10, 0.03) * smoothstep(26.0, 35.0, ds), disc);
    let moon = aaw(dm - 33.0, 1.0 + soft);
    if (moon > 0.0) {
        let m = vec2<f32>(x, h) - mp;
        let sea = smoothstep(0.42, 0.66, fbm3(m * 0.055 + 6.4)) * 0.62;
        c = mix(c, mix(vec3<f32>(0.95, 0.91, 0.82), vec3<f32>(0.60, 0.63, 0.70), sea) * (1.0 - 0.28 * smoothstep(16.0, 33.0, dm)), moon);
    }
    // cloud bars
    let cp = vec2<f32>(x * 0.013 - T * 0.006, h * 0.075 + 2.0);
    let n = fbm3(cp + vn(cp * 2.0 + 7.0) * 0.5);
    let n2 = fbm3(cp + vn(cp * 2.0 + 7.0) * 0.5 + vec2<f32>(0.0, 0.18));
    let nl = max(exp(-ds / 70.0) * (1.0 - night), exp(-dm / 70.0) * night);
    c = mix(c, mix(mix(c_zen, c_mid, 0.5), mix(c_mid, c_lit * 0.85, 0.30 + 0.6 * nl), sat(0.42 + (n2 - n) * -3.4)), smoothstep(0.48, 0.66, n) * smoothstep(40.0, 80.0, h) * (0.75 - 0.38 * max(disc, moon)));
    // Fuji, its light from behind: a burning edge, the face in blue shade
    let H = 104.0;
    let ax = abs(x);
    let ph = H * exp(-max(ax - 7.5, 0.0) / 74.0) - 1.5 * bump(x / 4.0) + (vn(vec2<f32>(x * 0.2, 4.0)) - 0.5) * 2.0 + (vn(vec2<f32>(x * 0.6, 14.0)) - 0.5) * 0.8;
    let fin = aaw(h - ph, 1.2 + soft);
    if (fin > 0.0) {
        let v = H - h;
        let hw = 7.5 + 74.0 * log(H / clamp(h, 2.0, H));
        let u = clamp(x / hw, -0.98, 0.98);
        let a = asin(u * 0.84) * 1.2;
        let g = mix(gully(a, v), 0.5, sat(soft * 0.42));
        let li = sat(0.44 - 0.42 * u + (g - gully(a + 0.05, v - 1.0)) * 3.0 / (1.0 + soft));
        let sn = smoothstep(-0.18 - 0.3 * soft, 0.18 + 0.3 * soft, (30.0 - v) / 20.0 + (g - 0.56) * 1.9 + (vn(vec2<f32>(a * 7.0, v * 0.12)) - 0.5) * 0.9) * smoothstep(60.0, 44.0, v);
        let rock = mix(hex(0x3E3862u), hex(0x2B4560u), smoothstep(30.0, 90.0, v)) * (0.60 + 0.55 * g) * (c_amb * 0.95 + c_lit * li * 0.55);
        let snow = mix(c_amb * vec3<f32>(0.95, 1.02, 1.12), c_lit * vec3<f32>(0.58, 0.76, 0.84) + vec3<f32>(0.08, 0.14, 0.24), li);
        var m = mix(rock, snow, sn);
        m = mix(m, mix(c_haze, c_mid, 0.4) * 0.62, 0.05 + 0.50 * exp(-h / 20.0));
        m += c_lit * 0.42 * smoothstep(-2.6, -0.2, h - ph) * exp(-ax / 42.0);
        c = mix(c, m, fin);
    }
    // the far shore
    let h1 = 7.0 + 9.0 * vn(vec2<f32>(x * 0.035 + 7.0, 1.0)) + 3.0 * vn(vec2<f32>(x * 0.13, 5.0));
    c = mix(c, mix(hex(0x34486Eu) * (c_amb * 0.9 + c_lit * 0.25), c_haze * 0.7, 0.15 + 0.5 * exp(-h / 6.0)), aaw(h - h1, 1.2 + soft));
    let h2 = 3.0 + 3.6 * vn(vec2<f32>(x * 0.27, 8.0)) + 7.0 * smoothstep(40.0, 96.0, ax) * (0.6 + vn(vec2<f32>(x * 0.12, 2.0)));
    let wl = vn(vec2<f32>(x * 0.3, h * 0.4));
    var w = mix(hex(0x1A2F3Cu), hex(0x5C7E54u), wl) * (c_amb * 0.8 + c_lit * 0.4 * wl);
    w = mix(w, hex(0xE58CAAu) * (c_fa * 0.6 + c_fl * 0.45 * (0.3 + wl)), smoothstep(0.46, 0.62, vn(vec2<f32>(x * 0.09 + 2.0, h * 0.10))) * 0.85);
    c = mix(c, w, aaw(h - h2, 1.2 + soft));
    // a few lit windows on the shore
    let hs = vec2<f32>((abs(x + 62.0) - 5.0), h - 4.0);
    c = mix(c, vec3<f32>(1.0, 0.66, 0.28), aa(box(hs, vec2<f32>(1.1, 1.0))) * lamp);
    return c;
}

fn gate(u: f32, v: f32) -> vec4<f32> {
    var c = vec4<f32>(0.0);
    if (abs(u) > 27.0 || v > 42.0) { return c; }
    let red = hex(0xE8391Eu);
    let au = abs(u);
    let s = sign(u);
    let pu = (au - 14.6 + v * 0.04) * s;
    let ny = sat(0.55 - pu / 2.3 * 0.55);
    c = mix(c, vec4<f32>(mix(red * (c_amb * 0.62 + c_lit * (0.14 + 0.95 * ny * ny)), hex(0x221E2Cu) * (c_amb + 0.3), smoothstep(4.4, 3.6, v)), 1.0), aa(max(abs(pu) - 2.4, v - 32.0)));
    c = mix(c, vec4<f32>(red * (c_amb * 0.55 + c_lit * mix(0.25, 0.85, smoothstep(24.0, 27.0, v))), 1.0), aa(box(vec2<f32>(u, v - 25.5), vec2<f32>(19.0, 1.5))));
    let kv = v - 32.0 - 3.2 * pow(au / 23.0, 2.4);
    c = mix(c, vec4<f32>(red * (c_amb * 0.55 + c_lit * mix(0.2, 0.9, sat(kv / 2.4))), 1.0), aa(max(abs(kv - 1.0) - 1.4, au - 20.5 - kv * 0.4)));
    return mix(c, vec4<f32>(hex(0x2A2838u) * (c_amb + 0.4) + c_lit * 0.34 * smoothstep(3.6, 4.4, kv), 1.0), aa(max(abs(kv - 3.4) - 1.2, au - 22.0 - kv * 0.3)));
}

// the bough that leans in over the frame, from the left, and its sister at the right
const BOUGH = array<vec4<f32>, 9>(vec4<f32>(-126.0, 34.0, -104.0, -20.0), vec4<f32>(-104.0, -20.0, -76.0, -68.0), vec4<f32>(-76.0, -68.0, -34.0, -99.0), vec4<f32>(-34.0, -99.0, 14.0, -106.0), vec4<f32>(-108.0, -10.0, -92.0, 28.0), vec4<f32>(-84.0, -56.0, -80.0, -42.0), vec4<f32>(126.0, -46.0, 92.0, -64.0), vec4<f32>(92.0, -64.0, 56.0, -92.0), vec4<f32>(104.0, -57.0, 100.0, -14.0));
const THICK = array<vec2<f32>, 9>(vec2<f32>(5.5, 4.4), vec2<f32>(4.4, 3.4), vec2<f32>(3.4, 2.1), vec2<f32>(2.1, 0.8), vec2<f32>(2.2, 0.8), vec2<f32>(1.8, 0.6), vec2<f32>(3.8, 2.4), vec2<f32>(2.4, 0.9), vec2<f32>(1.9, 0.6));
fn wood_d(p: vec2<f32>) -> f32 {
    var d = 1e4;
    for (var i = 0; i < 9 + Z; i++) {
        let b = BOUGH[i];
        d = min(d, seg(p, b.xy, b.zw, THICK[i].x, THICK[i].y));
    }
    return d;
}
const BALLS = array<vec4<f32>, 19>(
        vec4<f32>(-88.0, -78.0, 16.0, 0.10), vec4<f32>(-52.0, -100.0, 14.0, 0.15), vec4<f32>(-114.0, -32.0, 14.0, 0.15), vec4<f32>(78.0, -86.0, 13.0, 0.15), vec4<f32>(112.0, -28.0, 11.0, 0.20),
        vec4<f32>(-6.0, -110.0, 11.0, 0.55), vec4<f32>(-81.0, -40.0, 7.0, 0.60), vec4<f32>(-92.0, 28.0, 9.0, 0.60), vec4<f32>(56.0, -94.0, 11.0, 0.60), vec4<f32>(100.0, -13.0, 9.0, 0.65), vec4<f32>(16.0, -105.0, 8.0, 0.65),
        vec4<f32>(-103.0, -18.0, 15.0, 0.80), vec4<f32>(-32.0, -100.0, 13.0, 0.85), vec4<f32>(-91.0, -58.0, 15.0, 0.95), vec4<f32>(96.0, -63.0, 15.0, 0.95), vec4<f32>(-62.0, -83.0, 16.0, 1.0), vec4<f32>(-104.0, 9.0, 12.0, 0.95), vec4<f32>(106.0, -40.0, 12.0, 1.0),
        vec4<f32>(74.0, -80.0, 12.0, 1.0));
fn ball(k: i32) -> vec4<f32> { return BALLS[k]; }
fn cherry(c0: vec3<f32>, q: vec2<f32>, gust: f32) -> vec3<f32> {
    var c = c0;
    let lp = vec2<f32>(0.0, -62.0);
    let cp = q + vec2<f32>(sin(T * 0.47 + q.y * 0.02), cos(T * 0.61 + q.x * 0.02)) * 1.1 + vec2<f32>(0.8, 0.5) * gust * (0.6 + 0.4 * sin(q.x * 0.05));
    let d0 = wood_d(cp);
    if (d0 < 1.5) {
        let up = wood_d(cp + vec2<f32>(0.6, -1.7));
        let wl = sat(0.25 + (up - d0) * 0.36 + (vn(cp * vec2<f32>(0.5, 0.5) + 3.0) - 0.5) * 0.7);
        c = mix(c, mix(hex(0x1E1218u), hex(0x9A6A52u), wl) * (c_amb * 0.75 + c_lit * 0.75 * wl), aa(d0));
    }
    var i = 0;
    loop {
        if (i >= 209 + Z) { break; }
        let k = i / 11;
        let b = ball(k);
        let kf = f32(k);
        let ct = b.xy + vec2<f32>(sin(T * 0.83 + kf * 1.9), cos(T * 0.69 + kf * 2.3)) * (0.35 + 0.55 * b.w) + gust * 0.8 * vec2<f32>(sin(kf * 2.0), cos(kf * 3.0));
        let br = b.z;
        let dc = cp - ct;
        if (dot(dc, dc) > (br + 14.0) * (br + 14.0)) { i += 11; continue; }
        let tl = lp - ct;
        let tn = normalize(tl);
        let thr = exp(-length(tl) / 60.0) * (0.35 + 0.65 * max(sun_up, night * 0.7));
        let far = 1.0 - b.w;
        let j = i - k * 11;
        if (j == 0) {
            let ms = smoothstep(2.0 + 3.0 * far, -3.0 - 2.0 * far, length(dc) - br * 0.92 + (vn(cp * 0.30 + kf) - 0.5) * 9.0);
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
                let li = sat(0.42 + 0.60 * dot(nr, tn) - 0.14 * nr.y + (r2 - 0.5) * 0.25) * (0.72 + 0.32 * b.w);
                c = mix(c, flower(c, o, R, r1 * 6.283 + kf, nr, li, thr * (0.35 + 0.9 * sat(dot(nr, tn) + 0.3)), 1.0 + 2.6 * far * far, 1.0), 1.0 - 0.34 * far);
            }
        } else if (b.w > 0.4 && ct.y < 20.0) {
            let s = vec2<f32>((r1 - 0.5) * br * 1.3, br * 0.55);
            c = bud(c, dc, s, s + vec2<f32>((r2 - 0.5) * 5.0, br * (0.5 + 0.35 * r2)), 0.85, 0.8);
        }
        i++;
    }
    return c;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u32(f.size.x) || id.y >= u32(f.size.y)) { return; }
    let q = vec2<f32>(f32(id.x) + 0.5 - 240.0, f32(id.y) + 0.5 - 136.0);
    let r = length(q);
    if (r > 121.0) { put(id.xy, vec3<f32>(0.0)); return; }
    T = f.time * f.speed;
    hour();
    // a press, on the knob or on the keys: the gust comes over the lake a moment later
    var gust = 0.0;
    var rip = 0.0;
    for (var i = 0; i < 4 + Z; i++) {
        let a = f.aux[i];
        let t = f.time - a.z - 0.10;
        if (a.w < 0.5 || t < 0.0 || t > 4.0) { continue; }
        gust += (sin(t * 7.5) + 0.9 * exp(-t * 2.0)) * exp(-t * 1.25) * smoothstep(0.0, 0.12, t) * 6.0;
        rip += exp(-t * 1.0) * smoothstep(0.0, 0.3, t) * smoothstep(4.0, 3.0, t);
    }
    gust = clamp(gust, -9.0, 9.0);
    let hz = 58.0;
    let dy = q.y - hz;
    var h = -dy;
    var sx = q.x;
    var soft = 0.0;
    var wave = 0.0;
    if (dy > 0.0) {
        let rows = 13.0 * log(1.0 + dy / 9.0);
        let w1 = vn(vec2<f32>(q.x * 0.03 + rows * 0.4 + T * 0.07, rows * 1.25 - T * 0.34)) - 0.5;
        let w2 = vn(vec2<f32>(q.x * 0.09 - T * 0.11, rows * 2.6 + T * 0.30)) - 0.5;
        wave = (w1 * 0.7 + w2 * 0.45) * (1.0 + rip * 0.8);
        // the lake is shown foreshortened, so that the sun comes into it
        h = max(dy * 2.05 + wave * (2.0 + dy * 0.22), 0.0);
        sx = q.x + w2 * (0.8 + dy * 0.05) + w1 * 2.2;
        soft = 0.9 + dy * 0.035;
    }
    var c = beyond(sx, h, soft);
    if (dy > 0.0) {
        c = mix(c * vec3<f32>(0.78, 0.80, 0.88), c_deep, 0.10 + 0.30 * smoothstep(0.0, 60.0, dy));
        c = mix(c, mix(c_mid, c_hor, 0.4), smoothstep(0.12, 0.40, wave) * 0.30);
        c *= 1.0 - 0.24 * smoothstep(-0.10, -0.38, wave);
        let on = max(smoothstep(0.1, 0.8, sun_up) * (1.0 - night), smoothstep(0.1, 0.8, moon_up) * night);
        c = mix(c, mix(vec3<f32>(1.0, 0.40, 0.17), vec3<f32>(0.72, 0.80, 0.92), night), bump(q.x / (13.0 + dy * 0.25)) * smoothstep(0.02, 0.26, wave) * on * smoothstep(6.0, 26.0, dy) * 0.80);
        c = mix(c, c_hor, bump((dy - 1.0) / 1.2) * 0.25);
    }
    let mn = fbm3(vec2<f32>(q.x * 0.017 - T * 0.020, dy * 0.06 + T * 0.004));
    c = mix(c, c_mist * 0.80, smoothstep(0.28, 0.64, mn) * bump((dy - 1.0) / 11.0) * 0.72);

    // the gate in the water
    let tv = 87.0 - q.y;
    if (q.x > 22.0 && abs(tv) < 44.0) {
        let tb = select(0.0, wave * (1.8 - tv * 0.07), tv < 0.0);
        let to = gate(q.x - 55.0 + tb, abs(tv) * select(1.0, 1.25, tv < 0.0));
        c = mix(c, select(to.rgb, to.rgb * 0.62, tv < 0.0), to.a * select(1.0, 0.82, tv < 0.0));
    }
    // lanterns afloat
    let fon = sat(dusk + night + dawn * 0.75);
    if (dy > -16.0 && fon > 0.02) {
        for (var i = 0; i < 4 + Z; i++) {
            let k = f32(i);
            let r1 = hash(vec2<f32>(k, 61.0));
            let s = array<f32, 4>(0.50, 1.05, 0.72, 0.50)[i];
            let ly = array<f32, 4>(68.0, 98.0, 80.0, 70.0)[i] + sin(T * 0.7 + k) * 0.6;
            let lx = fract(k * 0.29 + 0.16 + T * (1.2 + 1.6 * s) / 260.0) * 260.0 - 130.0;
            let o = vec2<f32>(q.x - lx - gust * 0.5, ly - q.y);
            if (abs(o.x) > 30.0 || abs(o.y) > 40.0) { continue; }
            let fl = 0.92 + 0.08 * sin(T * (2.1 + r1) + k * 9.0);
            let bnd = select(0.0, wave * (1.4 - o.y * 0.12), o.y < 0.0);
            c = afloat(c, o.x + bnd, o.y, s, fl, fon);
            c += vec3<f32>(1.0, 0.40, 0.11) * 0.55 * fon * fl * bump((o.x + bnd * 1.6) / (3.8 * s)) * smoothstep(-34.0 * s, -8.0 * s, o.y) * step(o.y, 0.0) * smoothstep(-0.12, 0.22, wave);
        }
    }
    // the light over the digits' place is held back, softly
    let e = q / vec2<f32>(112.0, 78.0);
    let quiet = smoothstep(1.18, 0.66, length(e));
    c *= 1.0 - (0.51 + 0.09 * dawn + 0.08 * noon) * quiet;

    // the cedar frame: a turned ring, its inner edge lit by the window
    let er = q / max(r, 0.01);
    let rd = r - 104.0;
    // its shadow inwards
    c *= 1.0 - 0.45 * smoothstep(-9.0, 0.0, rd) * (0.6 - 0.4 * er.y);
    if (rd > -1.0) {
        let an = atan2(er.y, er.x);
        let grain = vn(vec2<f32>(an * 9.0 + 40.0, r * 1.3)) * 0.6 + vn(vec2<f32>(an * 34.0 + 90.0, r * 2.6)) * 0.4;
        let tt = rd / 16.0;
        // rounded: the normal turns from inwards to outwards across the ring
        let nr = -cos(clamp(tt, 0.0, 1.0) * 3.14159);
        let lin = sat(-nr) * (0.35 + 0.65 * sat(0.55 + er.y * 0.6));      // light out of the window falls on the lower inner side
        let lup = sat(nr * -er.y * 0.8 + 0.25);
        var w = mix(hex(0x241318u), hex(0x8A4E34u), 0.22 + 0.70 * grain) * (c_amb * 1.05 + c_lit * (0.85 * lin + 0.60 * lup));
        w += c_lit * vec3<f32>(0.50, 0.40, 0.34) * bump((rd - 1.6) / 1.1) * (0.35 + 0.65 * sat(0.5 + er.y * 0.7));
        w *= 1.0 - 0.6 * bump((rd - 5.2) / 0.8);
        w *= 1.0 - 0.60 * smoothstep(12.0, 16.0, rd);
        // joints of the four pieces, pegged
        let ja = abs(fract((an + 0.785) / 1.5708 + 0.5) - 0.5) * 1.5708 * r;
        w *= 1.0 - 0.6 * aa(ja - 0.5);
        c = mix(c, w, aa(-rd));
    }
    // petals settled on the sill, some still arriving
    if (q.y > 40.0 && r > 84.0) {
        for (var i = 0; i < 30 + Z; i++) {
            let k = f32(i);
            let r1 = hash(vec2<f32>(k, 3.7));
            let r2 = hash(vec2<f32>(k, 9.1));
            let a = 1.5708 + (r1 - 0.5) * 1.9 * (0.5 + 0.5 * r2) + 0.12;
            let rr = 104.5 - 6.0 * r2 * r2 + 4.0 * hash(vec2<f32>(k, 27.0)) - 1.0;
            let o = q - vec2<f32>(cos(a), sin(a)) * rr - vec2<f32>(gust * 0.25 * r2, 0.0);
            if (dot(o, o) > 60.0) { continue; }
            let sz = 3.0 + 1.6 * r1;
            let pd = petal(o * vec2<f32>(1.0, 1.55), hash(vec2<f32>(k, 40.0)) * 6.283 + gust * 0.05, 0.75 + 0.25 * r1, sz);
            c *= 1.0 - 0.35 * sat(0.6 - (length(o - vec2<f32>(0.5, 1.4)) - sz * 0.8) * 0.5);
            c = mix(c, mix(hex(0xD8648Eu), hex(0xFFE2E8u), sat(0.5 + pd.y * 0.5 + (r2 - 0.5) * 0.4)) * (c_fa * 0.72 + c_fl * (0.35 + 0.4 * r2)), aa(pd.x));
        }
    }
    if (r > 56.0 && q.y < 52.0) { c = cherry(c, q, gust); }

    // petals in the air: a few always, along the rim; a press sends many
    for (var i = 0; i < 48 + Z; i++) {
        var pos = vec2<f32>(0.0);
        var alpha = 1.0;
        var fi = f32(i);
        var age = 0.0;
        if (i < 8) {
            let r1 = hash(vec2<f32>(fi, 1.7));
            let per = 9.0 + 5.0 * hash(vec2<f32>(fi, 8.3));
            age = T + r1 * 40.0;
            let cyc = age / per;
            let s = fract(cyc);
            let r4 = hash(vec2<f32>(fi, floor(cyc)));
            // down the round of the window, clear of the digits
            let side = select(1.0, -1.0, fract(fi * 0.5) < 0.25);
            let y = mix(-92.0, 100.0, s);
            let rr = 78.0 + 20.0 * r4;
            pos = vec2<f32>(side * sqrt(max(rr * rr - y * y, 0.0)) * smoothstep(1.02, 0.86, s) + sin(age * 1.4 + fi) * 5.0 + gust * 1.5, y * 0.96);
            alpha = smoothstep(1.0, 0.95, s) * smoothstep(0.0, 0.05, s);
        } else {
            let a = f.aux[(i - 8) / 10];
            if (a.w < 0.5) { continue; }
            age = f.time - a.z - 0.10;
            if (age < 0.0 || age > 4.6) { continue; }
            fi = f32((i - 8) % 10) + 100.0 + floor(fract(a.z * 0.731) * 900.0);
            let r1 = hash(vec2<f32>(fi, 1.7));
            let r2 = hash(vec2<f32>(fi, 8.3));
            let g = 1.0 - exp(-age * 1.6);
            pos = vec2<f32>(-96.0 + 130.0 * r1 + (46.0 + 70.0 * r2) * g + sin(age * 3.0 + fi) * 6.0, -88.0 + 46.0 * r2 * (1.0 - r1) - 10.0 * g + (13.0 + 12.0 * r2) * age * age * 0.62);
            alpha = smoothstep(0.0, 0.10, age) * smoothstep(4.6, 3.8, age);
        }
        let o = q - pos;
        if (dot(o, o) > 90.0) { continue; }
        let r3 = hash(vec2<f32>(fi, 15.1));
        let flip = 0.35 + 0.65 * abs(sin(age * (1.6 + r3 * 1.4) + fi));
        let pd = petal(o, r3 * 6.283 + age * (0.7 + r3), flip, 3.4 + 2.2 * r3);
        c = mix(c, mix(hex(0xD8648Eu), hex(0xFFE2E8u), sat(0.55 + pd.y * 0.5)) * (c_fa * 0.72 + c_fl * (0.34 + 0.45 * flip)), aa(pd.x) * alpha);
    }
    c = c * (0.74 + 0.43 * f.strength);
    let cs1 = sat3(c);
    c = mix(c, cs1 * cs1 * (3.0 - 2.0 * cs1), 0.42);
    put(id.xy, sat3(c) * smoothstep(120.5, 118.5, r));
}
