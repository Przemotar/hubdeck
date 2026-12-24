// Lava lamp, the screensaver of the keys: the inside of the lamp from very near. Molten wax lies glowing at the
// bottom over the bulb, cooled wax hangs at the top; between them drops rise, draw a neck, part, cool from orange
// to magenta, join the wax above and sink again. The wax is a true volume (a smooth union of balls, marched along
// straight rays); a second, dim and blurred plane of it swims far behind.
const TAU: f32 = 6.2831853;
const NB: i32 = 54;            // 15 drops of two or three balls, 5 beads, 6 balls of the bottom wax, 5 of the top
const K: f32 = 7.2;            // how far wax reaches for wax

var<private> ball: array<vec4<f32>, 54>;   // the balls near this ray: place, radius
var<private> kind: array<vec2<f32>, 54>;   // their heat 0..1 and how much they are drawn out upright
var<private> count: i32;
var<private> span: vec2<f32>;               // the depths between which there is wax on this ray
var<private> plain: bool;                   // the last ray met wax face on: one ray is enough there
var<private> halo: vec3<f32>;               // the light the wax throws into the liquid here

const CALM: f32 = 0.92;         // how far the wax sinks into its own glow behind an icon
const SOFT: f32 = 2.3;
const LATER: f32 = 0.0;
fn cut(s: f32) -> f32 { let t = f.time + LATER; return (t - s * floor(t / s)) / s; }      // 0..1, exact after a day too
fn wave(s: f32, a: f32) -> f32 { return sin(TAU * (cut(s) + a)); }

// the wax's colour by its heat, linear light
fn wax(h: f32) -> vec3<f32> {
    let a = mix(vec3<f32>(0.10, 0.004, 0.13), vec3<f32>(0.60, 0.012, 0.17), smoothstep(-0.25, 0.28, h));
    let b = mix(a, vec3<f32>(1.02, 0.050, 0.018), smoothstep(0.22, 0.54, h));
    let c = mix(b, vec3<f32>(1.25, 0.22, 0.010), smoothstep(0.48, 0.82, h));
    return mix(c, vec3<f32>(1.75, 0.66, 0.075), smoothstep(0.78, 1.25, h));
}

// --- a press: the warmth of a finger on the glass. Its wax swells towards the finger, glows, tears off drops that
// rise and melt, and one slow wave goes out through the liquid
const LIFE: f32 = 4.0;
var<private> warm: array<vec3<f32>, 4>;     // the presses alive now: place in the view, age
var<private> hands: i32;
var<private> still: f32;                    // 0..1: the calm behind an icon here

fn feel() {
    hands = 0;
    for (var i = 0; i < 4; i++) {
        let age = f.time - f.aux[i].z;
        if (f.aux[i].w > 0.5 && age >= 0.0 && age < LIFE) {
            warm[hands] = vec3<f32>(to_view(f.aux[i].xy), age);
            hands++;
        }
    }
}
// how strongly the wax is drawn to the finger, over the press
fn draw_in(t: f32) -> f32 { return smoothstep(0.0, 0.42, t) * (1.0 - smoothstep(1.1, 3.0, t)); }
// the wave: x how far it pushes outward at the distance d, y the light of its crest
fn swell(d: f32, t: f32) -> vec2<f32> {
    let s = (d - 14.0 - 92.0 * t) / 23.0;
    let live = smoothstep(0.0, 0.18, t) * exp(-0.55 * t) * (1.0 - smoothstep(2.2, 3.7, t));
    return live * vec2<f32>(exp(-s * s) - 0.5 * exp(-(s + 2.1) * (s + 2.1)), exp(-s * s * 1.6));
}
fn lean(q: vec2<f32>) -> vec2<f32> {
    var o = q;
    for (var i = 0; i < hands; i++) {
        let e = q - warm[i].xy;
        let d = length(e);
        o -= e / max(d, 1.0) * smoothstep(0.0, 24.0, d) * 15.0 * swell(d, warm[i].z).x;
    }
    return o;
}
fn warmth(q: vec2<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    for (var i = 0; i < hands; i++) {
        let t = warm[i].z;
        let d = length(q - warm[i].xy);
        let on = smoothstep(0.0, 0.06, t) * exp(-1.35 * t) * (1.0 - smoothstep(2.0, 3.8, t));
        c += wax(0.84 - 0.18 * t) * on * (0.52 * exp(-d * d / 1900.0) + 0.36 * exp(-d / 50.0));
        c += wax(0.86 - 0.30 * t) * 0.19 * smoothstep(0.1, 0.8, t) * swell(d, t).y;
    }
    return c;
}
// a ball of the press: born from nothing and melting to nothing
fn blob(q: vec2<f32>, b: vec4<f32>, h: f32, st: f32) {
    let l = length((q - b.xy) * vec2<f32>(1.0, 1.0 / st));
    let r = max(b.w, 0.0);
    halo += wax(h * 0.8) * exp(-1.5 * max(l - r * 0.8, 0.0) / (r * 0.55 + 9.0)) * (0.035 + 0.085 * h) * min(r / 14.0, 1.0);
    if (l < r + 30.0 && count < NB) {
        ball[count] = b;
        kind[count] = vec2<f32>(h, st);
        count++;
        let deepness = sqrt(max(r * r - max(l - 12.0, 0.0) * max(l - 12.0, 0.0), 0.0)) + 9.0;
        span = vec2<f32>(min(span.x, b.z - deepness), max(span.y, b.z + deepness));
    }
}

