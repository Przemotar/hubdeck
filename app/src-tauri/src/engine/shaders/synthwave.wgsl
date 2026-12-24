// Synthwave: the last minutes of a sunset on the neon grid. A giant striped sun stands behind low-poly mountains, its light
// catches their faces, the haze, the palms and the polished floor; the grid rushes towards you and lights things from below.
// All is drawn in q: pixels from the point of the horizon under the sun, y down. Counted so, the windows of the three middle
// columns stand at the same places lying and upright, and the motifs are aimed at the strips round the icons.
// A press: the key's window lights as a neon frame, a surge runs out from it, bends the picture, and every wire, ridge and
// star it passes flares; a short tear runs through the neighbours (`over`). `aux[0..3]`: x, y, start, 1 when on.
const TAU: f32 = 6.2831853;
const SUN: vec2<f32> = vec2<f32>(0.0, -66.0);
const SUN_R: f32 = 132.0;
const CYAN: vec3<f32> = vec3<f32>(0.16, 0.86, 1.0);
const PINK: vec3<f32> = vec3<f32>(1.0, 0.20, 0.62);

fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
// time cut to a whole number of periods before it is used, so a day changes nothing; `s` whole seconds
fn cyc(s: f32) -> f32 {
    let t = f.time * f.speed;
    return (t - s * floor(t / s)) / s;
}
fn wave(s: f32, ph: f32) -> f32 { return sin(TAU * (cyc(s) + ph)); }
// smooth noise that repeats every 64 cells across, so it can drift for ever
fn drift(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let t = p - i;
    let u = t * t * (3.0 - 2.0 * t);
    let x0 = i.x - 64.0 * floor(i.x / 64.0);
    let x1 = (i.x + 1.0) - 64.0 * floor((i.x + 1.0) / 64.0);
    return mix(mix(hash(vec2<f32>(x0, i.y)), hash(vec2<f32>(x1, i.y)), u.x), mix(hash(vec2<f32>(x0, i.y + 1.0)), hash(vec2<f32>(x1, i.y + 1.0)), u.x), u.y);
}
fn origin() -> vec2<f32> {
    let vs = view_size();
    return vec2<f32>(vs.x * 0.5, select(204.0, 304.0, vs.y > vs.x));
}
// 1 where an icon stands, 0 in the strips round it
fn icon_place(p: vec2<f32>) -> f32 {
    let pitch = vec2<f32>(100.0, 99.0);
    let c = p - pitch * floor(p / pitch) - vec2<f32>(39.5, 37.5);
    let d = length(max(abs(c) - vec2<f32>(9.0), vec2<f32>(0.0))) - 13.0;
    return 1.0 - smoothstep(0.0, 17.0, d);
}

// --- the sun: gold at the top, crimson, violet at the foot; gaps that widen downward and slide down
fn sun_colour(v: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(1.0, 0.76, 0.30), vec3<f32>(1.0, 0.40, 0.24), smoothstep(0.0, 0.22, v));
    c = mix(c, vec3<f32>(1.0, 0.15, 0.42), smoothstep(0.18, 0.50, v));
    return mix(c, vec3<f32>(0.66, 0.06, 0.56), smoothstep(0.48, 0.80, v));
}
fn sun_bars(y: f32) -> f32 {
    let per = 17.0;
    let s = y / per - cyc(5.0);
    let mid = (floor(s) + 0.5 + cyc(5.0)) * per;
    let gap = clamp((mid + 176.0) / 200.0, 0.0, 0.62) * per;
    let x = fract(s) * per;
    return 1.0 - aa(abs(x - per * 0.5) - gap * 0.5) * smoothstep(0.6, 1.6, gap);
}

