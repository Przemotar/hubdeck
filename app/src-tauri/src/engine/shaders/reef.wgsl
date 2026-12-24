// A reef in the late light. Far to near: open water with the sun above it, two hazy ridges, a turtle that passes,
// sand with the net of light, a school, the reef with its corals and kelp, eight large fish of three kinds, bubbles.
// Every movement is a sine of a whole number of turns in 4096 s: nothing jumps, a day changes nothing.
const TAU: f32 = 6.2831853;
var<private> tw: f32;
fn ph(hz: f32) -> f32 { return TAU * fract(tw * round(hz * 4096.0) / 4096.0); }
fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn rot(p: vec2<f32>, a: f32) -> vec2<f32> { let c = cos(a); let s = sin(a); return vec2<f32>(c * p.x + s * p.y, c * p.y - s * p.x); }
fn fbm(p: vec2<f32>) -> f32 { return 0.55 * vnoise(p) + 0.3 * vnoise(p * 2.1 + 7.3) + 0.15 * vnoise(p * 4.3 + 3.1); }

// the net of light on the ground: waves that focus it
fn net(p0: vec2<f32>) -> f32 {
    let p = p0 - TAU * floor(p0 / TAU) - 250.0;
    var i = p;
    var c = 1.0;
    for (var n = 1; n <= 4; n++) {
        let t = ph(0.031 * f32(n)) * select(-1.0, 1.0, n % 2 == 0) + f32(n) * 1.7;
        i = p + vec2<f32>(cos(t - i.x) + sin(t + i.y), sin(t - i.y) + cos(t + i.x));
        let u = vec2<f32>(sin(i.x + t), cos(i.y + t));
        c += 200.0 / length(p / (u + select(vec2<f32>(-0.001), vec2<f32>(0.001), u >= vec2<f32>(0.0))));
    }
    return min(pow(abs(1.17 - pow(c / 4.0, 1.4)), 8.0), 1.0);
}
struct Fish { c: vec3<f32>, a: f32 }
// q: pixels in the fish's own frame (nose to +x, y down), L half its length, turn: how much of its side is seen
fn fish(q: vec2<f32>, kind: i32, L: f32, beat: f32, turn: f32, seed: f32) -> Fish {
    var H = vec2<f32>(0.50, 0.50);
    var sh = vec3<f32>(1.12, 0.60, 0.10);
    if (kind == 1) { H = vec2<f32>(0.56, 0.52); sh = vec3<f32>(1.10, 0.86, 0.09); }
    if (kind == 2) { H = vec2<f32>(0.33, 0.33); sh = vec3<f32>(1.25, 0.62, 0.12); }
    if (kind == 3) { H = vec2<f32>(0.27, 0.27); sh = vec3<f32>(1.25, 0.75, 0.08); }
    let x = q.x / L;
    let back = clamp((1.0 - x) * 0.5, 0.0, 1.2);
    let wave = beat + x * 2.7;
    let amp = 0.012 + 0.085 * back * back;
    let y = q.y / L - amp * sin(wave);
    let slope = amp * 9.0 * cos(wave);                     // the side that turns to and from the light
    let s = (x + 0.72) / 1.72;
    let sc = clamp(s, 0.001, 0.999);
    let up = y < 0.0;
    let HH = select(H.y, H.x, up);
    var h = HH * pow(sin(3.14159 * pow(sc, sh.x)), sh.y) + sh.z * (1.0 - sc) * (1.0 - sc);
    let sn = clamp(s + 0.02, 0.001, 0.999);
    let h2 = HH * pow(sin(3.14159 * pow(sn, sh.x)), sh.y) + sh.z * (1.0 - sn) * (1.0 - sn);
    if (kind == 1) { h = max(h, 0.075 * smoothstep(1.0, 0.93, s)); }
    let dh = (h2 - h) / (0.02 * 1.72);
    var d = (abs(y) - h) * L / sqrt(1.0 + min(dh * dh, 9.0));
    d = max(d, max(-s, s - 1.0) * 1.72 * L);
    let v = clamp(y / max(h, 0.01), -1.0, 1.0);

    // --- fins, half clear, with rays
    var fin = vec4<f32>(0.0);
    let over = abs(y) - h;                                   // above the back or below the belly
    var fh = 0.0;
    var fc = vec3<f32>(0.0);
    let lag = 0.03 * sin(beat * 0.5 + x * 5.0);
    if (kind == 0) { fh = 0.17 * smoothstep(0.80, 0.45, s) * smoothstep(-0.10, 0.10, s) + 0.10 * smoothstep(0.35, 0.12, s) * smoothstep(-0.12, 0.08, s) + lag * 0.5; fc = select(vec3<f32>(0.10, 0.35, 0.80), vec3<f32>(0.95, 0.72, 0.16), up); }
    if (kind == 1) { fh = 0.20 * smoothstep(0.66, 0.35, s) * smoothstep(-0.06, 0.12, s) + lag * 0.5; fc = select(vec3<f32>(0.10, 0.10, 0.13), vec3<f32>(1.0, 0.80, 0.16), up); }
    if (kind == 2) { fh = 0.11 * smoothstep(0.78, 0.68, s) * smoothstep(0.02, 0.10, s) * select(step(s, 0.45), 1.0, up) + lag * 0.4; fc = vec3<f32>(0.80, 0.36, 0.60); }
    if (kind == 3) { fh = 0.15 * smoothstep(0.75, 0.55, s) * smoothstep(0.02, 0.18, s); fc = vec3<f32>(1.0, 0.50, 0.42); }
    if (fh > 0.01 && over > -0.05 && s > -0.12 && s < 0.85) {
        let k = clamp(over / fh, 0.0, 1.0);
        let ray = 0.72 + 0.28 * sin((x + over * 0.8) * L * 1.5);
        let edge = smoothstep(0.70, 0.95, k);
        fin = vec4<f32>(fc * (0.70 + 0.35 * k) * ray + vec3<f32>(0.10, 0.28, 0.42) * edge, aa((over - fh) * L * 0.8) * mix(0.88, 0.55, k));
    }
    // the tail: swings away, so it is seen shorter and longer
    let tl = (0.36 + select(0.0, 0.10, kind >= 2)) * (0.86 + 0.14 * cos(wave));
    let tx = -(x + 0.62) / tl;
    if (tx > 0.0 && tx < 1.35) {
        let open = sh.z * 0.9 + select(0.25, 0.30, kind == 2) * pow(tx, 1.15);
        let ty = abs(y) / open;
        let end = 1.0 - 0.30 * (1.0 - ty * ty) * select(0.45, 1.0, kind >= 2) + 0.03 * sin(beat);
        let td = max((abs(y) - open) * L * 0.85, (tx - end) * tl * L);
        let ray = 0.75 + 0.25 * sin(y / open * 17.0);
        var tc = vec3<f32>(1.0, 0.74, 0.14);
        if (kind == 2) { tc = mix(vec3<f32>(0.10, 0.62, 0.70), vec3<f32>(0.95, 0.42, 0.62), smoothstep(0.55, 0.9, ty)); }
        if (kind == 3) { tc = vec3<f32>(1.0, 0.68, 0.30); }
        let al = aa(td) * mix(0.96, 0.60, smoothstep(0.2, 1.0, tx));
        fin = mix(fin, vec4<f32>(tc * ray * (0.85 - slope * 0.25), max(al, fin.a)), al);
    }
    // the pennant's long white streamer
    if (kind == 1) {
        let b = clamp((0.16 - x) / 1.25, 0.0, 1.0);
        let yc = -0.50 - 0.62 * pow(b, 0.62) + 0.30 * b * b + 0.035 * sin(beat * 0.5 + b * 5.0) * b;
        let sd = (abs(y - yc) * 0.78 - 0.075 * (1.0 - b) * (1.0 - b * 0.3)) * L;
        let al = aa(max(sd, (x - 0.16) * L)) * step(-1.09, x) * 0.95;
        fin = mix(fin, vec4<f32>(0.92, 0.95, 0.98, max(al, fin.a)), al);
    }

    // --- the body: its pattern
    var c = vec3<f32>(0.0);
    var gl = 0.35;
    if (kind == 0) {
        let l = sin((y * (1.0 + 0.25 * s) + 0.16 * x) * 37.0);
        c = mix(vec3<f32>(0.035, 0.12, 0.50), vec3<f32>(0.98, 0.80, 0.22), smoothstep(0.05, 0.75, l) * smoothstep(0.77, 0.70, s));
        let g = s + 0.10 * y * y - 0.02;
        c = mix(c, vec3<f32>(0.03, 0.04, 0.12), smoothstep(0.66, 0.68, g) * smoothstep(-0.20, -0.02, y));
        c = mix(c, vec3<f32>(0.20, 0.62, 0.98), smoothstep(0.735, 0.75, g));
        c = mix(c, vec3<f32>(0.62, 0.80, 0.92), smoothstep(0.77, 0.80, g));
        let m = abs(s - 0.865 + 0.18 * y);
        c = mix(c, vec3<f32>(0.10, 0.45, 0.95), smoothstep(0.062, 0.05, m));
        c = mix(c, vec3<f32>(0.02, 0.03, 0.10), smoothstep(0.046, 0.036, m));
    } else if (kind == 1) {
        c = vec3<f32>(0.93, 0.94, 0.93);
        c = mix(c, vec3<f32>(1.0, 0.80, 0.18), smoothstep(0.20, 0.08, s + 0.25 * y));
        let k1 = abs(s - 0.70 - 0.20 * y) - 0.085;
        let k2 = abs(s - 0.27 + 0.34 * y) - 0.085;
        c = mix(c, vec3<f32>(0.035, 0.035, 0.055), max(smoothstep(0.012, -0.012, k1), smoothstep(0.012, -0.012, k2)));
        c = mix(c, vec3<f32>(0.05, 0.05, 0.07), smoothstep(0.03, 0.022, abs(s - 0.875)) * step(y, 0.02));
        gl = 0.22;
    } else if (kind == 2) {
        c = mix(vec3<f32>(0.06, 0.66, 0.66), vec3<f32>(0.10, 0.36, 0.78), smoothstep(0.3, -0.9, v));
        c = mix(c, vec3<f32>(0.55, 0.86, 0.45), smoothstep(0.1, 0.9, v) * 0.6);
        c = mix(c, vec3<f32>(0.95, 0.55, 0.52), smoothstep(0.76, 0.84, s) * smoothstep(0.035, 0.015, abs(abs(y + 0.03) - 0.07 + 0.2 * (s - 0.9))));
        c = mix(c, vec3<f32>(0.92, 0.94, 0.80), smoothstep(0.965, 0.975, s));
        gl = 0.75;
    } else {
        c = mix(vec3<f32>(1.0, 0.46, 0.16), vec3<f32>(0.95, 0.42, 0.62), smoothstep(-0.2, 0.9, v));
        gl = 0.6;
    }
    // scales: rows of round tiles, each a little differently turned
    let sz = max(L * 0.075, 1.6);
    let av = asin(v * 0.98) * h * L / sz;
    let row = floor(av);
    let sx = x * L / sz + 0.5 * (row - 2.0 * floor(row * 0.5));
    let cell = vec2<f32>(floor(sx), row);
    let fr = vec2<f32>(fract(sx), fract(av) - 0.5);
    let rim = smoothstep(0.0, 0.45, fr.x - 1.1 * fr.y * fr.y);
    let body = smoothstep(0.80, 0.70, s) * step(2.5, sz + select(0.0, 1.0, kind != 3));
    let j = hash(cell + seed * 17.0) - 0.5;
    if (kind == 2) { c = mix(mix(c, vec3<f32>(0.92, 0.42, 0.55), 0.55), c, mix(1.0, rim, body)); }
    c *= mix(1.0, 0.74 + 0.32 * rim, body);
    // light: from above and a little from the left, the sand's from below
    let n = normalize(vec3<f32>(-slope + (1.0 - turn) * 0.6 + smoothstep(0.75, 1.0, s) * 0.5 + j * 0.35 * body, v * 1.02 + 0.10 * (rim - 0.5) * body, sqrt(max(1.0 - v * v, 0.0)) + 0.25));
    let dif = max(dot(n, vec3<f32>(-0.25, -0.80, 0.55)), 0.0);
    var o = c * (vec3<f32>(0.24, 0.33, 0.42) + vec3<f32>(1.02, 1.00, 0.88) * dif + vec3<f32>(0.20, 0.16, 0.10) * max(n.y, 0.0));
    let hl = max(dot(n, normalize(vec3<f32>(-0.18, -0.62, 0.78))), 0.0);
    o += vec3<f32>(0.80, 0.95, 1.0) * gl * (pow(hl, 26.0) * (0.55 + 1.5 * max(j, 0.0) * body) + 0.35 * pow(hl, 7.0));
    // the gill's edge
    let gd = abs(length(vec2<f32>((s - 0.90) * 1.72, y - 0.02)) - 0.30);
    o *= 1.0 - 0.35 * smoothstep(0.035, 0.0, gd) * step(s, 0.80) * step(abs(y), 0.2);
    // the eye
    if (L > 13.0) {
        let es = select(select(0.865, 0.875, kind == 1), 0.86, kind == 2);
        let e = vec2<f32>((s - es) * 1.72, y + select(0.09, 0.05, kind >= 2)) * L;
        let er = max(L * 0.062, 1.5);
        let ed = length(e);
        o = mix(o, vec3<f32>(0.95, 0.78, 0.35), aa(ed - er));
        o = mix(o, vec3<f32>(0.01, 0.01, 0.02), aa(ed - er * 0.70));
        o += vec3<f32>(0.9) * aa(length(e + er * vec2<f32>(0.25, 0.32)) - er * 0.24);
        // the mouth
        o *= 1.0 - 0.5 * smoothstep(0.9, 0.2, abs((y - 0.035 - (1.0 - s) * 0.35) * L)) * step(0.955, s);
    }
    let ba = aa(d);
    var r = mix(fin.rgb * fin.a, o, ba);
    var al = mix(fin.a, 1.0, ba);
    // the breast fin rows
    let pr = rot(vec2<f32>(x - 0.24, y - 0.10), 0.55 + 0.35 * sin(beat * 0.6 + seed));
    let pk = clamp(-pr.x / 0.30, 0.0, 1.0);
    let pd = max((abs(pr.y) - 0.02 - 0.10 * sin(pk * 2.6)) * L, max(pr.x, -pr.x - 0.30) * L);
    let pa = aa(pd) * 0.55 * ba * step(6.0, L);
    let pc = select(select(vec3<f32>(0.95, 0.85, 0.45), vec3<f32>(0.85, 0.90, 0.95), kind == 1), vec3<f32>(0.45, 0.85, 0.90), kind == 2);
    r = mix(r, pc * (0.75 + 0.25 * sin(pr.y / (0.06 + pk * 0.12) * 11.0)), pa);
    return Fish(r, al);
}

