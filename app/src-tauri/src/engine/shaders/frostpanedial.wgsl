// Frost Pane, the dial: the round window of the hut that stands on the keys. There you look out at its lit walls; here
// you have come up to the glass. Inside, out of focus, the hearth burns low and a cat sits on the sill; outside, ice
// ferns grow in from the frame with the moon on one slope and the fire on the other. They grow and draw back very
// slowly. A press breathes on the pane: a golden ring of melt runs out, the ferns shrink to their roots and grow again.
// 240 px round (240,136), always upright; q is measured from the middle, y down.

const TAU: f32 = 6.2831853;
const TO_MOON: vec2<f32> = vec2<f32>(0.62, -0.785);
const HEARTH: vec2<f32> = vec2<f32>(-31.0, 74.0);

fn upto(n: i32) -> i32 { return min(n, i32(f.size.x)); }
fn st(a: f32, b: f32) -> f32 { return select(0.0, 1.0, b >= a); }
fn sq(x: f32) -> f32 { return x * x; }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
fn t0() -> f32 { let s = f.time * select(1.0, f.speed, f.speed > 0.05); return s - 1200.0 * floor(s / 1200.0); }
// a sine of about this period, whole again when the clock is cut at 1200 s
fn osc(t: f32, per: f32, ph: f32) -> f32 { return sin(TAU * (fract(t * round(1200.0 / per) / 1200.0) + ph)); }
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ra, rb, h);
}
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

// the keys' fern, larger: a bowed stem, plumes with a rib and two slopes, edges cut into barbs
// x height 0..1, yz the way the slope leans, w the plume's number
fn fern(q: vec2<f32>, ang: f32, bow: f32, end: f32, wid: f32, s: f32) -> vec4<f32> {
    let r = length(q);
    if (r > end + 1.0 || end < 1.0) { return vec4<f32>(0.0); }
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
    let u = (x - av * (0.60 + 0.022 * av)) / 7.4 + sd * 0.45 + s;
    let j = floor(u);
    let id = hash(vec2<f32>(j + 31.0 * sd, s * 7.0));
    let pb = (u - j - 0.5) * 6.2;
    let l = av * 1.18;
    let reach = wid * min(1.0, 2.2 * k) * (0.45 + 0.55 * smoothstep(1.0, 0.72, k)) * (0.62 + 0.50 * id) + 1.0;
    let kl = 1.0 - l / reach;
    var best = vec4<f32>(0.0);
    if (kl > -0.05) {
        let bd = along * 0.60 + out * 0.80;
        let bo = along * 0.80 - out * 0.60;
        let ap = abs(pb);
        let z = fract((l - ap * 0.9) / 2.9 + id * 3.0);
        let hw = (0.8 + 2.5 * pow(clamp(kl, 0.0, 1.0), 0.7)) * (0.78 + 0.46 * abs(2.0 * z - 1.0));
        let lift = smoothstep(hw + 0.55, hw - 0.55, ap) * (0.34 + 0.22 * (1.0 - ap / hw) + 0.44 * smoothstep(1.3, 0.2, ap)) * smoothstep(-0.05, 0.12, kl);
        best = vec4<f32>(lift, bo * sign(pb) * smoothstep(0.0, 1.0, ap) + bd * 0.35 * (2.0 * z - 1.0), id);
    }
    let w0 = 0.8 + 1.3 * k;
    let h0 = smoothstep(w0 + 0.5, w0 - 0.6, av) * smoothstep(0.0, 0.06, k);
    if (h0 > best.x) { best = vec4<f32>(h0, out * smoothstep(0.1, w0, av), 0.31); }
    return best;
}
// the two ferns of one of the fifteen places round the frame
const PLACES: f32 = 15.0;
fn rim_ice(q: vec2<f32>, i: f32, t: f32, grown: f32) -> vec4<f32> {
    let k = i - PLACES * floor(i / PLACES);
    let h1 = hash(vec2<f32>(k + 3.0, 11.0));
    let h2 = hash(vec2<f32>(k + 3.0, 47.0));
    let h3 = hash(vec2<f32>(k + 3.0, 83.0));
    let a = (i + 0.5 + 0.5 * (h1 - 0.5)) / PLACES * TAU;
    let e = vec2<f32>(cos(a), sin(a));
    // shorter where the numbers reach out to the sides, long above and below
    let room = mix(31.0, 58.0, smoothstep(0.25, 0.75, abs(e.y))) - 9.0 * smoothstep(0.5, 1.0, e.y);
    // and shorter in front of what there is to see: the candles, the lamp, the fire, the cat
    var clear = 1.0;
    for (var j = 0; j < upto(4); j++) {
        let s = select(select(select(vec2<f32>(46.0, 66.0), vec2<f32>(-31.0, 76.0), j == 2), vec2<f32>(62.0, -54.0), j == 1), vec2<f32>(-64.0, -62.0), j == 0);
        let d = e * 92.0 - s;
        clear = min(clear, 1.0 - 0.46 * exp(-dot(d, d) / 700.0));
    }
    let breath = 1.0 + 0.16 * osc(t, 47.0 + 21.0 * h1, h2) + 0.05 * osc(t, 13.0, h3);
    let c = vec2<f32>(-e.x, -e.y);
    let p = vec2<f32>(dot(q - e * 114.0, c), dot(q - e * 114.0, vec2<f32>(-c.y, c.x)));
    var g = fern(p, 0.62 * (h2 - 0.5), 0.017 * (h3 - 0.5), room * clear * (0.62 + 0.55 * h3) * breath * grown, 13.0, h1);
    let o = fern(p, 1.02 * select(-1.0, 1.0, h3 > 0.5) + 0.3 * (h1 - 0.5), 0.010 * select(1.0, -1.0, h3 > 0.5), 31.0 * clear * (0.6 + 0.6 * h2) * breath * grown, 9.0, h2 + 0.3);
    if (o.x > g.x) { g = o; }
    return vec4<f32>(g.x, c * g.y + vec2<f32>(-c.y, c.x) * g.z, g.w);
}

