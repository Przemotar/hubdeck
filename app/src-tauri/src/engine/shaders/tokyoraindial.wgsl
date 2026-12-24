// Tokyo Rain on the dial: the same road, one step further. A cast-iron cover in the wet asphalt, its rim of
// wave scales washed by neon, and in its hollow a pool of rain. A round neon sign hangs over it: the pool holds
// its two tubes, upside down and trembling with every drop. A press drops a heavy one into the middle.
const TAU: f32 = 6.2831853;
const PINK: vec3<f32> = vec3<f32>(1.0, 0.030, 0.215);
const CYAN: vec3<f32> = vec3<f32>(0.025, 0.66, 1.0);
const AMBER: vec3<f32> = vec3<f32>(1.0, 0.40, 0.055);
const VIOLET: vec3<f32> = vec3<f32>(0.36, 0.11, 1.0);

var<private> T: f32 = 0.0;          // wrapped at 64 s; every rate is a whole number of 1/64

fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn cov(d: f32, w: f32) -> f32 { return clamp(0.5 - d / w, 0.0, 1.0); }
fn times(n: i32) -> i32 { return min(n, i32(f.size.x)); }
fn g2(d: f32, w: f32) -> f32 { return exp(-d * d / (w * w)); }

// the iron's height, 0..1: two lips, a ring of wave scales, a studded inner lip going down to the pool
fn iron(q: vec2<f32>) -> f32 {
    let r = length(q);
    let a = atan2(q.y, q.x) / TAU;
    // scales: rows of overlapping arcs, 30 round the ring
    let n = 32.0;
    let step1 = 5.6;
    let u = (r - 101.5) / step1;
    var h = 0.0;
    let row = floor(u);
    // the row whose arc covers this place: look at this row's scale and the one before it
    for (var k = 0; k < times(3); k++) {
        let rw = row + 1.0 - f32(k);
        let sh = 0.5 * (rw - 2.0 * floor(rw * 0.5));
        let c = (fract(a * n + sh) - 0.5) / n * TAU * r;
        let d = length(vec2<f32>(c, r - 101.5 - (rw - 1.0) * step1));
        let big = TAU * 110.0 / n * 0.56;
        if (d < big) {
            let e = big - d;
            // a raised rim, a second line inside it, a boss
            h = 0.34 + 0.46 * (1.0 - smoothstep(0.4, 3.2, abs(e - 1.8))) + 0.36 * (1.0 - smoothstep(0.2, 2.4, abs(e - 5.8))) + 0.34 * smoothstep(8.4, 11.0, e);
            break;
        }
    }
    let band = smoothstep(104.5, 106.0, r) * (1.0 - smoothstep(114.5, 116.0, r));
    h = mix(0.18, h, band);
    h = max(h, 0.95 * (1.0 - smoothstep(1.0, 3.2, abs(r - 117.6))));
    h = max(h, 0.80 * (1.0 - smoothstep(0.6, 2.6, abs(r - 103.6))));
    return h;
}