// --- mountains
fn peak(x: f32, a: vec4<f32>) -> f32 { return a.y - abs(x - a.x) * select(a.z, a.w, x > a.x); }
fn near_height(x: f32) -> f32 {
    var h = 15.0;
    h = max(h, peak(x, vec4<f32>(-222.0, 104.0, 0.9, 1.05)));
    h = max(h, peak(x, vec4<f32>(-168.0, 76.0, 1.2, 1.1)));
    h = max(h, peak(x, vec4<f32>(-124.0, 52.0, 0.9, 1.0)));
    h = max(h, peak(x, vec4<f32>(-66.0, 38.0, 0.7, 0.8)));
    h = max(h, peak(x, vec4<f32>(74.0, 42.0, 0.8, 0.7)));
    h = max(h, peak(x, vec4<f32>(130.0, 56.0, 1.1, 0.9)));
    h = max(h, peak(x, vec4<f32>(170.0, 98.0, 1.3, 1.0)));
    return max(h, peak(x, vec4<f32>(232.0, 78.0, 0.8, 1.0)));
}
fn far_height(i: f32) -> f32 {
    let x = i * 19.0;
    return 24.0 + 0.16 * abs(x) + (hash(vec2<f32>(i, 3.0)) - 0.35) * (22.0 + 0.12 * abs(x));
}
struct Mount { on: f32, col: vec3<f32>, wire: f32, ridge: f32, over: f32 }
// a low-poly mesh: columns that lean to the vanishing point, four rows from foot to ridge, each cell two flat faces
fn mountains(q: vec2<f32>) -> Mount {
    var m: Mount;
    let h = -q.y;
    let w = 23.0;
    let xw = q.x * (1.0 + 0.0011 * h) / w;
    var i = floor(xw);
    let b0 = i + 0.44 * (hash(vec2<f32>(i, 11.0)) - 0.5);
    let b1 = i + 1.0 + 0.44 * (hash(vec2<f32>(i + 1.0, 11.0)) - 0.5);
    if (xw < b0) { i -= 1.0; } else if (xw > b1) { i += 1.0; }
    let xa = i + 0.44 * (hash(vec2<f32>(i, 11.0)) - 0.5);
    let xb = i + 1.0 + 0.44 * (hash(vec2<f32>(i + 1.0, 11.0)) - 0.5);
    let u = clamp((xw - xa) / (xb - xa), 0.0, 1.0);
    let ha = near_height(xa * w);
    let hb = near_height(xb * w);
    let top = mix(ha, hb, u);
    let run = (xb - xa) * w;
    let slope = (hb - ha) / run;
    m.over = (h - top) / sqrt(1.0 + slope * slope);
    m.on = aa(m.over);
    if (m.over > 0.6) { return m; }
    var a = 0.0;
    var b = 0.0;
    for (var j = 1; j <= 4; j++) {
        let fj = f32(j) * 0.25;
        let k = select(0.24, 0.0, j == 4);
        let c = ha * (fj + k * (hash(vec2<f32>(i, f32(j) + 20.0)) - 0.5));
        let d = hb * (fj + k * (hash(vec2<f32>(i + 1.0, f32(j) + 20.0)) - 0.5));
        let y1 = mix(c, d, u);
        if (h <= y1 || j == 4) {
            let turn = hash(vec2<f32>(i, f32(j) + 40.0)) > 0.5;
            let dg = select(mix(b, c, 1.0 - u), mix(a, d, u), turn);
            let above = h > dg;
            var hx = 0.0;
            var hz = 0.0;
            if (turn) {
                hx = select(b - a, d - c, above);
                hz = select(d - b, c - a, above);
            } else {
                hx = select(b - a, d - c, above);
                hz = select(c - a, d - b, above);
            }
            let n = normalize(vec3<f32>(-hx / run, 0.9, -hz / 24.0));
            let l = normalize(vec3<f32>(-q.x, 70.0, 95.0));
            let lam = max(dot(n, l), 0.0);
            let bounce = max(-n.z, 0.0) * (1.0 - clamp(h / 90.0, 0.0, 1.0));
            m.col = vec3<f32>(0.060, 0.022, 0.150) + vec3<f32>(1.0, 0.22, 0.40) * pow(lam, 1.5) * 1.15 + vec3<f32>(0.04, 0.20, 0.42) * bounce;
            let y0 = mix(a, b, u);
            let sl = sqrt(1.0 + slope * slope);
            let e = min(min(abs(h - y0), abs(h - y1)) / sl, min(u, 1.0 - u) * run);
            let e2 = abs(h - dg) / sqrt(1.0 + pow(abs((d - a) / run), 2.0));
            m.wire = max(aa(e - 0.35) + 0.30 * exp(-e * 0.55), 0.55 * aa(e2 - 0.2));
            break;
        }
        a = c;
        b = d;
    }
    m.ridge = exp(-abs(m.over + 0.6) * 0.9);
    return m;
}

