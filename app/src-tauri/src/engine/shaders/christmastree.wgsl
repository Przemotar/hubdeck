// Choinka w pokoju: the whole lit Christmas tree standing in a dark room on Christmas Eve, seen from
// across it. A spruce in ragged drooping tiers (deep and bluish toward the trunk, crisp at the
// tips), warm mini lights wound round it, glass baubles and straw stars hanging from the tips, a
// straw star on top, presents in front. Around it the room, laid out on the deck's grille: a frosted
// window onto a snowy night street with a red velvet curtain, a candle burning on a walnut chest,
// an old winter painting above it, damask wallpaper and oak planks lit by the tree. A press sends a
// warm pulse along the light strings and over the room from the key, makes the candle flare and
// sets the nearby ornaments swinging.
// Drawn in the panel's upright view (to_view), the tree and the room fitted to it in each turn.

fn aa_w(d: f32, w: f32) -> f32 {
    return clamp(0.5 - d / max(w, 0.0001), 0.0, 1.0);
}
fn hex(v: u32) -> vec3<f32> {
    return vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}
fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}
fn sd_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}
const PI: f32 = 3.14159265;

// ---------------------------------------------------------------- the tree's frame
struct Tree {
    cx: f32,
    apex: f32,  // the top of the leader
    base: f32,  // the flank tips of the lowest tier
    hwb: f32,   // half-width there
    n: f32,     // tiers
    sc: f32,    // size of the branchlets
    ex: f32,    // how the cone widens (1 straight)
    w: f32,
    h: f32,
}
fn tree() -> Tree {
    let vs = view_size();
    let port = vs.y > vs.x;
    var t: Tree;
    t.w = vs.x;
    t.h = vs.y;
    t.cx = vs.x * 0.5;
    t.apex = select(9.0, 11.0, port);
    t.n = select(7.0, 9.0, port);
    t.sc = select(1.0, 1.12, port);
    t.base = vs.y * select(0.865, 0.895, port);
    t.hwb = vs.x * select(0.3, 0.43, port);
    t.ex = select(0.92, 0.85, port);
    return t;
}
fn cone_hw(t: Tree, y: f32) -> f32 {
    let x = clamp((y - t.apex) / (t.base - t.apex), 0.0, 1.2);
    return t.hwb * pow(max(x, 0.0001), t.ex);
}
// the tiers: k = 0 at the top; tb(k) where tier k's flank tips hang (tb(k + 1)) and starts (tb(k))
fn tb(t: Tree, k: f32) -> f32 {
    let x = clamp(k / t.n, 0.0, 1.0);
    return t.apex + (t.base - t.apex) * x * (0.6 + 0.4 * x);
}
fn band(t: Tree, y: f32) -> f32 {
    let yy = clamp((y - t.apex) / (t.base - t.apex), 0.0, 1.0);
    let x = (-0.6 + sqrt(0.36 + 1.6 * yy)) / 0.8;
    return min(floor(x * t.n), t.n);
}
struct Tier {
    oy: f32,   // where its branches leave the trunk
    y1: f32,   // its flank tips
    th: f32,
    hw: f32,
    sag: f32,  // how far its front hangs below the flank tips
    l: f32,    // branchlet length
}
fn tier_at(t: Tree, k: f32) -> Tier {
    var r: Tier;
    let y0 = tb(t, k);
    r.y1 = tb(t, k + 1.0);
    r.th = r.y1 - y0;
    r.oy = select(y0 - 0.55 * r.th, t.apex, k < 0.5);
    r.hw = cone_hw(t, r.y1);
    r.sag = 0.26 * r.th;
    r.l = clamp(r.th * 0.95, 15.0 * t.sc, 40.0 * t.sc);
    return r;
}
fn skirt_bot(r: Tier, dx: f32) -> f32 {
    let x = clamp(abs(dx) / r.hw, 0.0, 1.0);
    return r.y1 + r.sag * (1.0 - x * x);
}
fn skirt_top(r: Tier, dx: f32) -> f32 {
    let x = clamp(abs(dx) / r.hw, 0.0001, 1.0);
    return r.oy + (r.y1 - r.oy) * pow(x, 1.3);
}

// ---------------------------------------------------------------- the press
// how strongly the pulse touches view point v now: a ring running out from the key
fn press_ring(v: vec2<f32>) -> f32 {
    if (f.aux[0].w < 0.5) { return 0.0; }
    let age = f.time - f.aux[0].z;
    if (age < 0.0 || age > 4.0) { return 0.0; }
    let pv = to_view(f.aux[0].xy);
    let x = (length(v - pv) - age * 170.0) / 26.0;
    return exp(-x * x) * exp(-age * 0.55);
}

// ---------------------------------------------------------------- spruce
// a strip of needles along a shoot, in the shoot's own frame (u along it from its base, v across):
// a narrow twig mass and needles grouped in tufts that share a lean and a length (no comb).
// Returns (coverage, 0 at the twig .. 1 at the needle tips).
fn strip(u: f32, v: f32, L: f32, s: f32, soft: f32, crisp: f32, seed: f32) -> vec2<f32> {
    if (u < -1.5 || u > L + 1.5) { return vec2<f32>(0.0); }
    let av = abs(v);
    let tt = clamp(u / L, 0.0, 1.0);
    let nl = s * mix(8.0, 3.2, tt * tt) * (0.55 + 0.45 * smoothstep(0.0, 0.25, tt));
    if (av > nl * 1.35 + 1.0) { return vec2<f32>(0.0); }
    let sd = select(0.0, 1.0, v > 0.0);
    let body = clamp((nl * 0.38 - av) / 1.3 + 0.5, 0.0, 1.0) * smoothstep(-1.5, 1.0, u) * smoothstep(L + 1.5, L - 1.0, u);
    let sp = 2.3;
    let tuft = floor(u / (sp * 3.0));
    let ht = hash(vec2<f32>(tuft + seed, sd + 11.0));
    let lean = 0.45 + 0.8 * ht;
    let s1 = (u - av * lean) / sp;
    let i1 = floor(s1);
    let hn = hash(vec2<f32>(i1 + seed * 1.3, sd + 2.0));
    let l1 = nl * (0.6 + 0.65 * hn) * (0.75 + 0.45 * ht);
    let ub = (i1 + 0.5) * sp;
    var st = 0.0;
    if (ub > -0.5 && ub < L + 0.5 && hn > 0.07) {
        let d1 = abs(fract(s1) - 0.5 - (hn - 0.5) * 0.5) * sp;
        let thk = 0.42 * (1.0 - 0.45 * av / max(l1, 0.1));
        st = aa_w(d1 - thk, soft) * clamp((l1 - av) / soft + 0.5, 0.0, 1.0) * mix(0.55, 1.0, crisp);
    }
    let fill = body * 0.92;
    if (st > fill) {
        return vec2<f32>(st, (av / max(l1, 0.1)) * (0.65 + 0.5 * hn));
    }
    return vec2<f32>(fill, av / max(nl, 0.1) * 0.5);
}
// one spruce spray from a, heading dir, length L, scale s, sagging by droop: a leading shoot with
// four side shoots alternating, leaning forward. crisp 0 soft .. 1 needles one by one.
// Returns (coverage, 0 at the twig .. 1 at the needle tips, twig, the soft shadow it throws).
fn brush(p: vec2<f32>, a: vec2<f32>, dir: vec2<f32>, L: f32, s: f32, droop: f32, soft: f32, crisp: f32, seed: f32) -> vec4<f32> {
    let q = p - a;
    let u = dot(q, dir);
    if (u < -5.0 || u > L + 5.0) { return vec4<f32>(0.0); }
    let uc = clamp(u, 0.0, L);
    let off = q - dir * u - vec2<f32>(0.0, droop * uc * uc / L);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let v = dot(off, nrm);
    let av = abs(v);
    let tt = uc / L;
    let reach = s * 8.0 * 1.35 + L * 0.3 * (1.0 - tt) + 2.0;
    let halo = smoothstep(reach + 4.0, reach * 0.35, av) * smoothstep(-5.0, 3.0, u) * smoothstep(L + 5.0, L - 3.0, u);
    if (av > reach) { return vec4<f32>(0.0, 0.0, 0.0, halo); }
    var best = strip(u, v, L, s, soft, crisp, seed);
    // side shoots: base at u_j, on alternating sides, 0.7 rad forward
    let flip = select(-1.0, 1.0, fract(seed * 0.137) > 0.5);
    for (var j = 0; j < 4; j++) {
        let fj = f32(j);
        let side = select(-1.0, 1.0, (j % 2) == 0) * flip;
        if (v * side < -2.0) { continue; }
        let hj = hash(vec2<f32>(seed, fj));
        let hk = hash(vec2<f32>(seed + 3.3, fj * 1.7));
        // a shoot now and then is missing, the rest vary in place, length and angle
        if (hk < 0.2) { continue; }
        let uj = L * (0.12 + 0.19 * fj + (hj - 0.5) * 0.1);
        let lj = L * (0.48 - 0.07 * fj) * (0.65 + 0.6 * hj);
        let an = 0.55 + 0.4 * hk;
        let ca = cos(an);
        let sa = sin(an);
        let qx = u - uj;
        let qy = v * side;
        let us = qx * ca + qy * sa;
        let vs = -qx * sa + qy * ca;
        let sh = strip(us, vs, lj, s * 0.82, soft, crisp, seed + fj * 17.0);
        if (sh.x > best.x) { best = sh; }
    }
    // the twig
    let tw = aa_w(av - s * 0.7 * (1.0 - 0.6 * tt), soft) * step(0.0, u) * step(u, L);
    return vec4<f32>(max(best.x, tw), best.y, tw * (1.0 - best.x * 0.7), halo);
}