fn sd_box(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec2<f32>(r);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}
fn h4(x: vec4<f32>, y: vec4<f32>) -> vec4<f32> {
    let a = fract(x * 0.1031);
    let b = fract(y * 0.1030);
    let d = a * (b + 33.33) + b * (a + 33.33);
    return fract((a + b + 2.0 * d) * (a + d));
}
// the invented script of the keys' signs
fn glyph(u: vec2<f32>, g: f32) -> f32 {
    let b = h4(vec4<f32>(g), vec4<f32>(1.0, 2.0, 3.0, 4.0));
    let m = step(0.5, b.w) * 2.0 - 1.0;                     // half of them face the other way
    let v = vec2<f32>(u.x * m, u.y);
    let stem = b.y < 0.55;
    var d = seg(v, select(vec2<f32>(0.25, -0.70), vec2<f32>(0.55, -0.90), stem), select(vec2<f32>(-0.75, 0.90), vec2<f32>(0.55, 0.62), stem));
    d = min(d, seg(v, select(vec2<f32>(0.0, 0.05), vec2<f32>(0.55, 0.62), stem), select(vec2<f32>(0.75, 0.85), vec2<f32>(0.18, 0.88), stem)));
    let y = select(-0.62, 0.88, b.z > 0.6 && !stem) + 0.06 * v.x;
    d = min(d, max(abs(v.y - y), abs(v.x + select(0.12, 0.34, stem)) - select(0.68, 0.38, stem)));
    let q = v + vec2<f32>(0.32, -0.10);
    d = min(d, select(max(abs(abs(q.y - 0.10 * v.x) - 0.24), abs(q.x) - 0.20 - 0.16 * step(0.0, q.y)), abs(sd_box(q, vec2<f32>(0.32, 0.30), 0.1)), b.x < 0.6 && !stem));
    return min(d, seg(v, vec2<f32>(-0.62, -0.98), vec2<f32>(-0.40, -0.80)) + step(b.z, 0.5) * 2.0);
}

// a sign of the street in the water: its frame and its strokes, run a little; c its middle, h its half size
const BL = array<vec4<f32>, 4>(vec4<f32>(-62.0, -4.0, 9.5, 48.0), vec4<f32>(64.0, 9.0, 8.5, 42.0), vec4<f32>(-21.0, -64.0, 9.0, 20.0), vec4<f32>(24.0, 71.0, 19.0, 8.5));
const BC = array<vec4<f32>, 4>(vec4<f32>(0.36, 0.11, 1.0, 0.24), vec4<f32>(1.0, 0.40, 0.055, 0.085), vec4<f32>(0.025, 0.66, 1.0, 0.10), vec4<f32>(1.0, 0.030, 0.215, 0.20));
fn signs(m: vec2<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    for (var k = 0; k < times(4); k++) {
        let b = BL[k];
        let q = m - b.xy;
        let d = sd_box(q, b.zw, 2.0);
        if (d > 8.0) { continue; }
        let up = b.w > b.z;
        let s = min(b.z, b.w);
        let a = select(q.x, q.y, up);
        let st = s * 1.95;
        let n = max(floor((max(b.z, b.w) - 2.0) * 2.0 / st), 1.0);
        let j = clamp(floor(a / st + n * 0.5), 0.0, n - 1.0);
        let cc = a - (j + 0.5 - n * 0.5) * st;
        // upside down: it is a mirror
        let v = -select(vec2<f32>(cc, q.y), vec2<f32>(q.x, cc), up) / (s * 0.60);
        let g = glyph(v, f32(k) * 21.0 + j * 7.13 + 4.0) * s * 0.60;
        c += BC[k].rgb * BC[k].w * (0.10 * cov(d, 5.0) + 0.75 * g2(d + 1.6, 1.5) + 0.95 * exp(-g * g / 1.6) * cov(d + 2.0, 2.0) + 0.06 * exp(-max(d, 0.0) / 3.0));
    }
    return c;
}