// a sea turtle from above, nose to +x, L half its shell
fn turtle(q: vec2<f32>, L: f32, beat: f32) -> Fish {
    let x = q.x / L;
    let ay = abs(q.y) / L;
    let sg = sign(q.y);
    var c = vec3<f32>(0.0);
    var al = 0.0;
    // flippers: the front pair beats like wings, the hind pair steers
    for (var i = 0; i < 2; i++) {
        let fr = i == 0;
        let root = select(vec2<f32>(-0.72, 0.42), vec2<f32>(0.60, 0.52), fr);
        let len = select(0.62, 1.30, fr);
        let a = select(2.45 + 0.18 * sin(beat + 2.0 + sg * 0.4), 1.75 + 0.42 * sin(beat), fr);
        var e = rot(vec2<f32>(x, ay) - root, a);
        let u = clamp(e.x / len, 0.0, 1.0);
        e.y -= select(0.10, 0.34, fr) * u * u * (1.0 + 0.3 * sin(beat - 1.2));
        let w = select(0.17, 0.215, fr) * (1.0 - 0.72 * u * u) * (0.75 + 0.6 * sin(u * 2.6));
        let d = (length(vec2<f32>(e.x - u * len, e.y)) - w) * L;
        let k = vnoise(vec2<f32>(e.x * 9.0 + 3.0, e.y * 11.0));
        var fc = mix(vec3<f32>(0.25, 0.29, 0.17), vec3<f32>(0.86, 0.82, 0.54), smoothstep(0.60, 0.40, k) * 0.45 + 0.55 * smoothstep(-0.22 * L * w, 0.0, d));
        fc *= 0.85 - 0.30 * e.y / w * sg;
        c = mix(c, fc, aa(d));
        al = max(al, aa(d));
    }
    // the head
    let hd = vec2<f32>((x - 1.24) / 0.31, ay / (0.215 - 0.05 * (x - 1.24)));
    let nk = max(abs(x - 1.0) - 0.2, ay - 0.15) * L;
    let hh = min((length(hd) - 1.0) * 0.22 * L, nk);
    var hc = mix(vec3<f32>(0.30, 0.31, 0.17), vec3<f32>(0.88, 0.82, 0.54), smoothstep(0.55, 0.35, vnoise(vec2<f32>(x * 13.0, ay * 13.0 + 4.0))) * 0.7);
    hc *= 1.05 - 0.35 * ay * sg / 0.2;
    hc = mix(hc, vec3<f32>(0.02), aa((length(vec2<f32>(x - 1.36, ay - 0.155)) - 0.055) * L));
    c = mix(c, hc, aa(hh));
    al = max(al, aa(hh));
    // the shell
    let w = 0.80 * pow(max(1.0 - x * x, 0.0001), 0.5) * (1.0 + 0.16 * x) ;
    let ds = (length(vec2<f32>(x, ay / (0.80 + 0.13 * x))) - 1.0) * 0.86 * L;
    if (ds < 0.6) {
        let v = ay / max(w, 0.01);
        // plates: five along the middle, four beside, small ones round the edge
        let mid = 0.30 + 0.05 * cos(x * 15.7);
        let e1 = abs(v - mid);
        let xm = x * 2.5 + 0.5;
        let xl = x * 2.2 + (v - 0.55) * 0.5;
        let xr = atan2(ay, x) * 7.0;
        let ce = select(select(xr, xl, v < 0.80), xm, v < mid);
        let l1 = min(min(e1, abs(v - 0.80)) * 0.75, (0.5 - abs(fract(ce) - 0.5)) * select(select(0.13, 0.45, v < 0.80), 0.40, v < mid));
        let id = hash(vec2<f32>(floor(ce), select(select(3.0, 2.0, v < 0.80), 1.0, v < mid) + step(0.0, q.y) * 7.0 * step(mid, v)));
        let rays = vnoise(vec2<f32>((fract(ce) - 0.5) * 9.0 / (0.25 + v), id * 40.0));
        var sc = mix(vec3<f32>(0.20, 0.11, 0.05), vec3<f32>(0.68, 0.44, 0.17), 0.15 + 0.55 * rays + 0.35 * id);
        sc = mix(vec3<f32>(0.80, 0.70, 0.42), sc, smoothstep(0.012, 0.050, l1));
        let n = normalize(vec3<f32>(x * 0.85, v * w * sg * 1.15, sqrt(max(1.05 - x * x - v * v * 0.7, 0.03))));
        let li = max(dot(n, normalize(vec3<f32>(0.10, -0.60, 0.75))), 0.0);
        sc = sc * (0.30 + 0.95 * li) + vec3<f32>(0.40, 0.50, 0.48) * pow(li, 16.0) * 0.55;
        c = mix(c, sc, aa(ds));
        al = max(al, aa(ds));
    } else { c *= 0.60 + 0.40 * smoothstep(0.0, 0.14 * L, ds); }
    return Fish(c * al, al);
}

