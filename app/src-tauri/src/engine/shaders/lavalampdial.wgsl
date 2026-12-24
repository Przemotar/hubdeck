// The lava lamp on the dial: the same lamp seen from above, straight down into the glass. Drops of wax drift round
// the wall, touch, join and part; the bulb under the dark middle lights the side they turn to it. Deep below, out
// of focus, embers of wax pass under the clock. Seen: a circle of 120 px round (240,136).
const TAU: f32 = 6.2831853;
const NB: i32 = 36;
const K: f32 = 5.5;

var<private> ball: array<vec4<f32>, 36>;
var<private> kind: array<vec2<f32>, 36>;
var<private> count: i32;
var<private> span: vec2<f32>;
var<private> plain: bool;
var<private> halo: vec3<f32>;

const LATER: f32 = 0.0;
fn cut(s: f32) -> f32 { let t = f.time + LATER; return (t - s * floor(t / s)) / s; }
fn wave(s: f32, a: f32) -> f32 { return sin(TAU * (cut(s) + a)); }

// the wax's colour by its heat, linear light
fn wax(h: f32) -> vec3<f32> {
    let a = mix(vec3<f32>(0.10, 0.004, 0.13), vec3<f32>(0.60, 0.012, 0.17), smoothstep(-0.25, 0.28, h));
    let b = mix(a, vec3<f32>(1.02, 0.050, 0.018), smoothstep(0.22, 0.54, h));
    let c = mix(b, vec3<f32>(1.25, 0.22, 0.010), smoothstep(0.48, 0.82, h));
    return mix(c, vec3<f32>(1.75, 0.66, 0.075), smoothstep(0.78, 1.25, h));
}

// --- a press on the keys reaches the dial a moment later: wax wells up from the wall on the side of the pressed
// key, a wave crosses the glass, drops tear off and run round the wall both ways
const LIFE: f32 = 4.0;
const DELAY: f32 = 0.20;
var<private> warm: array<vec4<f32>, 4>;     // its place on the wall, age, angle
var<private> hands: i32;

