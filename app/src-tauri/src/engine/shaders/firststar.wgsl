// The First Star: Christmas Eve seen from inside a warm cottage, through its window (the deck's grille).
// Dusk is still rosy behind the mountains and the first star has come out over the village church.
// Planes, far to near: sky and star, mountains, the village's hill with its forest, the slope with the
// sleigh road, the yard with the Christmas tree, the neighbours' house and the people looking up; then
// the window itself: the garland under the eaves, snow on the sill, a cat and a candle.
// Composed in the 480x480 world square. What matters stands beside the mullions (x 90, 190, 290, 390),
// where no icon covers it; the garland and the sill follow the view.
const TAU: f32 = 6.2831853;
const STAR: vec2<f32> = vec2<f32>(269.5, 133.0);

fn clock() -> f32 { return f.time * select(1.0, f.speed, f.speed > 0.0); }


fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn soft(d: f32, w: f32) -> f32 { return 1.0 - smoothstep(-w, w, d); }
// a loop's end that is only known at run time: D3D12 then keeps the loop instead of unrolling it
fn upto(n: i32) -> i32 { return min(n, i32(f.size.x)); }
fn sq(x: f32) -> f32 { return x * x; }
fn hex(v: u32) -> vec3<f32> {
    return vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}
// a slow sine of period `per` seconds; the phase is wrapped before it is multiplied
fn osc(per: f32, ph: f32) -> f32 { return sin(TAU * (fract(clock() / per) + ph)); }
fn taper(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ta: f32, tb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ta, tb, h);
}
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
// the prelude's vnoise, its four corners hashed side by side: the same numbers, a third of the program
fn corners(x: vec4<f32>, y: vec4<f32>, u: vec2<f32>) -> f32 {
    let qx = fract(x * 0.1031);
    let qy = fract(y * 0.1030);
    let d = 2.0 * qx * qy + 33.33 * (qx + qy);
    let h = fract((qx + qy + 2.0 * d) * (qx + d));
    let m = mix(h.xz, h.yw, u.x);
    return mix(m.x, m.y, u.y);
}
fn vn(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let t = p - i;
    return corners(vec4<f32>(i.x, i.x + 1.0, i.x, i.x + 1.0), vec4<f32>(i.y, i.y, i.y + 1.0, i.y + 1.0), t * t * (3.0 - 2.0 * t));
}
fn fbm3(p: vec2<f32>) -> f32 {
    return 0.55 * vn(p) + 0.29 * vn(p * 2.07 + 11.3) + 0.16 * vn(p * 4.31 + 5.7);
}
// noise that repeats every `per` rows, for anything that scrolls for days
fn rnoise(p: vec2<f32>, per: f32) -> f32 {
    let i = floor(p);
    let t = p - i;
    let u = t * t * (3.0 - 2.0 * t);
    let y0 = i.y - per * floor(i.y / per);
    let y1 = (i.y + 1.0) - per * floor((i.y + 1.0) / per);
    return corners(vec4<f32>(i.x, i.x + 1.0, i.x, i.x + 1.0), vec4<f32>(y0, y0, y1, y1), u);
}

// --- what stands where
fn ms_at(i: i32) -> vec3<f32> {
    var v = vec3<f32>(110.0, 160.0, 0.86);
    if (i == 1) { v = vec3<f32>(371.0, 162.0, 0.84); }
    if (i == 2) { v = vec3<f32>(466.0, 168.0, 0.80); }
    if (i == 3) { v = vec3<f32>(64.0, 173.0, 0.74); }
    if (i == 4) { v = vec3<f32>(416.0, 180.0, 0.72); }
    if (i == 5) { v = vec3<f32>(170.0, 181.0, 0.70); }
    if (i == 6) { v = vec3<f32>(16.0, 190.0, 0.62); }
    if (i == 7) { v = vec3<f32>(318.0, 192.0, 0.58); }
    if (i == 8) { v = vec3<f32>(216.0, 200.0, 0.48); }
    return v;
}
fn hv_at(i: i32) -> vec4<f32> {
    var v = vec4<f32>(174.0, 256.0, 13.0, 1.0);
    if (i == 1) { v = vec4<f32>(213.0, 258.0, 15.0, -1.0); }
    if (i == 2) { v = vec4<f32>(322.0, 257.0, 14.0, -1.0); }
    if (i == 3) { v = vec4<f32>(82.0, 262.0, 14.0, 1.0); }
    if (i == 4) { v = vec4<f32>(303.0, 268.0, 18.0, 1.0); }
    if (i == 5) { v = vec4<f32>(200.0, 274.0, 19.0, 1.0); }
    if (i == 6) { v = vec4<f32>(393.0, 266.0, 15.0, -1.0); }
    if (i == 7) { v = vec4<f32>(254.0, 277.0, 17.0, -1.0); }
    if (i == 8) { v = vec4<f32>(425.0, 360.0, 64.0, 1.0); }
    return v;
}
fn ts_at(i: i32) -> vec4<f32> {
    var v = vec4<f32>(103.0, 297.0, 46.0, 13.0);
    if (i == 1) { v = vec4<f32>(231.0, 300.0, 34.0, 10.0); }
    if (i == 2) { v = vec4<f32>(337.0, 305.0, 48.0, 14.0); }
    if (i == 3) { v = vec4<f32>(120.0, 309.0, 62.0, 17.0); }
    if (i == 4) { v = vec4<f32>(468.0, 338.0, 150.0, 36.0); }
    if (i == 5) { v = vec4<f32>(70.0, 356.0, 118.0, 30.0); }
    if (i == 6) { v = vec4<f32>(16.0, 374.0, 186.0, 46.0); }
    if (i == 7) { v = vec4<f32>(170.0, 374.0, 164.0, 52.0); }
    return v;
}
fn fv_at(i: i32) -> vec4<f32> {
    var v = vec4<f32>(267.0, 369.0, 36.0, -1.0);
    if (i == 1) { v = vec4<f32>(279.5, 367.0, 29.0, -1.0); }
    if (i == 2) { v = vec4<f32>(312.0, 369.0, 29.0, 1.0); }
    return v;
}

// one mountain laid before the ones so far: (its crest here, its peak, the skyline)
fn ridge(st: vec4<f32>, m: vec3<f32>, w: vec2<f32>, jag: f32) -> vec4<f32> {
    let d = abs(w.x - m.x);
    let y = m.y + d * m.z * (0.82 + 0.0028 * d) + jag * smoothstep(0.0, 14.0, d);
    let mine = step(y, w.y) + step(y, st.x) * step(w.y, st.x);
    return vec4<f32>(mix(st.xyz, vec3<f32>(y, m.xy), min(mine, 1.0)), min(st.w, y));
}

// --- the land's lines
fn hill_b(x: f32) -> f32 { return 238.0 + 5.0 * sin(x * 0.0165 + 2.2) + 3.0 * sin(x * 0.041); }
fn hill_c(x: f32) -> f32 { return 286.0 + 5.0 * sin(x * 0.0125 + 0.2) + 2.0 * sin(x * 0.037 + 1.0); }
fn hill_d(x: f32) -> f32 { return 320.0 + 4.0 * sin(x * 0.0150 + 3.6) + 1.6 * sin(x * 0.047 + 0.6); }
fn road_y(x: f32) -> f32 { return hill_c(x) + 22.5 + 2.0 * sin(x * 0.02); }

// --- snow falling in the distance: one layer, its rows wrapped every 64
fn flakes(w: vec2<f32>, cell: f32, fall: f32, rad: f32, prob: f32, seed: f32) -> f32 {
    let q = vec2<f32>(w.x / cell + 0.22 * sin(TAU * (fract(clock() / 11.0) + w.y * 0.006) + seed), w.y / cell - fract(clock() * fall / (cell * 64.0)) * 64.0);
    let c = floor(q);
    let id = vec2<f32>(c.x, c.y - 64.0 * floor(c.y / 64.0)) + seed;
    let h = hash(id);
    let o = vec2<f32>(0.25 + 0.5 * hash(id + 3.1), 0.25 + 0.5 * hash(id + 7.3));
    return step(h, prob) * clamp(rad + 0.6 - length((q - c - o) * cell), 0.0, 1.0) * (0.5 + 0.5 * hash(id + 11.0));
}