fn add(q: vec2<f32>, b0: vec4<f32>, h0: f32, st: f32) {
    var b = b0;
    var h = h0;
    for (var i = 0; i < hands; i++) {                    // the nearest wax feels the finger
        let e = warm[i].xy - b0.xy;
        let g = draw_in(warm[i].z) * exp(-dot(e, e) / 4600.0);
        b = vec4<f32>(b.xy + e * 0.40 * g, b.z, b.w * (1.0 + 0.24 * g));
        h += 0.55 * g;
    }
    let e = (q - b.xy) * vec2<f32>(1.0, 1.0 / st);
    let l = length(e);
    let g = max(l - b.w * 0.8, 0.0) / (b.w * 0.55 + 9.0);
    halo += wax(h * 0.8) * exp(-g * 1.5) * (0.035 + 0.085 * h) * min(b.w / 20.0, 1.0);
    if (l < b.w + 30.0 && count < NB) {
        ball[count] = b;
        kind[count] = vec2<f32>(h, st);
        count++;
        let deepness = sqrt(max(b.w * b.w - max(l - 12.0, 0.0) * max(l - 12.0, 0.0), 0.0)) + 9.0;
        span = vec2<f32>(min(span.x, b.z - deepness), max(span.y, b.z + deepness));
    }
}

// a drop's way: 0 in the wax below, 1 in the wax above
fn way(p: f32) -> f32 {
    let q = fract(p);
    let a = clamp((q - 0.02) / 0.49, 0.0, 1.0);
    let b = clamp((q - 0.53) / 0.47, 0.0, 1.0);
    return mix(a, a * a * (3.0 - 2.0 * a), 0.55) * (1.0 - mix(b, b * b * (3.0 - 2.0 * b), 0.55));
}

