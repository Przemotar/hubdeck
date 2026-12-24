// The copper kettle of the keys, seen from right above where it stands in the fire: the turned lid is the calm
// middle, the hammered shoulder mirrors the flames, and they lick out from under it all round, like a corona.
// 240 px round (240,136), always upright. Every phase is wrapped before use.
const TAU: f32 = 6.2831853;
fn cyc(period: f32) -> f32 { return fract(f.time / period); }
fn sn(period: f32, o: f32) -> f32 { return sin(TAU * (fract(f.time / period) + o)); }
fn run(speed: f32, per: f32) -> f32 { return fract(f.time * (speed / per)) * per; }
fn wrap(v: f32, per: f32) -> f32 { return v - per * floor(v / per); }

// value noise that repeats every `per` in both directions (round the ring, and in time)
fn pn(p: vec2<f32>, per: vec2<f32>) -> f32 {
    let i = floor(p);
    let t = p - i;
    let u = t * t * (3.0 - 2.0 * t);
    let a = i - per * floor(i / per);
    let b = select(a + 1.0, vec2<f32>(0.0), a + 1.5 > per);
    return mix(mix(hash(a), hash(vec2<f32>(b.x, a.y)), u.x), mix(hash(vec2<f32>(a.x, b.y)), hash(b), u.x), u.y);
}
fn fbp(p: vec2<f32>, per: vec2<f32>, oct: i32) -> f32 {
    var v = 0.0;
    var a = 0.52;
    var q = p;
    var w = per;
    for (var i = 0; i < 4; i++) {
        if (i >= oct) { break; }
        v += a * pn(q, w);
        q = q * 2.0 + vec2<f32>(7.0, 0.37);
        w *= 2.0;
        a *= 0.5;
    }
    return v;
}
fn nd(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let t = p - i;
    let u = t * t * (3.0 - 2.0 * t);
    let du = 6.0 * t * (1.0 - t);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let k = a - b - c + hash(i + vec2<f32>(1.0, 1.0));
    return vec3<f32>(a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y, du * vec2<f32>(b - a + k * u.y, c - a + k * u.x));
}
fn relief(p: vec2<f32>) -> vec3<f32> {
    let a = nd(p);
    let b = nd(p * 2.1 + vec2<f32>(7.7, 3.1));
    let c = nd(p * 4.3 + vec2<f32>(1.9, 8.3));
    return a * 0.5 + vec3<f32>(b.x, b.yz * 2.1) * 0.28 + vec3<f32>(c.x, c.yz * 4.3) * 0.15;
}
struct Cell { a: f32, b: f32, id: f32, v: vec2<f32> }
fn cells2(p: vec2<f32>) -> Cell {
    let i = floor(p);
    var o: Cell;
    o.a = 9.0;
    o.b = 9.0;
    for (var k = 0; k < 9; k++) {
        let c = i + vec2<f32>(f32(k % 3) - 1.0, f32(k / 3) - 1.0);
        let h1 = hash(c + 3.0);
        let w = c + vec2<f32>(0.12) + 0.76 * vec2<f32>(h1, hash(c + 31.7)) - p;
        let d = length(w);
        if (d < o.a) { o.b = o.a; o.a = d; o.id = fract(h1 * 57.31); o.v = w; } else if (d < o.b) { o.b = d; }
    }
    return o;
}
fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn show(c: vec3<f32>) -> vec3<f32> { return pow(max(c / (1.0 + 0.55 * c), vec3<f32>(0.0)), vec3<f32>(0.56)); }
fn screen(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> { return 1.0 - (1.0 - min(a, vec3<f32>(1.0))) * (1.0 - clamp(b, vec3<f32>(0.0), vec3<f32>(1.0))); }
const WARM: vec3<f32> = vec3<f32>(1.08, 0.40, 0.125);
fn ramp(x: f32) -> vec3<f32> {
    let c1 = vec3<f32>(0.42, 0.045, 0.012);
    let c2 = vec3<f32>(0.95, 0.27, 0.04);
    let c3 = vec3<f32>(1.0, 0.63, 0.13);
    let c4 = vec3<f32>(1.0, 0.93, 0.64);
    var c = mix(vec3<f32>(0.0), c1, smoothstep(0.0, 0.26, x));
    c = mix(c, c2, smoothstep(0.18, 0.50, x));
    c = mix(c, c3, smoothstep(0.46, 0.78, x));
    return mix(c, c4, smoothstep(0.74, 1.05, x));
}

fn taper(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ta: f32, tb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ta, tb, h);
}
const COPPER: vec3<f32> = vec3<f32>(1.0, 0.31, 0.120);
const EDGE: f32 = 97.0;       // the kettle's belly
const LID: f32 = 66.0;
const SP: vec2<f32> = vec2<f32>(0.7431, -0.6691);   // where the spout points