// --- a palm's crown: fronds thrown out like water from a fountain, leaflets combed along them. (cover, light)
fn crown(q: vec2<f32>, c: vec2<f32>, len: f32, leaves: f32, sway: f32, sun: f32) -> vec2<f32> {
    let r = q - c;
    if (dot(r, r) > len * len * 1.8) { return vec2<f32>(0.0); }
    var cov = aa(length(r * vec2<f32>(1.0, 0.8)) - len * 0.06);
    var lit = 0.0;
    for (var i = 0; i < 14; i++) {
        let k = f32(i);
        let th = (k - 6.5) * 0.265 + sign(k - 6.5) * 0.16 + 0.09 * sin(k * 5.1) + sway * (0.6 + 0.5 * sin(k * 2.3));
        let far = len * (0.86 + 0.18 * sin(k * 7.7));
        let vx = sin(th) * far;
        let vy = -cos(th) * far * 1.05;
        let g = far * (0.70 + 0.20 * sin(k * 3.1));
        // the nearest place on the frond: a guess on its chord, then two steps along the curve
        let v0 = vec2<f32>(vx, vy);
        let ch = vec2<f32>(vx, vy + g);
        var s = clamp(dot(r, ch) / dot(ch, ch), 0.0, 1.0);
        for (var m = 0; m < 2; m++) {
            let tg = vec2<f32>(vx, vy + 2.0 * g * s);
            s = clamp(s + dot(r - v0 * s - vec2<f32>(0.0, g * s * s), tg) / dot(tg, tg), 0.0, 1.0);
        }
        let away = r - v0 * s - vec2<f32>(0.0, g * s * s);
        let tn = vec2<f32>(vx, vy + 2.0 * g * s);
        let dd = length(away) * sign((tn.x * away.y - tn.y * away.x) * vx);
        let reach = far * 0.30 * pow(s, 0.4) * (1.0 - s * s * 0.93) * select(0.08 + 0.02 * leaves, 1.0, dd > 0.0);
        let t = abs(dd) / max(reach, 0.1);
        if (t > 1.2) { continue; }
        let arc = far * 1.05 / leaves;
        let comb = abs(fract(s * leaves - t * 0.8) - 0.5) * arc;
        let leaf = aa(comb - arc * 0.5 * (1.12 - t * t)) * aa((t - 1.0) * reach);
        let spine = aa(abs(dd) - mix(len * 0.022, 0.4, s));
        cov = max(cov, max(leaf, spine));
        // the sun is behind: it burns along the backs of the fronds that lean to it and through their tips
        let to_sun = smoothstep(-0.3, 0.7, vx / far * sun);
        lit = max(lit, (aa(abs(dd + 0.3) - 0.45) * (1.0 - 0.5 * s) + 0.42 * leaf * t * s) * (0.35 + 0.65 * to_sun));
    }
    return vec2<f32>(cov, lit);
}

// --- the floor: how much of a pixel `fp` cells wide the lines at the whole numbers, `w` cells wide, cover
fn lines(x: f32, w: f32, fp: f32) -> f32 {
    let a = x - fp * 0.5 + w * 0.5;
    let b = a + fp;
    let ia = floor(a) * w + min(fract(a), w);
    let ib = floor(b) * w + min(fract(b), w);
    return clamp((ib - ia) / fp, 0.0, 1.0);
}