// the room's light from upper left on the cone: lighter and cooler on the left flank, falling off
// on the right, darker round the rim so the cone looks round
fn side_light(t: Tree, p: vec2<f32>) -> vec4<f32> {
    let lx = clamp((p.x - t.cx) / (cone_hw(t, p.y) + 12.0), -1.25, 1.25);
    let m = mix(1.16, 0.70, clamp(lx * 0.5 + 0.5, 0.0, 1.0)) * (1.0 - 0.22 * smoothstep(0.5, 1.05, abs(lx)));
    let tint = mix(vec3<f32>(0.93, 1.0, 1.09), vec3<f32>(1.02, 0.99, 0.95), clamp(lx * 0.5 + 0.5, 0.0, 1.0));
    return vec4<f32>(tint * m, lx);
}

// one tier: a skirt of branchlets fanning out from the trunk and drooping, the tips its ragged edge
fn tier_col(p: vec2<f32>, col_in: vec3<f32>, t: Tree, k: f32, field: vec3<f32>, lt: vec4<f32>) -> vec3<f32> {
    let r = tier_at(t, k);
    let dx = p.x - t.cx;
    if (p.y < r.oy - 3.0 || p.y > r.y1 + r.sag + r.l * 0.85 + 6.0 || abs(dx) > r.hw + r.l + 6.0) { return col_in; }
    var col = col_in;
    let warm = vec3<f32>(1.0, 0.8, 0.55);
    // the dense inside of the tier, under its branchlets
    let sb = skirt_bot(r, dx);
    let st = skirt_top(r, dx);
    let bot = sb - 0.25 * r.l;
    let ins = min(min(bot - p.y, p.y - st - 1.0), r.hw - 0.2 * r.l - abs(dx)) + (vnoise(p * 0.28 + vec2<f32>(k * 7.3, 1.0)) - 0.5) * 7.0;
    let bodyc = smoothstep(-2.0, 4.0, ins);
    if (bodyc > 0.0) {
        let nz = vnoise(vec2<f32>(dx * 0.3 + k * 13.1, p.y * 0.11));
        let dv = clamp((p.y - st) / max(bot - st, 1.0), 0.0, 1.0);
        var bc = hex(0x081a13) * (0.7 + 0.6 * nz) * (0.6 + 0.7 * dv) * lt.xyz;
        bc += field * 0.045 * warm;
        col = mix(col, bc, bodyc);
    }
    // branchlets on a polar grid round the point where the tier leaves the trunk; inner rings
    // first, so the outer tips lie in front
    let o = vec2<f32>(t.cx, r.oy);
    let rel = p - o;
    let rho = length(rel);
    let phi = atan2(rel.x, rel.y);
    let rc = 14.0 * t.sc;
    let arc = 14.0 * t.sc;
    let ip = floor(rho / rc);
    for (var ii = -3; ii <= 0; ii++) {
        let ri = ip + f32(ii);
        if (ri < 0.0) { continue; }
        let dphi = arc / ((ri + 0.5) * rc);
        let jp = floor(phi / dphi);
        for (var jj = -1; jj <= 1; jj++) {
            let cj = jp + f32(jj);
            let cid = vec2<f32>(ri + k * 37.0, cj + k * 11.0);
            let h1 = hash(cid);
            let h2 = hash(cid * 1.7 + 3.1);
            let h3 = hash(cid * 2.3 + 7.7);
            if (h3 < 0.08) { continue; }
            let ra = (ri + 0.1 + 0.8 * h1) * rc;
            let pa = (cj + 0.15 + 0.7 * h2) * dphi;
            let a = o + ra * vec2<f32>(sin(pa), cos(pa));
            let adx = a.x - t.cx;
            // sprays pointing at you, near the trunk line, look short
            let bl = r.l * (0.7 + 0.5 * h3) * mix(0.55, 1.18, smoothstep(0.05, 0.9, abs(sin(pa))));
            let pd = pa + (h1 - 0.5) * 0.4;
            let dir = normalize(vec2<f32>(sin(pd), cos(pd) + 0.15));
            let atop = skirt_top(r, adx);
            let abot = skirt_bot(r, adx);
            if (abs(adx) > r.hw - 0.3 * bl * abs(dir.x) || a.y > abot - 0.3 * bl * dir.y || a.y < atop - 1.0) { continue; }
            let near = clamp(max((a.y - atop) / max(abot - atop, 1.0), abs(adx) / r.hw), 0.0, 1.0);
            // deep in the shadow of the tier above at its top, lit at its hanging edge
            let lv = mix(0.5, 1.22, near * near) * (0.75 + 0.5 * h3);
            let sz = (0.46 + 0.14 * near) * t.sc;
            let soft = mix(1.8, 1.15, near);
            let b = brush(p, a, dir, bl, sz, 0.1 + 0.12 * h2, soft, near, h1 * 100.0 + k);
            col *= 1.0 - b.w * 0.3;
            if (b.x > 0.001) {
                let hue = 0.5 * h1 + 0.5 * h2;
                let dark = mix(hex(0x0a1a14), hex(0x0f2a1c), near) * (0.8 + 0.4 * hue);
                let tip = mix(hex(0x1d382f), hex(0x3d7a4c), near * near) * (0.75 + 0.5 * hue);
                var nc = mix(dark, tip, smoothstep(0.05, 1.05, b.y)) * lt.xyz * lv;
                // warm light from the bulbs nearby, strongest on the tips
                nc += field * (0.04 + 0.3 * b.y) * warm * (0.6 + 0.4 * lv);
                nc = mix(nc, vec3<f32>(0.09, 0.055, 0.035) + field * 0.05, b.z * 0.8);
                col = mix(col, nc, b.x);
            }
        }
    }
    return col;
}

// the deep inside of the cone, seen in the pockets between tiers: dark, bluish far branches, a warm
// glow along the trunk from the bulbs inside
fn inside(t: Tree, p: vec2<f32>, col_in: vec3<f32>) -> vec3<f32> {
    let dx = p.x - t.cx;
    let hw = cone_hw(t, p.y);
    let ins = min(hw * 0.72 - abs(dx), p.y - t.apex - 16.0);
    let m = smoothstep(-2.0, 12.0, ins) * smoothstep(t.base + 8.0, t.base - 6.0, p.y);
    if (m <= 0.0) { return col_in; }
    let n1 = vnoise(vec2<f32>(dx * 0.09 + 3.0, p.y * 0.05));
    let n2 = vnoise(vec2<f32>((dx + sign(dx) * p.y * 0.5) * 0.18, p.y * 0.09 + 7.0));
    var c = mix(hex(0x020605), hex(0x06110e), n1);
    c = mix(c, hex(0x10251f), smoothstep(0.55, 0.95, n2) * 0.7);
    c += vec3<f32>(1.0, 0.6, 0.28) * 0.05 * exp(-abs(dx) / (0.3 * hw + 6.0)) * smoothstep(t.apex + 20.0, t.apex + 80.0, p.y);
    return mix(col_in, c, m);
}

// ---------------------------------------------------------------- light strings
// one string wound round tier k: a tilted ring on the cone, its front half sagging toward you;
// bulbs crowd and dim toward the flanks where they turn away
struct Gl {
    front: vec3<f32>,
    back: vec3<f32>,
    field: vec3<f32>,
    wire: f32,
}
fn bulb_col(h: f32) -> vec3<f32> {
    return mix(vec3<f32>(1.0, 0.80, 0.52), vec3<f32>(1.0, 0.62, 0.30), h * h);
}
fn garland(t: Tree, k: f32, p: vec2<f32>, tm: f32) -> Gl {
    var o: Gl;
    o.front = vec3<f32>(0.0);
    o.back = vec3<f32>(0.0);
    o.field = vec3<f32>(0.0);
    o.wire = 0.0;
    if (k < 0.5 || k > t.n - 0.5) { return o; }
    let r0 = tier_at(t, k);
    let yg = r0.y1 - r0.th * 0.42;
    let rad = cone_hw(t, yg) * 0.84 + 0.1 * r0.l;
    let e = 0.2;
    let tilt = (hash(vec2<f32>(k, 3.3)) - 0.5) * 0.08 + select(0.07, -0.07, (i32(k) % 2) == 0);
    if (abs(p.y - yg) > (e + abs(tilt)) * rad + 16.0 || abs(p.x - t.cx) > rad + 16.0) { return o; }
    let nb = max(round(2.0 * PI * rad / (12.5 * t.sc)), 8.0);
    let dth = 2.0 * PI / nb;
    let sx = clamp((p.x - t.cx) / rad, -1.0, 1.0);
    let thf = asin(sx);
    let cf = cos(thf);
    // the wire, front half only, mostly lost among the needles
    let wy = yg + e * rad * cf + tilt * rad * sx;
    let slope = (-e * sx + tilt * cf) / max(cf, 0.2);
    o.wire = aa_w(abs(p.y - wy) / sqrt(1.0 + slope * slope) - 0.35, 1.1) * 0.55 * smoothstep(1.0, 0.8, abs(sx));
    for (var ps = 0; ps < 2; ps++) {
        let th0 = select(thf, PI - thf, ps == 1);
        let n0 = round(th0 / dth);
        for (var j = -3; j <= 3; j++) {
            let nn = n0 + f32(j);
            let nm = nn - nb * floor(nn / nb);
            let h = hash(vec2<f32>(nm, k * 7.1 + 1.0));
            let h2 = hash(vec2<f32>(nm * 1.3, k * 3.7 + 5.0));
            let th = (nn + (h - 0.5) * 0.5) * dth;
            let cth = cos(th);
            if ((ps == 0) != (cth > 0.0)) { continue; }
            // wound in and out among the branches: some deeper, some out on the tips, a few hidden
            let h3 = hash(vec2<f32>(nm * 0.37, k * 5.3 + 2.0));
            if (h3 < 0.12) { continue; }
            let rr = rad * (0.9 + 0.16 * h3);
            let bp = vec2<f32>(t.cx + rr * sin(th), yg + e * rr * cth + tilt * rad * sin(th) + (h2 - 0.5) * 7.0);
            let d = length(p - bp);
            if (d > 40.0) { continue; }
            // a slow breath for all, a deeper slow twinkle for one bulb in eight
            var br = 0.88 + 0.12 * sin(tm * (0.35 + 0.4 * h) + h * 40.0);
            if (h2 > 0.875) {
                br *= 0.55 + 0.45 * smoothstep(-0.6, 0.9, sin(tm * 0.6 + h * 90.0));
            }
            br *= (0.6 + 0.4 * hash(vec2<f32>(nm * 0.7, k + 9.0))) * (1.0 + press_ring(bp));
            let c = bulb_col(hash(vec2<f32>(nm * 2.7, k + 5.0)));
            if (ps == 0) {
                let face = 0.3 + 0.7 * cth;
                // some sit a little behind a twig
                let tuck = select(1.0, 0.3, h2 < 0.35);
                let core = aa_w(d - 1.25 * (0.6 + 0.4 * face), 0.9);
                o.front += c * br * face * (tuck * (core * 1.25 + 0.42 * exp(-d / 1.7)) + 0.11 * exp(-d / 5.5));
                o.field += c * br * face * exp(-d / 17.0);
            } else {
                let core = aa_w(d - 0.8, 1.0);
                o.back += c * br * (core * 0.5 + 0.18 * exp(-d / 2.0) + 0.05 * exp(-d / 6.0));
                o.field += c * br * 0.35 * exp(-d / 17.0);
            }
        }
    }
    return o;
}

