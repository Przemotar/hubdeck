// The balance of the watch on the keys, seen on the round dial: 240 px round (240,136), always upright.
// Planes, far to near: the turned sink, the great arbor's steel wheel, escape wheel and fork, the balance and
// its spring, the cock with the regulator, the gong. Metals, lamp and beat are those of the keys' scene.
const TAU: f32 = 6.2831853;
const L2: vec2<f32> = vec2<f32>(-0.6, -0.8);          // towards the lamp
const AXIS: vec2<f32> = vec2<f32>(0.375, 0.927);      // from the escape wheel to the balance, as on the keys
const ES: f32 = 1.42;                                 // the escapement's size against the keys'
const SWING: f32 = 0.960;                             // 55 degrees, a small swing: at 20 pictures a second the true 265 was a still, blurred ring; at the two ends the 18 screws stand half a step apart
const SHUT: f32 = 0.022;                              // the shutter at speed: less than the gap between two pictures, so the arms and screws stay readable
const CD: vec2<f32> = vec2<f32>(0.5, 0.8660254);      // the cock's direction, from the axis to its foot

fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn soft(d: f32, w: f32) -> f32 { return 1.0 - smoothstep(-w, w, d); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
fn taper(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ta: f32, tb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ta, tb, h);
}
fn fan(er: vec2<f32>, k: f32) -> f32 { return pow(abs(dot(er, L2)), k); }
fn brass(l: f32) -> vec3<f32> {
    let s = clamp(l, 0.0, 1.4);
    return mix(mix(vec3<f32>(0.075, 0.048, 0.042), vec3<f32>(0.60, 0.44, 0.25), smoothstep(0.0, 0.66, s)), vec3<f32>(1.0, 0.91, 0.72), smoothstep(0.55, 1.25, s));
}
fn steel(l: f32) -> vec3<f32> {
    let s = clamp(l, 0.0, 1.4);
    return mix(mix(vec3<f32>(0.028, 0.034, 0.052), vec3<f32>(0.30, 0.33, 0.38), smoothstep(0.0, 0.7, s)), vec3<f32>(0.93, 0.93, 0.92), smoothstep(0.6, 1.4, s));
}

// --- time: always cut to a whole number of periods before anything is multiplied, so a day changes nothing
fn cut(s: f32) -> f32 { return f.time - s * floor(f.time / s); }

// what a press does here, each the largest of the presses, never their sum: (bigger swing, the ruby's glow)
fn pushed() -> vec2<f32> {
    var e = vec2<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let a = f.aux[k];
        let t = f.time - a.z - 0.45;
        if (a.w > 0.5 && t > 0.0 && t < 6.0) {
            let end = 1.0 - smoothstep(1.2, 2.4, t);
            e = max(e, vec2<f32>(smoothstep(0.0, 0.35, t) * end, smoothstep(0.0, 0.12, t) * exp(-t * 1.1) * end));
        }
    }
    return e;
}
// the light that runs once round the rim, at the angle a
fn runner(a: f32) -> f32 {
    var e = 0.0;
    for (var k = 0; k < 4; k++) {
        let b = f.aux[k];
        let t = f.time - b.z - 0.45;
        if (b.w > 0.5 && t > 0.0 && t < 2.0) {
            let back = fract((2.1 + t * 5.2 - a) / TAU) * TAU;         // how far behind the front
            let tail = exp(-back * 2.4) * smoothstep(0.0, 0.22, back);
            let been = 1.0 - smoothstep(t * 5.2, t * 5.2 + 0.4, back);
            e = max(e, 1.3 * tail * been * smoothstep(0.0, 0.15, t) * (1.0 - smoothstep(0.9, 1.6, t)));
        }
    }
    return e;
}

// how much of the shutter's time a row of bars (one every `per`, half width hw) covers the place a, while the
// row moves from s to e in each of four short steps; `px` is a pixel in the same unit
fn bars(a: f32, per: f32, hw: f32, s: vec4<f32>, e: vec4<f32>, px1: f32) -> f32 {
    let m = (s + e) * 0.5;
    let h = max(abs(e - s), vec4<f32>(px1)) * 0.5;
    let u0 = (a - m - h + hw) / per;
    let u1 = (a - m + h + hw) / per;
    let w = vec4<f32>(2.0 * hw);
    let i0 = floor(u0) * w + min(fract(u0) * per, w);
    let i1 = floor(u1) * w + min(fract(u1) * per, w);
    return clamp(dot((i1 - i0) / (2.0 * h), vec4<f32>(0.25)), 0.0, 1.0);
}

