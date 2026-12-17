// Fuji and sakura: the mirror lake. The horizon runs through the middle of the middle row of keys, so every
// window above it has its mirror below. One backdrop function serves the sky and the water.

const T0: f32 = 0.0;      // seconds added to the clock (for looking at other hours)
const DAY: f32 = 900.0;   // a day, in seconds

// the scene's state for this pixel's frame
var<private> T: f32;
var<private> V: vec2<f32>;
var<private> tall: bool;
var<private> hz: f32;       // horizon
var<private> fx: f32;       // Fuji's axis
var<private> dusk: f32;
var<private> dawn: f32;
var<private> day: f32;
var<private> c_zen: vec3<f32>;
var<private> c_mid: vec3<f32>;
var<private> c_hor: vec3<f32>;
var<private> c_sun: vec3<f32>;
var<private> c_lit: vec3<f32>;   // the sun's light
var<private> c_amb: vec3<f32>;   // the sky's light, in the shadows
var<private> lamp: f32;
var<private> c_mist: vec3<f32>;
var<private> c_haze: vec3<f32>;
var<private> pagx: f32;

fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn aaw(d: f32, w: f32) -> f32 { return clamp(0.5 - d / w, 0.0, 1.0); }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn sat3(x: vec3<f32>) -> vec3<f32> { return clamp(x, vec3<f32>(0.0), vec3<f32>(1.0)); }
fn hex(v: u32) -> vec3<f32> {
    return vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}