// ---------------------------------------------------------------- ornaments
struct Orn {
    k: f32,
    hook: vec2<f32>,
    len: f32,
    r: f32,
    col: vec3<f32>,
    star: bool,
    behind: bool,
    ph: f32,
}
const N_ORN: i32 = 18;
// where ornament i hangs: (fraction down the tree, lateral -1..1 of the tier), kind, colour
// where ornament i hangs, for each turn (placed off the icons: in the gaps or the lower and outer
// parts of the windows): (fraction down the tree, lateral -1..1 of its tier); tf < 0: not in this turn
fn orn_at(t: Tree, i: i32) -> Orn {
    var tf = 0.5;
    var l = 0.0;
    if (t.h > t.w) {
        switch i {
            case 0: { tf = 0.34; l = -0.55; }
            case 1: { tf = 0.35; l = 0.45; }
            case 2: { tf = 0.56; l = 0.05; }
            case 3: { tf = 0.50; l = -0.80; }
            case 4: { tf = 0.52; l = 0.80; }
            case 5: { tf = 0.64; l = -0.55; }
            case 6: { tf = 0.68; l = 0.45; }
            case 7: { tf = 0.78; l = -0.70; }
            case 8: { tf = 0.80; l = 0.15; }
            case 9: { tf = 0.82; l = 0.70; }
            case 10: { tf = 0.93; l = -0.35; }
            case 11: { tf = 0.95; l = 0.45; }
            case 12: { tf = 0.18; l = 0.10; }
            case 13: { tf = 0.66; l = -0.95; }
            case 14: { tf = 0.32; l = -0.95; }
            case 15: { tf = 0.58; l = 0.95; }
            case 16: { tf = 0.72; l = -0.90; }
            default: { tf = 0.87; l = -0.20; }
        }
    } else {
        switch i {
            case 0: { tf = 0.31; l = -0.75; }
            case 1: { tf = 0.33; l = 0.65; }
            case 2: { tf = 0.48; l = 0.50; }
            case 3: { tf = 0.50; l = -0.80; }
            case 4: { tf = 0.58; l = 0.80; }
            case 5: { tf = 0.64; l = -0.40; }
            case 6: { tf = 0.66; l = 0.40; }
            case 7: { tf = 0.78; l = -0.70; }
            case 8: { tf = 0.80; l = 0.35; }
            case 9: { tf = 0.86; l = 0.55; }
            case 10: { tf = 0.93; l = -0.35; }
            case 11: { tf = -1.00; l = 0.00; }
            case 12: { tf = 0.18; l = 0.35; }
            case 13: { tf = -1.00; l = 0.00; }
            case 14: { tf = 0.40; l = -0.25; }
            case 15: { tf = 0.58; l = -0.75; }
            case 16: { tf = 0.72; l = -0.35; }
            default: { tf = 0.62; l = 0.06; }
        }
    }
    var o: Orn;
    o.star = false;
    o.col = hex(0xe0bd72u);
    o.r = 7.0;
    switch i {
        case 0: { o.col = hex(0x9a0f1cu); o.r = 7.0; }
        case 1: { o.col = hex(0xc8902cu); o.r = 6.5; }
        case 2: { o.col = hex(0x1d3f78u); o.r = 7.0; }
        case 3: { o.col = hex(0xc8902cu); o.r = 7.0; }
        case 4: { o.col = hex(0x9a0f1cu); o.r = 7.0; }
        case 5: { o.col = hex(0x8c0d1au); o.r = 8.0; }
        case 6: { o.col = hex(0x1d3f78u); o.r = 7.5; }
        case 7: { o.col = hex(0x1d3f78u); o.r = 8.0; }
        case 8: { o.col = hex(0xc8902cu); o.r = 8.5; }
        case 9: { o.col = hex(0x9a0f1cu); o.r = 8.5; }
        case 10: { o.col = hex(0x9a0f1cu); o.r = 9.0; }
        case 11: { o.col = hex(0xc8902cu); o.r = 9.0; }
        case 12: { o.col = hex(0x8c0d1au); o.r = 5.5; }
        case 13: { o.col = hex(0x1d3f78u); o.r = 8.0; }
        case 14: { o.star = true; o.r = 6.5; }
        case 15: { o.star = true; o.r = 7.0; }
        case 16: { o.star = true; o.r = 7.5; }
        default: { o.star = true; o.r = 8.0; }
    }
    o.k = clamp(floor(tf * t.n), 1.0, t.n - 1.0);
    if (tf < 0.0) { o.r = 0.0; }
    let tr = tier_at(t, o.k);
    let hx = t.cx + l * tr.hw * 0.86;
    o.behind = (i % 3) == 1;
    o.hook = vec2<f32>(hx, skirt_bot(tr, hx - t.cx) + select(-4.0, 3.0, o.behind));
    if (o.k > t.n - 1.5) {
        o.hook.y -= 0.5 * tr.th;
        o.behind = false;
    }
    o.r = o.r * t.sc * (0.8 + 0.25 * tf);
    o.len = select(5.0, 3.0, o.star) * t.sc + 2.0 * hash(vec2<f32>(f32(i), 4.0));
    o.ph = f32(i) * 1.9;
    return o;
}
fn orn_angle(o: Orn, tm: f32) -> f32 {
    var a = 0.03 * sin(tm * 0.55 + o.ph);
    if (f.aux[0].w > 0.5) {
        let age = f.time - f.aux[0].z;
        if (age >= 0.0 && age < 8.0) {
            let pv = to_view(f.aux[0].xy);
            let centre = o.hook + vec2<f32>(0.0, o.len + o.r);
            let near = exp(-length(pv - centre) / 90.0);
            let push = select(-1.0, 1.0, centre.x > pv.x + (o.ph - 3.0) * 3.0);
            a += push * 0.45 * near * sin(age * 4.6) * exp(-age * 0.8);
        }
    }
    return a;
}
// a glass bauble over col_in
fn bauble(w: vec2<f32>, col_in: vec3<f32>, b: Orn, tm: f32, field: vec3<f32>) -> vec3<f32> {
    let ang = orn_angle(b, tm);
    let down = vec2<f32>(sin(-ang), cos(ang));
    let centre = b.hook + down * (b.len + b.r);
    var col = col_in;
    // the thread
    let capc = centre - down * (b.r + 1.5);
    let dth = sd_segment(w, b.hook, capc);
    col = mix(col, vec3<f32>(0.5, 0.42, 0.3) * 0.6, aa_w(dth - 0.3, 1.0) * 0.7);
    // the ball, in its own frame (it turns with the swing)
    let rp0 = w - centre;
    let rp = vec2<f32>(rp0.x * down.y + rp0.y * down.x, -rp0.x * down.x + rp0.y * down.y);
    let d = length(rp);
    // the soft shadow it throws on the needles behind
    col *= 1.0 - 0.35 * smoothstep(b.r + 5.0, b.r - 1.0, length(rp - vec2<f32>(2.0, 2.5)));
    let cov = aa_w(d - b.r, 1.0);
    if (cov > 0.0) {
        let n2 = rp / b.r;
        let nz = sqrt(max(1.0 - dot(n2, n2), 0.0));
        let n = vec3<f32>(n2, nz);
        // a room light from upper left and in front
        let ld = normalize(vec3<f32>(-0.45, -0.6, 0.65));
        let diff = max(dot(n, ld), 0.0);
        let fres = (1.0 - nz) * (1.0 - nz);
        var c = b.col * (0.16 + 0.72 * diff * diff);
        // the dark green of the tree mirrored round its rim, a warm one from the lights below
        c = mix(c, vec3<f32>(0.03, 0.07, 0.05), fres * 0.55);
        c += vec3<f32>(1.0, 0.7, 0.4) * smoothstep(0.5, 1.0, n.y) * fres * 0.4;
        // the soft window of the room in the glass, and its sharp core
        let hv = n2 - vec2<f32>(-0.36, -0.40);
        c += vec3<f32>(1.0, 0.95, 0.88) * smoothstep(0.32, 0.12, length(hv * vec2<f32>(1.0, 1.35))) * 0.55;
        c += vec3<f32>(1.0, 0.97, 0.9) * smoothstep(0.16, 0.05, length(n2 - vec2<f32>(-0.33, -0.38))) * 0.5;
        // two bulbs mirrored as small sharp points toward the rim
        let pr = press_ring(centre);
        for (var k = 0; k < 2; k++) {
            let fk = f32(k);
            let hk = hash(vec2<f32>(fk * 3.7, b.ph * 3.0 + 1.0));
            let an = 0.5 + 1.9 * (fk + 0.5 * hk);
            let pt = vec2<f32>(cos(an), sin(an)) * (0.62 + 0.2 * hk);
            let tw = 0.7 + 0.3 * sin(tm * (0.5 + hk) + hk * 30.0);
            c += vec3<f32>(1.0, 0.8, 0.5) * smoothstep(0.16, 0.04, length(n2 - pt)) * tw * 0.7 * (1.0 + pr);
        }
        // the lights round it, caught in the glass
        c += b.col * 0.2 + field * 0.03 * fres;
        col = mix(col, c, cov);
    }
    // the ridged gold cap
    let cp = rp - vec2<f32>(0.0, -(b.r + 0.6));
    let dcap = max(abs(cp.x) - max(b.r * 0.3, 1.6), abs(cp.y) - 1.6);
    let capcov = aa_w(dcap, 1.0);
    if (capcov > 0.0) {
        let ridge = 0.72 + 0.28 * sin(cp.x * 3.0);
        let gold = vec3<f32>(0.60, 0.48, 0.25) * ridge * (0.7 + 0.5 * smoothstep(1.0, -2.0, cp.x));
        col = mix(col, gold, capcov);
    }
    return col;
}
// a straw star (gwiazdka ze slomy): four flattened straws crossed, tied with red thread
fn straw_star(rp: vec2<f32>, col_in: vec3<f32>, r: f32, colr: vec3<f32>, field: vec3<f32>, hwid: f32) -> vec3<f32> {
    var col = col_in;
    if (length(rp) > r + 2.0) { return col; }
    for (var k = 0; k < 4; k++) {
        let th = f32(k) * 0.7853982;
        let dk = vec2<f32>(cos(th), sin(th));
        let along = dot(rp, dk);
        let perp = dot(rp, vec2<f32>(-dk.y, dk.x));
        let lk = select(r * 0.72, r, (k % 2) == 0);
        let hw = hwid * clamp((lk - abs(along)) / (r * 0.3), 0.0, 1.0);
        let cv = aa_w(abs(perp) - hw, 0.9) * clamp(lk - abs(along) + 0.5, 0.0, 1.0);
        if (cv > 0.0) {
            let lit = 0.55 + 0.45 * abs(dot(dk, normalize(vec2<f32>(-0.6, -0.8))));
            let sheen = 1.0 - clamp(abs(perp) / max(hw, 0.3), 0.0, 1.0);
            let sc = colr * lit * (0.6 + 0.5 * sheen) + field * 0.12 * vec3<f32>(1.0, 0.8, 0.5);
            col = mix(col * (1.0 - 0.3 * cv), sc, cv);
        }
    }
    // the red tie in the middle
    let dt = length(rp);
    col = mix(col, vec3<f32>(0.6, 0.08, 0.09) * (0.8 + 0.4 * smoothstep(1.0, -1.0, rp.y + rp.x)), aa_w(dt - r * 0.2, 0.9));
    return col;
}
fn hanging_star(w: vec2<f32>, col_in: vec3<f32>, b: Orn, tm: f32, field: vec3<f32>) -> vec3<f32> {
    let ang = orn_angle(b, tm);
    let down = vec2<f32>(sin(-ang), cos(ang));
    let centre = b.hook + down * (b.len + b.r);
    var col = col_in;
    let dth = sd_segment(w, b.hook, centre - down * b.r * 0.9);
    col = mix(col, vec3<f32>(0.55, 0.16, 0.14) * 0.7, aa_w(dth - 0.3, 1.0) * 0.7);
    let rp0 = w - centre;
    // the star turns a little on its thread too
    let spin = ang * 2.0 + 0.08 * sin(tm * 0.23 + b.ph);
    let cs = cos(spin);
    let sn = sin(spin);
    let rp = vec2<f32>(rp0.x * cs - rp0.y * sn, rp0.x * sn + rp0.y * cs);
    return straw_star(rp, col, b.r, b.col, field, max(0.9, b.r * 0.14));
}
fn orn_draw(w: vec2<f32>, col_in: vec3<f32>, b: Orn, tm: f32, field: vec3<f32>) -> vec3<f32> {
    if (b.star) { return hanging_star(w, col_in, b, tm, field); }
    return bauble(w, col_in, b, tm, field);
}