struct Gear { d: f32, n: vec2<f32>, r: f32 }
fn gear(q: vec2<f32>, n: f32, ph: f32, m: f32) -> Gear {
    var g: Gear;
    let r = max(length(q), 0.001);
    let er = q / r;
    let et = vec2<f32>(-er.y, er.x);
    let rp = n * m * 0.5;
    let rr = rp - 1.2 * m;
    let ra = rp + 0.95 * m;
    let x = (fract(atan2(q.y, q.x) * n / TAU - ph + 0.5) - 0.5) * TAU / n * r;
    let t = clamp((r - rr) / (ra - rr), 0.0, 1.0);
    let df = abs(x) - m * mix(0.95, 0.30, t * sqrt(t));
    let dt = max(df, r - ra);
    let d1 = r - rr;
    g.d = smin(d1, dt, 0.8);
    g.n = er;
    if (dt < d1 && df > r - ra) { g.n = et * sign(x) * 0.9 + er * 0.43; }
    g.r = r;
    return g;
}
// a ruby in a gold setting
fn jewel(below: vec3<f32>, o: vec2<f32>, r: f32, e: f32) -> vec3<f32> {
    let l = max(length(o), 0.01);
    let n = o / l;
    let ro = r * 1.75;
    var c = below * (1.0 - 0.55 * soft(length(o - vec2<f32>(1.5, 2.0)) - ro, 2.0));
    let g = (l - r * 1.35) / (r * 0.4);
    c = mix(c, brass(0.55 + 0.65 * g * dot(n, L2) - 0.2 * g * g), aa(l - ro));
    let t = clamp(0.5 - 0.5 * dot(o, L2) / r, 0.0, 1.0);
    var s = mix(vec3<f32>(0.22, 0.005, 0.035), vec3<f32>(0.86, 0.06, 0.16), t * t * (0.4 + 0.6 * l / r));
    s += vec3<f32>(1.0, 0.75, 0.75) * exp(-dot(o - L2 * r * 0.55, o - L2 * r * 0.55) / (r * r * 0.035)) * 0.8;
    s = mix(s, vec3<f32>(0.03, 0.01, 0.02), aa(l - r * 0.30));
    s = mix(s, vec3<f32>(0.75, 0.75, 0.78), aa(length(o - L2 * 0.3) - r * 0.13));
    s *= 1.0 + 0.8 * min(e, 1.0);
    c += vec3<f32>(0.85, 0.08, 0.16) * e * 0.55 * exp(-max(l - r, 0.0) / (r * 0.9));
    return mix(c, s, aa(l - r));
}
// a blued screw in its sink
fn screw(below: vec3<f32>, o: vec2<f32>, k: f32, r: f32) -> vec3<f32> {
    let l = max(length(o), 0.01);
    let n = o / l;
    let c = mix(below, below * 0.35 + vec3<f32>(0.5, 0.48, 0.45) * max(-dot(n, L2), 0.0) * 0.8, aa(l - r - 1.6));
    let f1 = fan(n, 4.0);
    var s = mix(vec3<f32>(0.035, 0.07, 0.24), vec3<f32>(0.24, 0.42, 0.95), 0.15 + 0.55 * f1 + 0.3 * dot(n, L2) * smoothstep(r - 2.0, r - 0.5, l));
    let a = k * 2.4 + 0.5;
    s = mix(s, vec3<f32>(0.01, 0.015, 0.05), aa(abs(dot(o, vec2<f32>(sin(a), -cos(a)))) - 0.75));
    return mix(c, s, aa(l - r));
}

// 1 where the content stands
fn middle(q: vec2<f32>) -> f32 {
    let b = abs(q - vec2<f32>(0.0, 2.0)) - vec2<f32>(76.0, 58.0) + 46.0;
    return soft(length(max(b, vec2<f32>(0.0))) + min(max(b.x, b.y), 0.0) - 46.0, 11.0);
}