fn feel() {
    hands = 0;
    for (var i = 0; i < 4; i++) {
        let age = f.time - f.aux[i].z - DELAY;
        if (f.aux[i].w > 0.5 && age >= 0.0 && age < LIFE) {
            let e = to_view(f.aux[i].xy) - view_size() * 0.5 + vec2<f32>(0.0, 14.0);     // the middle key: below
            let a = atan2(e.y, e.x);
            warm[hands] = vec4<f32>(101.0 * cos(a), 101.0 * sin(a), age, a);
            hands++;
        }
    }
}
fn draw_in(t: f32) -> f32 { return smoothstep(0.0, 0.42, t) * (1.0 - smoothstep(1.1, 3.0, t)); }
fn swell(d: f32, t: f32) -> vec2<f32> {
    let s = (d - 8.0 - 88.0 * t) / 17.0;
    let live = smoothstep(0.0, 0.18, t) * exp(-0.45 * t) * (1.0 - smoothstep(2.2, 3.7, t));
    return live * vec2<f32>(exp(-s * s) - 0.5 * exp(-(s + 2.1) * (s + 2.1)), exp(-s * s * 1.6));
}
fn lean(q: vec2<f32>) -> vec2<f32> {
    var o = q;
    for (var i = 0; i < hands; i++) {
        let e = q - warm[i].xy;
        let d = length(e);
        o -= e / max(d, 1.0) * smoothstep(0.0, 20.0, d) * 10.0 * swell(d, warm[i].z).x;
    }
    return o;
}
// the light of it: whole at the wall, faint in the middle where the clock stands
fn warmth(q: vec2<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    let wall = 0.16 + 0.84 * smoothstep(55.0, 105.0, length(q));
    for (var i = 0; i < hands; i++) {
        let t = warm[i].z;
        let d = length(q - warm[i].xy);
        let on = smoothstep(0.0, 0.10, t) * exp(-1.0 * t) * (1.0 - smoothstep(2.0, 3.8, t));
        c += wall * wax(1.02 - 0.22 * t) * on * 0.36 * exp(-d / 34.0);
        c += wall * wax(0.95 - 0.30 * t) * 0.15 * swell(d, t).y;
    }
    return c;
}
fn blob(q: vec2<f32>, b: vec4<f32>, h: f32) {
    let l = length(q - b.xy);
    let r = max(b.w, 0.0);
    halo += wax(h * 0.8) * exp(-1.6 * max(l - r * 0.8, 0.0) / (r * 0.5 + 6.0)) * (0.035 + 0.085 * h) * min(r / 10.0, 1.0);
    if (l < r + 23.0 && count < NB) {
        ball[count] = b;
        kind[count] = vec2<f32>(h, 1.0);
        count++;
        let deepness = sqrt(max(r * r - max(l - 10.0, 0.0) * max(l - 10.0, 0.0), 0.0)) + 7.0;
        span = vec2<f32>(min(span.x, b.z - deepness), max(span.y, b.z + deepness));
    }
}
fn fingers(q: vec2<f32>) {
    for (var i = 0; i < hands; i++) {
        let t = warm[i].z;
        let a = warm[i].w;
        let g = smoothstep(-0.05, 0.36, t) * smoothstep(0.0, 0.05, t) * (1.0 - smoothstep(1.0, 2.7, t));
        let bob = sin(t * 5.2) * exp(-1.1 * t);
        blob(q, vec4<f32>((114.0 - 14.0 * g) * vec2<f32>(cos(a), sin(a)), 14.0, mix(-32.0, 21.0, g) + 2.5 * bob * g), 1.12 - 0.25 * t);
        for (var k = 0; k < 6; k++) {
            let u = t - 0.26 - 0.13 * f32(k);
            if (u <= 0.0) { continue; }
            let n = f32(k);
            let w = select(-1.0, 1.0, k % 2 == 0) * (0.62 + 0.27 * n);
            let aa = a + w * (1.0 - exp(-1.3 * u));
            let rad = 100.0 - (6.0 + 13.0 * fract(n * 0.618 + 0.3)) * smoothstep(0.0, 0.9, u);
            blob(q, vec4<f32>(rad * cos(aa), rad * sin(aa), 20.0, mix(-32.0, 7.6 - 0.6 * n, smoothstep(0.0, 0.30, u) * (1.0 - smoothstep(1.2, 2.8, u)))), 1.12 - 0.27 * u);
        }
    }
}

fn add(q: vec2<f32>, b0: vec4<f32>, h0: f32) {
    var b = b0;
    var h = h0;
    for (var i = 0; i < hands; i++) {                    // the nearest wax feels it
        let e = warm[i].xy - b0.xy;
        let g = draw_in(warm[i].z) * exp(-dot(e, e) / 2600.0);
        b = vec4<f32>(b.xy + e * 0.35 * g, b.z, b.w * (1.0 + 0.22 * g));
        h += 0.5 * g;
    }
    let l = length(q - b.xy);
    let g = max(l - b.w * 0.8, 0.0) / (b.w * 0.5 + 6.0);
    halo += wax(h * 0.8) * exp(-g * 1.6) * (0.035 + 0.085 * h) * min(b.w / 14.0, 1.0);
    if (l < b.w + 23.0 && count < NB) {
        ball[count] = b;
        kind[count] = vec2<f32>(h, 1.0);
        count++;
        let deepness = sqrt(max(b.w * b.w - max(l - 10.0, 0.0) * max(l - 10.0, 0.0), 0.0)) + 7.0;
        span = vec2<f32>(min(span.x, b.z - deepness), max(span.y, b.z + deepness));
    }
}