// ---------------------------------------------------------------- the room
// Around the tree the room it stands in, laid out on the deck's grille: the window's bars, the sill,
// the candle's flame and the chest's top fall in the gaps between the keys, so each key window
// shows a calm piece of it (a pane of snowy night, a fold of curtain, the painting, a present).
fn sd_box(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec2<f32>(r);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}
fn fbm_n(p: vec2<f32>, oct: i32) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    let rot = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    for (var i = 0; i < 7; i++) {
        if (i >= oct) { break; }
        v += a * vnoise(q);
        q = rot * q * 2.02 + vec2<f32>(17.3, 9.1);
        a *= 0.5;
    }
    return v;
}
struct Room {
    floor_y: f32,
    win: vec4<f32>,   // the window's glass: x0, y0, x1, y1
    bar: vec2<f32>,   // its mullion's x and its transom's y
    pic: vec4<f32>,   // a painting on the wall: x0, y0, x1, y1
    dres: vec3<f32>,  // a chest of drawers: x0, its top, x1 (x0 < 0: none)
    cand: vec2<f32>,  // the foot of a brass candlestick (x < 0: none)
}
fn room_at(t: Tree) -> Room {
    var rm: Room;
    rm.floor_y = t.base + 6.0;
    if (t.h > t.w) {
        rm.win = vec4<f32>(14.0, 12.0, 160.0, 186.0);
        rm.bar = vec2<f32>(87.0, 89.5);
        rm.pic = vec4<f32>(200.0, 46.0, 262.0, 134.0);
        rm.dres = vec3<f32>(-1.0, 0.0, 0.0);
        rm.cand = vec2<f32>(-1.0, 0.0);
    } else {
        rm.win = vec4<f32>(20.0, 9.0, 158.0, 178.0);
        rm.bar = vec2<f32>(89.5, 87.0);
        rm.pic = vec4<f32>(318.0, 12.0, 458.0, 80.0);
        rm.dres = vec3<f32>(354.0, 184.0, 500.0);
        rm.cand = vec2<f32>(389.5, 184.0);
    }
    return rm;
}
const WARM: vec3<f32> = vec3<f32>(1.0, 0.6, 0.28);
// the candle's flame: (x, y) of its middle and how bright it burns now
fn flame_at(rm: Room, tm: f32) -> vec3<f32> {
    let sway = (vnoise(vec2<f32>(tm * 1.1, 2.0)) - 0.5) * 1.4;
    var fl = 0.88 + 0.12 * vnoise(vec2<f32>(tm * 5.0, 7.0));
    fl *= 1.0 + 0.5 * press_ring(vec2<f32>(rm.cand.x, rm.cand.y - 52.0));
    return vec3<f32>(rm.cand.x + sway, rm.cand.y - 52.0, fl);
}
// how much of the tree's own light reaches a point of the room
fn tree_glow(t: Tree, p: vec2<f32>) -> f32 {
    let tp = t.apex + 25.0;
    let yy = clamp(p.y, tp, t.base);
    let dd = max(abs(p.x - t.cx) - cone_hw(t, yy) * 0.7, 0.0) + max(tp - p.y, 0.0) * 0.8 + max(p.y - t.base, 0.0) * 0.4;
    return exp(-dd / 70.0);
}
// the light falling on a point of the room: the tree's warm glow, the candle, the cold window
fn room_light(t: Tree, rm: Room, p: vec2<f32>, fl: vec3<f32>) -> vec3<f32> {
    var l = vec3<f32>(0.02, 0.019, 0.022) + WARM * 0.35 * press_ring(p);
    l += WARM * 0.5 * tree_glow(t, p);
    if (rm.cand.x > 0.0) {
        let d = length(p - fl.xy);
        l += vec3<f32>(1.0, 0.64, 0.32) * fl.z * 0.7 / (1.0 + d * d / 1100.0);
    }
    let wq = max(max(rm.win.xy - p, p - rm.win.zw), vec2<f32>(0.0));
    l += vec3<f32>(0.3, 0.42, 0.72) * 0.09 * exp(-length(wq) / 26.0);
    return l;
}
// a quiet damask wallpaper: small diamonds on a lattice, every other row offset, and fine stripes
fn wallpaper(p: vec2<f32>) -> f32 {
    let q = vec2<f32>(p.x / 22.0, p.y / 30.0);
    let row = floor(q.y);
    let qq = vec2<f32>(q.x + 0.5 * (row - 2.0 * floor(row * 0.5)), q.y);
    let c = fract(qq) - 0.5;
    let dm = abs(c.x) * 1.5 + abs(c.y);
    let motif = smoothstep(0.3, 0.24, dm) * (1.0 - 0.6 * smoothstep(0.12, 0.07, dm));
    let stripe = 0.5 + 0.5 * cos(p.x * 6.2832 / 11.0);
    return 0.88 + 0.15 * motif - 0.04 * stripe + (vnoise(p * 0.8) - 0.5) * 0.05;
}