// where all the wax is now: worked out by one pixel for its 256 neighbours (each for itself, it was a third of the picture's cost)
var<workgroup> all_wax: array<vec4<f32>, 54>;
var<workgroup> all_kind: array<vec2<f32>, 54>;
var<private> told: i32 = 0;
fn tell(b: vec4<f32>, h: f32, st: f32) {
    all_wax[told] = b;
    all_kind[told] = vec2<f32>(h, st);
    told++;
}
fn whereabouts(v: vec2<f32>) {
    let cols = select(3.0, 5.0, v.x > v.y);
    let base = cut(118.0);
    for (var i = 0; i < 15; i++) {
        let n = f32(i);
        let r1 = fract(n * 0.7548 + 0.31);
        let r2 = fract(n * 0.5698 + 0.17);
        let big = 12.0 + 22.0 * fract(n * 0.4142 + 0.62);
        let col = n - cols * floor(n / cols);
        // the drops of one column share out its height, so no window stays empty for long
        let p = base + col * 0.4667 + floor(n / cols) * cols / 15.0 + 0.045 * wave(171.0 + n * 23.0, r1);
        let s = way(p);
        let lag = 0.036 + 0.020 * r2 + select(0.0, 0.020, i < 8);
        let s2 = way(p - lag);
        let turn = sin(TAU * p);
        let x = 40.0 + (v.x - 80.0) * col / (cols - 1.0) + (r2 - 0.5) * 26.0 + turn * (9.0 + 9.0 * r1) + 6.0 * wave(23.0 + 3.0 * n, r2);
        let z = 24.0 * turn + (r1 - 0.5) * 16.0;
        let up = smoothstep(-0.25, 0.35, turn);
        let hot = mix(0.30 - 0.16 * s + 0.62 * (1.0 - smoothstep(0.0, 0.22, s)), 0.98 - 0.72 * s, up);
        let st = 1.0 + 0.16 * abs(turn) + 0.05 * wave(9.0 + n, r1);
        tell(vec4<f32>(x, mix(v.y + 12.0, -8.0, s), z, big), hot, st);
        if (i < 8) { tell(vec4<f32>(x + 2.0 * wave(17.0 + n, r2), mix(v.y + 12.0, -8.0, way(p - lag * 0.62)), z, big * 0.36), hot + 0.03, st); }   // the thread between them
        tell(vec4<f32>(x + 5.0 * wave(17.0 + n, r2), mix(v.y + 12.0, -8.0, s2), z, big * 0.56), hot + 0.05, st);
    }
    for (var i = 0; i < 5; i++) {
        let n = f32(i);
        let r1 = fract(n * 0.7548 + 0.52);
        let p = cut(67.0) + n * 0.61803 + 0.05 * wave(97.0 + n * 13.0, r1);
        let s = way(p);
        let turn = sin(TAU * p);
        let x = v.x * (0.12 + 0.19 * n) + 14.0 * wave(31.0 + 5.0 * n, r1);
        tell(vec4<f32>(x, mix(v.y + 6.0, -6.0, s), 26.0 + 10.0 * turn, 4.5 + 4.5 * r1), 0.92 - 0.62 * s, 1.1);
    }
    for (var i = 0; i < 6; i++) {
        let n = f32(i);
        let r1 = fract(n * 0.618 + 0.2);
        let x = v.x * (n + 0.5) / 6.0 + 14.0 * wave(41.0 + 7.0 * n, r1);
        tell(vec4<f32>(x, v.y + 11.0 + 9.0 * wave(29.0 + 4.0 * n, r1), -6.0 + 14.0 * r1, 32.0 + 13.0 * r1), 1.05, 1.0);
    }
    for (var i = 0; i < 5; i++) {
        let n = f32(i);
        let r1 = fract(n * 0.618 + 0.45);
        let x = v.x * (n + 0.5) / 5.0 + 16.0 * wave(47.0 + 6.0 * n, r1);
        tell(vec4<f32>(x, -13.0 + 7.0 * wave(37.0 + 5.0 * n, r1), -8.0 + 14.0 * r1, 20.0 + 15.0 * r1), 0.16, 1.0);
    }
}

fn gather(q: vec2<f32>) {
    count = 0;
    span = vec2<f32>(99.0, -99.0);
    halo = vec3<f32>(0.0);
    for (var i = 0; i < NB; i++) { add(q, all_wax[i], all_kind[i].x, all_kind[i].y); }
}

const DROP: array<vec3<f32>, 7> = array<vec3<f32>, 7>(      // how far aside, how fast up, how big
    vec3<f32>(-78.0, 28.0, 12.5), vec3<f32>(70.0, 36.0, 11.5), vec3<f32>(-28.0, 58.0, 12.5), vec3<f32>(108.0, 16.0, 10.5),
    vec3<f32>(20.0, 66.0, 10.5), vec3<f32>(-114.0, 12.0, 10.0), vec3<f32>(46.0, 50.0, 8.5));
fn fingers(q: vec2<f32>) {
    for (var i = 0; i < hands; i++) {
        let c = warm[i].xy;
        let t = warm[i].z;
        if (abs(q.x - c.x) > 175.0 || q.y - c.y > 80.0 || c.y - q.y > 225.0) { continue; }
        let g = smoothstep(-0.05, 0.36, t) * smoothstep(0.0, 0.05, t) * (1.0 - smoothstep(1.0, 2.7, t));
        let bob = sin(t * 5.2) * exp(-1.1 * t);
        blob(q, vec4<f32>(c.x, c.y + 4.0 - 9.0 * t, 14.0, mix(-42.0, 27.0, g) + 3.0 * bob * g), 1.12 - 0.25 * t, 1.0 + 0.16 * bob);
        for (var k = 0; k < 7; k++) {
            let u = t - 0.26 - 0.12 * f32(k);
            if (u <= 0.0) { continue; }
            let d = DROP[k];
            let r = mix(-42.0, d.z, smoothstep(0.0, 0.30, u) * (1.0 - smoothstep(1.5, 2.95, u)));
            let at = c + vec2<f32>(d.x * (1.0 - exp(-1.7 * u)) + 4.0 * sin(u * 2.7 + f32(k)) * min(u, 1.0), -1.45 * d.y * u * u / (u + 0.45));
            blob(q, vec4<f32>(at, 18.0, r), 1.12 - 0.27 * u, 1.0 + 0.22 * exp(-1.5 * u));
        }
    }
}