// --- a house in its own units (1 = the gable's width), y up from the gable's foot; the long side goes
// back to the left. `e` is a pixel in those units, `lit` its windows' light.
fn house(q: vec2<f32>, e: f32, seed: f32, lit: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    let big = 1.0 - smoothstep(0.02, 0.05, e);
    let lamp = hex(0xffb255) * lit;
    // chimney behind the ridge
    let cq = q - vec2<f32>(-0.80, 1.30);
    let chim = max(abs(cq.x) - 0.075, max(cq.y - 0.22, -cq.y - 0.30)) / e;
    let brick = 0.8 + 0.35 * step(0.5, fract(cq.y * 14.0)) * big;
    c = mix(hex(0x3a2230), hex(0x5d3238), smoothstep(0.05, -0.07, cq.x)) * brick;
    a = aa(chim);
    let ccap = (length(vec2<f32>(cq.x, max(cq.y - 0.21, 0.0) * 1.3 + min(cq.y - 0.21, 0.0) * 4.0)) - 0.10) / e;
    c = mix(c, hex(0x9aa9d6), aa(ccap));
    a = max(a, aa(ccap));
    // the long wall
    let u = (-0.5 - q.x) / 1.2;
    let yb = (q.y - u * 0.11) / (1.0 - 0.08 * clamp(u, 0.0, 1.0));
    let dw = max(max(-u, u - 1.0) * 1.2, max(-yb, yb - 0.62)) / e;
    let lg = fract(select(q.y, yb, q.x < -0.5) * 11.0);
    let logs = mix(0.85, 0.45 + 2.2 * lg * (1.0 - lg), big);
    var wall = mix(hex(0x1b1424), hex(0x35211f), clamp(yb * 1.3, 0.0, 1.0)) * logs;
    let wx = (fract(u * 2.0) - 0.5) * 0.6;
    let wq = vec2<f32>(wx, yb - 0.30);
    let sw = max(abs(wq.x) - 0.115, abs(wq.y) - 0.135);
    wall += lamp * 0.16 * exp(-max(sw, 0.0) * 12.0);
    wall = mix(wall, hex(0x6b5a62), aa((sw - 0.028) / e) * big);
    let bar1 = 1.0 - 0.7 * big * max(aa((abs(wq.x) - 0.008) / e), aa((abs(wq.y - 0.03) - 0.008) / e));
    wall = mix(wall, lamp * (0.62 + 0.55 * smoothstep(0.13, -0.10, wq.y) - 0.25 * smoothstep(0.05, 0.11, abs(wq.x))) * bar1, aa(sw / e));
    wall *= 1.0 - 0.55 * smoothstep(0.50, 0.62, yb);
    c = mix(c, wall, aa(dw));
    a = max(a, aa(dw));
    // the front, a gable
    let gy = 1.32 - abs(q.x) * 1.30;
    let dg = max(max(abs(q.x) - 0.5, -q.y), (q.y - gy) * 0.61) / e;
    var fr = mix(hex(0x221620), hex(0x4a2c22), clamp(q.y * 0.9, 0.0, 1.0)) * logs;
    let fq = vec2<f32>(abs(q.x) - 0.25, q.y - 0.32);
    let f1 = max(abs(fq.x) - 0.115, abs(fq.y) - 0.15);
    let f2 = max(abs(q.x) - 0.085, abs(q.y - 0.84) - 0.10);
    let fw = min(f1, f2);
    fr += lamp * 0.20 * exp(-max(fw, 0.0) * 9.0);
    fr = mix(fr, hex(0x76646a), aa((fw - 0.028) / e) * big);
    let bx = select(q.x, fq.x, f1 < f2);
    let by = select(q.y - 0.86, fq.y - 0.035, f1 < f2);
    let bar2 = 1.0 - 0.7 * big * max(aa((abs(bx) - 0.008) / e), aa((abs(by) - 0.008) / e));
    let cur = 0.30 * smoothstep(0.03, 0.10, abs(bx)) * smoothstep(-0.16, 0.12, by);
    fr = mix(fr, lamp * (0.70 + 0.50 * smoothstep(0.12, -0.12, by) - cur) * bar2, aa(fw / e));
    fr *= 1.0 - 0.6 * smoothstep(0.20, 0.0, (gy - q.y) * 0.61);
    c = mix(c, fr, aa(dg));
    a = max(a, aa(dg));
    // the roof's long side, a thick quilt of snow
    let r = q - vec2<f32>(0.0, 1.36);
    let D = vec2<f32>(-1.27, 0.055);
    let E = vec2<f32>(-0.66, -0.86);
    let det = D.x * E.y - D.y * E.x;
    let ru = (r.x * E.y - r.y * E.x) / det;
    let rv = (D.x * r.y - D.y * r.x) / det;
    let wob = 0.035 + 0.028 * sin(ru * 15.0 + seed) + 0.012 * sin(ru * 37.0 + seed * 2.0);
    let dr = max(max(-ru - 0.02, ru - 1.0) * 1.2, max(-rv - 0.02, rv - 0.98 - wob) * 0.86) / e;
    let lump = vn(vec2<f32>(ru * 5.0 + seed, rv * 4.0));
    var ro = mix(hex(0x7486bd), hex(0x47578f), smoothstep(0.0, 0.95, rv + 0.35 * (lump - 0.5)));
    ro *= 0.86 + 0.28 * vn(vec2<f32>(ru * 2.2 + rv * 0.8 + seed, rv * 1.6));
    let lip = 0.98 + wob - rv;
    ro = mix(ro, hex(0xb2bfe8), 0.75 * smoothstep(0.13, 0.07, lip) * smoothstep(0.0, 0.05, lip));
    ro *= 1.0 - 0.30 * smoothstep(0.045, 0.0, lip);
    ro = mix(ro, hex(0xb7c2e6), 0.55 * smoothstep(0.10, 0.0, rv));
    ro += hex(0xff9a48) * 0.12 * lit * smoothstep(0.80, 1.0, rv);
    c = mix(c, ro, aa(dr));
    a = max(a, aa(dr));
    // the gable's own edge of snow over a board, and the little lights hung along it
    let gp = (q.y - 1.33 + abs(q.x) * 1.30) * 0.61;
    let ends = abs(q.x) - 0.62;
    let board = max(abs(gp - 0.0) - 0.045, ends) / e;
    c = mix(c, hex(0x2a1a22), aa(board));
    a = max(a, aa(board));
    let edge = max(abs(gp - 0.075 - 0.012 * sin(q.x * 23.0 + seed)) - 0.052, ends + 0.03 * step(0.0, gp)) / e;
    c = mix(c, mix(hex(0x7f90c6), hex(0xc6d0ee), smoothstep(0.03, 0.12, gp)), aa(edge));
    a = max(a, aa(edge));
    let ls = abs(q.x) * 1.64 / 0.125;
    let ld = length(vec2<f32>((fract(ls) - 0.5) * 0.125, gp + 0.065));
    let li = floor(ls) + select(0.0, 9.0, q.x < 0.0);
    let lv = 0.6 + 0.4 * osc(3.0 + hash(vec2<f32>(li, 2.0)) * 2.0, hash(vec2<f32>(li, 5.0)));
    c += big * step(ends, -0.03) * hex(0xffc878) * lv * (aa((ld - 0.017) / e) + 0.38 * exp(-ld * 26.0)) * min(a, 1.0);
    return vec4<f32>(c, a);
}

// --- a spruce is tiers of drooping boughs, each bough with its own snow and shadow. One tier, number i of n
// from the ground: q from the foot, x right, y up, in pixels; h the height, hw the half width. Returns the
// snow, the light from the left (-1..1), the green's light, and how much the tier covers.
fn tier(q: vec2<f32>, h: f32, hw: f32, n: f32, seed: f32, i: f32) -> vec4<f32> {
    let v = q.y / h;
    let vb = 0.055 + i / n * 0.93;                     // the tier's hem
    let tall = min(1.84 / n, 1.02 - vb);
    let hr = hash(vec2<f32>(i, seed));
    let rad = hw * pow(max(1.0 - vb, 0.0), 0.86) * (0.90 + 0.18 * hr) + 1.0;
    let sx = q.x + rad * 0.07 * (hr - 0.5);
    let s = clamp((v - vb) / tall, -0.4, 1.0);
    let wd = rad * pow(1.0 - max(s, 0.0), 0.72);
    let th = asin(clamp(sx / max(mix(wd, rad, 0.45), 0.6), -1.0, 1.0) * 0.98);
    let nb = 3.0 + floor(6.0 * (1.0 - vb));
    let bt = th * nb / 3.14159 + hr * 7.0 + 0.16 * sin(th * 5.0 + i * 3.0 + seed);
    let bi = floor(bt);
    let bf = fract(bt) - 0.5;
    let bh = hash(vec2<f32>(bi, i + seed * 3.0));
    // boughs hang: lower at the rim, each with a tip
    let ragged = vn(vec2<f32>(q.x * 0.95, i * 5.0 + seed)) + 0.22 * sin(q.x * 0.61 + i * 2.4 + seed) - 0.5;
    let hem = vb - 0.30 / n * sq(sx / rad) + (1.9 * bf * bf * (0.7 + 0.7 * bh) - 0.42 * bh + 0.30 * ragged) / n;
    let up = (v - hem) * n;                              // 0 at the hem, about 1.9 at the tier's top
    let d1 = -(v - hem) * h * 0.80;
    let d2 = abs(sx) - wd - ragged * 1.6;
    let cov = aa(max(d1, d2));
    let fine = vn(vec2<f32>(q.x * 0.42 + 9.0 * bf * abs(bf), q.y * 0.55 + seed));
    let load = vn(vec2<f32>(q.x * 0.13 + seed * 3.0, v * n * 1.3));
    let fringe = 0.20 + 0.20 * fine + 1.1 * bf * bf + 0.42 * (0.52 - load);
    let snow = smoothstep(fringe, fringe + 0.20, up) * (1.0 - smoothstep(0.52 + 0.30 * bh, 0.88 + 0.32 * bh, up + 0.9 * bf * bf + 0.22 * fine));
    let lx = sin(th) * 0.75 + bf * 0.75;
    // the tier above shades the top of this one, and the clefts between boughs are dark
    let shade = (1.0 - 0.84 * smoothstep(0.66, 1.25, up)) * (1.0 - 0.60 * smoothstep(0.26, 0.5, abs(bf)));
    return vec4<f32>(snow * shade * (0.75 + 0.4 * fine), lx, shade * (0.50 + 0.5 * fine + 0.35 * fract(fine * 3.7 + bf)), cov);
}