// how high the fire stands at a place of the round (0..1), broad and slow: for the flames and for their mirror
fn stand(turn: f32) -> f32 {
    let a = pn(vec2<f32>(turn * 7.0 + run(0.11, 7.0), run(0.23, 64.0)), vec2<f32>(7.0, 64.0));
    let b = pn(vec2<f32>(turn * 13.0 - run(0.17, 13.0), run(0.41, 64.0)), vec2<f32>(13.0, 64.0));
    return clamp(0.68 * a + 0.32 * b, 0.0, 1.0);
}
// one flame that runs once round, now and then
fn runner(turn: f32) -> f32 {
    let u = cyc(23.0) * 23.0;
    let away = abs(fract(turn - 0.25 - smoothstep(0.0, 11.0, u) + 0.5) - 0.5);
    return exp(-pow(away / 0.050, 2.0)) * smoothstep(0.0, 1.2, u) * smoothstep(11.0, 9.0, u);
}

// --- a press on the keys, felt here a moment later: the fire is poked on the side of that key
var<private> NP: i32;
var<private> PR: array<vec4<f32>, 4>;  // the way to the key, age here, its own number
var<private> SHAKE: vec2<f32>;         // the kettle on its chain
var<private> RATTLE: vec2<f32>;        // the lid in its seat
var<private> PUFF: f32;
fn presses() {
    NP = 0; SHAKE = vec2<f32>(0.0); RATTLE = vec2<f32>(0.0); PUFF = 0.0;
    for (var i = 0; i < 4; i++) {
        let v = f.aux[i];
        let t = f.time - v.z - 0.15;
        if (v.w < 0.5 || t < 0.0 || t > 4.0) { continue; }
        var o = to_view(v.xy) - view_size() * 0.5;
        if (length(o) < 20.0) { o = vec2<f32>(0.0, 1.0); }
        o = normalize(o);
        PR[NP] = vec4<f32>(o, t, floor(fract(v.z * 0.3719) * 811.0));
        NP += 1;
        let end = smoothstep(4.0, 2.6, t);
        SHAKE -= (o * 6.5 + vec2<f32>(-o.y, o.x) * 2.5 * sin(t * 2.1)) * sin(TAU * t / 1.0) * exp(-t * 1.25) * end;
        RATTLE += vec2<f32>(sin(t * 27.0), sin(t * 21.0)) * 2.4 * exp(-t * 2.2) * end;
        PUFF += smoothstep(0.1, 0.5, t) * exp(-t * 0.75) * end;
    }
}
// the wave of flame: starts toward the key, runs round both ways and meets on the far side
fn poke(turn: f32) -> f32 {
    var v = 0.0;
    for (var i = 0; i < NP; i++) {
        let at = atan2(PR[i].y, PR[i].x) / TAU + 0.5;
        let away = abs(fract(turn - at + 0.5) - 0.5);
        let t = PR[i].z - away * 1.5;
        v += smoothstep(0.0, 0.22, t) * exp(-max(t - 0.22, 0.0) * 1.7) * smoothstep(3.1, 1.9, t) * (1.0 - 0.7 * away);
    }
    return min(v, 1.3);
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let q0 = vec2<f32>(f32(id.x), f32(id.y)) + 0.5 - vec2<f32>(240.0, 136.0);
    let r0 = length(q0);
    if (r0 > 121.5) { put(id.xy, vec3<f32>(0.0)); return; }
    presses();
    let q = q0 - SHAKE;
    let r = length(q);
    let er = q / max(r, 0.01);
    let turn = atan2(q.y, q.x) / TAU + 0.5;
    let fire = stand(turn);
    let pk = poke(turn);
    let extra = runner(turn) + 1.1 * pk;
    let breath = 0.93 + 0.07 * sn(5.3, 0.0);

    let m = relief(q * 0.11 + 20.0);
    var c = vec3<f32>(0.0);

    if (r > EDGE - 1.5) {
        // --- coals round the foot of the kettle, then the flames that come from under it
        let k = cells2(q0 / 11.0 + (m.yz) * 0.16 + 4.0);
        let gap = k.b - k.a;
        let own = 0.5 + 0.5 * sin(TAU * (cyc(3.0 + floor(k.id * 5.0)) + k.id * 7.0));
        let hot = clamp(0.36 + 0.42 * fire + 0.16 * own - 0.10 * k.id - 0.006 * (r - EDGE) + 0.35 * pk, 0.0, 1.0);
        let dome = clamp(1.0 - k.a * 1.1, 0.0, 1.0);
        c = show(vec3<f32>(0.10, 0.07, 0.06) * WARM * (0.3 + dome) * m.x);
        let open = smoothstep(0.36, 0.62, vnoise(q * 0.07 + 5.0)) * smoothstep(0.55, 0.0, gap);
        c = screen(c, ramp(hot * (0.24 + 0.50 * open + 0.22 * m.x)) * (0.45 + 0.55 * open));
        let out = r - EDGE + 3.0;
        let lean = (pn(vec2<f32>(turn * 13.0, r / 22.0 - run(0.80, 64.0)), vec2<f32>(13.0, 64.0)) - 0.5) * 1.5 * clamp(out / 20.0, 0.0, 1.0);
        let x = turn * 34.0 + lean;
        var v = -1.0;
        for (var i = -1; i <= 1; i++) {
            let cid = floor(x) + f32(i);
            let w = wrap(cid, 34.0);
            let h1 = hash(vec2<f32>(w, 3.0));
            let h2 = hash(vec2<f32>(w, 8.0));
            let mid = cid + 0.5 + (h1 - 0.5) * 0.7 + 0.14 * sn(3.0 + 3.0 * h2, h1);
            let grow = 0.72 + 0.28 * sn(2.7 + 3.1 * h1, h2);
            let high = 9.0 + (14.0 + 30.0 * h2) * smoothstep(0.15, 0.62, fire) * grow + 18.0 * extra;
            v = max(v, 1.0 - max(out, 0.0) / high - pow(abs(x - mid) / (0.52 + 0.34 * h1), 1.4) * 0.85);
        }
        let g = vec2<f32>(turn * 40.0 + lean * 1.3, r / 15.0 - run(1.35, 64.0));
        let bend = fbp(g + vec2<f32>(4.0, run(0.4, 64.0)), vec2<f32>(40.0, 64.0), 2);
        let n = fbp(g + vec2<f32>(bend * 1.6, bend * 1.4), vec2<f32>(40.0, 64.0), 4);
        let h = clamp(v * 0.95 + (n - 0.5) * 1.15 + 0.20 + 0.16 * pk, 0.0, 1.08);
        c = screen(c * (1.0 - 0.6 * smoothstep(0.1, 0.6, h)), ramp(h));
    }
    // --- the kettle: rings turned on a lathe, each with its slope; the slope decides what it mirrors
    let body = aa(r - EDGE);
    // the spout stands over the fire: a neck with an open mouth
    let sx = dot(q, SP);
    let sy = dot(q, vec2<f32>(-SP.y, SP.x));
    let sw = mix(12.0, 6.4, smoothstep(76.0, 106.0, sx));
    let sd = max(max(abs(sy) - sw, 76.0 - sx), length(vec2<f32>(max(sx - 106.0, 0.0), sy)) - 6.4 - 6.0 * step(sx, 106.0));
    let cs = aa(sd) * smoothstep(74.0, 90.0, sx);      // grows out of the shoulder
    if (max(body, cs) > 0.0) {
        var tilt = 0.0;                         // outward slope
        if (r > LID + 1.5) { tilt = mix(0.20, 0.93, pow(clamp((r - LID) / (EDGE - LID), 0.0, 1.0), 1.7)); }
        else { tilt = 0.10 + 0.24 * smoothstep(20.0, LID, r); }
        // the lid's rolled lip, and a raised ring within
        let rl = select(r, length(q - RATTLE), NP > 0);
        let lip = exp(-pow((rl - LID + 1.6) / 1.5, 2.0));
        let lip_in = exp(-pow((rl - LID + 6.0) / 2.0, 2.0));
        let bead = exp(-pow((rl - 47.0) / 1.5, 2.0));
        let bead_in = exp(-pow((rl - 44.0) / 1.8, 2.0));
        var n2 = er * tilt;
        // knob, under the hour: only a shade
        let kn = r / 9.5;
        if (kn < 1.0) { n2 = er * kn * 0.42; }
        if (r > LID + 1.5) { n2 += nd(q * 0.17 + 31.0).yz * 0.115 * (1.0 - 0.5 * smoothstep(0.7, 1.0, tilt)); }
        if (cs > 0.0) { let t = clamp(sy / max(sw, 1.0), -1.0, 1.0); n2 = vec2<f32>(-SP.y, SP.x) * t * 0.92 + SP * 0.22; }
        let s2 = length(n2);
        let en = n2 / max(s2, 0.001);
        let nz = sqrt(max(1.0 - min(s2 * s2, 0.98), 0.0));
        // what lies in the direction it mirrors: the dark room above, the flames round it low down
        let at = atan2(n2.y, n2.x) / TAU + 0.5;
        let there = stand(at);
        let lick = pn(vec2<f32>(at * 30.0 + (m.x - 0.4) * 2.0, s2 * 5.0 + run(1.1, 64.0)), vec2<f32>(30.0, 64.0));
        let low = smoothstep(0.60 - 0.20 * (there - 0.4), 1.02, s2 + (lick - 0.5) * 0.22);
        let glowing = low * (0.35 + 0.95 * there + 0.6 * (runner(at) + 1.3 * poke(at) * (1.0 - cs)) * step(LID, r)) * breath;
        // the lid is spun: its fine grooves draw every light out into a fan
        let fan = pow(abs(dot(er, vec2<f32>(cos(2.25 + 0.10 * sn(13.0, 0.0)), sin(2.25 + 0.10 * sn(13.0, 0.0))))), 7.0);
        let fan2 = pow(abs(dot(er, vec2<f32>(cos(0.75 + 0.12 * sn(17.0, 0.3)), sin(0.75 + 0.12 * sn(17.0, 0.3))))), 14.0);
        let onlid = step(r, LID) * (1.0 - cs);
        let grooves = 0.90 + 0.10 * sin(r * 2.3 + 1.5 * sin(r * 0.37));
        let patina = 0.62 + 0.75 * m.x;
        var e = COPPER * (0.027 + 0.026 * there * breath) * patina;
        e += COPPER * onlid * smoothstep(5.0, 26.0, r) * (0.070 * fan + 0.034 * fan2) * grooves * (0.75 + 0.5 * there) * breath;
        e += COPPER * vec3<f32>(1.0, 0.72, 0.42) * glowing * mix(1.10, 0.40, onlid) * (0.75 + 0.4 * patina);
        e += vec3<f32>(1.0, 0.62, 0.28) * pow(low, 5.0) * (0.25 + 0.9 * there) * breath * 0.9;
        // the rings: a lit crest, a dark inner foot; brighter where the fire stands higher
        let ring_l = (0.35 + 1.1 * fire + extra) * breath;
        e *= 1.0 - (0.55 * lip_in + 0.42 * bead_in) * onlid;
        e += COPPER * vec3<f32>(1.0, 1.15, 1.2) * (0.17 * lip + 0.036 * bead) * ring_l * (1.0 - cs);
        // the evening in a window: a cool touch on the slopes that look up and to the left
        e += vec3<f32>(0.34, 0.42, 0.56) * pow(clamp(dot(vec3<f32>(n2, nz), normalize(vec3<f32>(-0.36, -0.42, 0.83))), 0.0, 1.0), 60.0) * 0.05 * smoothstep(LID + 2.0, LID + 8.0, r);
        // soot and heat colours toward the belly, the dark seam under the lid's lip
        e *= 1.0 - 0.35 * smoothstep(0.50, 0.70, m.x) * smoothstep(LID, EDGE, r) * (1.0 - cs);
        let seam = smoothstep(4.5, 0.0, abs(rl - LID - 1.5)) * (1.0 - cs);
        e *= 1.0 - 0.72 * seam;
        // the shade of the spout's root and of the bail
        e *= 1.0 - 0.5 * (1.0 - cs) * smoothstep(6.0, 0.0, max(sd, 0.0)) * step(60.0, sx);
        if (cs > 0.0) {
            let mouth = length(vec2<f32>(sx - 107.0, sy) / vec2<f32>(3.6, 4.4));
            e = mix(e, vec3<f32>(0.012, 0.006, 0.004), smoothstep(1.15, 0.85, mouth));
            e += COPPER * 0.55 * smoothstep(0.35, 0.0, abs(mouth - 1.25)) * (0.4 + there);
        }
        c = mix(c, show(e), max(body, cs));
        // --- the bail lies folded back on the shoulder, its ears at both sides
        let br = 83.0;
        let ba = atan2(-q.x, q.y);                 // 0 at the foot, so the bow lies over the lower half
        let half = 1.42;
        let bx = clamp(ba, -half, half);
        let bd = select(length(q - vec2<f32>(-sin(bx), cos(bx)) * br), abs(r - br), abs(ba) < half) - 2.5;
        let shd = select(9.0, abs(length(q - vec2<f32>(0.0, -3.0)) - br), abs(ba) < half - 0.03) - 2.0;
        c *= 1.0 - 0.55 * smoothstep(3.0, -1.0, shd) * (1.0 - cs);
        let across = clamp((r - br) / 2.5, -1.0, 1.0);
        let hoop = vec3<f32>(0.060, 0.034, 0.022) * (0.5 + 0.6 * m.x) + WARM * (0.70 * pow(max(across, 0.0), 1.6) * (0.35 + there) + 0.05 * (1.0 - across * across)) * breath + vec3<f32>(0.10, 0.12, 0.16) * exp(-pow((across + 0.35) / 0.22, 2.0)) * 0.5;
        c = mix(c, show(hoop), aa(bd));
        for (var i = 0; i < 2; i++) {
            let lp = q - vec2<f32>((f32(i) * 2.0 - 1.0) * 82.5, 9.0);
            let l1 = length(lp);
            let dn = lp / max(l1, 0.01);
            let ed = smoothstep(2.0, 5.6, l1);
            let lug = COPPER * (0.10 + 0.55 * ed * max(dot(dn, er), 0.0) * (0.5 + there)) + vec3<f32>(0.16, 0.18, 0.22) * exp(-dot(lp + 1.6, lp + 1.6) * 0.5);
            c *= 1.0 - 0.4 * smoothstep(9.0, 5.0, l1);
            c = mix(c, show(lug), aa(l1 - 6.0));
        }
        // flames that reach round the belly's edge throw their light over it
        c = screen(c, vec3<f32>(0.80, 0.24, 0.04) * smoothstep(EDGE - 9.0, EDGE + 2.0, r) * (0.10 + 0.75 * fire * fire + 0.5 * extra) * (1.0 - cs));
        // poked, they lick in over the shoulder, to the lid's lip
        if (pk > 0.01 && r > LID - 6.0) {
            let in1 = EDGE + 2.0 - r;
            let g = vec2<f32>(turn * 34.0, in1 / 17.0 - run(1.7, 64.0));
            let bend = pn(g * vec2<f32>(1.0, 0.5) + vec2<f32>(3.0, 0.0), vec2<f32>(34.0, 32.0));
            let n = fbp(g + vec2<f32>(bend * 1.5, bend), vec2<f32>(34.0, 64.0), 3);
            let h = (1.0 - cs) * clamp(1.0 - in1 / (6.0 + 30.0 * pk) + (n - 0.5) * 1.5 - 1.2 * (1.0 - smoothstep(0.0, 0.45, pk)), 0.0, 1.0) * smoothstep(LID - 6.0, LID + 8.0, r);
            c = screen(c * (1.0 - 0.5 * smoothstep(0.1, 0.6, h)), ramp(h * 0.95));
        }
    }
    // --- steam from the spout, drawn up and to the left across the shoulder
    let sv = q - SP * 108.0;
    let along = dot(sv, vec2<f32>(-0.995, -0.10));
    if (along > -3.0) {
        let curl = fbp(vec2<f32>(sv.x / 26.0, sv.y / 26.0) + vec2<f32>(run(0.42, 64.0), run(0.18, 64.0)), vec2<f32>(64.0, 64.0), 3);
        let off = dot(sv, vec2<f32>(0.10, -0.995)) + (curl - 0.45) * min(along, 40.0) * 0.8;
        let wide = 3.2 + along * (0.13 + 0.07 * PUFF);
        let st = exp(-off * off / (wide * wide)) * smoothstep(-3.0, 6.0, along) * smoothstep(100.0, 15.0, along) * (0.25 + 1.2 * smoothstep(0.3, 0.7, curl));
        c = screen(c, vec3<f32>(0.66, 0.50, 0.42) * st * min(0.62 + 0.40 * PUFF, 1.2));
    }
    // --- sparks: they rise to the eye, so they leave the rim outward, a few in over the copper, soon dark
    for (var i = 0; i < 14; i++) {
        let fi = f32(i);
        let h1 = hash(vec2<f32>(fi, 9.0));
        let tt = f.time / (3.4 + 4.0 * h1) + h1 * 5.0;
        let no = wrap(floor(tt), 733.0);
        let a = fract(tt);
        let an = TAU * hash(vec2<f32>(no, fi + 21.0));
        let g = hash(vec2<f32>(no + 5.0, fi + 63.0));
        let rr = 100.0 + select(20.0, -30.0, g < 0.40) * a;
        let wa = an + (g - 0.5) * 0.9 * a + 0.06 * sin(TAU * (a * 2.0 + g));
        let e = vec2<f32>(cos(wa), sin(wa)) * rr;
        if (abs(q0.x - e.x) > 15.0 || abs(q0.y - e.y) > 15.0) { continue; }
        let d = max(length(q0 - e) - 0.4 - 0.5 * g, 0.0);
        let l = smoothstep(0.0, 0.1, a) * pow(1.0 - a, 1.2);
        c = screen(c, mix(vec3<f32>(1.0, 0.28, 0.05), vec3<f32>(1.0, 0.78, 0.40), l) * l * (exp(-d * d * 1.5) + 0.2 * exp(-d * 0.45)));
    }
    // --- the poke throws sparks up from that side; they arc in over the copper and go out
    for (var j = 0; j < NP; j++) {
        let g = PR[j];
        for (var i = 0; i < 26; i++) {
            let fi = f32(i);
            let h = vec4<f32>(hash(vec2<f32>(g.w, fi + 11.0)), hash(vec2<f32>(g.w + 3.0, fi + 47.0)), hash(vec2<f32>(g.w + 7.0, fi + 83.0)), hash(vec2<f32>(g.w + 1.0, fi + 129.0)));
            let a = g.z - 0.45 * h.z * h.z;
            let life = 0.8 + 1.5 * h.w;
            if (a <= 0.0 || a >= life) { continue; }
            let an = (h.x - 0.5) * 1.1;
            let o = vec2<f32>(g.x * cos(an) - g.y * sin(an), g.x * sin(an) + g.y * cos(an)) * 104.0;
            let way = (-g.xy * (30.0 + 95.0 * h.y) + vec2<f32>(-g.y, g.x) * (fract(h.x * 17.0) - 0.5) * 150.0);
            let e = o + way * (1.0 - exp(-1.7 * a));
            if (abs(q0.x - e.x) > 15.0 || abs(q0.y - e.y) > 15.0) { continue; }
            let b = o + way * (1.0 - exp(-1.7 * max(a - 0.05, 0.0)));
            let d = max(taper(q0, e, b, 0.5 + 0.8 * h.z, 0.2), 0.0);
            let l = smoothstep(0.0, 0.06, a) * pow(1.0 - a / life, 0.9);
            c = screen(c, mix(vec3<f32>(1.0, 0.28, 0.05), vec3<f32>(1.0, 0.80, 0.42), l) * l * (exp(-d * d * 1.5) + 0.24 * exp(-d * 0.4)));
        }
    }
    c *= aa(r0 - 120.0) * (1.0 - 0.30 * smoothstep(113.0, 120.0, r0));
    put(id.xy, c);
}