fn dist(p: vec3<f32>) -> f32 {
    var s = 1e-9;
    for (var i = 0; i < count; i++) {
        let b = ball[i];
        s += exp((b.w - length((p - b.xyz) * vec3<f32>(1.0, 1.0 / kind[i].y, 1.0))) / K);
    }
    return -K * log(s);
}

// the far wax: flat, out of focus, sunk in the liquid. rgb and how much it covers
fn far_wax(q: vec2<f32>, v: vec2<f32>) -> vec4<f32> {
    var s = 1e-6;
    var h = 0.0;
    var g = 0.0;
    for (var i = 0; i < 12; i++) {
        let n = f32(i);
        let r1 = fract(n * 0.7548 + 0.11);
        let p = cut(173.0) + n * 0.61803 + 0.05 * wave(211.0 + 17.0 * n, r1);
        let w = way(p);
        let r = 11.0 + 13.0 * fract(n * 0.4142 + 0.3);
        let c = vec2<f32>(v.x * fract(n * 0.3819 + 0.07) + 12.0 * wave(43.0 + 3.0 * n, r1), mix(v.y + 8.0, -8.0, w));
        let e = (q - c) * vec2<f32>(1.0, 0.8);
        let l = length(e);
        let k = exp((r - l) / 8.0);
        s += k;
        h += k * (0.75 - 0.6 * w);
        g += k * e.y / (r + 4.0);
    }
    let d = -8.0 * log(s);
    let a = smoothstep(7.0, -7.0, d);
    return vec4<f32>(wax(h / s - 0.08 + 0.22 * clamp(g / s, -1.0, 1.0)) * (0.17 + 0.17 * clamp(g / s, -1.0, 1.0)), a);
}

fn liquid(q: vec2<f32>, v: vec2<f32>) -> vec3<f32> {
    let y = q.y / v.y;
    var c = mix(vec3<f32>(0.0045, 0.0040, 0.034), vec3<f32>(0.015, 0.0028, 0.046), smoothstep(0.0, 0.6, y));
    c = mix(c, vec3<f32>(0.066, 0.0030, 0.021), smoothstep(0.45, 1.0, y));
    // slow veils of light rising from the bulb
    let sx = q.x * 0.013 + 0.5 * sin(y * 2.3 + TAU * cut(61.0));
    let veil = 0.5 + 0.25 * sin(sx * 4.1 + TAU * cut(53.0)) + 0.25 * sin(sx * 7.3 - TAU * cut(37.0) + y * 1.5);
    c *= 0.72 + 0.62 * veil * smoothstep(0.0, 0.9, y);
    c += vec3<f32>(0.25, 0.012, 0.004) * exp((y - 1.0) * 7.5) * (0.6 + 0.6 * veil);
    return c;
}