// --- someone in a winter coat, 1 unit tall, y up from the snow, seen from behind and a little aside,
// one hand up. Lit warm from our window, in front of them.
fn person(q: vec2<f32>, e: f32, coat: vec3<f32>, cap: vec3<f32>, hand: vec2<f32>) -> vec4<f32> {
    var c = hex(0x140f1c);
    let leg = min(taper(q, vec2<f32>(-0.075, 0.03), vec2<f32>(-0.06, 0.30), 0.062, 0.06), taper(q, vec2<f32>(0.085, 0.03), vec2<f32>(0.06, 0.30), 0.062, 0.06));
    var a = aa(leg / e);
    let k = clamp((q.y - 0.20) / 0.46, 0.0, 1.0);
    let w = mix(0.185, 0.115, k) ;
    let body = max(abs(q.x) - w, max(0.18 + 0.02 * cos(q.x * 14.0) - q.y, q.y - 0.68 + 0.55 * abs(q.x)));
    let round = 1.0 - 0.75 * sq(clamp(q.x / w, -1.0, 1.0));
    let arm = min(taper(q, vec2<f32>(-0.10, 0.60), hand, 0.052, 0.036), taper(q, vec2<f32>(0.125, 0.58), vec2<f32>(0.165, 0.34), 0.05, 0.04));
    c = mix(c, coat * (0.30 + 0.75 * round) * (1.0 - 0.3 * smoothstep(0.02, 0.0, abs(q.x - 0.01))), aa(body / e));
    c = mix(c, coat * (0.60 + 0.35 * smoothstep(0.05, -0.03, arm + 0.04)), aa(arm / e));
    let mitt = length(q - hand) - 0.045;
    c = mix(c, cap * 0.9, aa(mitt / e));
    a = max(a, max(aa(body / e), max(aa(arm / e), aa(mitt / e))));
    let hq = q - vec2<f32>(-0.01, 0.80);
    let head = length(hq) - 0.115;
    c = mix(c, hex(0x5a3a28) * (0.55 + 0.5 * smoothstep(0.1, -0.1, hq.x)), aa(head / e));
    let hat = max(length((hq - vec2<f32>(0.01, 0.015)) * vec2<f32>(1.0, 0.92)) - 0.13, -0.035 - hq.y - hq.x * 0.12);
    let rib = max(hat, hq.y + hq.x * 0.12 - 0.010);
    c = mix(c, cap * (0.55 + 0.6 * smoothstep(0.12, -0.08, abs(hq.x + 0.03))), aa(hat / e));
    c = mix(c, cap * 0.55 + 0.22, aa(rib / e));
    let pom = length(hq - vec2<f32>(0.02, 0.165)) - 0.042;
    c = mix(c, vec3<f32>(0.85, 0.80, 0.78), aa(pom / e));
    let scarf = max(abs(q.y - 0.675 - 0.1 * q.x) - 0.035, abs(q.x) - 0.115);
    c = mix(c, mix(cap, vec3<f32>(0.9, 0.8, 0.6), 0.35) * 0.8, aa(scarf / e));
    a = max(a, max(aa(head / e), max(aa(hat / e), max(aa(pom / e), aa(scarf / e)))));
    return vec4<f32>(c, a);
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<f32>(id.xy) + 0.5;
    let w = world(p);
    let vw = to_view(p);
    let vs = view_size();
    let speed = select(1.0, f.speed, f.speed > 0.0);
    let tt = f.time * speed;
    var wave = 0.0;
    var near_p = 0.0;
    var shed = 0.0;
    var flare = 0.0;
    var swing = 0.0;

    // --- the presses: a warm wave, the star's answer; then the nearest one's tinsel and powder snow
    var tinsel = vec3<f32>(0.0);
    var foil_a = 0.0;
    var flash = 0.0;
    var powder = 0.0;
    var o = vec2<f32>(0.0);
    var age = 9.0;
    var dist = 999.0;
    for (var k = 0; k < 4; k++) {
        let pr = f.aux[k];
        let ag = (f.time - pr.z) * speed;
        let on = step(0.5, pr.w) * step(0.0, ag) * step(ag, 5.0);
        let at = world(pr.xy);
        let di = length(w - at);
        let rise = on * smoothstep(0.0, 0.10, ag);
        near_p = max(near_p, exp(-sq(di / 58.0)) * rise * exp(-ag * 1.15));
        wave = max(wave, exp(-sq((di - 150.0 * ag) / 34.0)) * (1.0 - smoothstep(0.6, 1.5, ag)) * rise);
        shed = max(shed, on * (1.0 - smoothstep(70.0, 135.0, di)) * smoothstep(0.0, 0.25, ag - di * 0.003) * (1.0 - smoothstep(2.4, 4.8, ag)));
        flare = max(flare, on * smoothstep(0.25, 0.7, ag) * (1.0 - smoothstep(0.9, 3.2, ag)));
        swing += on * sin(ag * 6.4 - di * 0.012) * exp(-ag * 0.95) * smoothstep(0.0, 0.15, ag) * exp(-di / 160.0) * sign(w.x - at.x + 0.1);
        if (on > 0.5 && di < dist) { dist = di; age = ag; o = at; }
    }
    if (dist < 135.0 && age < 4.0) {
        let away = w - o;
        let rise = smoothstep(0.0, 0.10, age);
        let salt = floor(o.x * 0.01) + 5.0 * floor(o.y * 0.01);
        // powder: a cloud that opens, sinks and thins
        let cl = away - vec2<f32>(0.0, 16.0 * age);
        let cr = 24.0 + 44.0 * (1.0 - exp(-age * 2.2));
        powder = exp(-sq(length(cl) / cr) * 1.6) * smoothstep(0.32, 0.72, fbm3(cl * 0.075 * (1.0 - 0.13 * age) + o)) * rise * exp(-age * 1.25) * (1.0 - smoothstep(2.4, 3.6, age));
        // tinsel: strips of foil thrown from the key, tumbling as they fall
        let burst = (1.0 - exp(-age * 2.6)) / 1.6;
        for (var j = 0; j < upto(20); j++) {
            let fj = f32(j);
            let h1 = hash(vec2<f32>(fj, 3.0 + salt));
            let h2 = hash(vec2<f32>(fj, 17.0 + salt));
            let an = fj * 2.39996 + h1;
            let go = (62.0 + 95.0 * h2) * burst;
            let rel = away - vec2<f32>(cos(an), sin(an) * 0.86) * go - vec2<f32>(5.0 * sin(age * (1.7 + h1) + fj) * min(age, 1.0), 7.0 * age * age * (0.55 + 0.5 * h1) - 9.0 * age);
            if (dot(rel, rel) < 160.0) {
                let ang = fj * 1.7 + age * (2.2 + 2.5 * h2) * select(-1.0, 1.0, h1 > 0.5);
                let cs = vec2<f32>(cos(ang), sin(ang));
                let l = vec2<f32>(dot(rel, cs), dot(rel, vec2<f32>(-cs.y, cs.x)));
                let turn = cos(age * (4.0 + 4.0 * h1) + fj * 2.0);
                let strip = max(abs(l.x) - 4.6, abs(l.y - 0.9 * sin(l.x * 0.75 + fj)) - 0.35 - 0.75 * abs(turn));
                let foil = select(select(hex(0xffb93c), hex(0xf0402e), j % 4 == 1), hex(0xe4e9fb), j % 4 == 3);
                let life = (1.0 - smoothstep(2.0, 3.8, age + h1 * 0.8)) * rise;
                let ta = aa(strip) * life;
                tinsel = mix(tinsel, foil * (0.58 + 0.50 * abs(turn)), ta);
                foil_a = max(foil_a, ta);
                flash = max(flash, sq(sq(sq(max(turn, 0.0)))) * (0.6 * exp(-length(rel) * 0.6) + 0.5 * exp(-abs(rel.x) * 1.5 - abs(rel.y) * 0.4)) * life);
            }
        }
    }
    swing = clamp(swing, -1.0, 1.0);

    // --- the sky at dusk
    var col = vec3<f32>(0.0);
    let dusk = exp(-sq((w.x - 262.0) / 190.0));
    if (w.y < 262.0) {
    let up = clamp(w.y / 215.0, 0.0, 1.0);
    col = mix(hex(0x050a1f), hex(0x101f4c), smoothstep(0.05, 0.62, up));
    col = mix(col, hex(0x34407c), smoothstep(0.55, 0.92, up));
    col = mix(col, hex(0x8a5a78), smoothstep(0.70, 1.0, up) * 0.62 * dusk);
    col = mix(col, hex(0xd08a62), smoothstep(0.86, 1.03, up) * 0.42 * dusk);
    // stars, then thin cloud lit from below
    let sg = w / 14.0;
    let sc = floor(sg);
    let sh = hash(sc + 41.0);
    if (sh > 0.70 && w.y < 215.0) {
        let so = vec2<f32>(0.2 + 0.6 * hash(sc + 5.0), 0.2 + 0.6 * hash(sc + 9.0));
        let sd = length((sg - sc - so) * 14.0);
        let mag = hash(sc + 17.0);
        let tw = 0.70 + 0.30 * osc(2.6 + 4.0 * hash(sc + 2.0), sh * 7.0);
        col += mix(vec3<f32>(0.75, 0.85, 1.0), vec3<f32>(1.0, 0.9, 0.8), hash(sc + 23.0)) * (clamp(1.05 - sd, 0.0, 1.0) + 0.16 * mag * exp(-sd * 0.8)) * (0.20 + 0.75 * mag * mag) * tw * (1.0 - smoothstep(130.0, 205.0, w.y));
    }
    if (w.y < 215.0) {
        let drift = fract(tt / 900.0) * 64.0;
        let cl = rnoise(vec2<f32>(w.y * 0.045 + w.x * 0.006, w.x * 0.013 + drift), 64.0) * 0.62 + vn(vec2<f32>(w.y * 0.13, w.x * 0.036)) * 0.38;
        let cloud = smoothstep(0.50, 0.82, cl);
        col = mix(col, mix(hex(0x1c2b5c), hex(0x9a6a80), smoothstep(110.0, 205.0, w.y) * dusk), cloud * 0.42);
    }

    // --- the first star: a hot core, long tapering rays, and a halo that breathes, turns and rings
    let sv = w - STAR;
    let sr = length(sv);
    if (sr < 130.0) {
        let br = 0.90 + 0.10 * osc(7.3, 0.0) + 0.30 * flare;
        let sa = atan2(sv.y, sv.x);
        let ax = abs(sv.x);
        let ay = abs(sv.y);
        let lv = select(24.0, 44.0, sv.y > 0.0) * (1.0 + 0.10 * osc(5.1, 0.2) + 0.25 * flare);
        let lh = 21.0 * (1.0 + 0.12 * osc(6.3, 0.6) + 0.35 * flare);
        let rv = sq(clamp(1.0 - ay / lv, 0.0, 1.0));
        let rh = sq(clamp(1.0 - ax / lh, 0.0, 1.0));
        var ray = exp(-ax / (0.35 + 1.3 * rv)) * rv + exp(-ay / (0.35 + 1.2 * rh)) * rh;
        let dq = abs(vec2<f32>(sv.x + sv.y, sv.x - sv.y)) * 0.7071;
        let rd1 = sq(clamp(1.0 - dq.x / 11.0, 0.0, 1.0));
        let rd2 = sq(clamp(1.0 - dq.y / 11.0, 0.0, 1.0));
        ray += 0.55 * (exp(-dq.y / (0.3 + 0.8 * rd1)) * rd1 + exp(-dq.x / (0.3 + 0.8 * rd2)) * rd2);
        // soft beams of the halo, two fans turning against each other
        let t1 = TAU * fract(tt / 97.0);
        let t2 = TAU * fract(tt / 71.0);
        let fan = 0.5 + 0.28 * sin(sa * 7.0 + t1) + 0.22 * sin(sa * 11.0 - t2);
        let halo = exp(-sr / 15.0) * (0.34 + 0.40 * fan) + exp(-sr / 38.0) * 0.17 * (0.6 + 0.8 * fan);
        let r0 = 27.0 + 1.6 * osc(9.7, 0.3) + 10.0 * flare;
        let ring = exp(-sq((sr - r0) / 2.6)) * (0.055 + 0.13 * flare) * (0.55 + 0.9 * fan);
        let gold = hex(0xffc774);
        col += gold * halo * br * 0.62 + mix(gold, hex(0xbfd0ff), 0.45) * ring;
        col += hex(0xfff0cf) * min(ray * 1.15 * br + 1.5 * exp(-sq(sr / 2.5)), 1.4);
        // a breath of its light down to the steeple
        col += gold * exp(-sq(sv.x / (2.0 + 0.10 * max(sv.y, 0.0)))) * smoothstep(8.0, 34.0, sv.y) * (1.0 - smoothstep(52.0, 84.0, sv.y)) * (0.07 + 0.10 * flare);
    }
    // now and then a shooting star, high on the left or the right
    let mt = fract(tt / 37.0) * 37.0;
    if (mt < 1.3) {
        let alt = fract(floor(tt / 37.0) * 0.5) * 2.0;
        let mo = mix(vec2<f32>(120.0, 112.0), vec2<f32>(392.0, 108.0), alt) + vec2<f32>(mix(62.0, -62.0, alt), 26.0) * mt;
        let md = normalize(vec2<f32>(mix(62.0, -62.0, alt), 26.0));
        let mr = w - mo;
        let back = -dot(mr, md);
        let side = abs(dot(mr, vec2<f32>(-md.y, md.x)));
        col += vec3<f32>(0.9, 0.95, 1.0) * exp(-side * 1.5) * smoothstep(-1.0, 0.5, back) * exp(-max(back, 0.0) / 13.0) * sin(mt / 1.3 * 3.14159) * 0.75;
    }

    // --- the mountains: ridges with a lit and a shaded flank, rock showing through the snow
    if (w.y > 150.0 && w.y < 262.0) {
            let jag = 9.0 * (vn(vec2<f32>(w.x * 0.085, 2.0)) - 0.5) + 4.5 * (vn(vec2<f32>(w.x * 0.24, 8.0)) - 0.5);
        // from the far ones to the near: each stands in front of the last, its own slope the seam
        var crest = 214.0 + jag * 0.5;
        var peak = vec2<f32>(262.0, 210.0);
        var skyline = crest;
        var st = vec4<f32>(crest, peak, skyline);
        for (var i = 0; i < 9; i++) { st = ridge(st, ms_at(i), w, jag); }
        crest = st.x;
        peak = st.yz;
        skyline = st.w;
        let dn = w.y - crest;
        if (w.y > skyline - 1.0) {
            let drop = w.y - peak.y;
            let zig = 0.30 * drop * (vn(vec2<f32>(drop * 0.07, peak.x)) - 0.35) + 5.0 * (vn(vec2<f32>(drop * 0.21, peak.x + 4.0)) - 0.5);
            let flank = w.x - peak.x - zig;
            // ribs run down from the crest, away from the peak
            let rib = vn(vec2<f32>((w.x + sign(flank) * -0.55 * drop) * 0.115, drop * 0.025 + peak.x)) + 0.5 * vn(vec2<f32>((w.x - sign(flank) * 0.75 * drop) * 0.27, drop * 0.06));
            let light = smoothstep(2.5, -2.5, flank) * 0.62 + 0.55 * (rib - 0.62);
            var mc = mix(hex(0x1d2a58), hex(0x6876ae), clamp(light, 0.0, 1.0));
            let rk = (w.x - drop * 0.62 * sign(flank)) * 0.30;
            let rock = smoothstep(0.56, 0.80, vn(vec2<f32>(rk, drop * 0.055 + peak.x)) * 0.72 + 0.34 * vn(vec2<f32>(rk * 2.3, drop * 0.16)) + 0.12 * (rib - 0.7)) * smoothstep(1.0, 5.0, dn) * (1.0 - smoothstep(12.0, 38.0, dn));
            mc = mix(mc, hex(0x1a2350), rock * 0.62);
            mc = mix(mc, hex(0xc78f8e), 0.40 * dusk * clamp(light, 0.0, 1.0) * exp(-max(dn, 0.0) / 16.0));
            mc = mix(mc, hex(0x3b4480), smoothstep(3.0, 52.0, dn) * 0.88);
            col = mix(col, mc, aa(skyline - w.y));
        }
    }
    }

    // --- the village's hill: a far forest on its crest, fields under snow
    let hb = hill_b(w.x);
    if (w.y > hb - 14.0) {
        {
            let fr = 0.55;
            let gx = w.x / 4.6 + fr * 0.5;
            let gi = floor(gx);
            let big = smoothstep(0.34, 0.62, vn(vec2<f32>(w.x * 0.021, 1.0))) * (1.0 - 0.9 * exp(-sq((w.x - 268.0) / 30.0)));
            let ht = (4.0 + 8.0 * hash(vec2<f32>(gi, 2.0 + fr))) * big;
            let gu = abs(fract(gx) - 0.5) * 4.6;
            let base = hill_b(w.x) + 1.0 + fr * 3.5;
            let yy = (base - w.y) / max(ht, 0.1);
            let td = max(gu - 2.3 * (1.0 - yy) * (0.75 + 0.35 * fract(yy * 3.0)), w.y - base);
            col = mix(col, mix(hex(0x27325f), hex(0x131c3c), fr), aa(td) * step(0.5, ht) * step(-0.1, yy));
        }
        let dn = w.y - hb;
        let fld = fbm3(vec2<f32>(w.x * 0.030, w.y * 0.11));
        var fc = mix(hex(0x5e6ba6), hex(0x2f3c74), smoothstep(-2.0, 34.0, dn + 14.0 * (fld - 0.5)));
        fc += hex(0xff9c50) * 0.13 * exp(-sq((w.x - 268.0) / 74.0) - sq((dn - 28.0) / 15.0)) * (1.0 + 1.2 * wave);
        let edge = aa(hb - w.y);
        let woods = max(aa(hb + 1.0 - w.y), 0.0);
        col = mix(col, fc, edge * (1.0 - woods * 0.0) * smoothstep(0.0, 4.5, dn));
    }

    // --- the slope with the road, then our yard
    let hc = hill_c(w.x);
    let hd = hill_d(w.x);
    if (w.y > hc - 1.0) {
        let dn = w.y - hc;
        let n1 = fbm3(vec2<f32>(w.x * 0.022, w.y * 0.085 + 9.0));
        var sc2 = mix(hex(0x6473b0), hex(0x27356c), smoothstep(-3.0, 24.0, dn + 16.0 * (n1 - 0.5)));
        // the sleigh road: two runners' ruts and trodden snow between
        let rd = w.y - road_y(w.x);
        let rut = exp(-sq((rd - 1.6) / 0.8)) + exp(-sq((rd + 1.6) / 0.7));
        sc2 = sc2 * (1.0 - 0.34 * rut - 0.12 * soft(abs(rd) - 3.0, 1.5)) + hex(0x8fa0d8) * 0.16 * exp(-sq((rd - 3.4) / 0.8));
        col = mix(col, sc2, aa(hc - w.y));
    }
    let gz = 100.0 / max(w.y - 250.0, 8.0);           // the ground's depth and place under this pixel
    let gp = vec2<f32>((w.x - 240.0) * gz * 0.01, gz);
    if (w.y > hd - 1.0) {
        let dn = w.y - hd;
        // drifts: a height and its slope towards us and to the left
        let g1 = gp * vec2<f32>(4.6, 13.0);
        let h0 = vn(g1) + 0.42 * vn(g1 * 2.7 + 7.0);
        let hx = vn(g1 + vec2<f32>(0.22, 0.0)) + 0.42 * vn((g1 + vec2<f32>(0.22, 0.0)) * 2.7 + 7.0);
        let hz = vn(g1 + vec2<f32>(0.0, 0.25)) + 0.42 * vn((g1 + vec2<f32>(0.0, 0.25)) * 2.7 + 7.0);
        let nx = (hx - h0) * 3.2;
        let nz = (hz - h0) * 3.2;
        var yc = mix(hex(0x5f70b0), hex(0x26346a), smoothstep(-4.0, 30.0, dn));
        yc = mix(yc, hex(0x1d2958), smoothstep(40.0, 150.0, dn));
        yc *= 1.0 + 0.26 * clamp(nx, -1.0, 1.0) + 0.16 * (h0 - 0.7);
        // the light of our own window on the snow: two double panes thrown out from under the frame,
        // softer the further they fall, their cross bars between
        let zz = gz;
        let far = smoothstep(0.55, 1.5, zz);
        let spread = (w.x - 240.0) / (1.0 + 0.42 * zz);
        let px4 = abs(abs(spread) - 36.0);
        let sf = 1.6 + 4.2 * far;
        var pane = soft(px4 - 19.0, sf) * (1.0 - 0.72 * soft(px4 - 1.3, 1.0 + 1.6 * far));
        pane += 0.42 * soft(abs(abs(spread) - 102.0) - 18.0, sf + 2.0);
        let bands = soft(abs(zz - 1.14) - 0.225, 0.04 + 0.09 * far) + soft(abs(zz - 0.70) - 0.135, 0.035) + soft(abs(zz - 0.475) - 0.052, 0.018);
        let ours = pane * min(bands, 1.0) * (0.60 - 0.20 * far) * (1.0 + 0.05 * osc(4.3, 0.1) + 0.03 * osc(1.7, 0.4) + 0.35 * wave);
        // the neighbours' windows and the tree lay their own light
        let nb = exp(-sq((w.x - 424.0) / 34.0) - sq((w.y - 364.0) / 11.0)) + 0.8 * exp(-sq((w.x - 364.0) / 26.0) - sq((w.y - 358.0) / 9.0));
        let tr = exp(-sq((w.x - 170.0) / 62.0) - sq((w.y - 374.0) / 13.0));
        let grain = clamp(1.0 + 0.36 * nz - 0.12 * nx + 0.22 * (vn(gp * vec2<f32>(34.0, 60.0)) - 0.5) * smoothstep(1.5, 0.7, gz), 0.4, 1.6);
        yc = mix(yc, yc * vec3<f32>(0.85, 0.72, 0.42), clamp(ours * 1.3 + nb * 0.6, 0.0, 1.0));
        yc += (hex(0xffa03e) * (ours * 0.66 + nb * 0.50 * (1.0 + 0.5 * wave)) + hex(0xff7a4c) * tr * (0.17 + 0.03 * osc(3.7, 0.3) + 0.25 * wave)) * grain;
        // footprints from our door to the two who went out
        let run = (gz - 0.40) / 0.075;
        let ri = floor(run);
        let cx = 0.0 + 0.55 * smoothstep(0.4, 1.0, (ri * 0.075 + 0.44)) ;
        let fs = select(-0.030, 0.030, fract(ri * 0.5) > 0.25);
        let fq = vec2<f32>((gp.x - cx - fs) * 92.0, (fract(run) - 0.5) * 3.6);
        let fd = length(fq) - 0.95;
        let there = step(0.0, ri) * step(ri, 4.0);
        yc *= 1.0 - 0.34 * there * soft(fd, 0.55);
        yc += hex(0xffb070) * 0.13 * there * exp(-sq((fd - 0.5) / 0.35)) * smoothstep(-0.3, 0.6, fq.y);
        col = mix(col, yc, aa(hd - w.y));
    }
    // frost glints on all the near snow
    if (w.y > hc) {
        let gg = floor(w / 4.0);
        let gh = hash(gg + 61.0);
        if (gh > 0.965) {
            let on = pow(max(osc(3.5 + 5.0 * hash(gg + 7.0), gh * 50.0), 0.0), 10.0);
            col += vec3<f32>(0.80, 0.88, 1.0) * on * 0.45 * clamp(1.2 - length(w - gg * 4.0 - 2.0), 0.0, 1.0);
        }
    }

    // --- the sleigh with its lantern, crossing the road once in a while
    let st = fract(tt / 64.0) * 64.0;
    let sx = -40.0 + st * 11.5;
    if (abs(w.x - sx) < 34.0 && w.y > 290.0 && w.y < 322.0) {
        let q = vec2<f32>(w.x - sx, road_y(sx) - w.y);
        let trot = TAU * fract(tt / 0.8);
        let bob = 0.35 * sin(trot * 2.0);
        col += hex(0xffab50) * 0.42 * exp(-length(q - vec2<f32>(1.5, 7.0)) / 7.0);
        col += hex(0xffa040) * 0.20 * exp(-sq(q.x / 13.0) - sq(q.y / 2.6));
        // the horse
        let hq = q - vec2<f32>(16.0, bob);
        var hs = taper(hq, vec2<f32>(-3.8, 6.4), vec2<f32>(2.6, 6.5), 2.0, 1.9);
        hs = smin(hs, taper(hq, vec2<f32>(2.8, 7.2), vec2<f32>(5.4, 10.8), 1.5, 0.9), 0.8);
        hs = min(hs, taper(hq, vec2<f32>(5.2, 11.0), vec2<f32>(7.8, 9.6), 1.05, 0.65));
        hs = min(hs, taper(hq, vec2<f32>(-5.4, 7.2), vec2<f32>(-7.0, 3.8), 0.7, 0.4));
        hs = min(hs, taper(hq, vec2<f32>(2.6, 5.2), vec2<f32>(2.6 + 2.1 * sin(trot + 1.2), max(0.9 * cos(trot + 1.2), 0.0) - bob), 0.85, 0.45));
        hs = min(hs, taper(hq, vec2<f32>(2.6, 5.2), vec2<f32>(2.6 + 2.1 * sin(trot + 4.342), max(0.9 * cos(trot + 4.342), 0.0) - bob), 0.85, 0.45));
        hs = min(hs, taper(hq, vec2<f32>(-4.2, 5.2), vec2<f32>(-4.2 + 2.1 * sin(trot + 0.0), max(0.9 * cos(trot + 0.0), 0.0) - bob), 0.85, 0.45));
        hs = min(hs, taper(hq, vec2<f32>(-4.2, 5.2), vec2<f32>(-4.2 + 2.1 * sin(trot + 3.142), max(0.9 * cos(trot + 3.142), 0.0) - bob), 0.85, 0.45));
        col = mix(col, mix(hex(0x1a1020), hex(0x5a3626), clamp((hq.x + 7.0) * -0.06 + 0.75, 0.0, 1.0)), aa(hs));
        col = mix(col, hex(0x20141c), aa(taper(q, vec2<f32>(4.0, 3.6), vec2<f32>(14.0, 5.6), 0.30, 0.30)) * 0.9);
        // the sleigh: a curled runner, a red body, two people under a blanket
        let sl = q - vec2<f32>(-3.0, 0.0);
        let runner = min(taper(sl, vec2<f32>(-8.0, 0.5), vec2<f32>(5.0, 0.5), 0.45, 0.45), taper(sl, vec2<f32>(5.0, 0.5), vec2<f32>(7.6, 3.4), 0.5, 0.35));
        col = mix(col, hex(0xb08a50), aa(runner));
        let folk = min(min(length(sl - vec2<f32>(-3.6, 9.0)) - 1.5, length(sl - vec2<f32>(0.2, 8.6)) - 1.35), taper(sl, vec2<f32>(-3.8, 5.0), vec2<f32>(0.4, 5.0), 2.6, 2.4));
        col = mix(col, mix(hex(0x2a2038), hex(0x9a5a3a), smoothstep(-5.0, 3.0, sl.x)), aa(folk));
        let tub = max(max(sl.x - 4.4 - 0.25 * sl.y, -sl.x - 7.0 - 0.30 * sl.y), max(1.7 - sl.y, sl.y - 4.6 - 0.05 * sq(sl.x + 1.0)));
        col = mix(col, mix(hex(0x5c1420), hex(0xc23a2c), smoothstep(-7.0, 5.0, sl.x)), aa(tub));
        col += hex(0xffd890) * (aa(length(q - vec2<f32>(2.6, 7.4)) - 0.9) + 0.0);
    }

    // --- the houses: the village, then the neighbours' cottage. (x, foot, size, mirror)
    // the church: white walls lit from the square, a tall spire under the star
    {
        let c = vec2<f32>(w.x - 269.0, 266.0 - w.y);
        if (abs(c.x) < 32.0 && c.y > -2.0 && c.y < 66.0) {
            let nx = c.x + 13.0;
            let nave = max(abs(nx) - 13.0, max(-c.y, c.y - 14.0));
            let nroof = max((c.y - 25.5) * 0.9, max(13.4 - c.y, (abs(nx) - 15.0 + (c.y - 13.4) * 0.22)));
            let lamp = exp(-max(c.y, 0.0) / 17.0);
            let stone = mix(hex(0x3c3d68), hex(0xc99a6e), 0.12 + 0.62 * lamp);
            var cw = stone * 0.80;
            let bay = (fract(nx / 6.5) - 0.5) * 6.5;
            let lanc = max(abs(bay) - 0.95, max(4.0 - c.y, c.y - 10.0 + 0.5 * abs(bay)));
            cw = mix(cw, hex(0xffb458) * (0.9 + 0.3 * wave), aa(lanc));
            col = mix(col, cw, aa(nave));
            col = mix(col, mix(hex(0x5767a4), hex(0x93a2d4), smoothstep(14.0, 26.0, c.y)), aa(nroof));
            let tower = max(abs(c.x) - 5.6, max(-c.y, c.y - 34.0));
            let side = clamp(0.62 - c.x * 0.085, 0.0, 1.0);
            var tc = stone * (0.55 + 0.55 * side);
            tc = mix(tc, hex(0x6d5a72), aa(abs(c.y - 21.0) - 0.5) * 0.7);
            let belf = max(abs(c.x) - 1.5, max(23.5 - c.y, c.y - 30.0 + 0.6 * abs(c.x)));
            tc = mix(tc, hex(0xffc268) * (0.80 + 0.35 * wave + 0.20 * osc(2.3, 0.0)), aa(belf));
            let clock = length(c - vec2<f32>(0.0, 16.5)) - 2.4;
            tc = mix(tc, hex(0xffe2a8), aa(clock));
            tc = mix(tc, hex(0x4a2c2c), aa(min(taper(c, vec2<f32>(0.0, 16.5), vec2<f32>(0.0, 18.4), 0.25, 0.2), taper(c, vec2<f32>(0.0, 16.5), vec2<f32>(1.2, 16.2), 0.25, 0.2))));
            col = mix(col, tc, aa(tower));
            // the spire: a flared foot, an eight-sided needle, snow on its left faces
            let s1 = clamp((c.y - 33.0) / 28.0, 0.0, 1.0);
            let sw = 6.6 * pow(1.0 - s1, 1.25) * (1.0 - 0.10 * sin(s1 * 3.14159)) + 0.35;
            let spire = max(abs(c.x) - sw, max(33.0 - c.y, c.y - 62.0));
            let fc = c.x / max(sw, 0.4);
            var spc = mix(hex(0x9fb0e0), hex(0x26305c), smoothstep(-0.35, -0.15, fc + 0.25 * (vn(vec2<f32>(c.y * 0.5, 3.0)) - 0.5)));
            spc = mix(spc, hex(0x1a2246), smoothstep(0.35, 0.5, fc));
            spc += hex(0xffc070) * 0.22 * flare;
            col = mix(col, spc, aa(spire));
            let cr = min(max(abs(c.x) - 0.45, abs(c.y - 64.0) - 2.6), max(abs(c.x) - 1.6, abs(c.y - 64.6) - 0.40));
            col = mix(col, hex(0xe8c078), aa(cr));
        }
    }
    // which house stands in front here (its outline only); the house itself is drawn once, after the loop
    var hi = -1;
    var hq0 = vec2<f32>(0.0);
    var hs0 = 1.0;
    for (var i = 0; i < 9; i++) {
        let h = hv_at(i);
        let q = vec2<f32>((w.x - h.x) * h.w, h.y - w.y) / h.z;
        let e = 1.0 / h.z;
        let front = abs(q.x) < 0.70 + e && q.y < 1.52 + e - 1.25 * abs(q.x);
        let back = q.x < 0.0 && q.x > -2.02 - e + 0.76 * max(q.y - 0.5, 0.0) && q.y < 1.44 + e;
        let chim = abs(q.x + 0.80) < 0.13 && q.y < 1.62;
        if (q.y > -0.05 && (front || back || chim)) { hi = i; hq0 = q; hs0 = h.z; }
        col += hex(0xff9444) * select(0.34, 0.0, i == 8) * exp(-sq((q.x + 0.45) / 0.80) - sq((q.y + 0.10) / 0.17)) * (1.0 + 0.8 * wave);
    }
    var cottage = 0.0;
    if (hi >= 0) {
        let fi = f32(hi);
        let on = (0.89 + 0.11 * osc(4.6 + 0.7 * fi, fi * 0.37)) * (1.0 + 0.45 * wave);
        let r = house(hq0, 1.0 / hs0, fi * 1.7, on);
        // a bank of snow at the walls' foot
        let foot = smoothstep(-0.02, 0.07, hq0.y + select(0.0, 0.13 * (hq0.x + 0.5) / 1.2, hq0.x < -0.5) + 0.03 * sin(hq0.x * 9.0));
        col = mix(col, r.xyz, r.w * foot);
        if (hi == 8) { cottage = r.a * foot; }
    }

    // --- smoke from the neighbours' chimney
    if (w.x > 335.0 && w.x < 440.0 && w.y < 270.0 && w.y > 100.0) {
        let q = vec2<f32>(w.x - 373.0, 263.0 - w.y);
        let lean = 0.0011 * q.y * q.y + 2.6 * osc(13.0, q.y * 0.006);
        let wd = 2.6 + q.y * 0.085;
        let body = exp(-sq((q.x - lean) / wd));
        let nn = rnoise(vec2<f32>((q.x - lean) * 0.16 + 4.0, q.y * 0.055 - fract(tt / 120.0) * 48.0), 48.0) * 0.85 + 0.075 + 0.075 * sin(q.x * 0.55 + q.y * 0.21 - TAU * fract(tt / 3.5));
        let sm = body * smoothstep(0.24, 0.72, nn) * smoothstep(-1.0, 7.0, q.y) * (1.0 - smoothstep(60.0, 150.0, q.y));
        col = mix(col, mix(hex(0xc99a86), hex(0x7f8dc0), smoothstep(0.0, 40.0, q.y)), sm * 0.50);
    }

    // --- the fence along the yard, snow on its posts
    if (w.x > 196.0 && w.x < 352.0 && w.y > hd - 16.0 && w.y < hd + 4.0 && cottage < 0.5) {
        let gx = w.x / 13.0;
        let gi = floor(gx);
        let lean = 0.10 * (hash(vec2<f32>(gi, 4.0)) - 0.5);
        let q = vec2<f32>((fract(gx) - 0.5) * 13.0, hd + 1.5 - w.y);
        let tall = 8.5 + 2.0 * hash(vec2<f32>(gi, 6.0));
        let post = max(abs(q.x - lean * q.y) - 1.25, max(-q.y, q.y - tall));
        let rail = min(abs(q.y - 3.2 - 0.3 * sin(w.x * 0.2)), abs(q.y - 6.6 - 0.3 * sin(w.x * 0.17 + 1.0))) - 0.62;
        col = mix(col, mix(hex(0x17142a), hex(0x6a4433), smoothstep(9.0, 0.0, q.y) * 0.5), aa(rail));
        col = mix(col, hex(0x93a2d2), aa(min(abs(q.y - 4.2), abs(q.y - 7.6)) - 0.35) * 0.55);
        col = mix(col, mix(hex(0x15132a), hex(0x70482f), smoothstep(1.2, -1.2, q.x) * 0.7), aa(post));
        col = mix(col, hex(0xc3cdeb), aa((length((q - vec2<f32>(lean * tall, tall + 0.3)) * vec2<f32>(1.0, 1.35)) - 1.9)));
    }

    // --- the trees: (x, foot, height, half width). The fifth is the Christmas tree
    // the two that stand in front here, by their outlines; then their tiers, the far one's first
    var t1 = -1;
    var t2 = -1;
    var tr1 = vec4<f32>(0.0);
    var tr2 = vec4<f32>(0.0);
    for (var i = 0; i < 8; i++) {
        let tr = ts_at(i);
        let q = vec2<f32>(w.x - tr.x, tr.y - w.y);
        // its shadow on the snow, a soft pool
        col *= 1.0 - 0.42 * step(3.5, f32(i)) * exp(-sq(q.x / (tr.w * 0.8)) - sq((q.y - 1.0) / 5.0)) * (1.0 - cottage);
        let cone = tr.w * 1.10 * min(1.0 - q.y / tr.z, 1.0) + 7.0;
        if (abs(q.x) < cone && q.y > -10.0 && q.y < tr.z + 3.0 && (i > 4 || cottage < 0.99)) { t2 = t1; tr2 = tr1; t1 = i; tr1 = tr; }
    }
    var fs4 = vec4<f32>(0.0);
    var ti = 0;
    var tk = vec4<f32>(170.0, 374.0, 164.0, 52.0);
    var tq0 = vec2<f32>(0.0);
    for (var j = 0; j < upto(6); j++) {
        if (t1 < 0 || (j < 3 && t2 < 0)) { continue; }
        let i = select(t1, t2, j < 3);
        let fj4 = f32(j) - select(3.0, 0.0, j < 3);
        let tr = select(tr1, tr2, j < 3);
        let fi = f32(i);
        let q = vec2<f32>(w.x - tr.x - 0.9 * osc(8.0 + fi, fi * 0.21) * sq(clamp((tr.y - w.y) / tr.z, 0.0, 1.2)) * tr.z / 160.0, tr.y - w.y);
        let n = floor(4.0 + tr.z / 28.0);
        let lv = floor((q.y / tr.z - 0.055) / 0.93 * n) + fj4 - 1.0;
        var s = tier(q, tr.z, tr.w, n, fi * 2.3 + 1.0, lv);
        s.w *= step(-0.5, lv) * step(lv, n - 0.5) * select(1.0, 1.0 - cottage, i < 5);
        let trunk = aa(max(abs(q.x) - tr.w * 0.055, max(-q.y, q.y - tr.z * 0.2))) * step(fj4, 0.5);
        fs4 = vec4<f32>(mix(mix(fs4.xyz, vec3<f32>(0.0, 0.0, 0.10), trunk), s.xyz, s.w), max(fs4.w, max(s.w, trunk)));
        if (s.w > 0.4 || i == 7) { ti = i; tq0 = q; tk = tr; }
    }
    if (fs4.w > 0.0 || ti == 7) {
        let s = fs4;
        let q = tq0;
        let tr = tk;
        let near = step(3.5, f32(ti));
        let left = 0.5 - 0.5 * clamp(s.y, -1.0, 1.0);
        let dist = 1.0 - near;
        let snow = s.x * (1.0 - 0.80 * shed * near);
        var tc = mix(hex(0x07131a), hex(0x1d4a3c), clamp(s.z, 0.0, 1.2) * (0.45 + 0.45 * left));
        tc = mix(tc, mix(hex(0x35437c), hex(0xa9b7e2), left * 0.95), clamp(snow * 1.05, 0.0, 1.0));
        // our window warms the low boughs of the near ones, the cottage those beside it
        let low = clamp(1.0 - q.y / 95.0, 0.0, 1.0);
        tc += hex(0xff9a48) * near * low * low * (0.05 + 0.26 * snow + 0.10 * s.z) * select(0.55, 1.0, ti != 6) * (1.0 + 0.8 * wave);
        tc = mix(tc, hex(0x3a4680), 0.38 * dist);
        col = mix(col, tc, s.w);
        if (ti == 7) {
            // the lights: strings that sag round the tree, every lamp a little glass drop, light on the boughs
            let v = q.y / tr.z;
            var gleam = vec3<f32>(0.0);
            {
                // the nearest string, by its sag here
                let a0 = asin(clamp(q.x / max(tr.w * pow(clamp(1.0 - v, 0.02, 1.0), 0.86) * 0.93, 1.0), -1.0, 1.0));
                let g0 = floor((v - 0.10) / 0.125 + 0.5);
                let g = clamp(i32(floor((v - 0.10 - 0.035 * sin(a0 + g0) + 0.022 * cos(a0)) / 0.125 + 0.5)), 0, 6);
                let fg = f32(g);
                let v0 = 0.10 + 0.125 * fg;
                let rr = tr.w * pow(1.0 - v0, 0.86) * 0.93;
                let m = floor(7.6 - fg * 0.85);
                // the nearest lamp by its angle round the tree
                let an = asin(clamp(q.x / rr, -1.0, 1.0));
                let idx = clamp(floor((an / 3.14159 + 0.5) * m), 0.0, m - 1.0);
                let a2 = ((idx + 0.5) / m - 0.5) * 3.14159;
                let hh = hash(vec2<f32>(idx, fg + 3.0));
                let lp = vec2<f32>(sin(a2) * rr, (v0 + 0.035 * sin(a2 + fg) - 0.022 * cos(a2)) * tr.z + (hh - 0.5) * 3.0);
                let dq = q - lp;
                let dl = length(dq * vec2<f32>(1.0, 0.82));
                
                var lc = hex(0xffb84e);
                let which = (i32(idx) + g * 2) % 4;
                if (which == 1) { lc = hex(0xff4030); }
                if (which == 2) { lc = hex(0xffe0a0); }
                if (which == 3) { lc = hex(0x57b4ff); }
                let lvl = clamp(0.66 + 0.34 * osc(2.8 + 3.0 * hh, hh * 5.0) + 0.8 * wave, 0.0, 1.5);
                let fall = 1.0 - smoothstep(3.5, 8.0, dl);
                gleam += lc * lvl * (0.74 * exp(-dl / 3.2) * fall * (0.45 + 0.9 * s.x + 0.45 * s.z) + aa(dl - 1.95) * 0.85);
                gleam += vec3<f32>(1.0, 0.95, 0.85) * aa(dl - 0.75) * 0.6 * lvl;
            }
            col += gleam * max(s.w, 0.35);
        }
    }
    // the gold star on the tip of the tree, folded from tin: each arm has a light and a dark side
    let tq = vec2<f32>(w.x - 170.0 - 0.9 * osc(15.0, 7.0 * 0.21), 374.0 - 164.0 - 3.0 - w.y);
    let tl = length(tq);
    if (tl < 24.0) {
        let an = atan2(tq.x, tq.y) / TAU * 5.0;
        let af = (fract(an + 0.5) - 0.5) * TAU / 5.0;
        let sp = vec2<f32>(sin(af), cos(af)) * tl;
        // the edge from the tip (0, 7.4) to the notch
        let nt = vec2<f32>(sin(0.6283), cos(0.6283)) * 3.1;
        let en = normalize(vec2<f32>(7.4 - nt.y, nt.x));
        let sd = dot(vec2<f32>(abs(sp.x), sp.y) - vec2<f32>(0.0, 7.4), en);
        let face = select(0.62, 1.0, sp.x * select(1.0, -1.0, tq.x > 0.0) > 0.0);
        let lv = 1.0 + 0.10 * osc(4.1, 0.0) + 0.5 * wave + 0.4 * flare;
        col += hex(0xffb850) * 0.34 * exp(-max(sd, 0.0) / 4.2) * lv * (1.0 - smoothstep(14.0, 24.0, tl));
        col = mix(col, mix(hex(0xd98a28), hex(0xffe9a8), face * (1.0 - tl * 0.05)) * lv, aa(sd));
    }

    // --- a snowman by the tree
    let nq = vec2<f32>(w.x - 108.0, 371.0 - w.y);
    if (abs(nq.x) < 20.0 && nq.y > -5.0 && nq.y < 56.0) {
        col *= 1.0 - 0.40 * exp(-sq((nq.x + 2.0) / 13.0) - sq(nq.y / 3.4));
        let b1 = length((nq - vec2<f32>(0.0, 10.0)) * vec2<f32>(0.90, 1.0)) - 11.0;
        let b2 = length(nq - vec2<f32>(0.4, 25.5)) - 8.0;
        let b3 = length(nq - vec2<f32>(0.2, 37.0)) - 6.0;
        let bd = smin(smin(b1, b2, 2.0), b3, 1.4);
        var ctr = vec3<f32>(0.0, 10.0, 11.5);
        if (nq.y > 18.6) { ctr = vec3<f32>(0.4, 25.5, 8.4); }
        if (nq.y > 31.8) { ctr = vec3<f32>(0.2, 37.0, 6.4); }
        let nn = clamp((nq - ctr.xy) / ctr.z, vec2<f32>(-1.0), vec2<f32>(1.0));
        let nz = sqrt(max(1.0 - dot(nn, nn), 0.0));
        let cool = clamp(-0.55 * nn.x + 0.65 * nn.y + 0.25 * nz, 0.0, 1.0);
        let warm = clamp(0.75 * nn.x - 0.25 * nn.y + 0.45 * nz, 0.0, 1.0);
        var bc = hex(0x2c3a70) + hex(0x7f90cc) * 0.62 * cool + hex(0xffa050) * warm * warm * (0.52 + 0.35 * wave);
        bc *= 1.0 - 0.35 * exp(-sq((nq.y - 18.6) / 1.4)) - 0.30 * exp(-sq((nq.y - 31.6) / 1.2));
        // arms, coal, scarf, carrot, hat
        let arms = min(min(taper(nq, vec2<f32>(6.5, 27.0), vec2<f32>(14.5, 34.0), 0.75, 0.45), taper(nq, vec2<f32>(12.0, 31.8), vec2<f32>(15.2, 31.4), 0.45, 0.3)),
            min(taper(nq, vec2<f32>(-6.5, 27.0), vec2<f32>(-14.0, 33.0), 0.75, 0.45), taper(nq, vec2<f32>(-11.5, 31.0), vec2<f32>(-12.6, 35.0), 0.45, 0.3)));
        col = mix(col, hex(0x2c1c1a), aa(arms));
        col = mix(col, bc, aa(bd));
        let coal = min(min(length(nq - vec2<f32>(1.2, 28.5)), length(nq - vec2<f32>(1.4, 24.0))) - 0.95, min(length(nq - vec2<f32>(-1.6, 38.6)), length(nq - vec2<f32>(3.2, 38.6))) - 0.95);
        col = mix(col, hex(0x0c0a14), aa(coal));
        col = mix(col, hex(0xff8a34), aa(taper(nq, vec2<f32>(1.0, 36.6), vec2<f32>(6.6, 35.6), 1.15, 0.25)));
        let sc3 = min(max(abs(nq.y - 31.6 + 0.05 * sq(nq.x)) - 1.6, abs(nq.x - 0.3) - 6.3), taper(nq, vec2<f32>(-3.4, 30.5), vec2<f32>(-4.8, 21.5), 1.4, 1.7));
        let stripe = step(0.5, fract((nq.x * 0.8 + nq.y * 0.35) * 0.32));
        col = mix(col, mix(hex(0xb8262a), hex(0xf0d8b0), stripe * 0.75) * (0.55 + 0.06 * (nq.x + 7.0)), aa(sc3));
        let hq = nq - vec2<f32>(0.4, 42.0) ;
        let hat = min(max(abs(hq.x) - 4.3 - 0.06 * hq.y, max(-hq.y, hq.y - 7.6)), max(abs(hq.x) - 7.0, abs(hq.y - 0.3) - 0.8));
        col = mix(col, mix(hex(0x14101f), hex(0x5a3e3e), smoothstep(-1.0, 5.0, hq.x) * 0.7), aa(hat));
        col = mix(col, hex(0xa82a2a), aa(max(abs(hq.x) - 4.4, abs(hq.y - 2.0) - 0.9)));
        col = mix(col, hex(0xb8c4e8), aa(max(length((hq - vec2<f32>(0.0, 7.4)) * vec2<f32>(1.0, 3.2)) - 4.6, 7.0 - hq.y)));
    }

    // --- those who went out to look: a carol singer with a star on a pole, a child and a dog
    // their shadows fall away from our window
    let shx = min(abs(w.x - 268.5 + (w.y - 368.0) * 0.10) - 4.0, abs(w.x - 312.0 - (w.y - 368.0) * -0.16) - 3.2);
    col *= 1.0 - 0.45 * soft(shx, 1.6) * smoothstep(332.0, 356.0, w.y) * (1.0 - smoothstep(366.0, 370.0, w.y)) * aa(hd - w.y) * (1.0 - cottage);
    var who = -1;
    var pq0 = vec2<f32>(0.0);
    var ps0 = 1.0;
    for (var i = 0; i < 3; i++) {
        let v = fv_at(i);
        let q = vec2<f32>((w.x - v.x) * v.w, v.y - w.y) / v.z;
        if (q.y > -0.1 && q.y < 1.12 && q.x < 0.25 && q.x > select(-0.34, -0.20, i == 1)) { who = i; pq0 = q; ps0 = v.z; }
    }
    if (who >= 0) {
        var coat = hex(0x35527e);
        var cap = hex(0xc8402e);
        var hand = vec2<f32>(-0.21, 0.52);
        if (who == 1) { coat = hex(0x4a6a48); cap = hex(0xd8a040); hand = vec2<f32>(-0.16, 0.36); }
        if (who == 2) {
            coat = hex(0xc0392c); cap = hex(0x3f8f86);
            hand = vec2<f32>(-0.27, 0.86 + 0.05 * osc(6.0, 0.0) + 0.05 * flare);
        }
        let r = person(pq0, 1.0 / ps0, coat, cap, hand);
        col = mix(col, r.xyz * vec3<f32>(1.10, 0.86, 0.66) * (1.0 + 0.4 * wave), r.w);
    }
    // the singers' star, turning slowly on its pole, a candle inside the paper
    let pq = vec2<f32>(w.x - 271.0, 322.0 - w.y);
    if (abs(pq.x) < 24.0 && pq.y > -36.0 && pq.y < 22.0) {
        col = mix(col, hex(0x7a5636), aa(taper(pq, vec2<f32>(0.0, 0.0), vec2<f32>(4.0, -33.0), 0.55, 0.6)));
        let l = length(pq);
        let an = (atan2(pq.x, pq.y) / TAU + fract(tt / 23.0)) * 8.0;
        let af = (fract(an) - 0.5) * TAU / 8.0;
        let sp = vec2<f32>(abs(sin(af)), cos(af)) * l;
        let nt = vec2<f32>(sin(0.3927), cos(0.3927)) * 4.0;
        let en = normalize(vec2<f32>(8.6 - nt.y, nt.x));
        let sd = dot(sp - vec2<f32>(0.0, 8.6), en);
        let fl = 0.92 + 0.08 * osc(1.9, 0.0) + 0.5 * wave + 0.25 * flare;
        col += hex(0xff9a40) * 0.30 * exp(-max(sd, 0.0) / 5.0) * fl * (1.0 - smoothstep(14.0, 24.0, l));
        let red = step(0.5, fract(floor(an) * 0.5));
        let half_face = select(0.72, 1.0, af > 0.0);
        col = mix(col, mix(hex(0xffc85e), hex(0xf0583a), red) * half_face * fl * (1.05 - 0.03 * l), aa(sd));
        col = mix(col, hex(0xfff0c0) * fl, aa(l - 2.3));
    }
    // the dog sits and looks where the child points
    let dq = vec2<f32>(w.x - 301.5, 370.0 - w.y);
    if (abs(dq.x) < 11.0 && dq.y > -3.0 && dq.y < 18.0) {
        col *= 1.0 - 0.35 * exp(-sq(dq.x / 6.0) - sq(dq.y / 1.8));
        let wag = 0.9 * osc(0.9, 0.0) * smoothstep(-0.2, 0.6, osc(7.0, 0.0));
        var dg = taper(dq, vec2<f32>(0.9, 3.0), vec2<f32>(-0.6, 8.2), 3.0, 1.9);
        dg = smin(dg, length(dq - vec2<f32>(-1.0, 11.0)) - 2.2, 0.8);
        dg = min(dg, taper(dq, vec2<f32>(-1.8, 11.4), vec2<f32>(-4.4, 12.6), 1.2, 0.8));
        dg = min(dg, taper(dq, vec2<f32>(-1.6, 6.5), vec2<f32>(-2.2, 0.6), 0.9, 0.8));
        dg = min(dg, taper(dq, vec2<f32>(2.8, 1.4), vec2<f32>(6.0 , 3.4 + wag), 0.9, 0.55));
        let ear = taper(dq, vec2<f32>(0.2, 12.4), vec2<f32>(1.4, 9.6), 0.9, 0.7);
        col = mix(col, mix(hex(0x5a3420), hex(0xc98850), smoothstep(3.5, -2.0, dq.x)), aa(dg));
        col = mix(col, hex(0x3a2016), aa(ear));
        col = mix(col, hex(0xb83030), aa(max(abs(dq.y - 8.8) - 0.6, abs(dq.x + 0.8) - 2.0)));
    }

    // --- snow in the air, far and fine: the deck's own snow layer is the near one
    col = mix(col, hex(0xa9b8e0), flakes(w, 9.0, 7.0, 0.30, 0.17, 1.0) * 0.36);
    col = mix(col, hex(0xc6d2f0), flakes(w, 17.0, 12.0, 0.75, 0.22, 23.0) * 0.52);
    col = mix(col, hex(0xe0e7fa), flakes(w, 35.0, 19.0, 1.05, 0.13, 57.0) * 0.46);

    // --- the press, in the air before the window
    col = mix(col, hex(0xdfe6fb), clamp(powder * 0.95, 0.0, 0.70));
    col += hex(0xffab55) * near_p * 0.24 + hex(0xffa050) * wave * 0.075;
    col = mix(col, tinsel, foil_a) + hex(0xffe2a8) * flash;

    // --- the window. `off` is the place across a pane, 0 at its middle, 50 on the mullion
    let lying = vs.x > 300.0;
    let pitch = select(99.0, 100.0, lying);
    let c0 = select(37.5, 39.5, lying);
    let cell = floor((vw.x - c0) / pitch + 0.5);
    let off = (vw.x - c0 - cell * pitch);
    let bot = vs.y - vw.y;
    // snow heaped on the sill: low under the label, high at the mullions
    if (bot < 34.0) {
        let e = abs(off) / 50.0;
        let hgt = 1.8 + 12.0 * sq(0.5 - 0.5 * cos(3.14159 * e * e)) + 2.2 * (vn(vec2<f32>(vw.x * 0.085, 3.0)) - 0.5) + 0.6 * sin(vw.x * 0.31);
        let d = bot - hgt;
        let nn = vn(vec2<f32>(vw.x * 0.11, bot * 0.20 + 6.0));
        var sc4 = mix(hex(0x6f7fb8), hex(0xb9c5ea), clamp(1.0 + d * 0.13, 0.0, 1.0) * (0.72 + 0.4 * nn));
        sc4 = mix(sc4, hex(0xe9b581), (0.36 + 0.25 * near_p + 0.2 * wave) * smoothstep(0.0, -9.0, d) + 0.08);
        sc4 *= 1.0 - 0.22 * smoothstep(-2.0, -11.0, d);
        col *= 1.0 - 0.25 * exp(-max(d, 0.0) / 2.6);
        col = mix(col, sc4, aa(d));
    }
    // a candle in the first window, a cat in the last one
    let kq = vec2<f32>(vw.x - 9.0, bot);
    if (kq.x < 44.0 && bot < 74.0) {
        let puffed = 1.0 + 1.6 * near_p + 0.6 * wave;
        let lean = 0.5 * osc(2.3, 0.0) + 0.35 * osc(0.83, 0.2) + 2.2 * swing;
        let fq = kq - vec2<f32>(0.0, 31.5);
        let fy = clamp(fq.y / 11.0, 0.0, 1.0);
        let fw2 = 2.5 * pow(max(sin(3.14159 * pow(fy, 0.62)), 0.0), 0.9) * (1.0 - 0.25 * fy);
        let fd = max(abs(fq.x - lean * fy * fy) - fw2, max(-fq.y, fq.y - 11.0 - 0.7 * osc(1.3, 0.4)));
        col += hex(0xff9a3c) * (0.40 * exp(-length(fq - vec2<f32>(0.0, 4.0)) / 10.0) + 0.09 * exp(-length(fq - vec2<f32>(0.0, 4.0)) / 24.0)) * (0.94 + 0.06 * osc(1.1, 0.0)) * puffed;
        // wax with a rim that glows through, a run of it down the side, a tin saucer
        let wax = min(max(abs(kq.x) - 4.4, bot - 28.6 - 0.5 * sin(kq.x * 1.1)), taper(kq, vec2<f32>(3.4, 28.0), vec2<f32>(4.2, 18.0), 1.0, 1.3));
        let shine = clamp(1.0 - sq((kq.x + 1.2) / 5.2), 0.0, 1.0);
        let thru = exp(-(28.6 - bot) / 7.0);
        col = mix(col, hex(0xa8413a) * (0.38 + 0.62 * shine) + hex(0xff9040) * 0.60 * thru, aa(wax));
        col = mix(col, hex(0x20141a), aa(taper(fq, vec2<f32>(0.0, -3.5), vec2<f32>(0.3, 1.5), 0.5, 0.4)));
        col = mix(col, mix(hex(0xffa23a), hex(0xfff3cc), smoothstep(0.5, -2.0, fd)) * (1.0 - 0.35 * smoothstep(3.0, 0.0, fq.y)), aa(fd));
        let dish = max(length((kq - vec2<f32>(0.0, 5.5)) * vec2<f32>(1.0, 2.8)) - 10.5, bot - 6.5);
        col = mix(col, mix(hex(0x5c3a24), hex(0xe8b468), exp(-sq((kq.x + 3.0) / 3.0)) * 0.8 + 0.25 * smoothstep(3.0, 6.0, bot)), aa(dish));
    }
    let aq = vec2<f32>(vw.x - vs.x + select(15.0, 14.5, lying), bot) / 1.22;
    if (aq.x > -30.0 && aq.y < 50.0) {
        // it sits with its back to us, the room's light along its fur
        let ear_t = 0.9 * smoothstep(0.93, 1.0, osc(9.1, 0.0)) + 1.2 * near_p;
        let look = 0.8 * osc(17.0, 0.1) - 1.6 * flare;
        let hc2 = vec2<f32>(look, 31.0);
        var ct = taper(aq, vec2<f32>(0.0, 8.5), vec2<f32>(0.2, 21.0), 10.2, 6.2);
        ct = smin(ct, length((aq - hc2) * vec2<f32>(0.92, 1.0)) - 6.6, 2.2);
        let eq = aq - hc2;
        let el = max(max(-(eq.y - 3.0), (eq.y - 3.0) * 0.55 + abs(eq.x + 4.0 + ear_t * 0.4) * 1.25 - 4.3), -9.0);
        let er = max(max(-(eq.y - 3.0), (eq.y - 3.0) * 0.55 + abs(eq.x - 4.0) * 1.25 - 4.3), -9.0);
        ct = min(ct, min(el, er));
        let tip = vec2<f32>(-17.0 + 1.2 * osc(5.3, 0.0), 8.0 + 4.0 * osc(5.3, 0.15));
        let tail = min(taper(aq, vec2<f32>(-6.0, 3.6), vec2<f32>(-13.5, 3.8), 2.6, 2.3), taper(aq, vec2<f32>(-13.5, 3.8), tip, 2.3, 1.6));
        ct = min(ct, tail);
        let fur = vn(vec2<f32>(aq.x * 0.9, aq.y * 0.35));
        let rim = smoothstep(-3.4, -0.2, ct);
        var cc = mix(hex(0x170e16), hex(0x2e1b18), fur);
        let tabby = 0.5 + 0.5 * sin(aq.y * 1.25 + 0.05 * aq.x * aq.x + 1.5 * fur);
    cc = mix(cc, hex(0x6a4029), 0.42 * tabby * smoothstep(0.8, 4.5, abs(aq.x)) * step(-10.5, aq.x));
        cc += hex(0xff9a4a) * rim * (0.42 + 0.30 * fur + 0.4 * near_p) * (0.35 + 0.65 * smoothstep(4.0, -8.0, aq.x));
        cc += hex(0x8ea4e0) * 0.16 * rim * smoothstep(20.0, 36.0, aq.y);
        col = mix(col, cc, aa(ct));
    }

    // --- the garland under the eaves: a spruce rope with snow on it, glass lamps on their wire. It hangs
    // low at the mullions, so the lamps stand beside the icons
    if (vw.y < 46.0) {
        let e = off / 50.0;
        let sag = 1.0 + 11.0 * (0.5 - 0.5 * cos(3.14159 * e));
        let gy = vw.y - sag;
        let hh0 = vn(vec2<f32>(vw.x * 0.4, 2.0));
        // needles: strokes that lean out of the rope both ways
        let lean = fract(vw.x * 0.31 + abs(gy) * 0.42);
        let lean2 = fract(vw.x * 0.23 - abs(gy) * 0.36 + 0.4);
        let len1 = 3.0 + 3.6 * hash(vec2<f32>(floor(vw.x * 0.31 + abs(gy) * 0.42), sign(gy) + 3.0));
        let len2 = 2.6 + 3.6 * hash(vec2<f32>(floor(vw.x * 0.23 - abs(gy) * 0.36 + 0.4), sign(gy) + 9.0));
        let n1 = soft(abs(lean - 0.5) * 3.2 - 0.85, 0.5) * aa(abs(gy) - len1);
        let n2 = soft(abs(lean2 - 0.5) * 4.3 - 0.95, 0.5) * aa(abs(gy) - len2);
        let core = aa(abs(gy) - 2.9 - 0.9 * sin(vw.x * 0.9) * hh0);
        let cov = max(core, max(n1, n2));
        col *= 1.0 - 0.38 * exp(-max(gy, 0.0) / 5.0) * step(-2.0, gy);
        var gc = mix(hex(0x0b2018), hex(0x2f6a45), 0.25 + 0.55 * max(n1 * lean, n2 * lean2) + 0.20 * smoothstep(2.0, -3.0, gy));
        let sn = vn(vec2<f32>(vw.x * 0.17, 5.0)) + 0.35 * vn(vec2<f32>(vw.x * 0.6, gy * 0.5));
        gc = mix(gc, hex(0xaebbe2), 0.85 * smoothstep(0.62, 0.86, sn) * smoothstep(0.6, -2.2, gy));
        // lamps every 20 px; two neighbours' light falls on the needles between
        let li = floor((off + 50.0) / 20.0);
        let lx = li * 20.0 - 40.0;
        let gid = cell * 5.0 + li;
        let hh = hash(vec2<f32>(gid + 7.0, 9.0));
        let ly = 3.5 + 11.0 * (0.5 - 0.5 * cos(3.14159 * lx / 50.0));
        let rock = 0.05 * osc(4.0 + 2.0 * hh, hh * 3.0) + 0.62 * swing;
        let rel = vec2<f32>(off - lx, vw.y - ly);
        let lq = vec2<f32>(rel.x * cos(rock) + rel.y * sin(rock), rel.y * cos(rock) - rel.x * sin(rock));
        let wh = i32(gid + 50.0) % 4;
        var lc = hex(0xffb545);
        if (wh == 1) { lc = hex(0xff3b2c); }
        if (wh == 2) { lc = hex(0x35c46c); }
        if (wh == 3) { lc = hex(0xffdf9c); }
        let lvl = clamp(0.84 + 0.20 * osc(3.6 + 3.5 * hh, hh * 9.0) + 0.75 * wave + 0.45 * near_p, 0.0, 1.7);
        // a glass drop: wide at the shoulder, a drawn point
        let by = lq.y - 4.0;
        let bt = clamp(by / 11.0, 0.0, 1.0);
        let bw = 4.1 * pow(max(sin(3.14159 * pow(bt, 0.70)), 0.0), 0.62) * (1.0 - 0.18 * bt);
        let bd = max((abs(lq.x) - bw) * 0.92, max(-by, by - 11.0));
        let away2 = length((lq - vec2<f32>(0.0, 8.6)) * vec2<f32>(1.0, 0.8));
        gc += lc * 0.55 * lvl * exp(-away2 / 5.5);
        col = mix(col, gc, cov);
        // the light dies out before the next lamp's: no band behind the row (owner: "white strip")
        let ld = length((lq - vec2<f32>(0.0, 9.0)) * vec2<f32>(1.0, 0.74));
        col += lc * 0.62 * lvl * exp(-ld / 4.6) * (1.0 - smoothstep(4.0, 10.0, ld));
        let rx = lq.x / 4.1;
        var glass = lc * (0.42 + 0.30 * lvl) * (1.0 - 0.42 * rx * rx);
        glass += mix(lc, vec3<f32>(1.0, 0.94, 0.80), 0.62) * lvl * 0.62 * exp(-sq(lq.x / 1.7) - sq((by - 4.8) / 3.2));
        glass += vec3<f32>(1.0) * 0.55 * exp(-sq((lq.x + 1.9) / 0.75) - sq((by - 3.2) / 1.6));
        glass += lc * 0.28 * exp(-sq((lq.x - 2.2) / 0.8) - sq((by - 6.4) / 2.0));
        col = mix(col, glass, aa(bd));
        let sock = max(abs(lq.x) - 1.9, max(-lq.y - 0.5, lq.y - 4.6));
        col = mix(col, mix(hex(0x141a1c), hex(0x9a7a48), exp(-sq((lq.x + 0.7) / 0.7)) * 0.8 + 0.2 * step(0.5, fract(lq.y * 0.5))), aa(sock));
    }

    // the icons are read first: behind the middle of a pane lights are held down, and round whatever
    // stands on the key (its cover, felt a few pixels away) the scene lies in a soft shadow
    let row = floor(vw.y / select(100.0, 99.0, lying));
    let inp = vec2<f32>(off, vw.y - row * select(100.0, 99.0, lying) - select(38.5, 35.0, lying));
    let calm = soft(length(max(abs(inp) - vec2<f32>(9.0, 9.0), vec2<f32>(0.0))) - 15.0, 9.0) * (1.0 - 0.7 * near_p) * filled(vec2<f32>(id.xy));
    let lum = dot(col, vec3<f32>(0.299, 0.587, 0.114));
    col *= mix(1.0, 0.91 * min(1.0, (0.22 + 0.25 * max(lum - 0.22, 0.0)) / max(lum, 0.01)), calm);
    var near_ink = 0.0;
    for (var k = 0; k < 12; k++) {
        let a = f32(k) * 2.39996;
        let o = vec2<f32>(cos(a), sin(a)) * (3.0 + 0.95 * f32(k));
        near_ink += cover(i32(p.x + o.x), i32(p.y + o.y));
    }
    col *= 1.0 - 0.56 * smoothstep(0.0, 0.55, near_ink / 12.0) * (1.0 - 0.5 * near_p);

    // keys with their own lighter colour stay keys
    let base = px(i32(id.x), i32(id.y)).rgb;
    col = mix(col, base, keep_bg(base));
    put(id.xy, col);
}