// --- a press: the surge at q (its light, and how far it pushes the picture), and the key's own flash
struct Surge { e: f32, push: vec2<f32>, frame: vec3<f32>, floor: f32 }
fn surge(q: vec2<f32>, o: vec2<f32>) -> Surge {
    var s: Surge;
    for (var k = 0; k < 4; k++) {
        let b = f.aux[k];
        let age = f.time - b.z;
        if (b.w < 0.5 || age < 0.0 || age > 3.2) { continue; }
        let at = to_view(b.xy) - o;
        // the floor lies flat: across it the ring is an ellipse
        let flat = vec2<f32>(1.0, 1.9);
        let d = select(q, q * flat, q.y > 0.0) - select(at, at * flat, at.y > 0.0);
        let r = max(length(d), 0.01);
        let front = 34.0 + 240.0 * (1.0 - exp(-age * 0.95));
        let x = r - front;
        let fade = exp(-front / 150.0) * 1.55 * (1.0 - smoothstep(1.4, 3.0, age)) * smoothstep(0.0, 0.08, age);
        let ring = select(exp(-x * x / 60.0), 0.55 * exp(x / 70.0) + 0.45 * exp(x / 14.0), x < 0.0);
        s.e += ring * fade;
        s.push += d / r * exp(-x * x / 260.0) * fade * 7.0 * sin(clamp(x / 16.0, -3.14, 3.14));
        // the window's own frame: strikes, stutters once like a tube, holds, cools
        let c = abs(q - at) - vec2<f32>(37.0, 35.0) + 9.0;
        let bd = abs(length(max(c, vec2<f32>(0.0))) + min(max(c.x, c.y), 0.0) - 9.0);
        let strike = smoothstep(0.0, 0.04, age) * (1.0 - 0.75 * smoothstep(0.07, 0.10, age) * (1.0 - smoothstep(0.13, 0.17, age)));
        let hold = strike * (exp(-age * 1.5) + 0.35 * exp(-max(age - 0.2, 0.0) * 0.9)) * (1.0 - smoothstep(2.2, 3.1, age));
        // white-blue when it strikes, pink as it cools
        let gas = mix(vec3<f32>(0.55, 0.95, 1.0), vec3<f32>(1.0, 0.24, 0.66), smoothstep(0.15, 0.9, age));
        s.frame += (gas * (0.6 * aa(bd - 1.3) + 0.55 * exp(-bd / 5.5)) + vec3<f32>(0.75) * aa(bd - 0.4) * hold) * hold;
        s.floor += exp(-r / 60.0) * hold;
    }
    return s;
}