// the cat on the sill, seen from behind the glass against the fire; px from its seat, y up. x its distance, y ear light
fn cat(p: vec2<f32>, tail: f32, turn: f32) -> f32 {
    var d = smin(length((p - vec2<f32>(0.0, 9.5)) * vec2<f32>(0.86, 0.74)) - 8.6, length((p - vec2<f32>(-1.8, 19.0)) * vec2<f32>(1.0, 0.7)) - 5.0, 6.0);
    let h = p - vec2<f32>(-3.2 + turn, 29.5);
    d = smin(d, length(h * vec2<f32>(0.90, 1.05)) - 5.9, 2.0);
    // ears, each a leaning triangle with a round tip
    let e = vec2<f32>(abs(h.x) - 3.5, h.y - 4.2);
    d = min(d, seg(e, vec2<f32>(0.0, 0.0), vec2<f32>(1.1, 4.4), 2.5, 0.25));
    // the tail lies round and its tip beats
    let a = vec2<f32>(7.0, 2.6);
    let b = vec2<f32>(15.5, 2.0);
    let c = vec2<f32>(21.5, 4.6 + 2.6 * tail);
    d = min(d, min(seg(p, a, b, 2.5, 1.9), seg(p, b, c, 1.9, 1.3)));
    return max(d, -p.y - 0.5);
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let q = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    let r = max(length(q), 0.01);
    if (r > 121.5) { put(id.xy, vec3<f32>(0.0)); return; }
    let er = q / r;
    let t = t0();

    // --- the breath on the pane
    var grown = 1.0;
    var melt = 0.0;
    var gold = 0.0;
    var hot = 0.0;
    var wake = 0.0;
    let ang = atan2(q.y, q.x);
    let wob = 9.0 * (vnoise(q * 0.07 + 40.0) - 0.5) + 4.0 * (vnoise(q * 0.21 + 70.0) - 0.5);
    for (var j = 0; j < upto(4); j++) {
        let a = f.aux[j];
        let age = f.time - a.z - 0.10;
        if (a.w < 0.5 || age < 0.0 || age > 4.6) { continue; }
        let rr = 38.0 + 86.0 * (1.0 - exp(-2.3 * age));
        let e = r + wob - rr;
        let m = smoothstep(3.0, -3.0, e) * smoothstep(0.0, 0.12, age);
        let back = smoothstep(1.5, 4.5, age);
        grown = min(grown, mix(1.0, mix(0.40, 1.0, back), smoothstep(0.0, 1.0, smoothstep(0.15, 1.1, age))));
        melt = max(melt, m * (1.0 - back));
        let life = smoothstep(0.0, 0.10, age) * (1.0 - smoothstep(1.3, 2.8, age));
        gold = max(gold, exp(-sq(e / 3.6)) * life * smoothstep(40.0, 62.0, r));
        hot = max(hot, life * exp(-age * 0.5));
        wake = max(wake, smoothstep(0.2, 0.6, age) * (1.0 - smoothstep(3.2, 4.2, age)));
    }

    // --- the ferns: the three places nearest to this angle, four looks inside the pixel
    var ice = vec4<f32>(0.0);
    if (r > 48.0 && r < 116.0) {
        let i0 = floor(ang / TAU * PLACES);
        for (var n = 0; n < upto(12); n++) {
            let o = vec2<f32>(f32(n & 1) - 0.5, f32((n >> 1u) & 1) - 0.5) * 0.5 + vec2<f32>(0.12, -0.12) * (f32((n >> 1u) & 1) * 2.0 - 1.0);
            let g = rim_ice(q + o, i0 + f32(n >> 2u) - 1.0, t, max(grown, 0.02));
            // the higher one hides the lower: kept by weight, so edges stay soft
            let w = max(g.x - ice.x * 0.35, 0.0) * 0.25;
            ice += vec4<f32>(w, g.yz * w, 0.0);
            if (g.x > 0.4) { ice.w = g.w; }
        }
    }
    ice = vec4<f32>(min(ice.x, 1.0), ice.yz / max(ice.x, 0.02), ice.w);

    // --- the room behind the glass, out of focus
    let n1 = vnoise(q * 0.055 + 20.0);
    let n2 = 0.6 * vnoise(vec2<f32>(0.8 * q.x + 0.6 * q.y, 0.8 * q.y - 0.6 * q.x) * 0.13 + 50.0) + 0.4 * vnoise(vec2<f32>(0.5 * q.x - 0.86 * q.y, 0.5 * q.y + 0.86 * q.x) * 0.24 + 80.0);
    let p = q + ice.yz * ice.x * 6.0;
    let fl = 1.0 + 0.10 * osc(t, 2.9, 0.0) * osc(t, 7.3, 0.2) + 0.07 * osc(t, 1.3, 0.1) + 0.05 * osc(t, 0.71, 0.3) + 0.35 * hot;
    let hd = p - HEARTH;
    // the wall: old boards, lit from the hearth
    let board = 0.86 + 0.14 * smoothstep(0.0, 0.22, abs(fract(p.x / 21.0 + 0.3) - 0.5) * 2.0) + 0.10 * (vnoise(vec2<f32>(floor(p.x / 21.0 + 0.3) * 7.0, p.y * 0.02)) - 0.5);
    var c = (vec3<f32>(0.050, 0.026, 0.026) + vec3<f32>(0.40, 0.150, 0.042) * exp(-length(hd * vec2<f32>(0.80, 1.0)) / 48.0) * fl) * board;
    c *= 1.0 - 0.45 * smoothstep(10.0, 5.0, abs(p.y + 84.0 + 0.06 * p.x));
    // the fireplace: a stone arch, a mantel, the fire in it
    let st1 = vnoise(p * vec2<f32>(0.16, 0.24) + 7.0);
    let arch = max(abs(hd.x) - 21.0, length(vec2<f32>(hd.x * 0.62, min(hd.y - 1.0, 0.0))) - 15.5);
    let wall = max(abs(hd.x) - 36.0 - 0.05 * hd.y, -24.0 - hd.y);
    let stone = smoothstep(2.0, -2.0, wall);
    c = mix(c, (vec3<f32>(0.085, 0.050, 0.045) + vec3<f32>(0.62, 0.235, 0.065) * exp(-max(arch, 0.0) / 9.0) * fl) * (0.62 + 0.62 * st1), stone);
    let mantel = max(abs(hd.x) - 41.0, abs(hd.y + 26.0) - 2.6);
    c = mix(c, vec3<f32>(0.060, 0.030, 0.022) + vec3<f32>(0.32, 0.13, 0.04) * smoothstep(-1.0, 2.5, hd.y + 26.0) * exp(-abs(hd.x) / 26.0) * fl, smoothstep(1.2, -1.2, mantel));
    let fx = hd.x + 2.2 * osc(t, 1.7, p.y * 0.012) + 1.6 * osc(t, 1.1, p.y * 0.021 + 0.3);
    let tall = 13.0 + 5.0 * osc(t, 1.9, 0.0) * osc(t, 3.1, 0.2) + 7.0 * hot;
    let tongue = (9.0 - hd.y) / tall;
    let fw = 14.0 * (1.0 - tongue) * (0.75 + 0.35 * sin(fx * 0.55 + 1.5 * osc(t, 2.3, 0.0)));
    let blaze = smoothstep(4.0, -4.0, abs(fx) - fw) * smoothstep(1.25, 0.35, tongue) ;
    let into = smoothstep(1.6, -1.6, arch);
    c = mix(c, vec3<f32>(0.30, 0.080, 0.014) * fl + mix(vec3<f32>(0.85, 0.27, 0.04), vec3<f32>(1.0, 0.80, 0.36), smoothstep(0.35, 1.0, blaze)) * blaze * fl, into);
    c += vec3<f32>(0.24, 0.085, 0.020) * exp(-length(hd) / 26.0) * fl;
    // two candles on a shelf, and a lamp on its hook
    c = mix(c, vec3<f32>(0.075, 0.036, 0.024), smoothstep(1.2, -1.2, max(abs(p.x + 66.0) - 27.0, abs(p.y + 45.0) - 1.6)));
    for (var i = 0; i < upto(3); i++) {
        let k = f32(i);
        let lamp = select(vec3<f32>(-72.0 + 16.0 * k, -62.0 - 7.0 * k, 1.0), vec3<f32>(62.0, -56.0, 1.5), i == 2);
        let o = p - lamp.xy;
        let l = length(o);
        let g = 1.0 + 0.12 * osc(t, 1.4 + 0.3 * k, 0.1 + 0.3 * k) + 0.08 * osc(t, 0.9, 0.5 * k);
        if (i < 2) {
            let wax = max(abs(o.x) - 3.4, max(3.5 - o.y, o.y - (-46.5 - lamp.y)));
            c = mix(c, mix(vec3<f32>(0.62, 0.32, 0.13), vec3<f32>(0.17, 0.09, 0.06), smoothstep(3.0, 14.0, o.y)) * (0.75 + 0.25 * cos(o.x * 0.4)), smoothstep(0.9, -0.9, wax));
        } else {
            let body = max(abs(o.x) - 6.5 - 0.16 * o.y, abs(o.y) - 8.5);
            c = mix(c, vec3<f32>(0.55, 0.25, 0.07) * g * (0.7 + 0.5 * exp(-l * l / 40.0)), smoothstep(1.0, -1.0, body));
            let iron = min(min(abs(abs(o.x) - 6.6 - 0.16 * o.y) - 0.9, max(abs(o.y + 9.6) - 1.6, abs(o.x) - 6.4)), min(max(abs(o.y - 9.2) - 1.1, abs(o.x) - 9.0), max(abs(o.x) - 0.6, abs(o.y + 22.0) - 12.0)));
            c = mix(c, vec3<f32>(0.030, 0.020, 0.022), smoothstep(0.8, -0.6, iron) * smoothstep(12.0, 10.0, o.y) * st(-34.0, o.y));
        }
        let q2 = vec2<f32>(o.x, o.y * select(0.62, 0.42, o.y < 0.0));
        c += (vec3<f32>(1.0, 0.72, 0.32) * exp(-dot(q2, q2) / (2.6 * lamp.z)) + vec3<f32>(0.30, 0.135, 0.040) * exp(-l / (11.0 * lamp.z))) * g;
    }
    // sparks rise from the hearth and go out
    for (var i = 0; i < upto(5); i++) {
        let k = f32(i);
        let per = 1200.0 / round(1200.0 / (5.0 + 1.3 * k));
        let u = fract(t / per + k * 0.37);
        let at = HEARTH + vec2<f32>(20.0 * (hash(vec2<f32>(k, 5.0)) - 0.5) + 5.0 * sin(u * 9.0 + k), -20.0 - 50.0 * u);
        let o = p - at;
        c += vec3<f32>(1.0, 0.50, 0.14) * exp(-dot(o, o) / 2.6) * sin(u * 3.1416) * (1.0 - u) * 0.8;
    }
    // the sill and the cat
    let sill = smoothstep(-0.8, 0.8, p.y - 83.0);
    c = mix(c, vec3<f32>(0.050, 0.022, 0.014) + vec3<f32>(0.30, 0.12, 0.03) * exp(-abs(p.x + 31.0) / 34.0) * exp(-max(p.y - 83.0, 0.0) / 3.5) * fl, sill);
    let cp = vec2<f32>(p.x - 44.0, 84.0 - p.y) / 1.22;
    if (cp.y > -1.0 && cp.y < 42.0 && abs(cp.x) < 30.0) {
        let tail = osc(t, 5.3, 0.0) * smoothstep(-0.2, 0.6, osc(t, 17.0, 0.3)) + wake * sin(f.time * 9.0) * 0.0;
        let turn = 0.7 * osc(t, 23.0, 0.1);
        let d = cat(cp, tail, turn);
        let toward = cat(cp + vec2<f32>(-1.6, 0.5), tail, turn);
        let on = clamp(0.5 - d * 0.7, 0.0, 1.0);
        let rim = clamp((toward - d) * 0.75, 0.0, 1.0) * smoothstep(-3.2, -0.3, d);
        var k = vec3<f32>(0.020, 0.014, 0.020) + vec3<f32>(0.95, 0.42, 0.11) * rim * 0.80 * fl;
        // it looks at whoever touches the glass, and blinks
        let hq = cp - vec2<f32>(-3.2 + turn, 29.6);
        let shut = smoothstep(0.96, 0.99, sin(TAU * fract(t / 7.5)));
        let open = max(wake, 0.55 * smoothstep(0.35, 0.6, osc(t, 40.0, 0.6))) * (1.0 - shut);
        let ey = vec2<f32>(abs(hq.x) - 2.5, hq.y);
        k += vec3<f32>(0.55, 0.78, 0.28) * smoothstep(1.75, 0.9, length(ey * vec2<f32>(1.0, 1.15 / max(open, 0.08)))) * open * (1.0 + 0.9 * wake) * smoothstep(0.15, 0.55, abs(ey.x));
        c = mix(c, k, on);
    }

    // --- the glass: a skin of rime toward the frame, a breath of mist that leaves the middle open
    let mist = smoothstep(54.0, 112.0, r + 16.0 * (n1 - 0.5) + 6.0 * (n2 - 0.5));
    let rime = mist * mist * (1.0 - 0.92 * melt);
    let day = 0.5 + 0.5 * dot(er, TO_MOON);
    let hv = HEARTH - q;
    let hl = length(hv) + 1.0;
    let near = 1.10 * exp(-hl / 48.0) + 0.22 * exp(-hl / 130.0);
    let skin = vec3<f32>(0.115, 0.170, 0.275) * (0.50 + 0.75 * day) + vec3<f32>(0.50, 0.20, 0.055) * near * fl;
    c = mix(c, c * 0.55 + skin * (0.75 + 0.45 * n2), rime * 0.80);

    // --- the ferns in two lights
    if (ice.x > 0.01) {
        let m = dot(ice.yz, TO_MOON);
        let g1 = dot(ice.yz, hv / hl);
        let body = smoothstep(0.0, 0.35, ice.x);
        let moonly = (0.42 + 0.62 * day) * (1.0 + 0.30 * osc(t, 4.1, dot(q, vec2<f32>(0.0060, 0.0035))) * osc(t, 13.0, 0.2));
        var g = c * 0.60 + vec3<f32>(0.085, 0.130, 0.215) * moonly * (0.55 + 0.75 * ice.x);
        g += vec3<f32>(0.40, 0.55, 0.82) * moonly * max(m, 0.0) * 0.80;
        g *= 1.0 - 0.45 * max(-m, 0.0);
        g += vec3<f32>(1.05, 0.48, 0.14) * (max(g1, 0.0) * (0.24 + 0.95 * near) + 0.20 * near * ice.x) * fl;
        c = mix(c, g, body * 0.95);
        let gc = floor(q / 7.0);
        let on = hash(gc + 77.0);
        if (on > 0.35) {
            let go = q - (gc + 0.2 + 0.6 * vec2<f32>(hash(gc + 5.0), hash(gc + 61.0))) * 7.0;
            let flash = pow(max(osc(t, 4.0 + 9.0 * fract(on * 13.0), on * 9.0), 0.0), 7.0);
            let star = exp(-dot(go, go) / 0.8) + 0.35 * exp(-abs(go.x) / 1.4 - abs(go.y) / 0.32) + 0.35 * exp(-abs(go.y) / 1.4 - abs(go.x) / 0.32);
            c += (vec3<f32>(0.80, 0.92, 1.0) * moonly + vec3<f32>(0.9, 0.45, 0.12) * near) * flash * star * smoothstep(0.1, 0.5, ice.x) * 1.15;
        }
    }

    // --- snow going by outside, between us and the pane, only near the rim
    for (var i = 0; i < upto(3); i++) {
        let k = f32(i);
        let size = 17.0 + 9.0 * k;
        let rows = round((10.0 + 7.0 * k) * 1200.0 / size);
        let cols = round((2.0 + 2.0 * k) * 1200.0 / size);
        let g = vec2<f32>((q.x + 5.0 * osc(t, 11.0 + k, q.y * 0.004)) / size - fract(t / 1200.0) * cols, q.y / size - fract(t / 1200.0) * rows);
        let c0 = floor(g);
        let cn = vec2<f32>(c0.x - floor(c0.x / cols) * cols, c0.y - floor(c0.y / rows) * rows) + k * 17.0;
        if (hash(cn + 3.7) < 0.55) {
            let d = length((g - c0 - 0.3 - 0.4 * vec2<f32>(hash(cn + 17.1), hash(cn + 41.7))) * size);
            let rad = 0.95 + 0.60 * k;
            c += mix(vec3<f32>(0.55, 0.68, 0.92), vec3<f32>(1.0, 0.62, 0.30), clamp(near, 0.0, 0.8)) * smoothstep(rad, rad * 0.2, d) * 0.55 * smoothstep(56.0, 84.0, r);
        }
    }

    // --- the ring of melt
    c = c * (1.0 + 0.28 * hot * smoothstep(118.0, 60.0, r)) + (vec3<f32>(1.0, 0.58, 0.18) * (0.45 + 0.75 * smoothstep(0.35, 0.8, n2)) + vec3<f32>(0.22, 0.18, 0.12) * smoothstep(0.6, 1.0, gold)) * gold * 0.78;

    // --- where the numbers stand it stays low
    let mb = abs(q - vec2<f32>(0.0, 2.0)) - vec2<f32>(44.0, 22.0);
    let mid = smoothstep(52.0, 26.0, length(max(mb, vec2<f32>(0.0))));
    let lm = luma(c);
    c *= mix(1.0, min(1.0, (0.23 + max(lm - 0.23, 0.0) * 0.32) / max(lm, 0.001)), mid);

    // --- the frame: an old round of larch, its rings along the curve, snow blown into its lower lip
    if (r > 104.0) {
        let lip = 109.5;
        // the grain runs along the ring; er carries it round without a seam
        let grain = 0.55 * vnoise(er * 13.0 + r * 0.9 + 30.0) + 0.45 * vnoise(er * 34.0 - r * 1.3 + 70.0);
        let x = clamp((r - lip) / (120.0 - lip), 0.0, 1.0);
        let slope = cos(x * 3.1416);                                    // rounded: leans inwards, then outwards
        let nl = -slope * dot(er, TO_MOON);
        let nf = max(slope, 0.0) * (0.35 + 0.65 * max(dot(er, -hv / hl), 0.0));
        var w = vec3<f32>(0.20, 0.145, 0.115) * (0.55 + 0.75 * grain);
        w = w * (vec3<f32>(0.62, 0.86, 1.30) * (0.85 + 1.7 * max(nl, 0.0)) + vec3<f32>(2.4, 0.98, 0.27) * nf * (0.5 + 1.5 * near) * fl);
        w *= 1.0 - 0.6 * exp(-sq((r - 115.3) / 0.7));                   // a turned groove
        w += vec3<f32>(0.07, 0.10, 0.16) * smoothstep(0.52, 0.72, vnoise(er * 19.0 + 11.0)) * smoothstep(0.35, 0.65, vnoise(q * 0.55)) * (0.4 + 0.6 * day);
        c = mix(c * (1.0 - 0.45 * smoothstep(104.0, 109.5, r)), w, clamp(r - lip + 0.5, 0.0, 1.0));
        // snow lies in the lower curve, level on top as snow does, and a thin cap on the shoulders
        let bed = 99.5 + 1.8 * (vnoise(vec2<f32>(q.x * 0.055 + 9.0, 3.0)) - 0.5) + 0.9 * (vnoise(vec2<f32>(q.x * 0.17 + 9.0, 8.0)) - 0.5) + 0.0030 * sq(q.x);
        let top = q.y - bed;
        let cap = r - 117.2 + 4.0 * smoothstep(-0.25, -0.95, er.y) * (vnoise(er * 6.0 + 40.0) - 0.15) * -1.0;
        let sn = max(top, cap - 9.0 * smoothstep(-0.62, -0.10, er.y));
        let puff = 0.80 + 0.40 * vnoise(q * 0.22 + 5.0);
        var snow = vec3<f32>(0.200, 0.290, 0.480) * puff * (0.62 + 1.15 * exp(-max(sn, 0.0) / 2.2) * (0.35 + 0.65 * day) + 0.25 * exp(-max(sn, 0.0) / 8.0));
        snow += vec3<f32>(0.85, 0.33, 0.085) * (near * 0.75 + 0.05) * exp(-max(sn, 0.0) / 4.5) * fl * select(0.0, 1.0, er.y > 0.0);
        let sp = hash(floor(q / 2.0) + 3.0);
        snow += vec3<f32>(0.6, 0.7, 0.9) * st(0.955, sp) * pow(max(osc(t, 5.0 + 7.0 * fract(sp * 91.0), sp * 33.0), 0.0), 6.0);
        c = mix(c, snow, clamp(sn + 0.5, 0.0, 1.0));
    }
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    put(id.xy, c * clamp(120.8 - r, 0.0, 1.0));
}