// the night outside the window: snow clouds lit faintly by the town, the houses across the street with
// snow on their roofs and a few lit windows, two snowy spruces, snow falling
fn outside(rm: Room, p: vec2<f32>, tm: f32) -> vec3<f32> {
    let hgt = rm.win.w - rm.win.y;
    let v = (p.y - rm.win.y) / hgt;
    var c = mix(hex(0x070a15), hex(0x1a1f33), smoothstep(0.05, 0.75, v));
    // the snow clouds, drifting slowly
    c *= 0.8 + 0.4 * fbm_n(vec2<f32>(p.x * 0.03 + tm * 0.012, p.y * 0.07), 3);
    let eave = rm.win.y + hgt * 0.62;
    let hx = p.x + 9.0;
    let hi = floor(hx / 46.0);
    let hu = fract(hx / 46.0);
    let hh = hash(vec2<f32>(hi, 3.0));
    let ev = eave - 5.0 * hh;
    let rise = 9.0 + 7.0 * hh;
    let roof = ev - rise * (1.0 - abs(hu - 0.5) * 2.0);
    // a chimney on some roofs
    let chx = 0.7 - 0.12 * hh;
    let rc = ev - rise * (1.0 - abs(chx - 0.5) * 2.0);
    let inch = hh > 0.3 && abs(hu - chx) * 46.0 < 2.4;
    let tp = select(roof, min(roof, rc - 6.0), inch);
    let gy = eave + 20.0;
    if (p.y > tp) {
        // the roof under its snow, the dark wall, a warm window or two
        let sn = smoothstep(tp + 0.2, tp + 1.5, p.y);
        var hc = mix(hex(0x3a4258), hex(0x262c40), smoothstep(roof, ev, p.y)) * (0.9 + 0.2 * vnoise(p * 0.3));
        if (inch && p.y < roof + 1.0) {
            hc = mix(hex(0x3e465c), hex(0x0e0c12), smoothstep(tp + 1.2, tp + 2.2, p.y));
        }
        if (p.y > ev + 1.5) {
            hc = hex(0x0a0d18) * (1.0 - 0.3 * smoothstep(ev + 3.0, ev + 1.5, p.y));
            for (var w = 0; w < 2; w++) {
                let wx = select(0.3, 0.68, w == 1);
                let lit = hash(vec2<f32>(hi, f32(w) + 9.0));
                let wd = max(abs(hu - wx) * 46.0 - 2.2, abs(p.y - ev - 8.0) - 3.0);
                if (lit > 0.45) {
                    let glw = 0.8 + 0.2 * sin(tm * 0.3 + lit * 20.0);
                    hc = mix(hc, hex(0x7a4e22) * (0.6 + 0.5 * lit) * glw * (1.0 - 0.35 * aa_w(abs(hu - wx) * 46.0 - 0.4, 0.8)), aa_w(wd, 1.0));
                    hc += hex(0x7a4e22) * 0.06 * exp(-max(wd, 0.0) / 3.0);
                }
            }
        }
        c = mix(c, hc, sn);
    }
    if (p.y > gy) {
        // the snow on the ground, a little bluer and darker toward the house fronts
        let gn = vnoise(vec2<f32>(p.x * 0.05, p.y * 0.2));
        c = mix(hex(0x1a2032), hex(0x2c3448), smoothstep(gy, gy + 30.0, p.y)) * (0.92 + 0.16 * gn);
    }
    // two spruces in the garden, laden with snow: drooping tiers, snow lying on each
    for (var s = 0; s < 2; s++) {
        let fs = f32(s);
        let sx = mix(rm.win.x, rm.win.z, select(0.14, 0.83, s == 1));
        let sb = gy + 16.0 + 5.0 * fs;
        let sh = 52.0 - 12.0 * fs;
        let yy = (sb - p.y) / sh;
        if (yy > -0.08 && yy < 1.0) {
            let ax = abs(p.x - sx);
            let hw0 = sh * 0.34;
            let hw = max(1.0 - yy, 0.0) * hw0;
            let tq = yy * 6.5 + 0.5 * ax / hw0 + 0.25 * vnoise(vec2<f32>(p.x * 0.4, fs * 9.0));
            let tt = fract(tq);
            let edge = hw * (0.5 + 0.5 * (1.0 - tt)) + (vnoise(vec2<f32>(p.y * 0.9, ax * 0.6 + fs * 7.0)) - 0.5) * 2.5;
            let trunkc = aa_w(ax - 1.0, 1.0) * step(yy, 0.02);
            let cv = max(aa_w(ax - edge, 1.3) * step(0.0, yy), trunkc);
            let clump = smoothstep(0.3, 0.6, vnoise(p * 0.5 + vec2<f32>(fs * 3.0, 1.0)));
            let snowy = smoothstep(0.03, 0.1, tt) * smoothstep(0.45, 0.2, tt) * (0.4 + 0.6 * clump) * step(0.0, yy);
            let lit = 0.65 + 0.35 * smoothstep(edge, -edge, p.x - sx);
            c = mix(c, mix(hex(0x05080c), hex(0x56607a) * lit, snowy), cv);
        }
    }
    // snow falling, three depths
    for (var l = 0; l < 3; l++) {
        let fli = f32(l);
        let sz = 11.0 + 7.0 * fli;
        let q = vec2<f32>(p.x + sin(tm * 0.3 + p.y * 0.02 + fli) * (2.0 + fli), p.y - tm * (7.0 + 5.0 * fli)) / sz;
        let ci = floor(q);
        let hs = hash(ci + vec2<f32>(fli * 17.0, 5.0));
        if (hs > 0.45) {
            let o = vec2<f32>(0.2 + 0.6 * hash(ci + 3.1), 0.2 + 0.6 * hash(ci + 7.7));
            let d = length(fract(q) - o) * sz;
            c += vec3<f32>(0.62, 0.68, 0.8) * (0.35 + 0.25 * fli) * aa_w(d - 0.35 - 0.35 * fli, 1.0);
        }
    }
    return c;
}

// the window: its painted frame, a cross of bars, the glass with frost at the panes' corners
fn win_draw(t: Tree, rm: Room, p: vec2<f32>, col_in: vec3<f32>, tm: f32, fl: vec3<f32>, lw: vec3<f32>) -> vec3<f32> {
    let fw = 7.0;
    let wc = (rm.win.xy + rm.win.zw) * 0.5;
    let hs = (rm.win.zw - rm.win.xy) * 0.5;
    let sdo = sd_box(p - wc, hs, 0.0);
    if (sdo > fw + 14.0) { return col_in; }
    var col = col_in;
    let lt = lw;
    // the wall's thickness round the opening: a faint shadow
    col *= 1.0 - 0.35 * smoothstep(fw + 6.0, fw, sdo);
    let mul = abs(p.x - rm.bar.x) - 2.6;
    let trn = abs(p.y - rm.bar.y) - 3.0;
    let glass = max(sdo, -min(mul, trn));
    let gcov = aa_w(glass, 1.0);
    if (gcov > 0.0) {
        var g = outside(rm, p, tm);
        // frost grown in from each pane's edges, thickest in the corners
        let right = p.x > rm.bar.x;
        let low = p.y > rm.bar.y;
        let ex = min(p.x - select(rm.win.x, rm.bar.x + 2.6, right), select(rm.bar.x - 2.6, rm.win.z, right) - p.x);
        let ey = min(p.y - select(rm.win.y, rm.bar.y + 3.0, low), select(rm.bar.y - 3.0, rm.win.w, low) - p.y);
        let ec = min(min(ex, ey) * 1.6, length(vec2<f32>(ex, ey)) * 0.7);
        let frn = fbm_n(p * 0.3, 4);
        let fr2 = vnoise(p * vec2<f32>(0.9, 0.5) + vec2<f32>(frn * 6.0));
        let frost = smoothstep(0.8, -0.8, ec - 6.0 + (frn - 0.5) * 18.0 + (fr2 - 0.5) * 5.0);
        g = mix(g, (hex(0x5a6a88) * 0.5 + lt * 0.35) * (0.6 + 0.7 * fr2), frost * 0.6);
        // the room faintly mirrored in the glass
        g += lt * 0.06;
        col = mix(col, g, gcov);
    }
    // the frame and the bars, painted wood
    let onframe = aa_w(sdo - fw, 1.0) * (1.0 - gcov);
    if (onframe > 0.0) {
        let edge = min(abs(sdo), min(abs(mul), abs(trn)));
        let bevel = 0.8 + 0.35 * smoothstep(0.0, 2.5, edge) * smoothstep(0.0, 2.5, fw - sdo);
        let fc = hex(0x8a8070) * lt * 1.4 * bevel + vec3<f32>(0.01, 0.012, 0.02);
        col = mix(col, fc, onframe);
    }
    // the sill
    let sy = rm.win.w + fw - 1.0;
    let sd = sd_box(p - vec2<f32>(wc.x, sy + 3.0), vec2<f32>(hs.x + fw + 6.0, 3.0), 0.5);
    let sc = aa_w(sd, 1.0);
    if (sc > 0.0) {
        let up = smoothstep(sy + 2.5, sy, p.y);
        let lc = room_light(t, rm, vec2<f32>(p.x, sy - 6.0), fl);
        col = mix(col, hex(0x8a8070) * lc * (1.1 + 0.9 * up), sc);
    }
    col *= 1.0 - 0.4 * smoothstep(8.0, 0.0, p.y - sy - 6.0) * step(sy + 6.0, p.y) * step(abs(p.x - wc.x), hs.x + fw + 6.0);
    return col;
}