// along one ray to the wax, and its light there; `under_it` where there is none
fn ray(q: vec2<f32>, v: vec2<f32>, under_it: vec3<f32>) -> vec3<f32> {
    var c = under_it;
    plain = false;
    if (count == 0) { return c; }
    var z = span.y;
    var best = 1e9;
    var bz = 0.0;
    for (var i = 0; i < 30; i++) {
        let d = dist(vec3<f32>(q, z));
        if (d < best) { best = d; bz = z; }
        if (d < 0.12 || z < span.x) { break; }
        z -= max(d * 0.98, 0.3);
    }
    let a = smoothstep(0.8, 0.1, best);
    if (a > 0.0) {
        let p = vec3<f32>(q, bz);
        var n = vec3<f32>(0.0);
        var h = 0.0;
        var s = 1e-9;
        var o = vec2<f32>(0.0);
        for (var i = 0; i < count; i++) {
            let e = (p - ball[i].xyz) * vec3<f32>(1.0, 1.0 / kind[i].y, 1.0);
            let l = max(length(e), 0.01);
            let w = exp((ball[i].w - l) / K);
            n += e / l * w;
            o += e.xy * w;
            h += kind[i].x * w;
            s += w;
        }
        n = normalize(n + vec3<f32>(0.0, 0.0, 0.0001));
        h = h / s;
        let y0 = q.y / v.y;
        // currents of hotter and cooler wax that turn slowly inside, carried along with the drop
        o = o / s;
        let curl = sin(o.x * 0.13 + 1.9 * sin(o.y * 0.10 + TAU * cut(27.0)) + h * 5.0) * sin(o.y * 0.09 - 1.3 * sin(o.x * 0.11 - TAU * cut(33.0))) * (1.0 - 0.7 * still);
        h += 0.10 * curl + 1.5 * (y0 - 0.91) * smoothstep(0.76, 0.92, y0);     // nearest the bulb it is almost yellow
        let y = clamp(q.y / v.y, 0.0, 1.0);
        let nz = clamp(n.z, 0.0, 1.0);
        plain = a > 0.99 && nz > 0.55;
        let low = 0.5 + 0.5 * n.y;                          // 1 where it looks down, to the bulb
        let bulb = mix(0.62, 1.50, y * y);
        // light soaked into the wax from below, and the glow of its own middle
        let core = pow(max(dot(n, vec3<f32>(0.0, 0.42, 0.907)), 0.0), 2.2);
        var w = wax(h + 0.62 * (low - 0.66)) * (0.05 + 1.85 * pow(low, 2.9) * bulb);
        w += wax(h + 0.12) * core * core * (0.14 + 0.62 * h * h) * (1.0 + 0.45 * curl);
        w += wax(h - 0.45) * 0.30 * h;                       // hot wax glows of itself, red where no light reaches
        w += halo * 0.45;                                    // its neighbours shine on it
        // the rim: light that runs through the thin edge, warm below, the liquid's violet above
        let edge = pow(1.0 - nz, 2.6);
        w += wax(h + 0.30) * edge * (0.15 + 1.1 * low * low) * 0.85;
        w += vec3<f32>(0.30, 0.07, 0.55) * edge * (1.0 - low) * 0.60 * (1.0 - 0.75 * clamp(h, 0.0, 1.0));
        // the room in the glass: a soft window, up and to the left
        let hl = max(dot(n, normalize(vec3<f32>(-0.42, -0.50, 0.80))), 0.0);
        w += (wax(h + 0.12) * 0.22 * pow(hl, 12.0) + vec3<f32>(1.0, 0.70, 0.62) * 0.40 * pow(hl, 170.0) * (1.0 - still));
        c = mix(c, w, a);
    }
    return c;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let v = view_size();
    if (li == 0u) { whereabouts(v); }
    workgroupBarrier();
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    feel();
    let pp = vec2<f32>(id.xy) + 0.5;
    let q0 = to_view(pp);
    // the calm: the middle of a key that has an icon, nothing at its window's edge; a press near by wakes it
    let mid = abs(pp - (floor(pp / vec2<f32>(100.0, 99.0)) * vec2<f32>(100.0, 99.0) + vec2<f32>(39.5, 37.5)));
    still = filled(pp) * (1.0 - smoothstep(6.0, 23.0, length(max(mid - 17.0, vec2<f32>(0.0)))));
    let rest = still;
    for (var i = 0; i < hands; i++) {
        let e = q0 - warm[i].xy;
        still *= 1.0 - 0.6 * draw_in(warm[i].z) * exp(-dot(e, e) / 9000.0);
    }
    // wax is never a perfect ball: the whole picture sways a little, differently at each place
    let q = lean(q0) + (1.0 - rest) * vec2<f32>(3.4 * sin(q0.y * 0.047 + TAU * cut(19.0)) + 1.6 * sin(q0.y * 0.093 - TAU * cut(13.0)),
                           3.0 * sin(q0.x * 0.052 - TAU * cut(23.0)) + 1.5 * sin(q0.x * 0.101 + TAU * cut(17.0)));
    gather(q);
    fingers(q);
    halo += warmth(q0);

    let water = liquid(q0, v);
    let fw = far_wax(q, v);
    var c = mix(water, water * 0.45 + fw.rgb, fw.a) + halo * (1.0 - 0.5 * fw.a);

    let behind = c;
    for (var k = 0; k < 2; k++) {
        let o = 0.25 - 0.5 * f32(k);
        let one = ray(q + vec2<f32>(-o, o), v, behind);
        c = select(0.5 * (c + one), one, k == 0);
        if (plain || count == 0 || still > 0.5) { break; }
    }
    // behind an icon the wax goes out of focus: its own glow stays, its edges fade
    c = mix(c, water + halo * SOFT, CALM * still);
    // the bulb itself, under the wax
    c += vec3<f32>(0.80, 0.30, 0.030) * exp((q0.y - v.y) / 10.0) * (0.55 + 0.45 * sin(q0.x * 0.021 + TAU * cut(71.0)));
    // the glass of the lamp: round, so darker to its sides
    let gx = q0.x / v.x - 0.5;
    c *= 1.0 - 1.5 * gx * gx;
    // film: bright light rolls off softly and keeps its hue
    let m = max(max(c.r, c.g), c.b);
    c = mix(c * (1.0 - exp(-m * 1.5)) / max(m, 0.0001), 1.0 - exp(-c * 1.5), 0.30);
    c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    put(id.xy, c);
}