// --- the plate: a deep sink turned on the lathe, frosted gilding dark with age, its lip at the edge
fn plate(q: vec2<f32>, r: f32, n: vec2<f32>) -> vec3<f32> {
    var l = 0.07 + 0.22 * fan(n, 12.0) + 0.09 * pow(abs(dot(n, vec2<f32>(0.94, -0.34))), 14.0);
    l *= 0.86 + 0.28 * vnoise(vec2<f32>(r * 1.3, 4.0));
    l *= 1.0 - 0.62 * smoothstep(94.0, 98.0, r);
    l = mix(0.27 + 0.10 * dot(n, L2), l, aa(r - 109.0));
    l += 0.42 * dot(n, L2) * (exp(-pow((r - 110.4) / 0.6, 2.0)) - exp(-pow((r - 109.0) / 0.8, 2.0)));
    l += 0.12 * dot(n, L2) * -(exp(-pow((r - 79.0) / 0.9, 2.0)) + exp(-pow((r - 52.0) / 1.1, 2.0)));
    return mix(vec3<f32>(0.030, 0.026, 0.032), vec3<f32>(0.62, 0.49, 0.33), clamp(l * 1.30 - 0.03, 0.0, 1.0));
}

// --- escape wheel, fork and the steel wheel on the great arbor: the keys' own, ES times as large
fn escapement(below: vec3<f32>, q: vec2<f32>, x: f32, e: f32) -> vec3<f32> {
    var c = below;
    let eo = (q + AXIS * 54.0 * ES) / ES;
    if (dot(eo, eo) > 4200.0) { return c; }
    let uo = eo + vec2<f32>(-25.0, 26.0);
    let g = gear(uo, 40.0, x * 40.0 / 150.0, 1.5);
    c *= 1.0 - 0.5 * soft(length(uo - vec2<f32>(3.0, 4.0)) - 30.0, 4.0);
    var m = steel(0.13 + 0.30 * fan(uo / g.r, 8.0) + 0.03 * sin(g.r * 1.5));
    m = mix(m, steel(0.30 + 0.24 * dot(g.n, L2)), smoothstep(-4.4, -3.4, g.d));
    m = mix(m, m * 0.5, aa((abs(g.r - 18.0) - 0.6) * ES));
    c = mix(c, m, aa(g.d * ES) * aa(length(q) - 90.0));
    // 15 teeth, two beats a tooth
    let beat = fract(x);
    let snap = smoothstep(0.0, 0.30, beat);
    let par = (floor(x) - 2.0 * floor(floor(x) * 0.5)) * 2.0 - 1.0;
    let er = max(length(eo), 0.01);
    let en = eo / er;
    let a = atan2(eo.y, eo.x) + fract((floor(x) + snap) / 30.0) * TAU;
    let tt = fract(a / TAU * 15.0);
    let sp = er * abs(sin((fract(a / TAU * 3.0 + 0.5) - 0.5) * TAU / 3.0)) - 1.1;
    let body = max(er - 12.2, -max(max(er - 9.8, 3.2 - er), -sp));
    let ed = min(body, max(max(er - 16.6, 11.0 - er), (abs(tt - 0.5 + (er - 12.0) * 0.055) - 0.30 + (er - 12.0) * 0.048) * 5.6));
    c *= 1.0 - 0.5 * soft(length(eo - vec2<f32>(2.5, 3.5)) - 14.0, 4.0);
    c = mix(c, brass(0.55 + 0.35 * fan(en, 6.0) + 0.25 * dot(en, L2)), aa(ed * ES));
    c = jewel(c, eo * ES, 3.6, e);
    // the fork rocks from one ruby pallet to the other
    let ro2 = 0.19 * par * (2.0 * snap - 1.0);
    let fo0 = vec2<f32>(eo.x * AXIS.y - eo.y * AXIS.x, dot(eo, AXIS)) - vec2<f32>(0.0, 23.0);
    let fo = vec2<f32>(fo0.x + ro2 * fo0.y, fo0.y - ro2 * fo0.x);
    let ab = vec2<f32>(abs(fo.x), fo.y);
    var fd = taper(ab, vec2<f32>(0.0), vec2<f32>(9.5, -5.0), 2.6, 1.7);
    fd = min(fd, taper(fo, vec2<f32>(0.0), vec2<f32>(0.0, 15.0), 2.3, 1.2));
    fd = min(fd, taper(ab, vec2<f32>(0.0, 15.0), vec2<f32>(2.8, 18.5), 1.2, 0.8));
    c *= 1.0 - 0.45 * soft(fd - 1.0, 2.5) * step(0.5, fd);
    c = mix(c, steel(0.98 + 0.08 * fd - 0.012 * (fo.x + fo.y)), aa(fd * ES));
    let pd = taper(ab, vec2<f32>(9.8, -5.0), vec2<f32>(8.8, -9.5), 1.7, 1.6);
    return mix(c, vec3<f32>(0.88, 0.10, 0.20), aa(pd * ES));
}