// a long velvet curtain at the window's left, falling in folds to the floor
fn curtain(t: Tree, rm: Room, p: vec2<f32>, col_in: vec3<f32>, fl: vec3<f32>, lw: vec3<f32>) -> vec3<f32> {
    let x1 = rm.win.x + 5.0 + 3.0 * sin(p.y * 0.05);
    if (p.x > x1 + 2.0 || p.y < rm.win.y - 9.0 || p.y > rm.floor_y + 2.0) { return col_in; }
    let lt = lw;
    let ph = p.x * 0.75 + 1.2 * sin(p.y * 0.03);
    let fold = 0.5 + 0.5 * sin(ph);
    let sheen = pow(fold, 6.0);
    var c = hex(0x7a1420) * lt * (0.5 + 1.3 * fold) * 1.5 + vec3<f32>(0.9, 0.55, 0.5) * lt * sheen * 0.5;
    // the cold window light along its inner edge
    c += vec3<f32>(0.22, 0.28, 0.45) * 0.08 * sheen * smoothstep(x1 - 14.0, x1, p.x);
    c *= (0.7 + 0.3 * smoothstep(rm.win.x - 30.0, x1, p.x)) * 1.4;
    return mix(col_in, c, aa_w(p.x - x1, 1.2));
}

// a painting in a gilt frame: a winter forest at dusk, dark with age and varnish
fn painting(t: Tree, rm: Room, p: vec2<f32>, col_in: vec3<f32>, fl: vec3<f32>, lw: vec3<f32>) -> vec3<f32> {
    let pc = (rm.pic.xy + rm.pic.zw) * 0.5;
    let ph = (rm.pic.zw - rm.pic.xy) * 0.5;
    let sdo = sd_box(p - pc, ph, 0.0);
    if (sdo > 6.0) { return col_in; }
    var col = col_in;
    // its shadow on the wall, below and right
    col *= 1.0 - 0.45 * smoothstep(5.0, -1.0, sd_box(p - pc - vec2<f32>(1.5, 3.0), ph, 0.0));
    if (sdo > 0.5) { return col; }
    let lt = lw;
    let fwid = 6.0;
    if (sdo > -fwid) {
        // the old gilt frame: a rounded moulding, worn gold, darker in its hollows, a dark liner inside
        let r = clamp(-sdo / fwid, 0.0, 1.0);
        let prof = 0.5 + 0.5 * sin(r * 3.1416 * 0.85);
        let below = smoothstep(pc.y, pc.y + ph.y, p.y);
        var g = hex(0x6e5426) * lt * (0.7 + 1.2 * prof) * (0.85 + 0.4 * below) * (0.85 + 0.3 * vnoise(p * 0.8));
        g += vec3<f32>(1.0, 0.82, 0.5) * lt * smoothstep(0.75, 1.0, prof) * 0.5;
        g = mix(g, hex(0x120c08) * lt, smoothstep(0.8, 0.9, r));
        return mix(col, g, aa_w(sdo, 1.0));
    }
    // the canvas: a snowy field at dusk, a dark forest along the far edge, two spruces in front,
    // a lit cottage window; muted by old varnish
    let u = (p - rm.pic.xy - vec2<f32>(fwid)) / (rm.pic.zw - rm.pic.xy - vec2<f32>(2.0 * fwid));
    let hz = 0.56 + 0.04 * sin(u.x * 4.0 + 1.0);
    var c = mix(hex(0x34486c), hex(0x8a8ea0), smoothstep(0.0, hz - 0.1, u.y));
    c = mix(c, hex(0xe0a464), smoothstep(hz - 0.2, hz - 0.02, u.y) * 0.85);
    // the forest's far edge, soft
    let fe = hz - 0.07 - 0.05 * vnoise(vec2<f32>(u.x * 18.0, 3.0)) - 0.04 * vnoise(vec2<f32>(u.x * 50.0, 1.0));
    c = mix(c, hex(0x2c3038), smoothstep(fe - 0.015, fe + 0.025, u.y));
    if (u.y > hz) {
        c = mix(hex(0xd0c0b0), hex(0x7a84a0), smoothstep(hz, 1.0, u.y) * 0.8 + 0.2 * vnoise(vec2<f32>(u.x * 6.0, u.y * 20.0)));
    }
    // the cottage at the forest's edge, its window lit
    let cq = (u - vec2<f32>(0.66, hz - 0.02)) * vec2<f32>(1.0, 0.75);
    let cot = max(abs(cq.x) - 0.06, abs(cq.y + 0.03) - 0.035);
    c = mix(c, hex(0x2a2224), aa_w(cot * 70.0, 1.2));
    c = mix(c, hex(0xe8a050), aa_w((max(abs(cq.x - 0.015), abs(cq.y + 0.025)) - 0.012) * 70.0, 1.2));
    for (var s = 0; s < 2; s++) {
        let fs = f32(s);
        let sx = select(0.2, 0.33, s == 1);
        let sb = select(0.95, 0.88, s == 1);
        let sh = select(0.75, 0.5, s == 1);
        let yy = (sb - u.y) / sh;
        if (yy > 0.0 && yy < 1.0) {
            let tt = fract(yy * 6.0 + fs * 0.3 + 0.15 * vnoise(vec2<f32>(u.x * 40.0, fs)));
            let hw = (1.0 - yy) * 0.1 * (0.85 + 0.15 * (1.0 - tt));
            let sc = mix(hex(0x1c2a26), hex(0x4a5a5a), smoothstep(0.02, -0.06, u.x - sx) * 0.6);
            c = mix(c, sc, aa_w((abs(u.x - sx) - hw) * 80.0, 2.5));
        }
    }
    // brushwork and yellowed varnish
    c *= 0.9 + 0.2 * vnoise(vec2<f32>(p.x * 0.3, p.y * 1.1));
    c *= vec3<f32>(1.0, 0.92, 0.76);
    // lit by the candle and the tree below it: the light the frame's foot gets, fading upward
    let lb = room_light(t, rm, vec2<f32>(pc.x, rm.pic.w), fl);
    let lp0 = max(lt, lb * (0.6 + 0.4 * u.y));
    let lp = mix(lp0, vec3<f32>(luma(lp0)), 0.35);
    return c * lp * 2.6 + lp * 0.03;
}

// a walnut chest of drawers against the wall, the candlestick on it
fn chest(t: Tree, rm: Room, p: vec2<f32>, col_in: vec3<f32>, fl: vec3<f32>, lw: vec3<f32>) -> vec3<f32> {
    if (rm.dres.x < 0.0 || p.x < rm.dres.x - 6.0 || p.y < rm.dres.y - 4.0 || p.y > rm.floor_y + 1.0) { return col_in; }
    var col = col_in;
    let lt = lw;
    let topy = rm.dres.y;
    let grain = 0.8 + 0.3 * vnoise(vec2<f32>(p.x * 0.04, p.y * 0.9)) + 0.1 * vnoise(vec2<f32>(p.x * 0.3, p.y * 2.0));
    let wood = hex(0x5a3822) * grain;
    // the top: a slab overhanging the body, its polished surface catching the flame
    let slab = aa_w(rm.dres.x - 4.0 - p.x, 1.0) * aa_w(abs(p.y - topy - 1.5) - 3.5, 1.0);
    let body = aa_w(rm.dres.x - p.x, 1.0) * step(topy + 4.0, p.y) * aa_w(p.y - rm.floor_y + 7.0, 1.0);
    let foot = aa_w(abs(p.x - rm.dres.x - 6.0) - 3.0, 1.0) * step(rm.floor_y - 8.0, p.y);
    if (body + foot > 0.0) {
        var bc = wood * lt * 1.3;
        // two rows of drawers, their seams and brass knobs
        let dy = rm.floor_y - 7.0 - topy - 4.0;
        let r1 = topy + 4.0 + dy * 0.45;
        let seam = aa_w(abs(p.y - r1) - 0.6, 1.0) + aa_w(abs(p.y - topy - 5.5) - 0.5, 1.0) + aa_w(abs(p.x - rm.dres.x - 3.0) - 0.5, 1.0) * step(topy + 4.0, p.y);
        bc *= 1.0 - 0.6 * clamp(seam, 0.0, 1.0);
        bc += wood * lt * 0.5 * aa_w(abs(p.y - r1 - 1.6) - 0.6, 1.0);
        for (var k = 0; k < 2; k++) {
            let ky = select(topy + 4.0 + dy * 0.22, r1 + dy * 0.28, k == 1);
            let kd = length(p - vec2<f32>(rm.dres.x + 26.0, ky));
            let kn = aa_w(kd - 2.2, 1.0);
            let hi = smoothstep(1.6, 0.2, length(p - vec2<f32>(rm.dres.x + 25.4, ky - 0.8)));
            bc = mix(bc, hex(0x8a6a30) * lt * (0.9 + 2.5 * hi), kn);
            bc *= 1.0 - 0.3 * smoothstep(4.0, 2.0, length(p - vec2<f32>(rm.dres.x + 27.0, ky + 2.5))) * (1.0 - kn);
        }
        bc *= 0.75 + 0.25 * smoothstep(rm.floor_y, topy, p.y);
        col = mix(col, bc, max(body, foot));
    }
    if (slab > 0.0) {
        let face = smoothstep(topy + 1.0, topy - 1.0, p.y);
        var sc = wood * lt * mix(1.2, 2.2, face);
        // the flame mirrored in the polish
        sc += vec3<f32>(1.0, 0.7, 0.4) * fl.z * face * 0.5 * exp(-abs(p.x - fl.x) / 5.0);
        col = mix(col, sc, slab);
    }
    // a cut spruce sprig lying on the top beside the candle
    let sa = vec2<f32>(rm.cand.x + 12.0, topy - 1.0);
    if (p.x > sa.x - 6.0 && p.x < sa.x + 60.0 && p.y > topy - 16.0 && p.y < topy + 2.0) {
        let b = brush(p, sa, normalize(vec2<f32>(1.0, -0.12)), 50.0, 0.5, -0.05, 1.2, 1.0, 37.0);
        col *= 1.0 - b.w * 0.35;
        if (b.x > 0.001) {
            var nc = mix(hex(0x0f2a1c), hex(0x4a8a56), smoothstep(0.05, 1.05, b.y)) * (0.6 + 3.5 * lt);
            nc = mix(nc, vec3<f32>(0.1, 0.06, 0.035) * (0.3 + 3.0 * lt), b.z * 0.8);
            col = mix(col, nc, b.x);
        }
    }
    return col;
}