fn scene(p: vec2<f32>, q0: vec2<f32>, half_w: f32, high: f32, calm: f32, s: Surge) -> vec3<f32> {
    let q = q0 + s.push;
    let h = -q.y;
    var col = vec3<f32>(0.0);
    let sd = length(q - SUN) - SUN_R;
    let warm = exp(-max(sd, 0.0) / 46.0);
    if (h > 0.0) {
        // the sky
        col = mix(vec3<f32>(0.52, 0.07, 0.40), vec3<f32>(0.20, 0.045, 0.36), smoothstep(0.0, 95.0, h));
        col = mix(col, vec3<f32>(0.075, 0.045, 0.235), smoothstep(70.0, 240.0, h));
        col += vec3<f32>(1.0, 0.26, 0.42) * warm * 0.42;
        // the sun's rays through gaps in clouds below the horizon: broad, slow, two sheets against each other
        let sv = q - SUN;
        let an = atan2(sv.x, -sv.y);
        let ray = drift(vec2<f32>(an * 5.0 + 64.0 * cyc(160.0), 2.0)) * 0.6 + drift(vec2<f32>(an * 9.0 - 64.0 * cyc(115.0) + 40.0, 5.0)) * 0.4;
        let shaft = mix(0.4, smoothstep(0.38, 0.72, ray), smoothstep(-6.0, 10.0, sd)) * exp(-max(sd, 0.0) / 210.0);
        col += mix(vec3<f32>(0.34, 0.12, 0.62), vec3<f32>(1.0, 0.24, 0.46), warm) * shaft * 0.44 * mix(1.0, 0.45, calm);
        // stars: one to a cell, small; the few big ones carry a cross
        let cell = floor(q / 11.0);
        let sh = hash(cell + 91.0);
        let so = q - (cell + 0.2 + 0.6 * vec2<f32>(hash(cell + 7.0), hash(cell + 17.0))) * 11.0;
        let big = step(0.93, sh);
        let tw = 0.55 + 0.45 * sin(TAU * (cyc(3.0 + floor(sh * 57.0) % 5.0) + sh * 9.0));
        var star = step(0.55, sh) * exp(-dot(so, so) * 1.5) * (0.35 + 0.65 * tw);
        star += big * tw * (exp(-dot(so, so) * 0.8) * 1.3 + 0.55 * exp(-abs(so.x) * 1.9 - abs(so.y) * 0.42) + 0.55 * exp(-abs(so.y) * 1.9 - abs(so.x) * 0.42));
        col += mix(vec3<f32>(0.72, 0.82, 1.0), vec3<f32>(1.0, 0.72, 0.86), hash(cell + 3.0)) * star * smoothstep(70.0, 170.0, h) * (1.0 - warm * 0.7) * (1.0 - 0.9 * calm) * (1.0 + 2.5 * s.e);
        // the sun
        let v = (q.y - SUN.y + SUN_R) / (2.0 * SUN_R);
        let disc = aa(sd);
        if (sd < 1.0) {
            var c = sun_colour(v) * (0.80 + 0.35 * exp(sd / 16.0));
            c += vec3<f32>(1.0, 0.66, 0.36) * exp(sd / 2.2) * 0.45;
            let gaps = 1.0 - sun_bars(q.y + 1.5 * s.push.x);
            c = mix(c, col * 0.55 + vec3<f32>(0.05, 0.0, 0.10), gaps * mix(1.0, 0.55, calm));
            col = mix(col, c, disc);
        }
        col += mix(vec3<f32>(1.0, 0.62, 0.35), PINK, smoothstep(0.05, 0.5, v)) * exp(-abs(sd) / 3.2) * 0.42 * (0.85 + 0.15 * wave(5.0, q.x * 0.004));
        // two sheets of haze at their own speeds, lit from the sun's side
        let ha = drift(vec2<f32>(q.x * 0.0125 + 64.0 * cyc(420.0), q.y * 0.060));
        let hb = drift(vec2<f32>(q.x * 0.027 + 64.0 * cyc(233.0), q.y * 0.115 + 9.0));
        let hu = drift(vec2<f32>(q.x * 0.0125 + 64.0 * cyc(420.0), q.y * 0.060 + 0.22));
        let cl = smoothstep(0.50, 0.86, ha * 0.68 + hb * 0.34);
        let cu = smoothstep(0.50, 0.86, hu * 0.68 + hb * 0.34);
        let hz = mix(vec3<f32>(0.16, 0.06, 0.32), vec3<f32>(0.62, 0.12, 0.42), warm);
        col = mix(col, hz, cl * mix(0.55, 0.62, warm));
        col += mix(vec3<f32>(0.42, 0.16, 0.62), vec3<f32>(1.0, 0.42, 0.40), warm) * clamp(cl - cu, 0.0, 1.0) * 0.62;
        // a comet, now and then
        let tc = cyc(17.0) * 17.0 / 3.2;
        if (tc < 1.0) {
            let n = floor(cyc(544.0) * 32.0);
            let side = select(-1.0, 1.0, hash(vec2<f32>(n, 5.0)) > 0.5);
            let dir = normalize(vec2<f32>(side, 0.13 + 0.12 * hash(vec2<f32>(n, 6.0))));
            let c0 = vec2<f32>(-side * half_w * 1.05, -high + 5.0 + 10.0 * hash(vec2<f32>(n, 7.0)));
            let e = q - c0 - dir * tc * half_w * 2.3;
            let al = -dot(e, dir);
            let ac = abs(dot(e, vec2<f32>(-dir.y, dir.x)));
            let tail = select(0.0, exp(-al / 34.0) * exp(-ac * ac / (0.5 + al * 0.05)), al > 0.0);
            col += vec3<f32>(0.75, 0.90, 1.0) * (tail * 0.8 + 1.4 * exp(-dot(e, e) * 0.5)) * sin(tc * 3.14159);
        }
        // the far range, deep in the haze
        let fx = q.x / 19.0;
        let fi = floor(fx);
        let f0 = far_height(fi);
        let f1 = far_height(fi + 1.0);
        let ft = mix(f0, f1, fx - fi);
        let sk = floor(fx + (ft - h) * 0.030 * (hash(vec2<f32>(fi, 8.0)) - 0.5));
        let fs = (far_height(sk + 1.0) - far_height(sk)) / 19.0 * -sign(q.x);
        let fd = (h - ft) * 0.85;
        var fc = mix(vec3<f32>(0.34, 0.06, 0.36), vec3<f32>(0.15, 0.04, 0.30), smoothstep(0.0, 60.0, h));
        fc += vec3<f32>(0.55, 0.12, 0.26) * max(-fs, 0.0) * 0.60 * exp(-max(ft - h, 0.0) / 20.0) + vec3<f32>(1.0, 0.45, 0.45) * exp(-abs(fd + 0.5) * 1.1) * 0.55;
        col = mix(col, fc, aa(fd));
        // air between the ranges
        col = mix(col, vec3<f32>(0.62, 0.10, 0.42), 0.55 * exp(-h / 26.0));
        // the near range
        let m = mountains(q);
        let run1 = pow(0.5 + 0.5 * sin(TAU * (cyc(4.0) - abs(q.x) * 0.0105 - h * 0.007)), 3.0);
        let run2 = pow(0.5 + 0.5 * sin(TAU * (cyc(7.0) + abs(q.x) * 0.0075 - h * 0.013)), 2.0);
        let live = (0.30 + 1.25 * run1 + 0.65 * run2) * mix(1.0, 0.5, calm);
        var mc = m.col + mix(PINK, vec3<f32>(0.55, 0.25, 1.0), clamp(h / 100.0, 0.0, 1.0)) * m.wire * 0.62 * (live + 2.6 * s.e);
        mc += mix(CYAN, vec3<f32>(1.0, 0.55, 0.50), warm * 0.55) * m.ridge * (0.72 + 0.3 * live + s.e);
        mc = mix(mc, vec3<f32>(0.42, 0.06, 0.42), 0.38 * exp(-h / 18.0));
        col = mix(col, mc, m.on);
        col += CYAN * exp(-max(m.over, 0.0) / 4.0) * (1.0 - m.on) * 0.13 * (0.6 + live);
    } else {
        // the floor: polished, dark; the sun's reflection lies in it, broken by the stripes
        let y = max(q.y, 0.35);
        let still = 1.0 - 0.6 * calm;
        let up = half_w < 200.0;                    // upright the floor is twice as deep: finer cells
        let deep = select(116.0, 270.0, up);
        let fp = 1.0 / (select(0.80, 0.52, up) * y);
        let gx = q.x * fp;
        let gz = deep / y;
        let fz = deep / (y * y);
        let far = exp(-y / 24.0);
        col = mix(vec3<f32>(0.092, 0.034, 0.205), vec3<f32>(0.25, 0.03, 0.28), far);
        let rough = drift(vec2<f32>(q.x * 0.02 + 64.0 * cyc(97.0), gz * 1.4)) - 0.5;
        let ry = -y * 1.35;
        let rd = length(vec2<f32>(q.x + rough * 22.0, ry) - SUN) - SUN_R;
        let rv = (ry - SUN.y + SUN_R) / (2.0 * SUN_R);
        col += sun_colour(rv) * smoothstep(9.0, -14.0, rd) * mix(0.35, 1.0, sun_bars(ry)) * (0.13 * smoothstep(110.0, 50.0, y) + 0.32 * far) * still;
        // the grid, its light spilling on the floor beside it
        let gr = gz + 7.0 * cyc(8.0);
        let fx1 = fp * length(vec2<f32>(1.0, q.x / y));
        let wx = 0.035 + min(fx1 * 0.6, 0.09);
        let lx = mix(lines(gx, wx, fx1), wx, smoothstep(0.12, 0.34, fx1));
        let wz = 0.035 + min(fz * 0.45, 0.10);
        let lz = mix(lines(gr, wz, fz), wz, smoothstep(0.14, 0.34, fz));
        let nx = abs(fract(gx + 0.5) - 0.5);
        let nz = abs(fract(gr + 0.5) - 0.5);
        let open = smoothstep(0.42, 0.10, fz);
        let spill = 0.22 * exp(-nx * 7.0) * smoothstep(0.5, 0.12, fx1) + 0.22 * exp(-nz * 7.0) * open;
        // light running down the lines, towards you
        let lane = hash(vec2<f32>(floor(gx + 0.5), 61.0));
        let pulse = pow(0.5 + 0.5 * sin(TAU * (gz * 0.11 + 3.0 * cyc(8.0) + lane)), 6.0);
        let neon = mix(CYAN, vec3<f32>(1.0, 0.24, 0.78), smoothstep(0.10, 0.75, far));
        col += neon * (max(lx * (0.62 + 0.75 * pulse), lz * mix(0.55, 0.85, open)) + spill) * (0.95 + 1.8 * s.e) * (1.0 - 0.90 * calm);
        col += CYAN * s.floor * 0.12;
        // the horizon's burning line
        col += vec3<f32>(1.0, 0.36, 0.62) * (exp(-y / 1.1) * 0.8 + 0.22 * exp(-y / 6.0));
    }
    // cars on the road along the horizon: lamps, their beam, a red thread behind, both again in the floor
    if (abs(q.y - 2.0) < 14.0) {
        for (var k = 0; k < 2; k++) {
            let dir = select(-1.0, 1.0, k == 0);
            let trip = select(cyc(19.0), cyc(13.0), k == 0);
            let x = (q.x - dir * (trip * 2.0 - 1.0) * (half_w + 90.0)) * dir / 1.45;
            let yy = (q.y - 3.4) / 1.45;
            let body = min(max(abs(x) - 7.0, abs(yy + 1.2) - 1.3), max(abs(x + 1.0) - 3.4 + (-yy - 2.0) * 0.6, abs(yy + 3.2) - 1.2));
            col = mix(col, vec3<f32>(0.03, 0.01, 0.06), aa(body));
            let ay = abs(yy + 1.2);
            let beam = select(0.0, exp(-(x - 7.0) / 20.0) * exp(-ay * ay / (1.0 + (x - 7.0) * 0.16)), x > 7.0);
            let thread = select(0.0, exp((x + 7.0) / 34.0) * exp(-ay * ay * 0.8), x < -7.0);
            let mirror = exp(-abs(yy - 4.5) / 2.6) * 0.35;
            let lamp = exp(-dot(vec2<f32>(x - 7.5, ay), vec2<f32>(x - 7.5, ay)) / 3.5);
            let tail = exp(-dot(vec2<f32>(x + 7.5, ay), vec2<f32>(x + 7.5, ay)) / 3.0);
            col += vec3<f32>(0.85, 0.95, 1.0) * (beam * 0.7 + lamp * 1.3 + mirror * exp(-abs(x - 9.0) / 5.0));
            col += vec3<f32>(1.0, 0.08, 0.16) * (thread * 0.75 + tail * 1.3 + mirror * exp(-abs(x + 9.0) / 5.0));
        }
    }
    // two small palms on the far edge of the floor, black before the sun
    let sx = select(-1.0, 1.0, q.x > 0.0);
    let ft2 = vec2<f32>(sx * 66.0, 5.0);
    let fc2 = vec2<f32>(sx * 69.0, select(-89.0, -81.0, sx > 0.0));
    let fr = crown(q, fc2, 27.0, 7.0, 0.07 * wave(5.0, sx * 0.2) + 0.03 * wave(3.0, 0.1) + 0.03 * s.push.x, -sx);
    let k2 = clamp((q.y - fc2.y) / (ft2.y - fc2.y), 0.0, 1.0);
    let tx2 = mix(fc2.x, ft2.x, k2) + sx * 5.0 * sin(k2 * 3.14159);
    let trunk2 = aa(abs(q.x - tx2) - mix(0.9, 1.7, k2)) * step(fc2.y, q.y) * step(q.y, ft2.y);
    col = mix(col, vec3<f32>(0.055, 0.012, 0.085) + vec3<f32>(0.75, 0.16, 0.26) * fr.y * 0.4, max(fr.x, trunk2));
    // the near palms: trunks down the outer strips, crowns in the top corners
    let nc = vec2<f32>(sx * (half_w - 13.0), select(-high + 40.0, -high + 33.0, sx > 0.0));
    let nr = crown(q, nc, 62.0, 13.0, 0.085 * wave(5.0, sx * 0.25) + 0.045 * wave(3.0, sx * 0.1) + 0.02 * s.push.x, -sx);
    let k3 = (q.y - nc.y) / (high + 60.0);
    let tx3 = nc.x + sx * (9.0 * k3 - 12.0 * sin(clamp(k3, 0.0, 1.0) * 3.14159) * 0.6);
    let wd = mix(2.6, 5.0, clamp(k3 * 1.2, 0.0, 1.0));
    let tn = (q.x - tx3) / wd;
    let ring = fract((q.y + tn * tn * 2.0) / 6.5);
    let trunk3 = aa((abs(tn) - 1.0) * wd) * step(nc.y, q.y);
    let lit = max(-tn * sx, 0.0);
    var bark = vec3<f32>(0.050, 0.018, 0.085) * (0.6 + 0.8 * ring);
    bark += vec3<f32>(1.0, 0.30, 0.42) * smoothstep(0.35, 1.0, lit) * (0.35 + 0.5 * ring) * 0.95;
    bark += CYAN * smoothstep(0.2, 1.0, tn * sx) * 0.22 * smoothstep(-90.0, 60.0, q.y) * (0.6 + 0.6 * ring);
    col = mix(col, bark, trunk3);
    col = mix(col, vec3<f32>(0.030, 0.012, 0.070) + vec3<f32>(1.0, 0.27, 0.46) * nr.y * (1.0 + 0.6 * s.e) * (1.0 - 0.6 * calm), nr.x * (1.0 - 0.45 * calm));
    return col;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let p = vec2<f32>(id.xy) + 0.5;
    let base = px(i32(id.x), i32(id.y)).rgb;
    let o = origin();
    let q = to_view(p) - o;
    let calm = icon_place(p) * filled(p);
    let s = surge(q, o);
    var c = scene(p, q, o.x, o.y, calm, s);
    c += mix(CYAN, vec3<f32>(0.85, 0.35, 1.0), 0.35) * s.e * 0.22;
    // the bright things keep their hue where they would burn out
    c = select(c, 1.0 - exp(-(c - 0.62) / 0.38) * 0.38, c > vec3<f32>(0.62));
    // behind an icon the light goes down, evenly, and what moves loses its edge
    let lu = max(luma(c), 0.001);
    let low = min(lu, 0.05 + 0.42 * (1.0 - exp(-lu * 0.95)));
    let deep = mix(c / lu, vec3<f32>(2.25, 0.34, 1.05), 0.85 * smoothstep(0.22, 0.60, lu));
    c = mix(c, deep * low, calm);
    c += s.frame;
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    put(id.xy, mix(base, c, clamp(f.strength / 0.6 * 0.97, 0.0, 1.0) * (1.0 - keep_bg(base))));
}