// what hangs above and is mirrored: the ring sign's two tubes, and far signs drowned in the depth
fn above(m: vec2<f32>, on: f32, flare: f32) -> vec3<f32> {
    let r = length(m);
    let a = atan2(m.y, m.x);
    let e1 = abs(r - 97.0);
    let e2 = abs(r - 91.5);
    // the tubes are broken where they are fed
    let gap1 = smoothstep(0.035, 0.055, abs(fract(a / TAU - 0.13 + 0.5) - 0.5) * 6.0);
    let gap2 = smoothstep(0.035, 0.055, abs(fract(a / TAU - 0.62 + 0.5) - 0.5) * 6.0);
    let hum = 1.0 + 0.10 * cos(a * 3.0 - TAU * T * 24.0 / 64.0);
    let k1 = on * hum * gap1 * (1.0 + 0.9 * flare);
    let k2 = gap2 * (0.62 + 0.10 * cos(a * 2.0 + TAU * T * 16.0 / 64.0)) * (1.0 + 1.0 * flare);
    let w1 = on * hum * (1.0 + 0.9 * flare);
    let w2 = 0.62 * (1.0 + flare);
    var c = PINK * (k1 * 2.5 * g2(e1, 1.9) + w1 * (0.24 * exp(-e1 / 3.5) + 0.032 * exp(-e1 / 14.0))) + vec3<f32>(0.9, 0.75, 0.8) * k1 * g2(e1, 0.9);
    c += CYAN * (k2 * 1.5 * g2(e2, 1.3) + w2 * (0.12 * exp(-e2 / 3.5) + 0.018 * exp(-e2 / 14.0))) + vec3<f32>(0.4, 0.5, 0.5) * k2 * g2(e2, 0.7);
    // the street's tall signs stand on their heads in it, soft, their writing only dashes of light
    c += signs(m);
    c += VIOLET * 0.020 * g2(m.x + 62.0, 24.0) + AMBER * 0.010 * g2(m.x - 64.0, 22.0);
    return c + vec3<f32>(0.0045, 0.0035, 0.0125) + vec3<f32>(0.012, 0.004, 0.016) * smoothstep(80.0, -80.0, m.y);
}