// a brass candlestick with a tall ivory candle, its flame
fn candle(rm: Room, p: vec2<f32>, col_in: vec3<f32>, fl: vec3<f32>) -> vec3<f32> {
    if (rm.cand.x < 0.0) { return col_in; }
    let dx = p.x - rm.cand.x;
    let b = rm.cand.y;
    let d = length(p - fl.xy);
    var col = col_in;
    if (abs(dx) < 12.0 && p.y > b - 50.0 && p.y < b + 1.0) {
        // brass: a foot, a stem with a knop, a drip pan
        let ft = sd_box(vec2<f32>(dx, p.y - b + 2.0), vec2<f32>(7.0 - (p.y - b + 4.0) * 1.2, 1.8), 0.6);
        let kz = (p.y - b + 11.0) / 2.0;
        let stem = abs(dx) - (2.0 + 1.8 * exp(-kz * kz));
        let pan = sd_box(vec2<f32>(dx, p.y - b + 18.5), vec2<f32>(5.5, 1.0), 0.5);
        let brass = min(min(ft, pan), select(9.0, stem, p.y > b - 18.0 && p.y < b - 2.0));
        let bc = aa_w(brass, 1.0);
        if (bc > 0.0) {
            let lit = 0.25 + 0.75 * smoothstep(3.0, -3.0, dx);
            let near = 1.0 / (1.0 + d * d / 400.0);
            let gc = hex(0xa88238) * (0.1 + near * fl.z * 2.2 * lit) + vec3<f32>(1.0, 0.85, 0.55) * near * fl.z * smoothstep(0.8, 0.0, abs(dx + 1.0)) * 0.6;
            col = mix(col, gc, bc);
        }
        // the candle, glowing through its wax near the flame
        let cw = aa_w(abs(dx) - 2.8, 1.0) * step(b - 46.0, p.y) * step(p.y, b - 19.0);
        if (cw > 0.0) {
            let up = smoothstep(b - 30.0, b - 46.0, p.y);
            let sss = vec3<f32>(1.0, 0.72, 0.4) * fl.z * (0.12 + 0.6 * up * up);
            let side = 0.55 + 0.45 * smoothstep(2.5, -2.0, dx);
            col = mix(col, hex(0xe8dcc0) * (0.22 + 0.35 * up) * side * fl.z + sss * side, cw);
        }
        // the wick
        col = mix(col, vec3<f32>(0.05, 0.03, 0.02), aa_w(abs(dx) - 0.4, 0.8) * step(b - 49.0, p.y) * step(p.y, b - 46.0));
    }
    // the flame: a teardrop, white-gold inside, a blue foot, its halo
    let q = p - fl.xy;
    let qy = q.y + 1.0;
    let w = 2.3 * clamp(1.0 - max(-qy, 0.0) / 9.0, 0.0, 1.0) * sqrt(clamp(1.0 - max(qy, 0.0) / 4.0, 0.0, 1.0));
    let fd = abs(q.x) - w;
    let core = aa_w(fd, 0.9) * step(-10.0, qy) * step(qy, 3.9);
    let inner = smoothstep(1.2, 0.2, length(q * vec2<f32>(1.4, 0.45) + vec2<f32>(0.0, -0.5)));
    var fc = mix(vec3<f32>(1.0, 0.55, 0.18), vec3<f32>(1.0, 0.93, 0.75), inner);
    fc = mix(fc, vec3<f32>(0.3, 0.35, 0.8) * 0.6, smoothstep(1.5, 4.0, qy) * 0.6);
    col = mix(col, fc * fl.z, core);
    col += vec3<f32>(1.0, 0.62, 0.28) * fl.z * (0.28 * exp(-d / 4.0) + 0.06 * exp(-d / 14.0));
    return col;
}

// the floor: dark oak planks running toward you, the tree's light pooled and mirrored in the polish
fn floor_col(t: Tree, rm: Room, p: vec2<f32>, fl: vec3<f32>) -> vec3<f32> {
    let hz = t.h * 0.4;
    let dep = max(p.y - hz, 1.0) / max(rm.floor_y - hz, 1.0);
    let fx = (p.x - t.cx) / dep;
    let pl = fx / 24.0;
    let pi = floor(pl);
    let seam = abs(fract(pl) - 0.5) * 2.0;
    var a = hex(0x3e2818) * (0.75 + 0.4 * hash(vec2<f32>(pi, 1.0)));
    a *= 0.85 + 0.3 * vnoise(vec2<f32>(pl * 8.0, (p.y - hz) * 2.0 / dep));
    a *= 1.0 - 0.5 * smoothstep(0.9, 0.98, seam);
    let lt = room_light(t, rm, vec2<f32>(p.x, rm.floor_y - 6.0), fl);
    var c = a * lt * 1.9;
    // the tree's lights mirrored: a soft warm smear straight below it, and the cold window's
    let ux = (p.x - t.cx) / (t.hwb * 0.85);
    c += WARM * 0.07 * exp(-ux * ux) * exp(-(p.y - rm.floor_y) / 30.0);
    let wx = (p.x - (rm.win.x + rm.win.z) * 0.5) / 50.0;
    c += vec3<f32>(0.3, 0.4, 0.65) * 0.03 * exp(-wx * wx) * smoothstep(rm.floor_y, rm.floor_y + 20.0, p.y);
    if (rm.cand.x > 0.0) {
        c += vec3<f32>(1.0, 0.64, 0.3) * 0.03 * fl.z * exp(-abs(p.x - fl.x) / 10.0) * smoothstep(rm.floor_y, rm.floor_y + 10.0, p.y);
    }
    return c;
}

fn room(t: Tree, rm: Room, p: vec2<f32>, tm: f32, fl: vec3<f32>) -> vec3<f32> {
    var c: vec3<f32>;
    let lw = room_light(t, rm, p, fl);
    if (p.y < rm.floor_y) {
        c = hex(0x6a5844) * wallpaper(p) * lw;
        // the skirting board
        let sk = rm.floor_y - p.y;
        if (sk < 8.0) {
            c = hex(0x3a2a1c) * lw * (0.8 + 0.6 * smoothstep(7.0, 8.0, sk) + 0.3 * smoothstep(2.0, 0.0, sk));
        }
    } else {
        c = floor_col(t, rm, p, fl);
        c *= 1.0 - 0.5 * smoothstep(4.0, 0.0, p.y - rm.floor_y);
    }
    c = win_draw(t, rm, p, c, tm, fl, lw);
    c = curtain(t, rm, p, c, fl, lw);
    c = painting(t, rm, p, c, fl, lw);
    c = chest(t, rm, p, c, fl, lw);
    c = candle(rm, p, c, fl);
    return c;
}