// --- the balance: hairspring, three arms, the gilt rim, 18 timing screws. ts, te: where it was and went in
// each quarter of the shutter
fn balance(below: vec3<f32>, q: vec2<f32>, r: f32, n: vec2<f32>, ts: vec4<f32>, te: vec4<f32>, light: f32) -> vec3<f32> {
    let a = atan2(q.y, q.x);
    let et = vec2<f32>(-n.y, n.x);
    let smear = max(max(abs(te.w - ts.x), abs(te.x - ts.x)), abs(te.w - ts.w));
    let still = 1.0 - smoothstep(0.02, 0.16, smear);
    let ln = dot(n, L2);
    var c = below;
    // its shadow in the sink
    let sr = length(q - vec2<f32>(5.0, 7.0));
    c *= 1.0 - 0.62 * soft(abs(sr - 92.0) - 8.0, 5.0);
    // the hairspring: its inner end turns with the staff, its outer end is held; between them the angle is shared out
    let s = (r - 11.0) / 59.0;
    if (s < 1.02) {
        let k = (1.0 - s) / TAU;
        let dens = (9.0 - te.w / TAU) / 59.0;
        let cv = bars(9.0 * s - (a - 1.0472) / TAU, 1.0, 0.95 * dens, -ts * k, -te * k, dens);
        c = mix(c, vec3<f32>(0.16, 0.27, 0.62) * (0.75 + 0.8 * fan(n, 3.0)), cv * aa(r - 70.5) * aa(11.0 - r));
    }
    // arms
    let arm = bars(a, TAU / 3.0, (2.6 + 3.5 * smoothstep(74.0, 86.0, r) + 2.5 * smoothstep(34.0, 12.0, r)) / r, ts, te, 1.0 / r);
    c = mix(c, brass(0.50 + 0.3 * fan(n, 4.0)), arm * aa(r - 86.0) * (1.0 - 0.45 * middle(q)));
    // what the wheel carries round once a turn, so the eye can follow it when the screws have melted: the lamp
    // in its polish. Averaged over the shutter like the rest
    let sheen = dot(cos(vec4<f32>(a) - (ts + te) * 0.5 - 0.6), vec4<f32>(0.25));
    let gl1 = max(sheen, 0.0) * max(sheen, 0.0);
    // screws: a shank, a head
    let hw = select(4.4 * sqrt(clamp(1.0 - pow(max(r - 102.5, 0.0) / 4.0, 2.0), 0.0, 1.0)), 2.2, r < 99.0);
    if (r > 94.0 && r < 107.0) {
        let per = TAU / 18.0;
        let sc = bars(a, per, hw / r, ts, te, 1.0 / r);
        let u = clamp((fract((a - te.w) / per + 0.5) - 0.5) * per * r / 4.4, -1.0, 1.0);
        let edge = still * smoothstep(0.55, 1.0, abs(u));
        var col = brass(0.42 + 0.14 * ln + 0.30 * fan(n, 7.0) + 0.16 * (1.0 - still) * exp(-pow((r - 102.6) / 1.1, 2.0)) + still * (0.34 * (1.0 - u * u) - 0.20 + 0.42 * u * dot(et, L2)) + 0.42 * gl1 - 0.04 - 0.22 * edge);
        col *= 1.0 - 0.6 * aa(abs(r - 99.2) - 0.7);
        col *= 1.0 - 0.7 * still * aa(abs(u) * 4.4 - 0.7) * smoothstep(103.6, 104.4, r);
        c = mix(c, col, sc);
    }
    // the rim: a steel lamina inside, the gilt one round it, turned flat between polished bevels
    let rd = abs(r - 90.5) - 6.5;
    let far = pow(abs(dot(n, vec2<f32>(0.94, -0.34))), 12.0);
    let turned = vnoise(vec2<f32>(r * 0.95, 9.0)) - 0.5;
    var rc = brass(0.27 + 0.44 * fan(n, 11.0) + 0.09 * ln + 0.12 * far + 0.12 * turned + 0.42 * gl1);
    rc = mix(rc, brass(0.62 + 0.55 * ln), smoothstep(94.6, 95.4, r));
    rc = mix(rc, steel(0.46 - 0.50 * ln + 0.20 * gl1), smoothstep(87.4, 86.6, r));
    rc *= 1.0 - 0.55 * aa(abs(r - 87.2) - 0.4) - 0.40 * aa(abs(r - 94.2) - 0.3);
    let hole = bars(a + TAU / 36.0, TAU / 18.0, 1.5 / r, ts, te, 1.0 / r) * aa(abs(r - 91.0) - 1.5);
    let slit = bars(a + 0.13, TAU / 3.0, 0.9 / r, ts, te, 1.0 / r);
    rc *= 1.0 - 0.75 * max(hole, slit);
    rc += vec3<f32>(1.0, 0.86, 0.62) * light * 0.55;
    return mix(c, rc, aa(rd));
}