// a coral that branches in one plane: x distance to the bark in pixels, y how far across the branch, z how far up
fn tree(p0: vec2<f32>, len0: f32, th0: f32, ang: f32, shrink: f32, n: i32) -> vec3<f32> {
    var p = p0;
    var l = len0;
    var th = th0;
    var best = vec3<f32>(99.0, 0.0, 0.0);
    for (var i = 0; i < 7; i++) {
        if (i >= n) { break; }
        let k = clamp(p.y / l, 0.0, 1.0);
        let w = max(th * (1.0 - 0.25 * k), 0.62);
        let e = vec2<f32>(p.x, p.y - l * k);
        let d = length(e) - w;
        if (d < best.x) { best = vec3<f32>(d, e.x / w, (f32(i) + k) / f32(n)); }
        p.y -= l * 0.92;
        let side = select(-1.0, 1.0, p.x > 0.0);
        p = rot(vec2<f32>(abs(p.x), p.y), -ang * (1.0 + 0.22 * side * sin(f32(i) * 2.3 + 1.0)));
        l *= shrink * (1.0 + 0.12 * side);
        th *= 0.80;
    }
    return best;
}

const AB = array<vec4<f32>, 17>(
            vec4<f32>(6.0, 58.0, 74.0, 76.0), vec4<f32>(66.0, 26.0, 48.0, 44.0), vec4<f32>(-10.0, 34.0, 80.0, 66.0), vec4<f32>(-84.0, 14.0, 42.0, 32.0),
            vec4<f32>(20.0, 124.0, 36.0, 26.0), vec4<f32>(66.0, 66.0, 27.0, 24.0), vec4<f32>(116.0, 12.0, 26.0, 22.0), vec4<f32>(30.0, 26.0, 34.0, 30.0),
            vec4<f32>(-32.0, 88.0, 30.0, 24.0), vec4<f32>(-74.0, 42.0, 27.0, 23.0), vec4<f32>(-16.0, 40.0, 34.0, 30.0), vec4<f32>(-122.0, 6.0, 24.0, 17.0),
            vec4<f32>(88.0, 2.0, 24.0, 17.0), vec4<f32>(-52.0, 6.0, 34.0, 25.0), vec4<f32>(46.0, 92.0, 15.0, 13.0), vec4<f32>(-150.0, -1.0, 14.0, 10.0), vec4<f32>(152.0, -2.0, 13.0, 10.0));
const AM = array<vec2<f32>, 17>(
            vec2<f32>(0.0, 0.0), vec2<f32>(0.0, 8.0), vec2<f32>(0.0, 0.0), vec2<f32>(0.0, 8.0),
            vec2<f32>(3.0, 30.0), vec2<f32>(1.0, 44.0), vec2<f32>(2.0, 40.0), vec2<f32>(2.5, 58.0),
            vec2<f32>(1.5, 40.0), vec2<f32>(3.5, 48.0), vec2<f32>(1.0, 58.0), vec2<f32>(0.0, 40.0),
            vec2<f32>(3.5, 66.0), vec2<f32>(2.0, 70.0), vec2<f32>(2.0, 60.0), vec2<f32>(0.0, 60.0), vec2<f32>(0.0, 60.0));
const AP = array<vec4<f32>, 4>(vec4<f32>(94.0, 34.0, 25.0, 2.3), vec4<f32>(-98.0, 26.0, 21.0, 2.0), vec4<f32>(44.0, 104.0, 15.0, 3.0), vec4<f32>(-60.0, 60.0, 17.0, 3.2));
const AK = array<vec4<f32>, 4>(vec4<f32>(-112.0, 0.55, 0.62, 230.0), vec4<f32>(20.0, 0.45, 0.70, 250.0), vec4<f32>(-58.0, 0.10, 1.0, 262.0), vec4<f32>(-16.0, 0.0, 1.12, 330.0));
const AS = array<vec4<f32>, 8>(
                vec4<f32>(2.0, 26.0, 0.17, 0.30), vec4<f32>(1.0, 23.0, 0.57, 0.26),
                vec4<f32>(2.0, 40.0, 0.57, 0.08), vec4<f32>(1.0, 33.0, 0.45, 0.06), vec4<f32>(0.0, 35.0, 0.16, 0.05),
                vec4<f32>(1.0, 37.0, 0.44, 0.0), vec4<f32>(2.0, 44.0, 0.14, 0.0), vec4<f32>(0.0, 43.0, 0.51, 0.0));
const AU = array<f32, 8>(0.10, 0.70, 0.70, 0.50, 0.29, 0.44, 0.27, 0.51);   // their heights when the deck stands upright
struct Swim { p: vec2<f32>, v: vec2<f32> }
fn swim(i: f32, c: vec2<f32>, a: vec2<f32>, hz: f32) -> Swim {
    let k = vec4<f32>(hz, hz * 2.37, hz * 1.63, hz * 3.71);
    let o = vec4<f32>(hash(vec2<f32>(i, 1.0)), hash(vec2<f32>(i, 2.0)), hash(vec2<f32>(i, 3.0)), hash(vec2<f32>(i, 4.0))) * TAU;
    let g = vec4<f32>(ph(k.x), ph(k.y), ph(k.z), ph(k.w)) + o;
    let s = sin(g);
    let q = cos(g) * k * TAU;
    return Swim(c + a * vec2<f32>(s.x + 0.16 * s.y, 0.7 * s.z + 0.3 * s.w), a * vec2<f32>(q.x + 0.16 * q.y, 0.7 * q.z + 0.3 * q.w));
}