// ---------------------------------------------------------------- presents
// wrapped boxes on the floor in front of the tree, backlit by it: dark fronts, glowing tops
struct Gift {
    x0: f32,
    x1: f32,
    yb: f32,
    h: f32,
    paper: vec3<f32>,
    ribbon: vec3<f32>,
}
fn gift_at(t: Tree, i: i32) -> Gift {
    var g: Gift;
    var r = vec4<f32>(0.0);
    if (t.h > t.w) {
        switch i {
            case 0: { r = vec4<f32>(20.0, 60.0, 452.0, 24.0); }
            case 1: { r = vec4<f32>(54.0, 80.0, 460.0, 15.0); }
            case 2: { r = vec4<f32>(196.0, 238.0, 450.0, 20.0); }
            default: { r = vec4<f32>(232.0, 256.0, 458.0, 30.0); }
        }
    } else {
        switch i {
            case 0: { r = vec4<f32>(110.0, 150.0, 256.0, 24.0); }
            case 1: { r = vec4<f32>(144.0, 170.0, 264.0, 15.0); }
            case 2: { r = vec4<f32>(304.0, 348.0, 254.0, 20.0); }
            default: { r = vec4<f32>(340.0, 364.0, 263.0, 30.0); }
        }
    }
    g.x0 = r.x;
    g.x1 = r.y;
    g.yb = r.z;
    g.h = r.w;
    switch i {
        case 0: { g.paper = hex(0x7a1018); g.ribbon = hex(0xc9a04a); }
        case 1: { g.paper = hex(0x1c4a2a); g.ribbon = hex(0xb01c26); }
        case 2: { g.paper = hex(0xd8c8a4); g.ribbon = hex(0x9a1420); }
        default: { g.paper = hex(0x3a62a8); g.ribbon = hex(0xb0b4bc); }
    }
    return g;
}
fn gift(t: Tree, rm: Room, p: vec2<f32>, col_in: vec3<f32>, g: Gift, fl: vec3<f32>, seed: f32) -> vec3<f32> {
    let dp = 6.0;
    if (p.x < g.x0 - 10.0 || p.x > g.x1 + 10.0 || p.y < g.yb - g.h - dp - 8.0 || p.y > g.yb + 5.0) { return col_in; }
    var col = col_in;
    let xm = (g.x0 + g.x1) * 0.5;
    let sh = (t.cx - xm) * 0.04;
    // its shadow on the floor
    col *= 1.0 - 0.6 * smoothstep(3.0, -1.0, sd_box(p - vec2<f32>(xm + 1.0, g.yb - 1.0), vec2<f32>((g.x1 - g.x0) * 0.5 + 1.0, 2.5), 2.0));
    let lt = room_light(t, rm, vec2<f32>(xm, g.yb - g.h - 10.0), fl);
    let ty = g.yb - g.h;
    // the front
    let frontc = aa_w(max(max(g.x0 - p.x, p.x - g.x1), max(ty - p.y, p.y - g.yb)), 1.0);
    // the top, leaning back toward the tree
    let fz = clamp((ty - p.y) / dp, 0.0, 1.0);
    let tx0 = g.x0 + sh * fz + 1.5 * fz;
    let tx1 = g.x1 + sh * fz - 1.5 * fz;
    let topc = aa_w(max(max(tx0 - p.x, p.x - tx1), max(ty - dp - p.y, p.y - ty)), 1.0) * (1.0 - frontc);
    let kind = i32(round(seed / 2.3));
    var pat = 0.88 + 0.12 * smoothstep(0.3, 0.6, sin((p.x + p.y) * 0.9 + seed));
    if (kind == 1) { pat = 0.82 + 0.3 * smoothstep(0.28, 0.16, length(fract(p / 5.0 + vec2<f32>(0.5 * floor(p.y / 5.0), 0.0)) - 0.5)); }
    if (kind == 2) { pat = 0.84 + 0.1 * (step(fract(p.x / 6.0), 0.3) + step(fract(p.y / 6.0), 0.3)); }
    if (kind == 3) { pat = 0.9 + 0.2 * smoothstep(0.75, 1.0, sin(p.x * 0.25 + 1.0)); }
    let rx = xm + sh * fz;
    let rib = aa_w(abs(p.x - rx) - 2.0, 0.8);
    let rib2 = aa_w(abs(p.y - (ty - dp * 0.5)) - 1.2, 0.8) * topc;
    if (frontc > 0.0) {
        let v = (p.y - ty) / g.h;
        var c = g.paper * pat * lt * (0.8 - 0.3 * v);
        c += g.paper * WARM * 0.25 * smoothstep(2.0, 0.0, p.y - ty);
        // the tree's light round the edge that faces it
        let inner = select(p.x - g.x0, g.x1 - p.x, xm < t.cx);
        c += (g.paper + 0.1) * WARM * 0.18 * smoothstep(2.5, 0.0, inner) * (1.0 - v);
        c = mix(c, g.ribbon * lt * (0.7 - 0.3 * v) + g.ribbon * 0.05 * smoothstep(0.5, 0.0, abs(p.x - xm - 0.8)), rib);
        col = mix(col, c, frontc);
    }
    if (topc > 0.0) {
        var c = g.paper * pat * lt * (1.1 + 0.5 * fz) + g.paper * WARM * 0.08;
        c = mix(c, g.ribbon * lt * 1.6, max(rib, rib2));
        col = mix(col, c, topc);
    }
    // the bow: two loops and a knot
    let bc = vec2<f32>(xm + sh * 0.5, ty - dp * 0.5 - 2.0);
    var bow = 0.0;
    for (var s = 0; s < 2; s++) {
        let sg = select(-1.0, 1.0, s == 1);
        let q = (p - bc - vec2<f32>(sg * 4.6, -1.6)) / vec2<f32>(5.2, 3.2);
        let rr = length(q);
        bow = max(bow, aa_w((abs(rr - 0.7) - 0.3) * 3.0, 1.0));
    }
    bow = max(bow, aa_w(length(p - bc) - 2.0, 1.0));
    if (bow > 0.0) {
        let hl = smoothstep(2.0, -3.0, p.y - bc.y);
        col = mix(col, g.ribbon * lt * (1.0 + 1.0 * hl), bow);
    }
    return col;
}
fn gifts(t: Tree, rm: Room, p: vec2<f32>, col_in: vec3<f32>, fl: vec3<f32>) -> vec3<f32> {
    var col = col_in;
    for (var i = 0; i < 4; i++) {
        col = gift(t, rm, p, col, gift_at(t, i), fl, f32(i) * 2.3);
    }
    return col;
}

// the trunk, seen under the lowest branches, its foot in the pool of light
fn trunk(t: Tree, p: vec2<f32>, col_in: vec3<f32>) -> vec3<f32> {
    let floor_y = t.base + 6.0;
    let dx = p.x - t.cx;
    let tw = 3.5 * t.sc + (floor_y + 8.0 - p.y) * 0.03;
    let cv = aa_w(abs(dx) - tw, 1.0) * step(t.base - 40.0, p.y) * aa_w(p.y - floor_y - 8.0, 1.0);
    if (cv <= 0.0) { return col_in; }
    let bark = hex(0x24170e) * (0.75 + 0.5 * vnoise(vec2<f32>(dx * 0.8, p.y * 0.15))) * (1.0 - 0.5 * smoothstep(-tw, tw, dx));
    let lit = bark + vec3<f32>(0.06, 0.035, 0.014) * smoothstep(floor_y - 14.0, floor_y + 8.0, p.y);
    return mix(col_in, lit, cv);
}

// the straw star on the top, on its leader
fn top_star(t: Tree, p: vec2<f32>, col_in: vec3<f32>, tm: f32) -> vec3<f32> {
    let c = vec2<f32>(t.cx, t.apex - 3.0);
    let rr = 9.5 * t.sc;
    let d = length(p - c);
    var col = col_in;
    if (d > rr * 4.0) { return col; }
    col += vec3<f32>(1.0, 0.7, 0.35) * 0.12 * exp(-d / (rr * 0.9)) * (0.92 + 0.08 * sin(tm * 0.4));
    // the leader: a spray standing up out of the top whorl, and two short ones leaning out
    for (var i = 0; i < 3; i++) {
        let fi = f32(i) - 1.0;
        let a0 = vec2<f32>(t.cx + fi * 2.0, t.apex + select(16.0, 24.0, i != 1) * t.sc);
        let dr = normalize(vec2<f32>(fi * 0.9, -1.0 + abs(fi) * 1.25));
        let ln = select(20.0, 13.0, i != 1) * t.sc;
        let b = brush(p, a0, dr, ln, 0.42 * t.sc, 0.0, 1.2, 1.0, 51.0 + fi * 13.0);
        let nc = mix(hex(0x0f2a1c), hex(0x3a7048), smoothstep(0.05, 1.05, b.y)) * 0.9 + vec3<f32>(0.08, 0.05, 0.02) * b.y;
        col = mix(col, nc, b.x);
    }
    let rp = vec2<f32>(p.x - c.x, p.y - c.y);
    let rot = 0.3926991;
    let rq = vec2<f32>(rp.x * cos(rot) - rp.y * sin(rot), rp.x * sin(rot) + rp.y * cos(rot));
    col = straw_star(rq * 1.35, col, rr * 1.35 * 0.62, hex(0xc9a25a), vec3<f32>(0.0), 1.1);
    col = straw_star(rp, col, rr, hex(0xe2c27a), vec3<f32>(0.0), 1.4);
    return col;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let pp = vec2<f32>(id.xy) + 0.5;
    let p = to_view(pp);
    let t = tree();
    let tm = f.time * f.speed;

    let rm = room_at(t);
    let fl = flame_at(rm, tm);
    var col = room(t, rm, p, tm, fl);
    col = inside(t, p, col);
    col = trunk(t, p, col);
    let lt = side_light(t, p);

    // the strings on the tiers this pixel can see (back to front: kp + 1 .. kp - 2)
    let kp = band(t, p.y);
    var fr: array<vec3<f32>, 4>;
    var wr: array<f32, 4>;
    var field = vec3<f32>(0.0);
    var backg = vec3<f32>(0.0);
    for (var m = 0; m < 4; m++) {
        let g = garland(t, kp + 1.0 - f32(m), p, tm);
        fr[m] = g.front;
        wr[m] = g.wire;
        field += g.field;
        backg += g.back;
    }
    // the back halves of the strings glimmer through from behind
    col += backg * 0.6;

    // the ornaments that touch this pixel
    var oa = -1;
    var ob = -1;
    for (var i = 0; i < N_ORN; i++) {
        let o = orn_at(t, i);
        let d = length(p - o.hook - vec2<f32>(0.0, o.len + o.r));
        if (o.r > 0.0 && d < o.r + o.len + 6.0) {
            if (oa < 0) { oa = i; } else { ob = i; }
        }
    }

    for (var m = 0; m < 4; m++) {
        let kk = kp + 1.0 - f32(m);
        if (kk < 0.0 || kk > t.n - 1.0) { continue; }
        // a few hang a little deeper, behind the tips of their tier
        if (oa >= 0) {
            let o = orn_at(t, oa);
            if (o.k == kk && o.behind) { col = orn_draw(p, col, o, tm, field); }
        }
        if (ob >= 0) {
            let o = orn_at(t, ob);
            if (o.k == kk && o.behind) { col = orn_draw(p, col, o, tm, field); }
        }
        col = tier_col(p, col, t, kk, field, lt);
        col = mix(col, vec3<f32>(0.03, 0.035, 0.025), wr[m]);
        col += fr[m];
        if (oa >= 0) {
            let o = orn_at(t, oa);
            if (o.k == kk && !o.behind) { col = orn_draw(p, col, o, tm, field); }
        }
        if (ob >= 0) {
            let o = orn_at(t, ob);
            if (o.k == kk && !o.behind) { col = orn_draw(p, col, o, tm, field); }
        }
    }
    // the lights bloom a little through what is in front of them
    col += (fr[0] + fr[1] + fr[2] + fr[3]) * 0.12;
    col = top_star(t, p, col, tm);
    col = gifts(t, rm, p, col, fl);

    // the keys: a key with its own lighter colour stays a key, the icons stay on top
    let base = px(i32(id.x), i32(id.y));
    col = mix(col, base.rgb, keep_bg(base.rgb));
    col = mix(col, base.rgb, cover(i32(id.x), i32(id.y)));
    put(id.xy, col);
}