fn bump(x: f32) -> f32 { return exp(-x * x); }
fn press_at(i: i32) -> vec4<f32> { return f.aux[i]; }
// value noise on whole numbers: the prelude's float hash can wrap (0 to 1) along a cell's edge, a visible seam
fn ih(x: i32, y: i32) -> f32 {
    var n = (bitcast<u32>(x) * 1597334677u) ^ (bitcast<u32>(y) * 3812015801u);
    n = (n ^ (n >> 15u)) * 2246822519u;
    n = n ^ (n >> 13u);
    return f32(n & 65535u) / 65535.0;
}
fn vn(p: vec2<f32>) -> f32 {
    let fl = floor(p);
    let t = p - fl;
    let u = t * t * (3.0 - 2.0 * t);
    let x = i32(fl.x);
    let y = i32(fl.y);
    return mix(mix(ih(x, y), ih(x + 1, y), u.x), mix(ih(x, y + 1), ih(x + 1, y + 1), u.x), u.y);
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

fn hour() {
    let c = fract((T + T0) / DAY + 0.11);
    day = smoothstep(0.04, 0.30, c) * (1.0 - smoothstep(0.46, 0.70, c));
    let late = smoothstep(0.35, 0.50, c) * (1.0 - smoothstep(0.86, 0.995, c));
    dusk = (1.0 - day) * late;
    dawn = (1.0 - day) * (1.0 - late);
    c_zen = hex(0x6F8CC6u) * dawn + hex(0x2F80BEu) * day + hex(0x51478Au) * dusk;
    c_mid = hex(0xDB9FB6u) * dawn + hex(0x78B9D8u) * day + hex(0xC86C74u) * dusk;
    c_hor = hex(0xF9CFA8u) * dawn + hex(0xDCE6D8u) * day + hex(0xFFA85Eu) * dusk;
    c_sun = hex(0xEE3F2Cu) * dawn + hex(0xE5341Fu) * day + hex(0xFF4420u) * dusk;
    c_lit = vec3<f32>(1.12, 0.86, 0.74) * dawn + vec3<f32>(1.08, 1.0, 0.88) * day + vec3<f32>(1.18, 0.74, 0.50) * dusk;
    c_amb = vec3<f32>(0.56, 0.56, 0.80) * dawn + vec3<f32>(0.52, 0.66, 0.86) * day + vec3<f32>(0.46, 0.40, 0.68) * dusk;
    c_mist = vec3<f32>(1.0, 0.86, 0.83) * dawn + vec3<f32>(0.92, 0.97, 0.97) * day + vec3<f32>(1.0, 0.72, 0.60) * dusk;
    c_haze = mix(c_hor, c_mid, 0.45 + 0.30 * dusk);
    lamp = 0.45 * dawn + 0.22 * day + 1.0 * dusk;
}

// Fuji's gullies: a = the angle round the cone, v = the way down from the summit
fn gully(a: f32, v: f32) -> f32 {
    let w = vn(vec2<f32>(a * 2.0 + 4.0, v * 0.035)) * 0.9;
    let n1 = 1.0 - abs(vn(vec2<f32>(a * 4.2 + w + 11.0, v * 0.012 + 3.0)) * 2.0 - 1.0);
    let n2 = 1.0 - abs(vn(vec2<f32>(a * 10.5 + w * 2.2, v * 0.028 + 9.0)) * 2.0 - 1.0);
    let n3 = vn(vec2<f32>(a * 23.0 + w * 3.0, v * 0.075 + 1.0));
    return n1 * 0.48 + n2 * 0.32 + n3 * 0.20;
}

// everything beyond the near water: x from Fuji's axis, h up from the horizon
fn backdrop(x: f32, h: f32, soft: f32) -> vec3<f32> {
    let sp = vec2<f32>(-100.0, 99.0 + 2.0 * day - 3.0 * dusk);
    let ds = length(vec2<f32>(x, h) - sp);
    // sky
    var c = mix(c_hor, c_mid, smoothstep(0.0, 78.0, h));
    c = mix(c, c_zen, smoothstep(52.0, 190.0, h + x * 0.06));
    c += c_lit * vec3<f32>(0.30, 0.17, 0.09) * exp(-ds / 46.0) * (0.6 + 0.5 * dusk);
    // sun
    let disc = aaw(ds - 23.0, 1.0 + soft);
    c = mix(c, c_sun + vec3<f32>(0.10, 0.16, 0.06) * sat((sp.y - h) / 34.0 + 0.2), disc);
    // clouds: long, lit from the sun's side
    let cp = vec2<f32>(x * 0.0100 + h * 0.013 - T * 0.0035, h * 0.036 - x * 0.0035 + 2.0);
    let cw = vec2<f32>(vn(cp * 2.3 + 7.0) * 0.5, vn(cp * 1.7) * 0.8);
    let n = fbm3(cp + cw);
    let n2 = fbm3(cp + cw + vec2<f32>(-0.10 * clamp((x - sp.x) / 90.0, -1.0, 1.0), 0.16));
    let cl = smoothstep(0.47, 0.70, n) * smoothstep(18.0, 60.0, h);
    let cs = sat(0.55 + (n - n2) * 3.4);
    let cc = mix(mix(c_mid, c_amb, 0.35), mix(c_mist, vec3<f32>(1.0, 0.97, 0.95), 0.35), cs);
    c = mix(c, mix(cc, vec3<f32>(1.0, 0.62, 0.42), disc * 0.8), cl * (0.78 - 0.48 * disc));

    // Fuji
    let H = 125.0;
    let wd = select(142.0, 128.0, x < 0.0);
    let ax = abs(x + 1.0);
    let ph = H * exp(-max(ax - 8.0, 0.0) / wd) - 1.6 * bump((x - 1.0) / 4.5)
        + 3.0 * bump((x - 62.0) / 9.0) + (vn(vec2<f32>(x * 0.13, 4.0)) - 0.5) * 1.8;
    let fin = aaw(h - ph, 1.2 + soft);
    if (fin > 0.0) {
        let v = H - h;
        let hw = 8.0 + wd * log(H / clamp(h, 2.0, H));
        let u = clamp(x / max(hw, 1.0), -0.98, 0.98);
        let a = asin(u * 0.84) * 1.2;
        let eu = u * u * u * u;
        let g = gully(a, v);
        let g2 = gully(a + 0.055, v + 1.5);
        let slope = (g - g2) * 2.8 * (1.0 - 0.6 * eu) * (0.22 + 0.78 * smoothstep(4.0, 46.0, v)) * (1.0 - 0.62 * smoothstep(58.0, 100.0, v)) / (1.0 + soft * 1.1);
        let li = sat(0.50 - u * 0.66 + slope);
        let se = 0.12 + 0.3 * eu + 0.22 * soft;
        let sn = smoothstep(-se, se, (44.0 - v) / 30.0 + (g - 0.50) * (1.7 - eu));
        var rock = mix(hex(0x55609Au), hex(0x4F8290u), smoothstep(40.0, 112.0, v));
        rock *= 0.74 + 0.44 * g;
        // the woods of the lower slopes, in broken belts
        let wd1 = vn(vec2<f32>(x * 0.075, h * 0.16 + 30.0)) * 0.65 + vn(vec2<f32>(x * 0.21, h * 0.42)) * 0.35;
        rock = mix(rock, hex(0x2F6478u), smoothstep(0.42, 0.62, wd1) * smoothstep(62.0, 92.0, v) * 0.62);
        let rl = rock * (c_amb * 0.92 + c_lit * li * 0.78);
        let sl = mix(mix(vec3<f32>(0.56, 0.62, 0.84), c_amb, 0.45), mix(c_lit, vec3<f32>(1.06, 1.02, 1.04), 0.74 + 0.16 * day), smoothstep(0.12, 0.66, li));
        var m = mix(rl, sl, sn);
        // air: the foot dissolves
        m = mix(m, c_haze, 0.10 + 0.66 * exp(-h / 27.0));
        c = mix(c, m, fin);
    }
    // a belt of cloud across the mountain's foot
    let bn = fbm3(vec2<f32>(x * 0.016 + T * 0.006, h * 0.07 - 3.0));
    let belt = smoothstep(0.42, 0.72, bn) * bump((h - 37.0) / 13.0);
    c = mix(c, c_mist, belt * 0.72);

    // far hills
    let h1 = 12.0 + 13.0 * vn(vec2<f32>(x * 0.026 + 7.0, 1.0)) + 5.0 * vn(vec2<f32>(x * 0.085, 5.0)) + 1.4 * vn(vec2<f32>(x * 0.33, 6.0));
    let fs1 = vn(vec2<f32>(x * 0.085 + h * 0.10, h * 0.06)) - vn(vec2<f32>(x * 0.085 + h * 0.10 + 0.5, h * 0.06 + 0.1));
    let far = mix(hex(0x48709Cu) * (c_amb * 0.92 + c_lit * (0.26 + 0.40 * fs1)), c_haze, 0.20 + 0.62 * exp(-h / 8.5));
    c = mix(c, far, aaw(h - h1, 1.2 + soft));
    // wooded shores, higher at the sides
    let el = x + fx;          // from the left edge
    let er = V.x - el;        // from the right edge
    let h2 = 4.0 + 15.0 * bump((el - pagx) / 40.0) + 25.0 * bump((er - 8.0) / 52.0) * select(1.0, 0.7, tall)
        + 4.0 * vn(vec2<f32>(x * 0.06, 2.0)) + 3.4 * vn(vec2<f32>(x * 0.31, 8.0));
    let wi = aaw(h - h2, 1.2 + soft);
    if (wi > 0.0) {
        let tp = vec2<f32>(x * 0.27, h * 0.36);
        let tr = vn(tp) + 0.5 * vn(tp * 2.1 + 3.0);
        let tr2 = vn(tp + vec2<f32>(0.45, -0.5)) + 0.5 * vn(tp * 2.1 + vec2<f32>(3.9, 2.0));
        let l2 = sat(0.42 + (tr - tr2) * 0.9 + (h - h2) * 0.02);
        var w = mix(hex(0x2C5560u), hex(0x6E9560u), l2) * (c_amb * 0.75 + c_lit * 0.62 * l2);
        // cherry trees in the woods
        w = mix(w, hex(0xE59AB0u) * (c_amb * 0.55 + c_lit * 0.55 * (0.4 + l2)), smoothstep(0.56, 0.70, vn(vec2<f32>(x * 0.10 + 2.0, h * 0.15)) + (tr - 0.75) * 0.28) * 0.85);
        w = mix(w, c_haze, 0.14 + 0.34 * exp(-h / 4.0));
        // the sun behind catches the crowns
        w += c_lit * vec3<f32>(0.42, 0.28, 0.14) * smoothstep(-3.2, -0.4, h - h2) * exp(-abs(x - sp.x) / 120.0);
        c = mix(c, w, wi);
    }
    // the air itself glows round the sun
    c += c_lit * vec3<f32>(0.24, 0.13 + 0.07 * dusk, 0.05) * exp(-ds / 62.0) * (1.0 - disc) * (0.75 + 0.10 * dusk);
    return c;
}

// the three-storey pagoda on the left shore: u from its axis, v up from its foot
fn pagoda(u: f32, v: f32) -> vec4<f32> {
    var c = vec4<f32>(0.0);
    if (abs(u) > 16.0 || v > 38.0 || v < -2.0) { return c; }
    let st = clamp(floor(v / 8.5), 0.0, 2.0);
    let lv = v - st * 8.5;
    let k = 1.0 - st * 0.14;
    let au = abs(u);
    let side = sat(0.62 - u / 16.0);
    let lt = c_amb * 0.62 + c_lit * 0.62 * side;
    let wall = box(vec2<f32>(u, lv - 2.0), vec2<f32>(5.6 * k, 3.0));
    let post = max(aa(abs(au - 5.0 * k) - 0.6), aa(abs(au - 2.0 * k) - 0.35));
    var wc = mix(hex(0xE4D3C0u) * 0.92, hex(0xB83A2Cu), post) * lt;
    wc = mix(wc, mix(hex(0x3A2F3Au) * lt, vec3<f32>(1.0, 0.72, 0.34), lamp * 0.9), aa(box(vec2<f32>(u, lv - 2.0), vec2<f32>(1.1, 1.4))));
    wc = mix(wc, hex(0xA8382Cu) * lt, aa(abs(lv - 0.2) - 0.5));        // the balcony rail
    wc *= 1.0 - 0.40 * smoothstep(2.6, 4.6, lv);                       // the eaves' shadow
    c = mix(c, vec4<f32>(wc, 1.0), aa(wall));
    let ru = au / (12.5 * k);
    let rtop = 9.0 - 4.2 * pow(sat(ru), 0.6) + 1.7 * ru * ru;
    let roof = max(lv - rtop, (4.2 + 1.7 * ru * ru * ru) - lv);
    let ra = aa(max(roof, au - 12.5 * k));
    c = mix(c, vec4<f32>(mix(hex(0x2F3B50u), hex(0x93A6B2u), sat((lv - 4.6) / 3.2) * side) * (lt + 0.12), 1.0), ra);
    let fin = min(box(vec2<f32>(u, v - 29.0), vec2<f32>(0.6, 5.0)), box(vec2<f32>(u, v - 29.0), vec2<f32>(1.5, 1.6)));
    return mix(c, vec4<f32>(hex(0xC49A4Cu) * (lt + 0.1), 1.0), aa(fin));
}

// a fishing village on the far shore: thatched roofs, a lamp in each window; u from its left end, h up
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

// the gate, whole in one key window: u from its axis, v up from the water
fn torii(u: f32, v: f32) -> vec4<f32> {
    var c = vec4<f32>(0.0);
    if (abs(u) > 42.0 || v > 70.0) { return c; }
    let red = hex(0xE5402Au);
    let au = abs(u);
    let s = sign(u);
    // the four outrigger legs and their ties
    let lx = min(abs(au - 12.5), abs(au - 29.5));
    let legs = max(lx - 1.6, v - 25.0);
    let ties = min(box(vec2<f32>(au - 21.0, v - 20.0), vec2<f32>(11.0, 1.2)), box(vec2<f32>(au - 21.0, v - 10.5), vec2<f32>(10.5, 1.0)));
    let caps = box(vec2<f32>(lx, v - 25.6), vec2<f32>(2.5, 0.9));
    let lc = red * (c_amb * 0.50 + c_lit * 0.38);
    c = mix(c, vec4<f32>(lc * 0.82, 1.0), aa(min(legs, ties)));
    c = mix(c, vec4<f32>(hex(0x3A3440u) * (c_amb + 0.3), 1.0), aa(caps));
    // the two great posts, leaning in a little
    let px0 = 21.0 - v * 0.035;
    let hw = 3.5 - v * 0.010;
    let pu = (au - px0) * s;
    let post = max(abs(pu) - hw, v - 56.0);
    let nu = clamp(pu / hw, -1.0, 1.0);
    var lit = 0.30 + 0.70 * sat(0.62 - nu * 0.85);
    lit *= 1.0 - 0.45 * smoothstep(47.0, 55.0, v);
    lit *= 1.0 - 0.35 * bump((v - 39.5) / 2.5);
    var pc = red * (c_amb * 0.42 + c_lit * 0.80 * lit) + c_mid * 0.16 * smoothstep(0.55, 1.0, nu);
    pc = mix(pc, hex(0x2C2732u) * (c_amb + 0.5 * lit), smoothstep(6.6, 5.8, v));
    c = mix(c, vec4<f32>(pc, 1.0), aa(post));
    // nuki, the lower beam
    let nk = box(vec2<f32>(u, v - 43.5), vec2<f32>(28.0, 2.3));
    c = mix(c, vec4<f32>(red * (c_amb * 0.45 + c_lit * mix(0.34, 0.78, smoothstep(42.0, 45.4, v))), 1.0), aa(nk));
    // the tablet
    let tb = box(vec2<f32>(u, v - 50.5), vec2<f32>(3.6, 5.4));
    c = mix(c, vec4<f32>(hex(0xD9A646u) * (c_amb * 0.4 + c_lit * 0.65), 1.0), aa(tb));
    c = mix(c, vec4<f32>(hex(0x27404Au), 1.0), aa(tb + 1.1));
    // shimaki and kasagi, rising to the ends
    let lift = 4.6 * pow(au / 38.0, 2.2);
    let kv = v - 56.0 - lift;
    let shi = max(abs(kv - 1.6) - 2.0, au - 34.5 - kv * 0.4);
    c = mix(c, vec4<f32>(red * (c_amb * 0.45 + c_lit * mix(0.30, 0.85, sat(kv / 3.2))), 1.0), aa(shi));
    let kas = max(abs(kv - 5.0) - 1.7, au - 37.0 - kv * 0.35);
    c = mix(c, vec4<f32>(mix(hex(0x2B2833u), hex(0x8D8FA0u), smoothstep(4.6, 6.6, kv)) * (c_amb * 0.6 + c_lit * 0.55), 1.0), aa(kas));
    return c;
}

// the boat, bow to the right: u along it, v up from the water
fn boat(u: f32, v: f32) -> vec4<f32> {
    var c = vec4<f32>(0.0);
    if (abs(u) > 44.0 || v > 42.0) { return c; }
    let wood = hex(0x8A5A3Cu);
    let uv = vec2<f32>(u, v);
    // the pole and the man at the stern
    let sw = sin(T * 0.55) * 2.0;
    let pa0 = vec2<f32>(-39.0 - sw, 0.0);
    let pa1 = vec2<f32>(-25.0 + sw * 0.5, 37.0);
    let pole = seg(uv, pa0, pa1, 0.95, 0.80);
    let mu = u + 19.0 + (v - 8.0) * 0.10;        // he leans on it
    let wa = (v - 15.0) / 9.0;
    let bw = 3.1 + 1.9 * wa * wa - 2.6 * smoothstep(21.5, 24.5, v);
    let body = max(abs(mu) - bw, max(v - 24.6, 5.0 - v)) * 0.9;
    let ml = sat(0.55 - mu / 8.0);
    let fold = 1.0 - 0.25 * step(0.0, 14.0 - v) * bump((mu + 0.5) / 0.8);
    c = mix(c, vec4<f32>(hex(0x3A5590u) * fold * (c_amb * 0.55 + c_lit * 0.85 * ml), 1.0), aa(body));
    let sash = max(abs(mu) - bw, abs(v - 14.8) - 1.0);
    c = mix(c, vec4<f32>(hex(0xC8402Eu) * (c_amb * 0.5 + c_lit * 0.5), 1.0), aa(sash));
    c = mix(c, vec4<f32>(hex(0xD0A062u) * (c_amb * 0.5 + c_lit * 0.55), 1.0), aa(pole));
    let ha = mix(pa0, pa1, 0.62);
    let hb = mix(pa0, pa1, 0.42);
    let arm = min(seg(uv, vec2<f32>(-20.6, 21.8), ha + vec2<f32>(2.2, -0.4), 2.0, 1.5), seg(uv, vec2<f32>(-19.6, 20.0), hb + vec2<f32>(2.2, 0.6), 1.9, 1.6));
    c = mix(c, vec4<f32>(hex(0x5878B4u) * (c_amb * 0.55 + c_lit * 0.75 * ml), 1.0), aa(arm));
    let hands = min(length(uv - ha), length(uv - hb)) - 1.35;
    let head = length(vec2<f32>(mu + 0.9, v - 26.6)) - 2.7;
    c = mix(c, vec4<f32>(hex(0xE3AE88u) * (c_amb * 0.4 + c_lit * 0.65), 1.0), aa(min(head, hands)));
    let hat = max(27.4 - v + abs(mu + 0.8) * 0.06, (v - 32.6) * 0.82 + abs(mu + 0.8) * 0.62);
    c = mix(c, vec4<f32>(hex(0xE9CB8Au) * (c_amb * 0.42 + c_lit * (0.30 + 0.62 * ml)), 1.0), aa(hat));
    // the cabin: a bent-bamboo roof, lit from inside
    let cu = (u - 0.5) / 14.5;
    let arch = 6.0 + 15.0 * sqrt(max(0.0, 1.0 - pow(abs(cu), 2.7)));
    let cab = max(max(v - arch, abs(u - 0.5) - 14.5), 5.0 - v);
    let weave = 0.86 + 0.14 * sin(u * 2.1) * sin(v * 2.1);
    let cl = sat(0.50 - cu * 0.45 + (v - 13.0) * 0.045);
    c = mix(c, vec4<f32>(hex(0xC79B5Eu) * weave * (c_amb * 0.42 + c_lit * 0.80 * cl), 1.0), aa(cab));
    let ribs = abs(abs(u - 0.5) - 8.5) - 0.6;
    c = mix(c, vec4<f32>(hex(0x7A5230u) * (c_amb * 0.5 + c_lit * 0.6 * cl), 1.0), aa(max(ribs, cab)));
    let win = max(box(vec2<f32>(u - 0.5, v - 11.5), vec2<f32>(6.0, 3.6)), cab);
    let shoji = 0.72 + 0.28 * step(0.22, abs(fract((u - 0.5) / 4.0) - 0.5) * 2.0);
    c = mix(c, vec4<f32>(mix(hex(0xB9A58Cu) * c_amb, vec3<f32>(1.0, 0.74, 0.38), 0.35 + 0.6 * lamp) * shoji, 1.0), aa(win));
    // hull: low amidships, a long raised bow
    let t = clamp((u + 30.0) / 66.0, 0.0, 1.0);
    let sheer = 6.2 + 12.0 * pow(t, 5.0) + 4.0 * pow(1.0 - t, 4.0);
    let ends = max(u - 25.5 - v * 0.75, -u - 28.5 - v * 0.28);
    let hull = max(max(v - sheer, ends), -v - 0.5);
    let hl = 0.45 + 0.55 * sat(v / sheer);
    var hc = wood * (c_amb * 0.5 + c_lit * 0.62 * hl);
    hc *= 1.0 - 0.28 * bump((v - sheer * 0.52) / 0.6);
    hc = mix(hc, hex(0xD6A871u) * (c_amb * 0.45 + c_lit * 0.65), smoothstep(-2.1, -1.5, v - sheer));
    c = mix(c, vec4<f32>(hc, 1.0), aa(hull));
    // lantern on a bent rod at the bow
    let rod = min(seg(uv, vec2<f32>(23.0, 8.0), vec2<f32>(23.5, 26.0), 0.6, 0.5), seg(uv, vec2<f32>(23.5, 26.0), vec2<f32>(30.0, 27.5), 0.5, 0.4));
    c = mix(c, vec4<f32>(hex(0x4A3428u), 1.0), aa(rod));
    let lp = vec2<f32>(u - 30.0, v - 21.0);
    let ln = length(lp / vec2<f32>(3.9, 5.0)) - 1.0;
    let lcx = mix(vec3<f32>(0.96, 0.44, 0.20), vec3<f32>(1.0, 0.90, 0.60), sat(-ln * 1.3)) * (0.80 + 0.25 * lamp) * (0.93 + 0.07 * step(0.4, fract(lp.y * 0.5)));
    c = mix(c, vec4<f32>(lcx, 1.0), aa(ln * 3.9));
    c = mix(c, vec4<f32>(hex(0x3A2A24u), 1.0), aa(box(vec2<f32>(lp.x, abs(lp.y) - 5.0), vec2<f32>(2.0, 0.7))));
    return c;
}

// the cherry wood, in corner coordinates (x from the side edge, y down): the distance to it
fn wood_d(p: vec2<f32>) -> f32 {
    // along the top and the side, so that the middle of the corner window stays open
    var d = seg(p, vec2<f32>(-12.0, 36.0), vec2<f32>(22.0, 18.0), 5.2, 4.0);
    d = min(d, seg(p, vec2<f32>(22.0, 18.0), vec2<f32>(56.0, 9.0), 4.0, 2.8));
    d = min(d, seg(p, vec2<f32>(56.0, 9.0), vec2<f32>(90.0, 13.0), 2.8, 1.8));
    d = min(d, seg(p, vec2<f32>(90.0, 13.0), vec2<f32>(117.0, 27.0), 1.8, 0.8));
    d = min(d, seg(p, vec2<f32>(22.0, 18.0), vec2<f32>(38.0, -6.0), 2.4, 1.6));
    d = min(d, seg(p, vec2<f32>(96.0, 15.0), vec2<f32>(105.0, 42.0), 1.3, 0.6));
    d = min(d, seg(p, vec2<f32>(-2.0, 31.0), vec2<f32>(7.0, 58.0), 2.6, 1.6));
    d = min(d, seg(p, vec2<f32>(7.0, 58.0), vec2<f32>(5.0, 92.0), 1.6, 0.7));
    d = min(d, seg(p, vec2<f32>(48.0, 11.0), vec2<f32>(68.0, 31.0), 1.4, 0.6));
    return d;
}

// blossoms over a picture: two sizes of flowers on jittered grids, the near ones larger
fn blossoms(c0: vec3<f32>, p: vec2<f32>, sd: f32, near_sun: f32) -> vec3<f32> {
    var c = c0;
    let d0 = wood_d(p + (vec2<f32>(vn(p * 0.11 + sd), vn(p * 0.11 + 40.0 + sd)) - 0.5) * 7.0);
    if (d0 > 34.0) { return c; }
    // the mass behind: soft, darker, seen through
    let mn = vn(p * 0.16 + sd) * 0.6 + vn(p * 0.34 + 9.0) * 0.4;
    let cm = vn(p * 0.045 + sd * 3.0 + 2.0) + 0.24 * exp(-length(p - vec2<f32>(8.0, 12.0)) / 45.0);
    let mass = smoothstep(0.0, 6.0, smoothstep(0.34, 0.74, cm) * 19.0 - 1.0 - d0 + (mn - 0.5) * 14.0);
    let mc = mix(hex(0xB5628Cu), hex(0xF0A6BCu), smoothstep(0.30, 0.70, mn)) * (c_amb * 0.62 + c_lit * 0.46);
    c = mix(c, mc, mass * 0.80);
    var cov = max(mass, aa(d0));      // what is there to take a shadow
    // wood
    let wt = vn(p * vec2<f32>(0.35, 0.9) + 3.0);
    let up = wood_d(p + vec2<f32>(-1.2, -1.6));
    let wl = sat(0.35 + (up - d0) * 0.34 + (wt - 0.5) * 0.5);
    c = mix(c, mix(hex(0x3B2530u), hex(0xA9785Eu), wl) * (c_amb * 0.45 + c_lit * 0.65), aa(d0));
    // flowers
    for (var i = 0; i < 18; i++) {
        let l = i / 9;
        let k = i % 9;
        let cell = select(12.5, 16.5, l == 1);
        let q = p / cell + vec2<f32>(sd * 7.0 + f32(l) * 13.4, f32(l) * 5.3);
        let ci = floor(q) + vec2<f32>(f32(k % 3) - 1.0, f32(k / 3) - 1.0);
        let h1 = hash(ci + 3.1);
        let h2 = hash(ci + 47.7);
        let h3 = hash(ci + 91.3);
        let o = (q - ci - vec2<f32>(0.2 + 0.6 * h1, 0.2 + 0.6 * h2)) * cell;
        let R = cell * (0.56 + 0.18 * h3);
        if (length(o) > R + 3.0) { continue; }
        let ctr = p - o;
        let dw = wood_d(ctr);
        let clump = smoothstep(0.34, 0.74, vn(ctr * 0.045 + sd * 3.0 + 2.0) + 0.24 * exp(-length(ctr - vec2<f32>(8.0, 12.0)) / 45.0));
        let room = 19.0 * clump - f32(l) * 3.0;
        if (dw > room) {
            // a bud hanging at the edge of the cluster
            if (l == 0 && dw < 15.0 && h3 > 0.45 && wood_d(ctr - vec2<f32>(0.0, 8.0)) < dw - 5.0) {
                let stalk = seg(o, vec2<f32>((h1 - 0.5) * 5.0, -dw - 1.0), vec2<f32>(0.0, -2.0), 0.45, 0.45);
                c = mix(c, hex(0x7E5A45u) * (c_amb * 0.5 + c_lit * 0.6), aa(stalk) * 0.9);
                let bd = (length(o / vec2<f32>(max(2.1 - 0.20 * o.y, 0.5), 3.0)) - 1.0) * 2.1;
                c = mix(c, mix(hex(0xB83468u), hex(0xF58DB0u), sat(0.55 - o.x * 0.25)) * (c_amb * 0.45 + c_lit * 0.62), aa(bd));
                c = mix(c, hex(0x8A3E3Cu) * (c_amb * 0.5 + c_lit * 0.5), aa(length(o - vec2<f32>(0.0, -2.5)) - 1.1));
            }
            continue;
        }
        // turned and tilted
        let an = h1 * 6.283;
        let cs = cos(an);
        let sn = sin(an);
        var e = vec2<f32>(cs * o.x + sn * o.y, -sn * o.x + cs * o.y);
        e.y /= 0.62 + 0.38 * h2;
        let r = length(e) / R;
        let th = atan2(e.y, e.x);
        let sg = 1.25664;
        let pa = (fract(th / sg) - 0.5) * sg;
        let pid = floor(th / sg);
        // one petal: an egg with a notch at its tip
        let px1 = r * cos(pa);
        let py1 = r * sin(pa);
        let egg = length(vec2<f32>((px1 - 0.55) / 0.46, py1 / (0.25 + 0.17 * px1))) - 1.0;
        let notch = 0.16 - abs(py1) * 1.6 - (1.0 - px1);
        let pd = max(egg * 0.36, notch) * R;
        // its shadow on what is behind
        c *= 1.0 - 0.34 * cov * sat((1.06 - length(o - vec2<f32>(1.2, 1.8)) / R) * 2.2);
        cov = max(cov, aa(pd));
        let up2 = sat(0.60 - o.y / R * 0.22 - o.x / R * 0.16 + (hash(ci + pid + 17.0) - 0.5) * 0.35);
        let depth = sat(0.05 + 0.75 * h3 + f32(l) * 0.35 - clump * 0.12);
        var pc = mix(hex(0xF08FB0u), hex(0xFFE6EAu), smoothstep(0.10, 0.70, px1));
        pc = mix(pc, hex(0xDB82A6u), smoothstep(0.20, 0.42, abs(py1) / (0.2 + px1 * 0.6)) * 0.45);
        pc *= (c_amb * 0.52 + c_lit * (0.26 + 0.44 * up2)) * mix(vec3<f32>(0.82, 0.66, 0.78), vec3<f32>(1.06), depth);
        pc += vec3<f32>(0.20, 0.07, 0.04) * near_sun * px1;
        c = mix(c, pc, aa(pd));
        // the eye: crimson star and gold stamens
        c = mix(c, hex(0xB02A5Au) * (c_amb * 0.4 + c_lit * 0.6), sat((0.17 - r) * R * 0.9) * 0.8);
        let sf = abs(fract(th / 0.698) - 0.5) * 0.698 * r * R;
        c = mix(c, hex(0xD8496Eu), sat(0.8 - sf) * step(r, 0.42) * step(0.16, r) * 0.40);
        c = mix(c, hex(0xFFDC7Au) * (c_lit * 0.8 + 0.1), sat(1.25 - length(vec2<f32>(sf, (r - 0.42) * R))) * (0.35 + 0.60 * depth));
    }
    return c;
}

// the banner: u, v from its top middle, v down
fn banner(c0: vec3<f32>, u0: f32, v: f32) -> vec3<f32> {
    if (abs(u0) > 22.0 || v < -92.0 || v > 74.0) { return c0; }
    var c = c0;
    let wv = v / 64.0;
    let ph = v * 0.075 - T * 1.1;
    let u = u0 - sin(ph) * 1.7 * wv - sin(T * 0.37) * 2.2 * wv;
    let fold = cos(ph + u0 * 0.10) * wv;
    // cord and rod
    let cord = abs(abs(u0) - 11.0 * sat((v + 14.0) / 14.0)) - 0.35;
    c = mix(c, hex(0x5A3A34u) * (c_amb + 0.2), aa(max(cord, max(v, -92.0 - v))));
    let d = box(vec2<f32>(u, v - 32.0), vec2<f32>(11.5, 32.0));
    c = mix(c, c * 0.66, 0.6 * sat(0.5 - box(vec2<f32>(u - 2.5, v - 34.0), vec2<f32>(11.5, 32.0)) / 4.0));
    let li = 0.62 + 0.30 * fold - u * 0.012;
    let lt = c_amb * 0.42 + c_lit * 0.72 * li;
    var bc = hex(0xD42A2Au) * lt;
    bc = mix(bc, hex(0xE8C27Au) * lt, aa(abs(abs(u) - 9.6) - 0.4) * 0.8);
    // the two characters
    let a = vec2<f32>(u, v - 20.0);
    let b = vec2<f32>(u, v - 45.0);
    var k = abs(box(a, vec2<f32>(5.2, 7.2))) - 1.15;
    k = min(k, box(a, vec2<f32>(5.0, 0.95)));
    k = min(k, box(b - vec2<f32>(0.0, -4.0), vec2<f32>(7.4, 1.0)));
    k = min(k, box(b, vec2<f32>(1.2, 9.6)));
    k = min(k, seg(vec2<f32>(abs(b.x), b.y), vec2<f32>(0.6, -3.6), vec2<f32>(7.6, 5.0), 0.7, 1.35));
    k = min(k, box(b - vec2<f32>(0.0, 4.9), vec2<f32>(3.6, 0.85)));
    bc = mix(bc, hex(0xFFF0DCu) * (lt + 0.06), aa(k));
    c = mix(c, bc, aa(d));
    let rod = min(box(vec2<f32>(u0, v), vec2<f32>(13.5, 1.0)), box(vec2<f32>(u, v - 64.5), vec2<f32>(12.5, 1.0)));
    c = mix(c, hex(0x4A2E2Au) * (c_amb * 0.6 + c_lit * 0.7), aa(rod));
    return c;
}

// the stone lantern on the bank: u, v up from its foot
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

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u32(f.size.x) || id.y >= u32(f.size.y)) { return; }
    let pp = vec2<f32>(f32(id.x) + 0.5, f32(id.y) + 0.5);
    T = f.time * f.speed;
    V = view_size();
    tall = V.y > V.x;
    hz = select(136.0, 240.0, tall);
    fx = select(240.0, 136.0, tall);
    hour();
    let q = to_view(pp);
    let sun_x = fx - 100.0;
    pagx = select(60.0, 24.0, tall);

    // --- the water bends what it mirrors
    let dy = q.y - hz;
    var sx = q.x;
    var h = -dy;
    var soft = 0.0;
    var wave = 0.0;
    var ringl = 0.0;
    if (dy > 0.0) {
        let rows = 15.0 * log(1.0 + dy / 11.0);
        let w1 = vn(vec2<f32>(q.x * 0.030 + rows * 0.4 + T * 0.07, rows * 1.25 - T * 0.34)) - 0.5;
        let w2 = vn(vec2<f32>(q.x * 0.085 - T * 0.11, rows * 2.6 + T * 0.27)) - 0.5;
        wave = w1 * 0.75 + w2 * 0.34;
        // the pressed water
        for (var i = 0; i < 4; i++) {
            let pr = press_at(i);
            let age = f.time - pr.z;
            if (pr.w < 0.5 || age < 0.0 || age > 4.0) { continue; }
            var o = to_view(pr.xy);
            if (o.y < hz - 10.0) { continue; }
            o.y = max(o.y, hz + 14.0);
            let rr = length((q - o) * vec2<f32>(1.0, 1.7));
            let x1 = rr - age * 34.0;
            let am = exp(-x1 * x1 / 90.0) * exp(-age * 0.95) * smoothstep(0.0, 0.15, age);
            ringl += sin(x1 * 0.55) * am;
        }
        // a fish comes up now and then
        let fc = T / 9.0;
        let ff = floor(fc);
        let fa = fract(fc) * 9.0;
        let fp = vec2<f32>(hash(vec2<f32>(ff, 3.0)) * V.x, hz + 30.0 + hash(vec2<f32>(ff, 6.0)) * (V.y - hz - 48.0));
        let fr = length((q - fp) * vec2<f32>(1.0, 2.0));
        ringl += 0.40 * sin((fr - fa * 7.5) * 1.1) * bump((fr - fa * 7.5) / 4.5) * smoothstep(3.6, 0.6, fa);
        h = max(dy + wave * (2.2 + min(dy, 130.0) * 0.045) + ringl * 6.0, 0.0);
        sx = q.x + w2 * (0.8 + min(dy, 130.0) * 0.020) + w1 * 2.4 + ringl * 3.0;
        soft = 0.6 + dy * 0.010;
    }
    // the puff of air from a press: what hangs, grows or floats near it sways and settles
    var gust = vec2<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let pr = press_at(i);
        let age = f.time - pr.z;
        if (pr.w < 0.5 || age < 0.0 || age > 3.0) { continue; }
        let o = q - to_view(pr.xy);
        gust += vec2<f32>(0.6, 1.0) * sin(age * 13.0) * exp(-age * 1.9) * 4.0 * exp(-dot(o, o) / 9000.0);
    }
    var c = backdrop(sx - fx, h, soft);

    // pagoda and its double
    let pg = pagoda(sx - pagx, h - 9.0);
    c = mix(c, mix(pg.rgb, c_haze, 0.14), pg.a);

    c = village(c, sx - select(108.0, 96.0, tall), h);

    if (dy > 0.0) {
        // water's own colour, deeper towards us
        let deep = hex(0x2E5E86u) * dawn + hex(0x1F6C92u) * day + hex(0x4A3A78u) * dusk;
        let near_w = smoothstep(0.0, 150.0, dy);
        c = mix(c * vec3<f32>(0.90, 0.92, 0.95), deep, 0.12 + 0.34 * near_w);
        // glints that wake and sleep along the sun's path
        let gs = vec2<f32>(q.x / 5.0, 9.0 * log(1.0 + dy / 12.0));
        let gi0 = floor(gs);
        let go = gs - gi0 - 0.5;
        let gp = hash(gi0 + 2.0);
        let tw = pow(sat(sin(T * (0.7 + gp) + gp * 40.0)), 6.0) * step(0.45, gp);
        let gk = tw * bump(go.x * 2.4) * bump(go.y * (dy + 12.0) / 9.0 / 0.9) * bump((q.x - sun_x) / (24.0 + dy * 0.22)) * smoothstep(3.0, 14.0, dy);
        // sky light on the crests, the sun's path
        c += (c_hor - c * 0.6) * smoothstep(0.17, 0.42, wave) * 0.20;
        let path = bump((q.x - sun_x) / (15.0 + dy * 0.12)) * smoothstep(-0.02, 0.26, wave + 0.02);
        c = mix(c, mix(c_sun, vec3<f32>(1.0, 0.82, 0.54), 0.58), path * 0.72);
        c = mix(c, vec3<f32>(1.0, 0.90, 0.74), gk * 0.75);
        c += c_hor * ringl * 0.34;
        // the shore's bright edge
        c = mix(c, c_hor, bump((dy - 1.0) / 1.3) * 0.45);
    }
    // mist on the lake
    let mn = fbm3(vec2<f32>(q.x * 0.011 - T * 0.012, dy * 0.045 + T * 0.004));
    let mist = smoothstep(0.34, 0.72, mn) * (bump((dy - 4.0) / 13.0) * 0.86 + bump((dy - 34.0) / 20.0) * 0.30);
    c = mix(c, c_mist, mist);

    // --- a far sail, crossing as slowly as a cloud
    let fs = vec2<f32>(q.x - (fx + select(34.0, 56.0, tall) + 34.0 * sin(T * 0.011 - 0.4)), abs(q.y - hz - 9.0));
    if (abs(fs.x) < 12.0 && fs.y < 18.0) {
        let sref = select(1.0, 0.55, q.y > hz + 9.0);
        let sail = box(vec2<f32>(fs.x + 0.4 - wave, fs.y - 8.6), vec2<f32>(4.6 - 0.05 * fs.y, 5.6));
        let sl = c_amb * 0.45 + c_lit * (0.62 - 0.05 * fs.x);
        c = mix(c, vec3<f32>(0.98, 0.94, 0.88) * sl * (0.90 + 0.10 * step(0.3, fract(fs.x * 0.32))), aa(sail) * sref * 0.94);
        let hu = max(abs(fs.x - wave) - 5.6 - fs.y * 0.7, fs.y - 2.0 - 0.02 * fs.x * fs.x);
        c = mix(c, hex(0x5B4048u) * (c_amb + 0.25 * c_lit), aa(hu) * sref);
    }

    // --- the gate
    let tb = select(vec2<f32>(340.0, 168.0), vec2<f32>(235.0, 370.0), tall);
    let tv = tb.y - q.y;
    let refl = tv < 0.0;
    let bend = select(0.0, wave * (1.6 - tv * 0.05) + ringl * 3.0, refl);
    let to = torii(q.x - tb.x + bend, abs(tv) + select(0.0, bend * 0.5, refl));
    c = mix(c, select(to.rgb, mix(to.rgb * 0.80, c, 0.18), refl), to.a * select(1.0, 0.80, refl));
    // the water round its feet
    let ft = abs(abs(q.x - tb.x) - 21.0);
    c = mix(c, c_hor, bump((tv + 0.5) / 1.1) * smoothstep(13.0, 3.0, ft) * 0.6);

    // --- the boat: poled from window to window, resting in each
    let leg = T / 46.0 + 2.15;
    let cols = select(6.0, 4.0, tall);
    let lf = fract(leg);
    let bx0 = (floor(leg) % cols) + smoothstep(0.60, 1.0, lf);
    let under_way = smoothstep(0.60, 0.72, lf) * smoothstep(1.0, 0.88, lf);
    let bb = vec2<f32>(bx0 * 100.0 - 62.0 + sin(lf * 6.283) * 2.5, V.y - 35.0 + sin(T * 0.8) * 0.5);
    let bv = bb.y - q.y;
    let brf = bv < 0.0;
    let bbend = select(0.0, wave * (2.0 - bv * 0.09) + ringl * 2.0, brf);
    let rock = sin(T * 0.63) * 0.018 + gust.y * 0.012;
    let bu = q.x - bb.x + bbend;
    let bo = boat(bu + bv * rock, abs(bv) * select(1.0, 1.12, brf) + bu * rock * select(-1.0, 1.0, brf));
    c = mix(c, c * 0.62, 0.55 * bump((bv + 2.0) / 3.0) * smoothstep(38.0, 24.0, abs(bu)));
    c = mix(c, select(bo.rgb, mix(bo.rgb * 0.72, c, 0.25), brf), bo.a * select(1.0, 0.78, brf));
    // the wake, while he poles
    let wk = vec2<f32>(q.x - bb.x + 30.0, (q.y - bb.y) * 1.0);
    let wv = abs(abs(wk.y - 1.0) + wk.x * 0.16) - 0.7;
    c = mix(c, c_hor, under_way * 0.42 * aa(wv) * smoothstep(-46.0, 0.0, wk.x) * step(wk.x, 34.0) * (0.5 + 0.5 * smoothstep(-0.2, 0.2, wave)));
    // the lantern's glow, in air and on the water
    let lq = q - vec2<f32>(bb.x + 30.0, bb.y - 21.0);
    c += vec3<f32>(1.0, 0.50, 0.17) * (0.12 + 0.48 * lamp) * exp(-length(lq) / 9.0);
    let lw = q - vec2<f32>(bb.x + 30.0, bb.y + 18.0);
    c += vec3<f32>(1.0, 0.52, 0.18) * (0.10 + 0.5 * lamp) * bump(lw.x / 5.0) * bump(lw.y / 15.0) * smoothstep(-0.10, 0.30, wave);

    // --- petals lying on the water, drifting
    if (dy > 14.0) {
        let cw2 = vec2<f32>(17.0, 9.0);
        let g = vec2<f32>(q.x - T * 1.3 + wave * 3.0, dy) / cw2;
        for (var i = 0; i < 9; i++) {
            let ci = floor(g) + vec2<f32>(f32(i % 3) - 1.0, f32(i / 3) - 1.0);
            let h1 = hash(ci + 5.0);
            let raft = vn(ci * vec2<f32>(0.21, 0.34) + 8.0);
            if (h1 > raft * 2.3 - 1.12) { continue; }
            let h2 = hash(ci + 55.0);
            let o = (g - ci - vec2<f32>(0.2 + 0.6 * h2, 0.2 + 0.6 * hash(ci + 77.0))) * cw2;
            let h4 = hash(ci + 23.0);
            let sz = (0.75 + 0.011 * min(dy, 130.0)) * (1.0 + h4);
            let ta = h2 * 6.283 + sin(T * 0.21 + h1 * 9.0) * 0.5;
            let oo = vec2<f32>(o.x, o.y * 2.0);
            let e = vec2<f32>(cos(ta) * oo.x + sin(ta) * oo.y, (cos(ta) * oo.y - sin(ta) * oo.x) * 1.45) / sz;
            let dd = max(length(e) - 1.0, 0.30 - abs(e.y) * 1.2 - (1.0 - e.x)) * sz * 0.62;
            c = mix(c, c * 0.74, 0.55 * sat(0.8 - (length((oo - vec2<f32>(0.4, 2.0)) / sz) - 1.0) * sz * 0.5));
            let tone = mix(hex(0xF29BB8u), hex(0xFFE3E8u), sat(0.45 + 0.35 * e.x + (h4 - 0.5) * 0.6));
            c = mix(c, tone * (c_amb * 0.5 + c_lit * 0.52), aa(dd));
        }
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
        let gl1 = sat(0.10 + gt * 0.7 + 0.45 * exp(min(gv - gh, 0.0) / 5.0));
        let gc = mix(hex(0x2C4A3Cu), hex(0x86A350u), gl1) * (c_amb * 0.5 + c_lit * 0.55);
        c = mix(c, c * 0.55, 0.6 * sat(1.0 - abs(gv - gh + 1.0) / 4.0) * there);
        c = mix(c, gc, aa(gv - gh) * there);
        // wet stones at the edge, fallen petals on the moss
        for (var i = 0; i < 4; i++) {
            let k = f32(i);
            let rc = vec2<f32>(select(62.0, 74.0, left) - k * 9.5 + 2.0 * sin(k * 5.0), 1.0 + k * 2.6);
            let rr = vec2<f32>(7.6 - k * 0.8 + 1.5 * sin(k * 3.7 + select(0.0, 2.0, left)), 5.4 - k * 0.5);
            let e = (vec2<f32>(ex, gv) - rc) / rr;
            let dd = (length(e) - 1.0 + (gt - 0.5) * 0.25) * rr.y;
            let lx = select(e.x, -e.x, left);
            let sl = sat(0.42 + e.y * 0.42 + lx * 0.28 + (gt - 0.5) * 0.5);
            let sc = mix(hex(0x343A4Eu), hex(0xA9A7A6u), sl) * (c_amb * 0.6 + c_lit * 0.5);
            c = mix(c, c * 0.6, 0.6 * sat(0.6 - dd * 0.3));
            c = mix(c, mix(sc, gc, smoothstep(0.35, 0.95, e.y + (gt - 0.5))), aa(dd));
        }
        let pc0 = floor(vec2<f32>(ex, gv) / 7.0);
        let po = vec2<f32>(ex, gv) - (pc0 + 0.25 + 0.5 * vec2<f32>(hash(pc0 + 3.0), hash(pc0 + 9.0))) * 7.0;
        let pon = step(0.60, hash(pc0 + 31.0)) * step(gv, gh - 2.0) * there;
        c = mix(c, hex(0xF6A9BFu) * (c_amb * 0.5 + c_lit * 0.5), aa(length(po * vec2<f32>(0.7, 1.2)) - 1.2) * pon);
        if (left) { c = stone(c, q.x - 19.0, gv - 17.0); }
        // grasses
        for (var i = 0; i < 7; i++) {
            let gi = floor(ex / 5.0) + f32(i) - 3.0;
            let g1 = hash(vec2<f32>(gi, select(3.0, 9.0, left)));
            let g2 = hash(vec2<f32>(gi, 21.0));
            let rootx = (gi + 0.5) * 5.0;
            if (rootx < 0.0 || rootx > select(56.0, 70.0, left)) { continue; }
            let len = (10.0 + 24.0 * g1 * g1) * select(1.0, 0.55, left);
            let t = (gv - gh * 0.55) / len;
            if (t < 0.0 || t > 1.0) { continue; }
            let lean = (g2 - 0.35) * 16.0 + sin(T * 0.9 + gi * 0.7) * 1.3 + gust.x * 1.5;
            let bd = abs(ex - rootx - lean * t * t) - 1.3 * (1.0 - t);
            c = mix(c, mix(hex(0x2E5238u), hex(0xA3BC58u), t * 0.8 + g1 * 0.2) * (c_amb * 0.5 + c_lit * 0.55), aa(bd));
        }
        // irises on the right
        if (!left) {
            for (var i = 0; i < 3; i++) {
                let k = f32(i);
                let sway = sin(T * 0.8 + k * 1.7) * 1.2 + gust.x * 1.4;
                let top = vec2<f32>(11.0 + k * 12.5 + sway, 41.0 - 7.0 * k + 13.0 * step(0.5, k) * step(k, 1.5));
                let e0 = vec2<f32>(ex, gv);
                let st = seg(e0, vec2<f32>(14.0 + k * 10.0, 6.0), top - vec2<f32>(0.0, 3.0), 1.0, 0.7);
                c = mix(c, hex(0x5E8A48u) * (c_amb * 0.5 + c_lit * 0.55), aa(st));
                let o = e0 - top;
                let ox = abs(o.x);
                let fall = (length(vec2<f32>(ox * 0.80 - o.y * 0.60 - 3.6, ox * 0.60 + o.y * 0.80 - 0.4) / vec2<f32>(4.2, 2.3)) - 1.0) * 2.3;
                let fallb = (length((o - vec2<f32>(0.0, -3.6)) / vec2<f32>(2.5, 4.2)) - 1.0) * 2.3;
                let stand = (length((vec2<f32>(ox, o.y) - vec2<f32>(1.5, 3.8)) / vec2<f32>(2.0, 4.2)) - 1.0) * 2.0;
                let lt = c_amb * 0.55 + c_lit * (0.50 + 0.04 * o.x);
                c = mix(c, mix(hex(0x7A63D0u), hex(0xB6A4F0u), sat(o.y * 0.12)) * lt, aa(stand));
                c = mix(c, mix(hex(0xA48CF0u), hex(0x5A3FB4u), sat(ox * 0.17)) * lt, aa(fall));
                c = mix(c, mix(hex(0xB39CF4u), hex(0x5F45BCu), sat(-o.y * 0.13)) * lt, aa(fallb));
                c = mix(c, hex(0xFFD75Eu) * lt, aa(length((o - vec2<f32>(0.0, -1.6)) / vec2<f32>(0.8, 1.8)) - 0.9));
            }
        }
    }

    // --- the banner, hung from the right branch
    c = banner(c, q.x - (V.x - 20.0) + gust.x * sat((q.y - 104.0) / 60.0) * 1.6, q.y - 104.0);

    // --- the cherry, both upper corners
    if (q.y < 150.0) {
        let reach = sat(ex / 120.0 + q.y / 200.0);
        let sw = vec2<f32>(sin(T * 0.47 + q.y * 0.012), cos(T * 0.61 + ex * 0.02)) * 1.7 * reach + gust * reach;
        var cp = vec2<f32>(ex, q.y) + sw;
        if (!left) { cp = vec2<f32>(cp.x * 0.95 + cp.y * 0.10 - 2.0, cp.y * 1.06 - cp.x * 0.10 + 6.0); }
        c = blossoms(c, cp, select(1.0, 0.0, left), exp(-length(q - vec2<f32>(sun_x, hz - 99.0)) / 60.0));
    }

    // what stands before the water hides the petals that have landed on it
    let clothy = aa(box(vec2<f32>(q.x - (V.x - 20.0), q.y - 136.0), vec2<f32>(12.5, 34.0)));
    let banky = step(gv, select(17.0, 24.0, left) * sqrt(max(0.0, 1.0 - pow(min(ex / select(62.0, 74.0, left), 1.0), 2.0))));
    let before = max(clothy, banky);

    // --- petals in the air: the wind's own, then a press's
    for (var i = 0; i < 90; i++) {
        if (i >= 10 && press_at((i - 10) / 20).w < 0.5) { continue; }
        // a press's petals are told apart by its moment, not its slot: a newer press moves it one slot on
        var fi = f32(i);
        if (i >= 10) { fi = f32((i - 10) % 20) + 100.0 + floor(fract(press_at((i - 10) / 20).z * 0.731) * 900.0); }
        let r1 = hash(vec2<f32>(fi, 1.7));
        let r2 = hash(vec2<f32>(fi, 8.3));
        let r3 = hash(vec2<f32>(fi, 15.1));
        var pos = vec2<f32>(0.0);
        var lying = 0.0;
        var alpha = 1.0;
        var ring = -1.0;
        var big = 1.0;
        var age = T + r1 * 40.0;
        if (i < 10) {
            // a slow fall across the whole scene
            let per = 13.0 + r2 * 9.0;
            let cyc = age / per;
            let s = fract(cyc);
            let r4 = hash(vec2<f32>(fi, floor(cyc)));
            let yl = mix(hz + 24.0, V.y - 4.0, r3);
            pos = vec2<f32>(r4 * (V.x + 40.0) - 50.0 + s * 60.0 + sin(age * 1.3 + fi) * 7.0, mix(-8.0, yl, s));
            alpha = smoothstep(1.0, 0.97, s);
        } else {
            let pr = press_at((i - 10) / 20);
            age = f.time - pr.z;
            if (pr.w < 0.5 || age < 0.0 || age > 18.0) { continue; }
            let o = to_view(pr.xy);
            let yl = mix(max(o.y - 26.0, hz + 22.0), min(max(o.y + 34.0, hz + 80.0), V.y - 5.0), r3);
            let tau = 1.3 + 0.011 * abs(yl - o.y) + r2 * 0.9;
            let s = min(age / tau, 1.0);
            let ang = r1 * 6.283;
            let burst = 1.0 - exp(-age * 4.0);
            pos.x = o.x + cos(ang) * (14.0 + 34.0 * r2) * burst + sin(age * 3.1 + fi) * 12.0 * s * (1.0 - s);
            pos.y = mix(o.y, yl, s * s * (1.6 - 0.6 * s)) + (sin(ang) * 20.0 - 16.0) * burst * (1.0 - s * s);
            big = mix(1.55, 0.95, s);      // thrown towards us, then falling away
            let la = max(age - tau, 0.0);
            pos.x -= la * (1.0 + r1);
            lying = smoothstep(0.0, 0.2, la);
            ring = select(-1.0, la, la > 0.0);
            alpha = smoothstep(18.0, 13.0, age) * smoothstep(0.0, 0.06, age);
        }
        let o2 = q - pos;
        if (dot(o2, o2) > 240.0) { continue; }
        // the ring where it touched the water
        if (ring > 0.0 && ring < 1.6) {
            let rr = length(o2 * vec2<f32>(1.0, 2.2)) - ring * 9.0;
            c += c_hor * 0.36 * bump(rr / 1.3) * (1.0 - ring / 1.6) * (1.0 - before);
        }
        alpha *= 1.0 - lying * clothy;
        let an = r3 * 6.283 + age * (0.6 + r1) * (1.0 - lying);
        let flip = mix(0.35 + 0.65 * abs(sin(age * (1.6 + r2 * 1.4) + fi)), 0.9, lying);
        var e = o2 * vec2<f32>(1.0, 1.0 + lying);
        e = vec2<f32>(cos(an) * e.x + sin(an) * e.y, (-sin(an) * e.x + cos(an) * e.y) / flip);
        let sz = (3.1 + 1.5 * r2) * big;
        let egg = length(vec2<f32>(e.x, e.y / (0.62 + 0.10 * e.x / sz))) - sz;
        let nt = sz * 0.34 - abs(e.y) * 1.3 - (sz - e.x);
        let pd = max(egg, nt) * 0.8;
        c = mix(c, c * 0.72, lying * alpha * 0.6 * sat(0.5 - (length(o2 * vec2<f32>(1.0, 2.0) - vec2<f32>(0.6, 2.4)) - sz) * 0.5));
        let pc = mix(hex(0xEE8BACu), hex(0xFFE8ECu), sat(0.55 + e.x / sz * 0.5)) * (c_amb * 0.48 + c_lit * (0.34 + 0.34 * flip));
        c = mix(c, pc, aa(pd) * alpha);
    }

    // --- finish: the user's strength, a soft shoulder, light keys stay keys
    c = c * (0.72 + 0.45 * f.strength);
    // the near corners fall into shade, the middle stays in the light; a little more contrast
    let sh = length((q - V * 0.5) / (V * 0.5));
    c *= 1.0 - 0.16 * smoothstep(0.85, 1.42, sh);
    let cs1 = sat3(c);
    c = mix(c, cs1 * cs1 * (3.0 - 2.0 * cs1), 0.42);
    let lu = dot(c, vec3<f32>(0.299, 0.587, 0.114));
    c = c * select(1.0, (0.60 + (lu - 0.60) * 0.47) / max(lu, 0.01), lu > 0.60);
    // a soft shade gathers behind the icons and labels, so the sky can stay bright and the words readable
    var near_ink = 0.0;
    for (var i = 0; i < 81; i++) {
        let ox = (i % 9 - 4) * 2;
        let oy = (i / 9 - 4) * 2;
        near_ink += cover(i32(id.x) + ox, i32(id.y) + oy) * exp(-f32(ox * ox + oy * oy) / 26.0);
    }
    let shade = 1.0 - exp(-near_ink / 5.5);      // the weights add up to about 20
    c = mix(c, c * vec3<f32>(0.50, 0.53, 0.62), shade * 0.78);
    let base = px(i32(id.x), i32(id.y)).rgb;
    c = mix(sat3(c), base, keep_bg(base));
    put(id.xy, c);
}