// the rim of the cover at q: wet iron between the pool's neon and the lamps of the street
fn rim(q: vec2<f32>, ang: f32, pow1: f32, flare: f32) -> vec3<f32> {
        let r = length(q);
        let h0 = iron(q);
        let hx = iron(q + vec2<f32>(0.8, 0.0));
        let hy = iron(q + vec2<f32>(0.0, 0.8));
        let pit = vnoise(q * 0.8) * 0.6 + vnoise(q * 1.9) * 0.4;
        let n = normalize(vec3<f32>(-(hx - h0) * 2.5 + (vnoise(q * 0.9 + 7.0) - 0.5) * 0.28, -(hy - h0) * 2.5 + (vnoise(q * 0.9 + 19.0) - 0.5) * 0.28, 1.0));
        let er = q / r;
        // the ring sign lights it from within, the street from two sides
        let ring = sat(-dot(n.xy, er) + 0.10);
        let lp = normalize(vec3<f32>(-0.80, -0.45, 0.42));
        let lc = normalize(vec3<f32>(0.85, 0.20, 0.40));
        let la = normalize(vec3<f32>(0.10, 0.90, 0.45));
        let near = exp(-(r - 100.0) / 14.0);
        let deep = 0.30 + 0.70 * smoothstep(0.30, 0.80, h0);
        // each lamp stands somewhere: its side of the ring has its colour
        let wp = 0.12 + 0.88 * smoothstep(-0.5, 0.9, dot(er, vec2<f32>(-0.85, -0.52)));
        let wc = 0.12 + 0.88 * smoothstep(-0.4, 0.9, dot(er, vec2<f32>(0.96, -0.10)));
        let wa = 0.08 + 0.92 * smoothstep(-0.2, 0.9, dot(er, vec2<f32>(-0.05, 1.0)));
        let side = 0.75 + 0.25 * cos(ang - TAU * T * 3.0 / 64.0);
        let dp = sat(dot(n, lp));
        let dc = sat(dot(n, lc));
        let da = sat(dot(n, la));
        var lit = PINK * (ring * near * 0.60 * pow1 + 0.13 * dp * dp * side) + CYAN * (0.12 * dc * dc) + AMBER * 0.10 * da * da + CYAN * ring * near * 0.16 * (1.0 + flare);
        lit *= vec3<f32>(0.50, 0.50, 0.58) * (0.55 + 0.75 * pit) * deep;
        // wet: narrow lights on every edge
        let v = vec3<f32>(0.0, 0.0, 1.0);
        let wet = 0.55 + 0.45 * smoothstep(0.35, 0.65, vnoise(q * 0.07 + 3.0));
        let sp = pow(sat(dot(n, normalize(lp + v))), 16.0);
        let sc = pow(sat(dot(n, normalize(lc + v))), 16.0);
        let sa = pow(sat(dot(n, normalize(la + v))), 16.0);
        let sr = pow(sat(dot(n, normalize(vec3<f32>(-er * 0.95, 0.35) + v))), 20.0);
        lit += ((PINK + 0.10) * sp * 1.05 * side * wp + (CYAN + 0.06) * sc * 0.95 * wc + (AMBER + 0.05) * sa * 0.85 * wa + (PINK + 0.12) * sr * near * 1.3 * pow1) * wet * deep;
        lit += vec3<f32>(0.004, 0.0035, 0.007);
        // water stands in the low places and mirrors a little of the sky's colour
        let low = 1.0 - smoothstep(0.16, 0.34, h0);
        lit = mix(lit, vec3<f32>(0.006, 0.004, 0.012) + PINK * 0.035 * near * pow1 + VIOLET * 0.014, low * 0.75);
        // drops that strike the iron: a spark, gone at once
        let sid = floor(q / 9.0);
        let sl = T * floor(20.0 + 24.0 * hash(sid + 5.0)) / 64.0 + hash(sid);
        let sq = (fract(q / 9.0) - 0.25 - 0.5 * vec2<f32>(hash(sid + floor(sl)), hash(sid + 40.0 + floor(sl) * 1.7))) * 9.0;
        let sage = fract(sl);
        lit += vec3<f32>(0.7, 0.75, 1.0) * g2(length(sq) - sage * 14.0, 0.8) * (1.0 - smoothstep(0.0, 0.16, sage)) * 0.5 * step(hash(sid + 77.0), 0.5);
        // a groove round the cover, then the road
        lit *= 1.0 - 0.80 * g2(r - 120.0, 1.0);
        lit *= 1.0 - 0.55 * smoothstep(118.5, 121.0, r);
        return lit;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let q = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    let r = length(q);
    if (r > 122.0) { put(id.xy, vec3<f32>(0.0)); return; }
    T = f.time - 64.0 * floor(f.time / 64.0);

    // --- the water: rings of the small rain, each at its own place and pace, and the heavy drops of the presses
    var slope = vec2<f32>(0.0);
    var spark = 0.0;
    for (var k = 0; k < times(9); k++) {
        let h = hash(vec2<f32>(f32(k), 4.0));
        let life = T * (14.0 + f32(k % 5) * 3.0) / 64.0 + h;
        let age = fract(life);
        let turn = floor(life);
        let an = (f32(k) * 0.382 + hash(vec2<f32>(turn, f32(k) + 9.0))) * TAU;
        let far = 74.0 + 24.0 * hash(vec2<f32>(turn + 3.0, f32(k)));
        let v = q - vec2<f32>(cos(an), sin(an)) * far;
        let l = max(length(v), 0.01);
        let at = age * 46.0;
        let e = (1.0 - age) * (1.0 - age) * smoothstep(0.0, 0.04, age);
        slope += v / l * sin((l - at) * 0.95) * g2(l - at, 5.0) * e;
        spark += g2(l, 1.3 + 2.0 * age) * (1.0 - smoothstep(0.02, 0.10, age));
    }
    var flare = 0.0;
    var on = 1.0;
    var drop = 0.0;
    for (var i = 0; i < times(4); i++) {
        let a = f.aux[i];
        let age = f.time - a.z - 0.12;
        if (a.w < 0.5 || age < -0.12 || age > 3.9) { continue; }
        // the tube loses its hold, then flares
        on = min(on, 1.0 - 0.75 * step(age, 0.0) - 0.5 * step(0.07, age) * step(age, 0.13));
        flare = max(flare, smoothstep(0.0, 0.05, age) * exp(-max(age, 0.0) * 1.7) * (1.0 - smoothstep(2.6, 3.6, age)));
        let t = max(age, 0.0);
        let at = 90.0 * (1.0 - exp(-t * 1.9)) + 10.0 * t;
        let e = exp(-t * 1.25) * smoothstep(0.0, 0.05, t);
        slope += q / max(r, 0.01) * sin((r - at) * 0.52) * g2(r - at, 13.0 + 8.0 * t) * e * 2.6;
        drop = max(drop, g2(r, 2.0 + 26.0 * t) * exp(-t * 7.0) * step(0.0, age));
    }
    // now and then, twice in the 64 s, the ring stumbles by itself
    let st = fract(T * 2.0 / 64.0) * 32.0 - 21.0;
    if (st > 0.0 && st < 0.55) { on *= 0.40 + 0.60 * step(0.5, hash(vec2<f32>(floor(st * 11.0), 7.0))); }
    // a slow breath over the whole pool
    let sw = vec2<f32>(sin(q.y * 0.090 + TAU * T * 9.0 / 64.0) + 0.6 * sin(q.x * 0.13 - TAU * T * 14.0 / 64.0), sin(q.x * 0.080 - TAU * T * 11.0 / 64.0) + 0.6 * sin(q.y * 0.12 + TAU * T * 17.0 / 64.0));
    let edge = smoothstep(35.0, 92.0, r);
    let m = q + slope * 3.4 + sw * (0.35 + 0.65 * edge);
    var pool = above(m, on, flare);
    // the crests catch the light of the tubes themselves
    let cr = dot(slope, vec2<f32>(-0.5, -0.86));
    pool += (PINK * 0.13 * on * sat(0.6 - q.x * 0.010) + CYAN * 0.10 * sat(0.5 + q.x * 0.010) + 0.008) * max(cr, 0.0) * (0.22 + 0.78 * edge) * (1.0 + 2.0 * flare);
    pool += vec3<f32>(0.75, 0.8, 1.0) * (min(spark, 1.0) * 0.5 + drop * 0.35);
    // under the water the iron goes on: a worn star, only just seen
    let ang = atan2(q.y, q.x);
    let petal = abs(r - 34.0 - 12.0 * abs(cos(ang * 2.5 - TAU * 0.25 * 2.5)));
    pool += vec3<f32>(0.0060, 0.0042, 0.0115) * g2(petal, 3.0) * (1.0 - 0.7 * dot(q, vec2<f32>(0.5, 0.86)) / 50.0);

    // --- the iron
    var c = pool;
    let water = 102.4 + 0.8 * sin(ang * 5.0 + 1.0) + 0.5 * sin(ang * 11.0);
    if (r > 97.0) {
      var sum = vec3<f32>(0.0);
      for (var k = 0; k < times(4); k++) {
        let o = vec2<f32>(f32(k & 1), f32(k >> 1u)) * 0.5 - 0.25;
        sum += rim(q + o, ang, on * (1.0 + 1.8 * flare), flare) * 0.25;
      }
      let shore = r - water;
      c = mix(pool * (1.0 - 0.5 * smoothstep(-3.0, 0.0, shore)), sum, smoothstep(-0.8, 0.8, shore));
      // the water's skin climbs the iron: one bright hair
      c += (PINK * 0.55 * on * (1.0 + 1.8 * flare) + CYAN * 0.12) * g2(shore + 0.6, 0.8) * (0.5 + 0.5 * sin(ang * 3.0 + 0.8));
    }
    // --- the eye, as on the keys
    c = 1.0 - exp(-max(c, vec3<f32>(0.0)) * 1.55);
    c = pow(c, vec3<f32>(1.0 / 2.2));
    c = mix(c, c * c * (3.0 - 2.0 * c), 0.45);
    // calm where the digits stand
    let b = abs(q - vec2<f32>(0.0, 2.0)) - vec2<f32>(74.0, 46.0) + 30.0;
    let mid = 1.0 - smoothstep(-16.0, 14.0, length(max(b, vec2<f32>(0.0))) + min(max(b.x, b.y), 0.0) - 30.0);
    c *= 1.0 - 0.34 * mid;
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(c, base, keep_bg(base)));
}