// --- the cock, in its own frame: x from the axis to the foot, y to the left
fn cock(w: vec2<f32>) -> f32 {
    var d = smin(taper(w, vec2<f32>(146.0, 0.0), vec2<f32>(92.0, 0.0), 36.0, 20.0), taper(w, vec2<f32>(88.0, 0.0), vec2<f32>(20.0, 0.0), 14.0, 8.0), 22.0);
    d = smin(d, length(w) - 17.0, 12.0);
    return smin(d, length(w - vec2<f32>(93.0, 28.0)) - 14.0, 10.0);
}
fn upper(q: vec2<f32>, below: vec3<f32>, e: f32, beam: f32) -> vec3<f32> {
    var c = below;
    let w = vec2<f32>(dot(q, CD), q.y * CD.x - q.x * CD.y);
    let d = cock(w);
    if (d < 26.0) {
        let so = q - vec2<f32>(7.0, 10.0);
        c *= 1.0 - 0.66 * soft(cock(vec2<f32>(dot(so, CD), so.y * CD.x - so.x * CD.y)), 7.0);
        let wo = q - vec2<f32>(0.0, 4.0);
        c = mix(c, steel(0.12) * vec3<f32>(0.9, 0.95, 1.1), aa(cock(vec2<f32>(dot(wo, CD), wo.y * CD.x - wo.x * CD.y))));
        let nl = vec2<f32>(cock(w + vec2<f32>(0.7, 0.0)) - d, cock(w + vec2<f32>(0.0, 0.7)) - d) / 0.7;
        let nn = vec2<f32>(nl.x * CD.x - nl.y * CD.y, nl.x * CD.y + nl.y * CD.x);
        let u = fract(dot(q, vec2<f32>(0.80, 0.60)) / 13.0);
        let tr = u * smoothstep(1.0, 0.86, u);
        let sheen = exp(-pow(abs(dot(q - vec2<f32>(20.0, 88.0), vec2<f32>(0.5, 0.866))) / 40.0, 2.0));
        var t = steel(0.38 + 0.24 * tr + 0.16 * sheen) * mix(vec3<f32>(0.96, 0.98, 1.04), vec3<f32>(1.10, 1.0, 0.88), sheen);
        let lb = dot(nn, L2);
        let bv = steel(0.42 + 0.78 * lb) + vec3<f32>(0.02, 0.04, 0.09) * max(-lb, 0.0);
        t = mix(t, t * 0.6, soft(abs(d + 3.4) - 0.3, 0.6) * 0.7);
        let gleam = 0.5 + 0.5 * cos(TAU * (dot(q, vec2<f32>(0.35, 0.94)) / 52.0 - beam));
        t = mix(t, bv * (0.66 + 1.0 * gleam * gleam * gleam), aa(-(d + 2.9)));
        c = mix(c, t, aa(d));
    }
    // the regulator: a ring round the jewel, its tail over the scale, its arm with the two pins on the last coil
    let wr = max(length(w), 0.01);
    let wa = atan2(w.y, w.x);
    let mk = abs(fract(wa / 0.044 + 0.5) - 0.5) * 0.044 * wr;
    c = mix(c, vec3<f32>(0.03, 0.03, 0.045), aa(mk - 0.6) * aa(abs(wr - 90.5) - 2.4 - 1.2 * step(abs(wa), 0.026)) * aa((abs(wa) - 0.135) * 90.0));
    let tip = vec2<f32>(86.0, 3.5);
    let pin = vec2<f32>(63.0, -31.0);
    var rg = abs(wr - 13.5) - 3.0;
    rg = min(rg, taper(w, vec2<f32>(15.0, 0.5), tip, 4.0, 0.9));
    rg = min(rg, taper(w, vec2<f32>(14.0, -7.0), pin, 2.6, 2.6));
    c *= 1.0 - 0.5 * soft(rg - 1.5, 2.5) * step(0.0, rg);
    c = mix(c, steel(1.05 + 0.22 * rg), aa(rg));
    c = mix(c, brass(0.9), aa(length(w - pin) - 1.4));
    c = mix(c, jewel(c, q, 6.0, e), 0.42);
    let jp = w - vec2<f32>(93.0, 28.0);
    c = screw(c, vec2<f32>(q.x - 61.0, q.y - 86.0), 1.0, 5.0);
    return jewel(c, vec2<f32>(jp.x * CD.x - jp.y * CD.y, jp.x * CD.y + jp.y * CD.x), 7.0, e);
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let q = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    let r = max(length(q), 0.01);
    if (r > 122.0) { put(id.xy, vec3<f32>(0.0)); return; }
    let n = q / r;
    let a = atan2(q.y, q.x);
    let e = pushed();
    let t4 = cut(4.0);

    // the swing: five moments of the shutter. Same beat and same zero as the balance on the keys
    let amp = SWING * (1.0 + 0.20 * e.x);
    let w0 = 3.14159265 * (2.5 * t4 - 0.15);
    // at the turn the wheel stands, and the eye takes it sharp
    let dw = 3.14159265 * 2.5 * 0.25 * mix(0.008, SHUT, smoothstep(0.15, 0.85, abs(cos(w0))));
    let ts = amp * sin(vec4<f32>(w0) + dw * vec4<f32>(-2.0, -1.0, 0.0, 1.0));
    let te = amp * sin(vec4<f32>(w0) + dw * vec4<f32>(-1.0, 0.0, 1.0, 2.0));
    let light = runner(a);

    var c = plate(q, r, n);
    c = escapement(c, q, 2.5 * cut(12.0), e.y);
    c = balance(c, q, r, n, ts, te, light);
    c = upper(q, c, e.y, 0.25 * t4);

    // the gong
    let gd = abs(r - 114.5) - 1.1;
    c = mix(c, c * 0.4, soft(abs(r - 112.0) - 1.0, 2.0) * 0.5);
    c = mix(c, mix(vec3<f32>(0.07, 0.12, 0.30), vec3<f32>(0.42, 0.54, 0.86), clamp(0.16 + 0.44 * fan(n, 6.0) + (r - 114.5) * 0.3 * dot(n, L2), 0.0, 1.0)), aa(gd));
    let gw = 0.5 + 0.5 * cos(TAU * (a / TAU * 5.0 - 0.25 * t4));
    c += vec3<f32>(0.60, 0.70, 0.82) * gw * gw * gw * gw * aa(gd) * 0.45;
    c += vec3<f32>(0.75, 0.85, 1.00) * light * exp(-max(gd, 0.0) * 0.45);

    // the case: steel, a gold tick each minute
    let m60 = (abs(fract(a / TAU * 60.0 + 0.5) - 0.5)) / 60.0 * TAU * r;
    let m5 = 0.7 * step(abs(fract(a / TAU * 12.0 + 0.5) - 0.5), 0.1);
    var rc = steel(0.22 + 0.45 * fan(n, 8.0) + 0.12 * dot(n, L2));
    rc = mix(rc, brass(0.85), aa(m60 - 0.6 - m5) * aa(117.2 - r));
    c = mix(c, rc, aa(116.4 - r));

    // the lamp's pool and the cool window
    let lamp = 1.92 - 0.95 * smoothstep(10.0, 270.0, length(q - vec2<f32>(-80.0, -90.0)));
    c = c * lamp * mix(vec3<f32>(1.07, 1.0, 0.90), vec3<f32>(0.98, 1.08, 1.30), smoothstep(-50.0, 130.0, q.x * 0.8 + q.y * 0.2));
    c = c + vec3<f32>(0.020, 0.018, 0.016) * (lamp - 0.7);
    c = select(c, 1.0 - exp(-(c - 0.6) / 0.4) * 0.4, c > vec3<f32>(0.6));
    // calm under the content: the bright things bow their heads, hues stay
    let calm = middle(q);
    let lu = max(luma(c), 0.001);
    let low = min(lu, 0.20 + (max(lu, 0.20) - 0.20) * 0.14);
    c = mix(c, mix(c, vec3<f32>(lu), 0.22) * mix(low, 0.074, 0.72) / lu, calm);
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(c, base, keep_bg(base)));
}