fn gather(q: vec2<f32>) {
    count = 0;
    span = vec2<f32>(99.0, -99.0);
    halo = vec3<f32>(0.0);
    let turn = cut(420.0);
    for (var i = 0; i < 11; i++) {
        let n = f32(i);
        let r1 = fract(n * 0.7548 + 0.31);
        let r2 = fract(n * 0.5698 + 0.17);
        // rising towards the eye it grows and cools, sinking to the bulb it shrinks and heats
        let lift = wave(61.0 + 7.0 * n, r1);
        let a = TAU * (n / 11.0 + turn) + 0.27 * wave(37.0 + 5.0 * n, r2) + 0.12 * wave(19.0 + 3.0 * n, r1);
        let big = (10.8 + 4.4 * fract(n * 0.4142 + 0.62)) * (1.0 + 0.13 * lift);
        let rad = 120.0 - big * 1.0 + 3.0 * wave(29.0 + 4.0 * n, r2);
        let hot = 0.56 - 0.36 * lift + 0.10 * (r2 - 0.5);
        add(q, vec4<f32>(rad * cos(a), rad * sin(a), 14.0 * lift, big), hot);
        let a2 = a - (0.25 + 0.10 * wave(23.0 + 4.0 * n, r2)) * select(-1.0, 1.0, r1 > 0.5);
        let rad2 = 114.5 - big * 0.72 + 3.0 * wave(31.0 + 2.0 * n, r1);
        add(q, vec4<f32>(rad2 * cos(a2), rad2 * sin(a2), 14.0 * lift, big * 0.72), hot + 0.06);
    }
    for (var i = 0; i < 4; i++) {
        let n = f32(i);
        let r1 = fract(n * 0.7548 + 0.52);
        let a = TAU * (n * 0.25 + 0.07 - cut(263.0)) + 0.3 * wave(41.0 + 5.0 * n, r1);
        let rad = 85.0 + 4.0 * wave(33.0 + 6.0 * n, r1);
        add(q, vec4<f32>(rad * cos(a), rad * sin(a), 24.0, 2.8 + 2.4 * r1), 0.70 + 0.2 * wave(27.0 + n, r1));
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

// along one ray to the wax, and its light there; `under_it` where there is none
fn ray(q: vec2<f32>, inward: vec2<f32>, under_it: vec3<f32>) -> vec3<f32> {
    var c = under_it;
    plain = false;
    if (count == 0) { return c; }
    var z = span.y;
    var best = 1e9;
    var bz = 0.0;
    for (var i = 0; i < 22; i++) {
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
        // currents of hotter and cooler wax that turn slowly inside, carried along with the drop
        o = o / s;
        let curl = sin(o.x * 0.23 + 1.9 * sin(o.y * 0.17 + TAU * cut(27.0)) + h * 5.0) * sin(o.y * 0.16 - 1.3 * sin(o.x * 0.21 - TAU * cut(33.0)));
        h += 0.10 * curl;
        let nz = clamp(n.z, 0.0, 1.0);
        plain = a > 0.99 && nz > 0.55;
        let low = 0.5 + 0.5 * dot(n.xy, inward);            // 1 where it looks to the bulb, under the middle
        let bulb = 0.95;
        // light soaked into the wax from below, and the glow of its own middle
        let core = pow(max(dot(n, vec3<f32>(0.42 * inward, 0.907)), 0.0), 2.2);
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
        w += (wax(h + 0.12) * 0.22 * pow(hl, 12.0) + vec3<f32>(1.0, 0.70, 0.62) * 0.40 * pow(hl, 170.0));
        c = mix(c, w, a);
    }
    return c;
}

// the deep: the bulb's light under the liquid, slow veils in it, and wax far below, out of focus
fn deep(p: vec2<f32>) -> vec3<f32> {
    let l = length(p);
    var c = mix(vec3<f32>(0.0075, 0.0016, 0.020), vec3<f32>(0.0045, 0.0040, 0.034), smoothstep(0.0, 118.0, l));
    let sw = p + 9.0 * vec2<f32>(sin(p.y * 0.035 + TAU * cut(47.0)), sin(p.x * 0.031 - TAU * cut(59.0)));
    let veil = 0.5 + 0.25 * sin(sw.x * 0.052 + sw.y * 0.021 + TAU * cut(43.0)) + 0.25 * sin(sw.y * 0.057 - sw.x * 0.017 - TAU * cut(31.0));
    // shafts of the bulb's light between the drops, turning slowly
    let an = atan2(p.y, p.x);
    let shaft = sin(an * 5.0 + TAU * cut(83.0)) * sin(an * 8.0 - TAU * cut(59.0) + 0.02 * l);
    c += vec3<f32>(0.150, 0.0062, 0.0030) * exp(-pow((l - 100.0) / 23.0, 2.0)) * max(0.32 + 0.70 * veil + 0.45 * shaft, 0.12);
    var s = 1e-6;
    var h = 0.0;
    var g = 0.0;
    for (var i = 0; i < 6; i++) {
        let n = f32(i);
        let r1 = fract(n * 0.7548 + 0.11);
        let a = TAU * (n / 6.0 + cut(307.0)) + 0.5 * wave(67.0 + 9.0 * n, r1);
        let rad = 50.0 + 20.0 * wave(53.0 + 8.0 * n, r1);
        let e = sw - rad * vec2<f32>(cos(a), sin(a));
        let r = 12.0 + 9.0 * r1;
        let le = length(e);
        let k = exp((r - le) / 7.0);
        s += k;
        h += k * (0.27 + 0.10 * wave(71.0 + 5.0 * n, r1));
        g -= k * dot(e, sw) / (max(l, 8.0) * (r + 4.0));
    }
    let a = smoothstep(8.0, -9.0, -7.0 * log(s));
    let side = clamp(g / s, -1.0, 1.0);
    return mix(c, c * 0.5 + wax(h / s + 0.15 * side) * (0.075 + 0.055 * side), a);
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let p = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    let l = length(p);
    if (l > 121.0) { put(id.xy, vec3<f32>(0.0)); return; }
    feel();
    let q = lean(p) + vec2<f32>(2.2 * sin(p.y * 0.055 + TAU * cut(19.0)) + 1.1 * sin(p.y * 0.11 - TAU * cut(13.0)),
                          2.2 * sin(p.x * 0.058 - TAU * cut(23.0)) + 1.1 * sin(p.x * 0.104 + TAU * cut(17.0)));
    gather(q);
    fingers(q);
    let hand = warmth(p);
    halo += hand;
    let inward = -p / max(l, 1.0);
    var c = deep(p) + (halo - hand) * smoothstep(20.0, 95.0, l) + hand;
    let behind = c;
    for (var k = 0; k < 2; k++) {
        let o = 0.25 - 0.5 * f32(k);
        let one = ray(q + vec2<f32>(-o, o), inward, behind);
        c = select(0.5 * (c + one), one, k == 0);
        if (plain || count == 0) { break; }
    }
    // the wall of the glass: it bends the light of the wax beside it into a thin line
    let wall = exp(-pow((l - 117.6) / 1.1, 2.0));
    let room = pow(max(dot(-inward, vec2<f32>(-0.64, -0.77)), 0.0), 5.0);
    c = c * (1.0 - 0.6 * smoothstep(113.0, 117.0, l)) + wall * (halo * 2.2 + vec3<f32>(0.030, 0.012, 0.055) + vec3<f32>(0.42, 0.30, 0.36) * room);
    c *= clamp(120.0 - l, 0.0, 1.0);
    // film: bright light rolls off softly and keeps its hue
    let m = max(max(c.r, c.g), c.b);
    c = mix(c * (1.0 - exp(-m * 1.5)) / max(m, 0.0001), 1.0 - exp(-c * 1.5), 0.30);
    c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    put(id.xy, c);
}