// --- a press: a finger on the glass, with a pinch of food. `pg`: where (view), its age; `pn` how many live (0: costs nothing)
const LAST: f32 = 4.0;
var<private> pn: i32;
var<private> calm: f32;                                    // 1 behind an icon, 0 on an empty key and at a window's edge
fn pg(i: i32) -> vec3<f32> { let a = f.aux[i]; let t = f.time - a.z; return vec3<f32>(to_view(a.xy), select(99.0, t, a.w > 0.5 && t >= 0.0)); }
fn ss(a: f32, b: f32, t: f32) -> vec2<f32> { let x = clamp((t - a) / (b - a), 0.0, 1.0); return vec2<f32>(x * x * (3.0 - 2.0 * x), 6.0 * x * (1.0 - x) / (b - a)); }
// what a fish at home in h does: away at once, then back, curious, closer than it was, then home
fn stir(h: vec2<f32>, seed: f32) -> Swim {
    var o = Swim(vec2<f32>(0.0), vec2<f32>(0.0));
    for (var i = 0; i < pn; i++) {
        let d = h - pg(i).xy;
        let r = length(d);
        let u = d / sqrt(r * r + 200.0);
        let t = pg(i).z - r * 0.0011;
        let a = ss(0.0, 0.42, t);
        let b = ss(0.62 + 0.25 * seed, 1.75 + 0.3 * seed, t);
        let e = ss(2.55 + 0.3 * seed, 3.62, t);
        let go = 132.0 * exp(-r * r / 32000.0);
        let near = max(r - 30.0 - 16.0 * seed, 0.0) * 0.74 * exp(-r * r / 40000.0);
        o.p += u * (go * a.x * (1.0 - b.x) - near * b.x * (1.0 - e.x));
        o.v += u * (go * (a.y * (1.0 - b.x) - a.x * b.y) - near * (b.y * (1.0 - e.x) - b.x * e.y));
    }
    let m = 1.0 / sqrt(1.0 + dot(o.p, o.p) / 9000.0);
    return Swim(o.p * m, o.v * m);
}
// three more beats of the tail for everyone who felt it (whole ones: nothing jumps when it is over)
fn hurry() -> f32 { return 3.0 * TAU * (ss(0.0, 1.3, pg(0).z).x + ss(0.0, 1.3, pg(1).z).x + ss(0.0, 1.3, pg(2).z).x + ss(0.0, 1.3, pg(3).z).x); }
// one press's push at q: how far it bends the picture (xy), the light on its crest, the touch itself
fn wave(i: i32, q: vec2<f32>) -> vec4<f32> {
    let m = pg(i);
    let t = m.z;
    let d = q - m.xy;
    let r = length(d);
    let s = r - 12.0 - 215.0 * t * (1.0 - 0.10 * t);
    let far = exp(-r / 210.0) * smoothstep(0.0, 0.07, t) * smoothstep(1.9, 0.9, t);
    let wv = cos(s * 0.115) * exp(-min(s * s / 1500.0, 60.0)) * far;
    // the light net shivers on after it
    let sh = 1.5 * vec2<f32>(sin(q.y * 0.16 + t * 15.0), cos(q.x * 0.14 + t * 13.0)) * exp(-r * r / 15000.0) * smoothstep(0.05, 0.3, t) * smoothstep(1.9, 0.4, t);
    return vec4<f32>(sh - d / (r + 6.0) * wv * 8.5, max(wv, 0.0) * wv, exp(-r * r / 1500.0) * smoothstep(0.0, 0.05, t) * exp(-t * 3.6));
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    tw = f.time - 4096.0 * floor(f.time / 4096.0);
    let V = view_size();

    // the keys' middles with an icon are calm; the live presses
    let pp = vec2<f32>(f32(id.x), f32(id.y)) + 0.5;
    let kc = abs(pp - 100.0 * floor(pp / vec2<f32>(100.0, 99.0)) * vec2<f32>(1.0, 0.99) - vec2<f32>(39.5, 37.5));
    calm = filled(pp) * (1.0 - smoothstep(22.0, 37.0, length(max(kc - 8.0, vec2<f32>(0.0))) + 8.0));
    let on = vec4<f32>(f.time) - vec4<f32>(f.aux[0].z, f.aux[1].z, f.aux[2].z, f.aux[3].z);
    let lit = vec4<f32>(f.aux[0].w, f.aux[1].w, f.aux[2].w, f.aux[3].w) > vec4<f32>(0.5);
    let ok = vec4<i32>(1, 2, 3, 4) * vec4<i32>(lit & (on >= vec4<f32>(0.0)) & (on < vec4<f32>(LAST)));
    pn = max(max(ok.x, ok.y), max(ok.z, ok.w));
    let q0 = to_view(pp);
    // the push runs out through the water: it bends the picture and gathers the light on its crest
    let push = wave(0, q0) + wave(1, q0) + wave(2, q0) + wave(3, q0);
    let q = q0 + push.xy * (1.0 - 0.6 * calm);
    let crest = push.z;
    let touch = push.w;
    let live = 1.0 - calm;
    let wide = select(0.0, 95.0, pn > 0);
    let fast = hurry();
    let up = V.y > V.x;
    let k = select(1.0, 0.80, up);                         // the reef stands closer together upright
    let g = q.y - V.y;                                     // height over the lower edge, negative up
    let yy = q.y / V.y;

    // --- the water and the sun over it
    let sun = vec2<f32>(V.x * 0.40, -46.0);
    let to = q - sun;
    let far = length(to * vec2<f32>(0.75, 1.0)) / V.y;
    var water = mix(vec3<f32>(0.045, 0.27, 0.42), vec3<f32>(0.014, 0.090, 0.215), smoothstep(0.0, 0.95, yy));
    water = mix(water, vec3<f32>(0.010, 0.045, 0.13), smoothstep(0.35, 1.25, far) * 0.75);
    water += vec3<f32>(0.20, 0.46, 0.46) * exp(-far * 3.6);
    water += vec3<f32>(0.020, 0.085, 0.105) * exp(-abs(g + 78.0) / 46.0) * exp(-pow((q.x - V.x * 0.5) / 190.0, 2.0));
    var c = water;
    // the surface seen from below
    let cz = 60.0 / (q.y + 9.0);
    let sw = vnoise(vec2<f32>((q.x - sun.x) * cz * 0.035 + 1.2 * sin(ph(0.013)), cz * 2.6 + 3.0 * sin(ph(0.009)))) * 0.6
        + vnoise(vec2<f32>((q.x - sun.x) * cz * 0.075 - 1.5 * sin(ph(0.017)), cz * 5.0 + 2.0 * cos(ph(0.021)))) * 0.4;
    c += vec3<f32>(0.45, 0.80, 0.78) * mix(smoothstep(0.52, 0.80, sw), 0.22, calm) * exp(-q.y / 13.0) * (0.30 + 0.9 * exp(-abs(to.x) / 90.0));
    // shafts
    let ang = to.x / (to.y + 30.0);
    let r1 = vnoise(vec2<f32>(ang * 6.0 + 1.3 * sin(ph(0.0071)), 4.0 + 2.5 * sin(ph(0.011))));
    let r2 = vnoise(vec2<f32>(ang * 15.0 - 1.6 * sin(ph(0.0093)), 9.0 + 2.5 * cos(ph(0.016))));
    let shaft = smoothstep(0.30, 0.95, mix(r1 * 0.62 + r2 * 0.42, 0.50, calm)) * exp(-far * 1.35) * smoothstep(1.5, 0.3, abs(ang));
    c += vec3<f32>(0.26, 0.56, 0.58) * shaft * 0.62;

    // --- two ridges in the haze
    let gx = q.x - V.x * 0.5;
    let hz1 = 84.0 + 34.0 * fbm(vec2<f32>(gx * 0.017 + 5.0, 1.0)) + 13.0 * vnoise(vec2<f32>(gx * 0.11, 2.0)) + 26.0 * smoothstep(60.0, 190.0, abs(gx - 20.0));
    c = mix(c, water * 0.62 + vec3<f32>(0.0, 0.018, 0.040), smoothstep(-1.5, 2.5, g + hz1) * 0.62);
    let hz2 = 50.0 + 34.0 * fbm(vec2<f32>(gx * 0.028 + 1.0, 8.0)) + 12.0 * vnoise(vec2<f32>(gx * 0.19, 5.0)) + 30.0 * smoothstep(40.0, 200.0, abs(gx));
    let m2 = smoothstep(-1.0, 1.5, g + hz2);
    let tx2 = fbm(vec2<f32>(gx * 0.12, g * 0.16));
    c = mix(c, water * 0.55 + vec3<f32>(0.010, 0.045, 0.075) + vec3<f32>(0.03, 0.09, 0.11) * smoothstep(0.45, 0.8, tx2) * smoothstep(14.0, 0.0, g + hz2), m2 * 0.85);

    // --- a turtle far out, now and then
    let ts = swim(5.0, vec2<f32>(0.5, 0.42) * V, vec2<f32>(0.62, 0.10) * V, 0.0061);
    let te = q - ts.p;
    if (abs(te.x) < 42.0 && abs(te.y) < 32.0 && live > 0.0) {
        let tn = ts.v.x / sqrt(ts.v.x * ts.v.x + 1.5);
        var l = rot(vec2<f32>(te.x * select(-1.0, 1.0, tn >= 0.0), te.y), clamp(ts.v.y / (abs(ts.v.x) + 4.0), -0.4, 0.4) - 0.16);
        var tt = turtle(vec2<f32>(l.x / max(abs(tn), 0.35), l.y / 0.62), 17.0, ph(0.24) + fast / 3.0);
        tt.c *= live;
        tt.a *= live;
        c = c * (1.0 - tt.a) + mix(tt.c, water * 1.1 * tt.a, 0.42);
    }

    // --- a far shoal, hundreds of small silver backs that turn as one
    let sh = swim(9.0, vec2<f32>(0.56, 0.46) * V, vec2<f32>(0.30, 0.10) * V, 0.0083);
    // a press opens a hole in it that closes again
    var so = q - sh.p;
    var gap = live;
    for (var i = 0; i < pn; i++) {
        let d = q - pg(i).xy;
        let r = length(d);
        let hr = 58.0 * ss(0.0, 0.5, pg(i).z).x * (1.0 - ss(1.1, 3.2, pg(i).z).x);
        so += d / max(r, 1.0) * (sqrt(max(r * r - hr * hr, 0.0)) - r);
        gap *= smoothstep(hr - 5.0, hr + 1.0, r + 1.0);
    }
    so = rot(so, 0.22 * sin(ph(0.019)) + 0.10 * sin(so.x * 0.03 + ph(0.05)));
    so.y += 7.0 * sin(so.x * 0.035 + ph(0.043));
    let sr = length(so / vec2<f32>(74.0, 27.0 + 6.0 * sin(ph(0.027))));
    if (sr < 1.25 && gap > 0.0) {
        let sd = select(-1.0, 1.0, sh.v.x >= 0.0);
        for (var m = 0; m < 2; m++) {
            let gp = so / vec2<f32>(9.0, 5.6) + f32(m) * vec2<f32>(0.5, 0.5) + vec2<f32>(0.0, 0.0);
            let ic = floor(gp);
            let h1 = hash(ic + f32(m) * 41.0 + 3.0);
            let h2 = hash(ic.yx + f32(m) * 17.0 + 60.0);
            if (sr + 0.35 * h1 > 1.12) { continue; }
            let e = (gp - ic - 0.5 - 0.42 * (vec2<f32>(h1, h2) - 0.5) - 0.06 * sin(ph(0.21) + h1 * TAU)) * vec2<f32>(9.0 * sd, 5.6);
            let bd = abs(e.y) - 1.25 * (1.0 - e.x * e.x / 10.0) ;
            let tl = max(abs(e.y) - 0.35 * (-e.x - 2.2), abs(e.x + 3.6) - 1.0);
            let al = max(aa(max(bd, abs(e.x) - 3.2)), aa(tl) * 0.7);
            let flash = pow(0.5 + 0.5 * sin(so.x * 0.055 + so.y * 0.05 - ph(0.16) + h1 * 0.9), 5.0);
            c = mix(c, water * 1.15 + vec3<f32>(0.05, 0.12, 0.15) + vec3<f32>(0.38, 0.52, 0.52) * flash * step(e.y, 0.6), al * 0.85 * gap);
        }
    }

    // --- the sand, running back into the blue
    let dune = 60.0 + 5.0 * sin(gx * 0.021 + 1.0) + 2.0 * sin(gx * 0.05);
    let dp = clamp((g + dune) / dune, 0.0, 1.0);
    let z = 1.0 / (dp + 0.16);
    let w = vec2<f32>(gx * z * 0.030, z * 5.0);
    var play = 0.10;
    if (live > 0.0) { play = mix(0.10, net(select(q * 0.052 + vec2<f32>(1.0, 4.0), w * vec2<f32>(2.1, 1.5), g > -dune)), live); }
    play *= 1.0 + 1.6 * min(crest + touch, 1.0);
    if (g > -dune - 2.0) {
        let rip = sin(w.y * 7.0 + 2.6 * vnoise(w * vec2<f32>(1.2, 0.8)) + w.x * 0.8);
        let grain = vnoise(vec2<f32>(gx * 0.55, g * 0.9));
        var sand = vec3<f32>(0.56, 0.47, 0.34) * (0.66 + 0.09 * rip * smoothstep(0.0, 0.4, dp) + 0.10 * grain);
        sand *= 0.72 + 0.55 * exp(-pow((gx + 30.0) / 130.0, 2.0));
        sand += vec3<f32>(0.62, 0.74, 0.60) * play * 0.85 * smoothstep(0.0, 0.25, dp) * (0.45 + 0.7 * exp(-pow((gx + 20.0) / 150.0, 2.0)));
        c = mix(c, mix(water + vec3<f32>(0.02, 0.05, 0.06), sand, smoothstep(0.0, 0.45, dp) * 0.94), smoothstep(-2.0, 2.0, g + dune));
    }

    // --- the reef: rounded bodies, the nearest wins
    var reef = vec4<f32>(0.0);
    let bump = fbm(q * 0.10) - 0.5;
    let bumpf = vnoise(q * 0.42) - 0.5;
    if (g > -190.0) {
        // x from the left edge (negative: from the right one), height, radii; kind, depth, colour seed
        var bz = -999.0;
        var second = -999.0;
        var bi = -1;
        var be = vec2<f32>(0.0);
        var outer = 99.0;
        for (var i = 0; i < 17; i++) {
            let b = AB[i];
            let cx = select(b.x * k, V.x + b.x * k, b.x < 0.0);
            let e = vec2<f32>(q.x - cx, g + b.y) / b.zw;
            let rough = select(0.10, 0.55, AM[i].x < 0.4);
            let lob = select(0.075 * sin(atan2(e.y, e.x) * 5.0 + f32(i) * 2.0) + 0.05 * sin(atan2(e.y, e.x) * 8.0 + f32(i)), 0.0, AM[i].x < 0.4);
            let l = length(e) + bump * rough + bumpf * rough * 0.18 + lob * smoothstep(0.3, 1.0, length(e));
            let d = (l - 1.0) * min(b.z, b.w);
            outer = min(outer, d);
            if (l < 1.0) {
                let z = AM[i].y + b.w * 0.8 * sqrt(1.0 - l * l);
                if (z > bz) { second = bz; bz = z; bi = i; be = e * (l / max(length(e), 0.01)); } else { second = max(second, z); }
            }
        }
        if (bi >= 0) {
            let mt = AM[bi].x;
            let r = AB[bi].zw;
            let nz = sqrt(max(1.0 - dot(be, be), 0.0));
            let sph = be / (0.55 + 0.45 * nz) * r;           // the skin's own place, wrapped round
            var n = vec3<f32>(be, nz + 0.12);
            var al = vec3<f32>(0.0);
            var ao = 1.0;
            if (mt < 0.4) {                                  // stone, grown over
                let a = fbm(sph * 0.13 + 3.0);
                let b2 = vnoise(sph * 0.33 + 9.0);
                al = mix(vec3<f32>(0.27, 0.23, 0.32), vec3<f32>(0.52, 0.25, 0.42), smoothstep(0.48, 0.66, a));
                al = mix(al, vec3<f32>(0.20, 0.34, 0.22), smoothstep(0.55, 0.75, b2) * 0.7);
                let gx1 = vnoise(sph * 0.22 + vec2<f32>(0.6, 0.0)) - vnoise(sph * 0.22 - vec2<f32>(0.6, 0.0));
                let gy1 = vnoise(sph * 0.22 + vec2<f32>(0.0, 0.6)) - vnoise(sph * 0.22 - vec2<f32>(0.0, 0.6));
                n += vec3<f32>(-gx1, -gy1, 0.0) * 1.3;
                ao = 0.55 + 0.7 * a;
            } else if (mt < 1.8) {                           // brain coral
                let wv = (sph.x * 0.55 + sph.y * 0.35) * 0.55 + vnoise(sph * 0.13 + mt * 7.0) * 13.0 + vnoise(sph * 0.27) * 4.0;
                let m = mix(0.3, sin(wv), smoothstep(0.12, 0.45, nz));
                al = select(mix(vec3<f32>(0.34, 0.36, 0.12), vec3<f32>(0.84, 0.76, 0.34), smoothstep(-0.95, 0.1, m)), mix(vec3<f32>(0.10, 0.36, 0.36), vec3<f32>(0.34, 0.78, 0.66), smoothstep(-0.95, 0.1, m)), mt > 1.2);
                ao = 0.84 + 0.18 * m;
            } else {                                         // polyps: small round heads side by side
                let sz = select(4.6, 7.0, mt > 2.8);
                let s2 = sph / sz;
                let ic = floor(s2);
                var bd = 9.0;
                var bo = vec2<f32>(0.0);
                for (var j = 0; j < 9; j++) {
                    let cc = ic + vec2<f32>(f32(j % 3) - 1.0, f32(j / 3) - 1.0);
                    let o = s2 - cc - 0.06 - 0.88 * vec2<f32>(hash(cc * 1.37 + mt * 11.3 + 5.1), hash(cc.yx * 2.11 + 31.7));
                    let dd = dot(o, o);
                    if (dd < bd) { bd = dd; bo = o; }
                }
                bd = sqrt(bd);
                n += vec3<f32>(bo * 1.1, 0.0);
                ao = 1.12 - 0.72 * smoothstep(0.25, 0.85, bd) * smoothstep(0.05, 0.40, nz);
                n += vec3<f32>(bumpf, vnoise(sph * 0.11 + 4.0) - 0.5, 0.0) * 0.8;
                var a1 = vec3<f32>(0.86, 0.40, 0.18);
                if (mt > 2.2) { a1 = vec3<f32>(0.40, 0.34, 0.80); }
                if (mt > 2.8) { a1 = vec3<f32>(0.88, 0.34, 0.52); }
                if (mt > 3.2) { a1 = vec3<f32>(0.92, 0.66, 0.34); }
                al = mix(a1, a1 * 0.4 + 0.52, smoothstep(0.34, 0.08, bd) * 0.75);
            }
            n = normalize(n + vec3<f32>(vnoise(sph * 0.07 + 11.0) - 0.5, vnoise(sph * 0.07 + 27.0) - 0.5, 0.0) * 0.8);
            let dif = max(dot(n, vec3<f32>(select(0.42, -0.42, q.x > V.x * 0.5), -0.78, 0.46)), 0.0);
            let lit = play * max(-n.y, 0.0);
            var o = al * ao * (vec3<f32>(0.10, 0.17, 0.27) + vec3<f32>(0.92, 0.95, 0.80) * dif * (0.90 + 0.8 * lit));
            o += vec3<f32>(0.10, 0.28, 0.34) * pow(1.0 - n.z, 3.0) * max(-n.y, 0.0) * 1.4;
            o *= 0.42 + 0.58 * smoothstep(0.0, 13.0, bz - second);   // shade where one leans on another
            o *= 0.78 + 0.30 * smoothstep(-2.0, -64.0, g);
            o = mix(o, water, clamp(0.30 - AM[bi].y * 0.0045, 0.0, 0.3));
            reef = vec4<f32>(o, aa(outer));
        }
    }

    // --- corals that branch: a sea fan, a staghorn, another fan; they stand behind the round ones
    var br = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let b = AP[i];
        let bx = select(b.x * k, V.x + b.x * k, b.x < 0.0);
        var e = vec2<f32>(q.x - bx, -(g + b.y));
        if (abs(e.x) > 75.0 || e.y < -8.0 || e.y > 100.0) { continue; }
        let soft = i < 2;
        e.x -= select(0.010, 0.055, soft) * e.y * e.y * 0.10 * live * sin(ph(0.09) + f32(i) * 2.0 + e.y * 0.02) + 2.5 * (vnoise(e * 0.07 + f32(i) * 9.0) - 0.5);
        let t = tree(e, b.z, b.w, select(0.52, 0.36, soft), select(0.80, 0.80, soft), select(5, 7, soft));
        if (t.x < 0.6) {
            var tc = mix(vec3<f32>(0.40, 0.05, 0.24), vec3<f32>(1.0, 0.36, 0.56), t.z);
            if (i == 1) { tc = mix(vec3<f32>(0.42, 0.13, 0.05), vec3<f32>(1.0, 0.62, 0.20), t.z); }
            if (i == 2) { tc = mix(vec3<f32>(0.32, 0.24, 0.16), vec3<f32>(0.96, 0.88, 0.70), t.z * t.z); }
            if (i == 3) { tc = mix(vec3<f32>(0.16, 0.18, 0.42), vec3<f32>(0.62, 0.74, 1.0), t.z * t.z); }
            let sh = 0.50 + 0.50 * sqrt(max(1.0 - t.y * t.y, 0.0)) - 0.22 * t.y * select(-1.0, 1.0, q.x > V.x * 0.5);
            br = mix(br, vec4<f32>(mix(tc * sh, water, 0.14), 1.0), aa(t.x));
        }
    }

    // --- kelp: broad leaves on long stems, light through them
    var kelp = vec4<f32>(0.0);
    let still = live;
    for (var i = 0; i < 4; i++) {
        let b = AK[i];
        let fi = f32(i);
        let hh = -g;
        let topp = b.w * select(1.0, 1.5, up);
        if (hh > topp + 20.0) { continue; }
        let bend = (sin(ph(0.055) + fi * 1.9 + hh * 0.011) * hh * 0.045 + sin(ph(0.031) + fi + hh * 0.021) * 5.0) * still;
        let x = q.x - (select(b.x * k, V.x + b.x * k, b.x < 0.0) + bend);
        if (abs(x) > 60.0 * b.z) { continue; }
        let stepv = 19.0 * b.z;
        let n0 = floor(hh / stepv);
        for (var m = -2; m <= 0; m++) {
            let nn = n0 + f32(m);
            if (nn < 2.0 || nn * stepv > topp) { continue; }
            let odd = nn - 2.0 * floor(nn * 0.5);
            let side = odd * 2.0 - 1.0;
            let rr = hash(vec2<f32>(nn, fi + 40.0));
            var e = vec2<f32>(x * side, hh - nn * stepv);
            e = rot(e, 0.62 + 0.35 * rr + 0.13 * still * sin(ph(0.10) + nn * 1.3 + fi));
            let len = (40.0 + 14.0 * rr) * b.z;
            let u = e.x / len;
            if (u < 0.0 || u > 1.0) { continue; }
            let my = e.y + 9.0 * b.z * u * u * (1.0 + 0.5 * still * sin(ph(0.13) + nn * 2.1)) - 3.0 * b.z * sin(u * 3.1);
            let wd = 7.4 * b.z * pow(sin(3.14159 * pow(u, 0.62)), 0.8) + 0.35 * sin(u * 21.0 + nn);
            let d = (abs(my) - wd) * 0.86;
            if (d < 0.6) {
                let across = my / max(wd, 0.5);
                var lc = mix(vec3<f32>(0.10, 0.25, 0.08), vec3<f32>(0.56, 0.60, 0.16), 0.40 + 0.35 * across + 0.25 * u);
                lc *= 0.80 + 0.20 * cos(across * 9.0 + u * 9.0);
                lc += vec3<f32>(0.20, 0.22, 0.06) * smoothstep(1.2, 0.2, abs(my));
                lc *= 0.55 + 0.75 * smoothstep(20.0, 240.0, hh);
                lc += vec3<f32>(0.20, 0.26, 0.06) * shaft;
                kelp = mix(kelp, vec4<f32>(mix(lc, water, b.y), 1.0), aa(d) * 0.94);
            }
        }
        let sd = abs(x) - 1.5 * b.z;
        if (hh < topp) { kelp = mix(kelp, vec4<f32>(mix(vec3<f32>(0.34, 0.34, 0.12) * (1.0 - 0.3 * x), water, b.y), 1.0), aa(sd)); }
    }

    // --- the fish; the school first, then the reef before it, then the large ones
    let sc = swim(77.0, vec2<f32>(0.50, 0.33) * V, vec2<f32>(0.36, 0.13) * V, 0.0135);
    for (var i = 0; i < 26; i++) {
        if (i == 18) {
            c = c * (1.0 - kelp.a) + kelp.rgb;
            c = c * (1.0 - br.a) + br.rgb;
            var shy = 0.0;
            for (var j = 0; j < pn; j++) { let m = pg(j); let md = m.xy - vec2<f32>(100.0, V.y - 60.0); shy += 46.0 * ss(0.0, 0.22, m.z).x * (1.0 - ss(1.6, 3.8, m.z).x) * exp(-dot(md, md) / 26000.0); }
            let out = 26.0 + 17.0 * sin(ph(0.017) + 1.2) + 4.0 * sin(ph(0.061)) - shy;
            let ex = q.x - (62.0 * k + 22.0);
            let ec = -61.0 - 5.0 * sin(ex * 0.055 + 0.4) + 2.0 * sin(ph(0.10) - ex * 0.05);
            let eu = (out + 12.0 - ex) ;                       // from the tip of the nose back
            if (ex > -20.0 && eu > -2.0 && abs(g - ec) < 14.0) {
                let gape = 1.5 + 0.9 * sin(ph(0.21));
                let yv = g - ec;
                let hw = 7.4 * pow(clamp(eu / 13.0, 0.0, 1.0), 0.42) * (1.0 + 0.10 * smoothstep(20.0, 10.0, eu));
                let v = clamp(yv / max(hw, 0.1), -1.0, 1.0);
                let sp = vnoise(vec2<f32>(eu * 0.75, yv * 0.75 + 20.0));
                var mc = mix(vec3<f32>(0.90, 0.70, 0.20), vec3<f32>(0.20, 0.11, 0.05), smoothstep(0.56, 0.68, sp) * smoothstep(9.0, 15.0, eu));
                mc *= 0.30 + 0.85 * max(-0.62 * v + 0.62 * sqrt(1.0 - v * v), 0.0) + 0.12 * max(v, 0.0);
                let mo = abs(yv - 1.8 - 0.10 * eu) - gape * (1.0 - eu / 10.0);
                mc = mix(mc, vec3<f32>(0.14, 0.03, 0.05), aa(mo) * step(eu, 10.0));
                let ey = length(vec2<f32>(eu - 7.6, yv + 2.7));
                mc = mix(mc, vec3<f32>(0.92, 0.92, 0.80), aa(ey - 2.3));
                mc = mix(mc, vec3<f32>(0.02), aa(ey - 1.3));
                c = mix(c, mc, aa(abs(yv) - hw) * step(0.0, eu) * live);
            }
            c = mix(c, reef.rgb, reef.a);
            let sf = (q - vec2<f32>(V.x * 0.335, V.y - 17.0)) / vec2<f32>(1.0, 0.62);
            let sl = length(sf);
            if (sl < 19.0) {
                let sa = atan2(sf.y, sf.x) + 0.5;
                let fa = abs(fract(sa / TAU * 5.0) - 0.5) * TAU / 5.0;
                let arm = vec2<f32>(sl * cos(fa), sl * sin(fa));
                let aw = 4.4 * (1.0 - arm.x / 21.0);
                let ds = max(arm.y - aw, arm.x - 14.5) * 0.8;
                c *= 1.0 - 0.40 * smoothstep(4.0, -1.0, ds - 0.8);
                let t = clamp(arm.y / aw, 0.0, 1.0);
                var stc = mix(vec3<f32>(0.98, 0.46, 0.16), vec3<f32>(0.62, 0.15, 0.10), t * t);
                stc = mix(stc, vec3<f32>(1.0, 0.84, 0.56), 0.8 * aa(length(vec2<f32>((fract(arm.x / 3.0) - 0.5) * 3.0, arm.y)) - 0.7));
                c = mix(c, stc * (0.92 - 0.25 * sf.y / 15.0), aa(ds));
            }
        }
        if (live <= 0.0) { continue; }
        let fi = f32(i);
        var w = sc;
        var kind = 3;
        var L = 10.5;
        var fog = 0.16;
        if (i < 18 && (abs(q.x - sc.p.x) > 100.0 + wide || abs(q.y - sc.p.y) > 60.0 + wide)) { continue; }
        let hs = hash(vec2<f32>(fi, 9.0));
        if (i < 18) {
            let o = vec2<f32>(hash(vec2<f32>(fi, 5.0)) - 0.5, hash(vec2<f32>(fi, 6.0)) - 0.5);
            let el = vec2<f32>((f32(i % 6) - 2.5) * 21.0 + o.x * 15.0, (f32(i / 6) - 1.0) * 19.0 + o.y * 14.0 + 4.0 * f32(i % 2));
            w.p += el * (1.0 + 0.12 * sin(ph(0.04) + 1.0)) + vec2<f32>(4.0, 3.0) * sin(vec2<f32>(ph(0.07), ph(0.09)) + hs * TAU);
            w.v += vec2<f32>((hs - 0.5) * 3.5, 1.5 * cos(ph(0.09) + hs * TAU));
            L = 8.5 + 4.0 * hs;
            fog = 0.34 - 0.24 * hs;
        } else {
            var a = AS[i - 18];
            if (up) { a.z = AU[i - 18]; }
            kind = i32(a.x);
            L = a.y * select(1.0, 0.92, up);
            fog = a.w;
            if (abs(q.y - a.z * V.y) > 0.085 * V.y + L * 1.35 + 36.0 * select(0.0, 1.0, i == 23) + wide) { continue; }
            w = swim(fi, vec2<f32>(0.5, a.z) * V, vec2<f32>(0.47, select(0.055, 0.035, up)) * V, 0.0092 + 0.0037 * hs);
            if (i == 23) { w = swim(21.0, vec2<f32>(0.5, a.z) * V, vec2<f32>(0.47, 0.045) * V, 0.0092 + 0.0037 * hash(vec2<f32>(21.0, 9.0))); w.p += vec2<f32>(50.0, 24.0) + 7.0 * sin(vec2<f32>(ph(0.023), ph(0.031))); }
        }
        if (pn > 0) {
            let away = stir(w.p, hs);
            w.p += away.p;
            w.v += away.v * 0.22;
        }
        let e = q - w.p;
        if (abs(e.x) > L * 1.3 || abs(e.y) > L * 1.35) { continue; }
        let tn = w.v.x / sqrt(w.v.x * w.v.x + 2.5);
        let dir = select(-1.0, 1.0, tn >= 0.0);
        let side = max(abs(tn), 0.20);
        let pitch = clamp(w.v.y / (abs(w.v.x) + 6.0), -0.5, 0.5) * 0.8;
        var l = rot(vec2<f32>(e.x * dir, e.y), pitch);
        l.x /= side;
        let beat = -(ph(select(0.42, 1.15, i < 18) + 0.1 * hs) + hs * TAU + fast);
        var fs = fish(l, kind, L, beat, side, fi);
        fs.c *= live;
        fs.a *= live;
        if (fs.a > 0.0) {
            let glow = 0.88 + 0.55 * shaft + 0.10 * (1.0 - yy) + 0.55 * play * smoothstep(0.25 * L, -0.35 * L, e.y);
            c = c * (1.0 - fs.a) + mix(fs.c * glow, water * fs.a, fog);
        }
    }


    // --- a press: the sand it lifts, more the nearer it is to the ground
    for (var j = 0; j < pn; j++) {
        let t = pg(j).z - 0.05;
        let low = smoothstep(205.0, 45.0, V.y - pg(j).y);
        let e = vec2<f32>(q.x - pg(j).x, g + 14.0);
        if (low <= 0.0 || t <= 0.0 || abs(e.x) > 125.0 || g < -110.0) { continue; }
        let gr = 1.0 - exp(-2.4 * t);
        let R = vec2<f32>(26.0 + 52.0 * gr, 12.0 + 36.0 * gr);
        let de = exp(-dot(e / R, e / R));
        let n = vnoise(e / (13.0 + 9.0 * gr) + vec2<f32>(3.0, 7.0 + 1.1 * t)) * 0.65 + vnoise(e / (5.5 + 3.0 * gr) + vec2<f32>(9.0 - e.x * 0.004 * t, 2.0 + 1.6 * t)) * 0.35;
        let al = smoothstep(0.16, 0.72, de * (0.35 + 1.1 * n)) * smoothstep(0.0, 0.30, t) * smoothstep(3.7, 0.9, t) * low;
        c = mix(c, vec3<f32>(0.74, 0.64, 0.47) * (0.62 + 0.55 * n - 0.004 * e.y), al * 0.80 * (1.0 - 0.6 * calm));
    }

    // --- grass and an anemone at the very front
    if (g > -62.0) {
        for (var i = 0; i < 40; i++) {
            let fi = f32(i);
            let an = i >= 16;
            let h1 = hash(vec2<f32>(fi, 61.0));
            let h2 = hash(vec2<f32>(fi, 62.0));
            var root = vec2<f32>(V.x * 0.69 + (fi - 8.0) * 4.6 * k + 5.0 * h1, 4.0);
            var hgt = 24.0 + 32.0 * h1;
            var th = 2.5;
            var lean = (h2 - 0.5) * 20.0;
            if (an) { let u = (fi - 27.5) / 11.5; root = vec2<f32>(V.x * 0.5 + u * 13.0, -5.0 + 7.0 * (1.0 - u * u)); hgt = 27.0 + 13.0 * h1 - 7.0 * u * u; th = 2.0; lean = u * 24.0 + 5.0 * (h2 - 0.5); }
            let u = (-g - root.y) / hgt;
            if (u < -0.4 || u > 1.08) { continue; }
            let uu = clamp(u, 0.0, 1.0);
            let sway = sin(ph(0.12) + fi * select(0.35, 0.8, an) - uu * 1.6) * uu * uu * select(8.0, 5.0, an) * live;
            let x = q.x - root.x - lean * uu * uu - sway;
            let wd = select(th * (1.0 - uu * uu) + 0.2, th * (0.75 + 0.55 * smoothstep(0.75, 0.95, uu)), an);
            let sl = (2.0 * lean * uu) / hgt;
            let cap = select(0.0, max(u - 1.0, 0.0) * hgt, an);
            let d = length(vec2<f32>(x / sqrt(1.0 + sl * sl), cap)) - wd;
            if (d < 0.6) {
                let nx = clamp(x / wd, -1.0, 1.0);
                var gc = mix(vec3<f32>(0.03, 0.13, 0.08), vec3<f32>(0.34, 0.62, 0.22), uu) * (0.80 - 0.32 * nx);
                if (an) { gc = mix(mix(vec3<f32>(0.18, 0.20, 0.13), vec3<f32>(0.52, 0.72, 0.50), uu), vec3<f32>(0.98, 0.52, 0.78), smoothstep(0.74, 0.92, uu)) * (0.80 - 0.40 * nx) + 0.10 * uu; }
                c = mix(c, gc, aa(d));
            }
        }
    }

    // --- bubbles: a string now and then, from two places
    for (var i = 0; i < 14; i++) {
        if (live <= 0.0) { break; }
        let fi = f32(i);
        let h1 = hash(vec2<f32>(fi, 71.0));
        let life = select(16.0, 32.0, i % 2 == 0);
        let age = fract(tw / life + select(0.0, 0.37, i < 7) + 0.030 * f32(i % 7) + 0.01 * h1) * 1.9;
        if (age > 1.0) { continue; }
        let src = select(0.36, 0.70, i < 7) * V.x;
        let bp = vec2<f32>(src + (h1 - 0.5) * 16.0 + sin(age * 24.0 + fi) * (2.0 + 4.0 * age), V.y - 24.0 - age * (V.y - 14.0));
        let r = 1.5 + 2.4 * h1 + age * 1.2;
        let e = q - bp;
        let bd = length(e);
        if (bd < r + 1.0) {
            let a = aa(bd - r) * live;
            c += vec3<f32>(0.45, 0.75, 0.80) * a * (0.10 + 0.62 * smoothstep(r - 1.8, r, bd) * (0.65 - 0.35 * e.y / r));
            c += vec3<f32>(0.9) * live * aa(length(e + vec2<f32>(r * 0.35, r * 0.40)) - r * 0.22);
        }
    }
    c += vec3<f32>(0.34, 0.66, 0.66) * (crest * (0.62 + 1.1 * play) + 0.42 * touch) * (1.0 - 0.55 * calm);

    // --- a press, before the glass: food that sinks and is eaten, bubbles from under the finger
    for (var j = 0; j < pn; j++) {
        let t = pg(j).z;
        let d = q0 - pg(j).xy;
        let vis = 1.0 - 0.55 * calm;
        if (abs(d.x) < 72.0 && d.y > -52.0 && d.y < 100.0) {
            for (var i = 0; i < 14; i++) {
                let fi = f32(i);
                let h1 = hash(vec2<f32>(fi, 81.0));
                let h2 = hash(vec2<f32>(fi, 82.0));
                let an = fi * 2.4 + h1;
                let out = (18.0 + 40.0 * h2) * (1.0 - exp(-4.5 * t));
                let fp = vec2<f32>(cos(an) * out + 3.0 * sin(t * 3.0 + fi), sin(an) * out * 0.62 + 11.0 * t * (0.7 + 0.6 * h1));
                let e = rot(d - fp, t * (1.2 + 2.0 * h1) + fi);
                let sz = (2.3 + 1.5 * h2) * smoothstep(0.0, 0.10, t) * smoothstep(3.3 - 1.1 * h1, 2.9 - 1.1 * h1, t);
                if (sz < 0.1 || dot(e, e) > 30.0) { continue; }
                let thin = 0.40 + 0.60 * abs(cos(t * (2.0 + h2) + fi));
                let fd = length(vec2<f32>(e.x, e.y / thin)) - sz;
                var fc = mix(vec3<f32>(1.0, 0.36, 0.14), vec3<f32>(1.0, 0.80, 0.26), h1);
                if (i % 5 == 0) { fc = vec3<f32>(0.62, 0.86, 0.34); }
                c = mix(c, fc * (0.70 + 0.45 * thin), aa(fd * 0.8) * vis);
            }
        }
        if (abs(d.x) < 46.0 && d.y < 34.0) {
            for (var i = 0; i < 18; i++) {
                let fi = f32(i);
                let h1 = hash(vec2<f32>(fi, 91.0));
                let h2 = hash(vec2<f32>(fi, 92.0));
                let a = t - 0.045 * fi * (0.6 + 0.8 * h2);
                let life = 1.5 + 1.0 * h2;
                if (a < 0.0 || a > life) { continue; }
                let r = (2.2 + 5.6 * h1 * h1) * smoothstep(0.0, 0.18, a) * (1.0 + 0.16 * a);
                let bp = vec2<f32>((h2 - 0.5) * 40.0 + 4.0 * sin(a * 5.0 + fi * 2.0) * min(a, 1.0), 14.0 * (hash(vec2<f32>(fi, 93.0)) - 0.2) - a * (34.0 + 26.0 * a + 7.0 * r));
                let e = d - bp;
                let bd = length(e);
                if (bd > r + 1.0) { continue; }
                let al = smoothstep(life, life - 0.22, a) * vis;
                c += vec3<f32>(0.45, 0.75, 0.80) * aa(bd - r) * al * (0.09 + 0.80 * smoothstep(r - 2.0, r, bd) * (0.65 - 0.35 * e.y / max(r, 0.5)));
                c += vec3<f32>(0.95) * al * aa(length(e + vec2<f32>(r * 0.35, r * 0.40)) - r * 0.22);
            }
        }
    }
    // the light lies over all of it, and specks drift in it
    c += vec3<f32>(0.10, 0.22, 0.22) * shaft * 0.35;
    c = c / (1.0 + 0.16 * max(c - 0.5, vec3<f32>(0.0)));
    put(id.xy, c);
}