@compute @workgroup_size(16, 16)
fn over(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let p = vec2<f32>(id.xy) + 0.5;
    var c = px(i32(id.x), i32(id.y)).rgb;
    for (var i = 0; i < 4; i++) {
        let b = f.aux[i];
        let age = f.time - b.z;
        if (b.w < 0.5 || age < 0.0 || age > 0.8) { continue; }
        // the tear: a few slices of the picture slip sideways as the surge goes by, their colours apart
        let d = p - b.xy;
        if (max(abs(d.x) - 40.0, abs(d.y) - 38.0) < 0.0) { continue; }
        let x = length(d) - 34.0 - 240.0 * (1.0 - exp(-age * 0.95));
        let near = exp(-x * x / 900.0) * (1.0 - smoothstep(0.35, 0.8, age));
        if (near < 0.03) { continue; }
        let v = dot(p, f.down);
        let slice = floor(v / 7.0);
        let tick = floor(age * 14.0);
        let on = step(0.62, hash(vec2<f32>(slice + 300.0, tick + 3.0)));
        let slip = (hash(vec2<f32>(slice + 300.0, tick + 50.0)) - 0.5) * 13.0 * near * on;
        let side = vec2<f32>(f.down.y, -f.down.x);
        let s = p + side * slip;
        let sp = side * 2.4 * near;
        c = vec3<f32>(px_smooth(s + sp).r, px_smooth(s).g, px_smooth(s - sp).b);
    }
    put(id.xy, c);
}
