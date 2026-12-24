// The ringed giant of the keys, seen from right above its pole: 240 px round (240,136), always upright.
// The globe rests under the digits, a six-sided jet round its pole; the same star burns behind its edge at
// the upper left. The rings run round the rim, each ringlet at its own pace; the globe's shadow lies over
// them; two moonlets keep the gaps open, pull waves out of the gaps' edges and throw long thin shadows.
// A press, here or on a key: the edge flares and a wave runs out through the rings.
const TAU: f32 = 6.2831853;
const RG: f32 = 73.0;                     // the globe's radius, px
const R0: f32 = 79.0;                     // the rings, px
const R1: f32 = 118.5;
const SD: vec2<f32> = vec2<f32>(-0.6018, -0.7986);   // towards the star, in the picture

fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
fn g2(x: f32) -> f32 { return exp(-x * x); }
fn wrap(x: f32, n: f32) -> f32 { return x - n * floor(x / n); }
fn upto(n: u32) -> i32 { return i32(min(n, f.size.x)); }
fn fbm3(p: vec2<f32>) -> f32 {
    let rot = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    let a = rot * p * 2.02 + vec2<f32>(17.3, 9.1);
    let b = rot * a * 2.02 + vec2<f32>(17.3, 9.1);
    return vnoise(p) * 0.55 + vnoise(a) * 0.29 + vnoise(b) * 0.16;
}
fn n3(p: vec3<f32>) -> f32 {
    let z = floor(p.z);
    let t = p.z - z;
    let u = t * t * (3.0 - 2.0 * t);
    return mix(vnoise(p.xy + z * vec2<f32>(37.13, 17.71)), vnoise(p.xy + (z + 1.0) * vec2<f32>(37.13, 17.71)), u);
}
fn ringnoise(x: f32, k: f32, row: f32) -> f32 {
    let a = fract(x) * k;
    let i = floor(a);
    let u = a - i;
    return mix(hash(vec2<f32>(i, row)), hash(vec2<f32>(wrap(i + 1.0, k), row)), u * u * (3.0 - 2.0 * u));
}
fn band(r: f32, a: f32, b: f32, w: f32) -> f32 { return smoothstep(a - w, a + w, r) * (1.0 - smoothstep(b - w, b + w, r)); }
fn rings(r: f32, fw: f32) -> vec2<f32> {
    let w = max(fw * 0.7, 0.002);
    let f1 = 1.0 - smoothstep(0.25, 0.9, fw * 30.0);
    let f2 = 1.0 - smoothstep(0.25, 0.9, fw * 85.0);
    let f3 = 1.0 - smoothstep(0.25, 0.9, fw * 210.0);
    let a = vnoise(vec2<f32>(r * 11.0, 3.5)) - 0.5;
    let b = (vnoise(vec2<f32>(r * 34.0, 7.5)) - 0.5) * f1;
    let c = (vnoise(vec2<f32>(r * 95.0, 11.5)) - 0.5) * f2;
    let e = (vnoise(vec2<f32>(r * 210.0, 15.5)) - 0.5) * f3 + (vnoise(vec2<f32>(r * 520.0, 19.5)) - 0.5) * (1.0 - smoothstep(0.25, 0.9, fw * 480.0));
    let fine = a * 0.45 + b * 1.25 + c * 1.15 + e * 0.7;
    var d = band(r, 1.235, 1.50, w) * (0.10 + 0.20 * smoothstep(1.25, 1.5, r) + max(fine, -0.3) * 0.45);
    d += band(r, 1.50, 1.855, w) * (0.84 + fine * 0.80);
    d += band(r, 1.875, 1.935, w) * (0.10 + 0.12 * b);
    d += band(r, 1.955, 2.21, w) * (0.62 + fine * 0.80);
    d *= 1.0 - 0.95 * band(r, 1.672, 1.690, w) * (1.0 - smoothstep(0.012, 0.05, fw) * 0.6);
    d *= 1.0 - 0.95 * band(r, 2.128, 2.144, w) * (1.0 - smoothstep(0.012, 0.05, fw) * 0.6);
    d += 0.35 * exp(-abs(r - 2.285) / max(0.006, fw * 0.8)) * min(0.008 / fw, 1.0);
    return vec2<f32>(clamp(d, 0.0, 1.0), sat(0.42 + a * 0.35 + b * 0.95 + c * 1.35 + e * 1.15));
}
fn star_tint(h: f32) -> vec3<f32> {
    return mix(mix(vec3<f32>(1.0, 0.62, 0.36), vec3<f32>(1.0, 0.93, 0.84), smoothstep(0.0, 0.35, h)), vec3<f32>(0.62, 0.80, 1.0), smoothstep(0.45, 0.9, h));
}

// the radius in the rings' own measure (as on the keys) at the pixel radius
fn ring_r(d: f32) -> f32 { return 1.235 + (d - R0) / (R1 - R0) * 1.075; }

// the light at the point v from the middle of the dial, ready for the screen
fn look(v: vec2<f32>) -> vec3<f32> {
    let d = length(v);
    let t = wrap(f.time * f.speed, 86400.0);
    let er = v / max(d, 0.001);
    let ang = atan2(v.y, v.x);
    let turn = ang / TAU;
    let toward = dot(er, SD);

    // the press: a front that runs out from the globe, and what it leaves behind
    var front = 0.0;
    var after = 0.0;
    var flare = 0.0;
    var push = 0.0;
    for (var k = 0; k < upto(4u); k++) {
        let b = f.aux[k];
        let a = f.time - b.z - 0.12;
        if (b.w < 0.5 || a < 0.0 || a > 3.6) { continue; }
        let e = RG - 6.0 + 62.0 * (1.0 - exp(-a * 1.15)) + 3.5 * cos(2.0 * ang + b.z - a * 2.0) * smoothstep(0.0, 0.5, a);
        let fade = 1.0 - smoothstep(1.7, 3.4, a);
        front = max(front, g2((d - e) / 3.8) * fade);
        after = max(after, smoothstep(0.0, 8.0, e - d) * exp(-max(e - d, 0.0) / 22.0) * fade);
        flare = max(flare, smoothstep(0.0, 0.12, a) * exp(-a * 1.7));
        push += 2.2 * sin((d - e) * 0.62) * exp(-abs(d - e) / 9.0) * fade;
    }

    // space behind: the two gases, a few stars
    let gas = fbm3(v * 0.030 + vec2<f32>(3.0, 8.0));
    var c = mix(vec3<f32>(0.004, 0.028, 0.042), vec3<f32>(0.080, 0.026, 0.007), smoothstep(-0.5, 0.7, toward + (gas - 0.5) * 2.0)) * gas * gas * 1.0;
    let cell = floor(v / 7.0);
    let sh = hash(cell + 40.0);
    let so = (v / 7.0 - cell - vec2<f32>(0.25) - 0.5 * vec2<f32>(hash(cell + 51.3), hash(cell + 77.9))) * 7.0;
    c += star_tint(hash(cell + 90.1)) * exp(-dot(so, so) / 0.5) * pow(sh, 22.0) * 1.7 * (0.8 + 0.2 * sin(t * (1.0 + sh * 2.0) + sh * 60.0));

    // --- the globe
    let inside = clamp(RG - d + 0.5, 0.0, 1.0);
    if (inside > 0.0) {
        let u = min(d / RG, 0.9995);
        let z = sqrt(1.0 - u * u);
        let six = cos(6.0 * (ang - fract(t / 420.0) * TAU));
        // the six-sided stream: circles of latitude pressed into a hexagon near the pole
        let hex = u * (1.0 + 0.040 * six * exp(-pow((u - 0.52) / 0.24, 2.0)));
        let sp = fract(t / 150.0) * TAU;
        let cs = vec2<f32>(cos(sp), sin(sp));
        var m = vec2<f32>(v.x * cs.x + v.y * cs.y, -v.x * cs.y + v.y * cs.x) / RG;
        // near the pole the cloud is wound into the eye
        let wa = 2.6 * exp(-u * u * 9.0);
        m = vec2<f32>(m.x * cos(wa) - m.y * sin(wa), m.x * sin(wa) + m.y * cos(wa));
        let rough = n3(vec3<f32>(m * 4.0, hex * 9.0));
        let curl = n3(vec3<f32>(m * 9.0 + 7.0, hex * 20.0 + rough * 3.0));
        let l2 = hex + (rough - 0.5) * 0.050 + (curl - 0.5) * 0.030;
        let wisp = n3(vec3<f32>(m * 10.0 + curl, l2 * 30.0));
        let fleck = n3(vec3<f32>(m * 22.0 + 3.0 + wisp, l2 * 46.0));
        let belts = vnoise(vec2<f32>(l2 * 9.0 + 2.0, 5.5));
        let thin = vnoise(vec2<f32>(l2 * 27.0, 9.5));
        let cloud = belts * 0.46 + thin * 0.26 + wisp * 0.17 + fleck * 0.11;
        let calm = smoothstep(0.55, 0.98, u);
        let gap = smoothstep(0.47, 0.24, cloud);
        let jet = exp(-pow((hex - 0.52) / 0.020, 2.0)) + 0.5 * exp(-pow((hex - 0.585) / 0.012, 2.0));
        let seam = pow(1.0 - abs(2.0 * wisp - 1.0), 5.0) * (0.2 + 1.8 * fleck * fleck);
        var g = mix(vec3<f32>(0.0010, 0.0032, 0.0060), vec3<f32>(0.0085, 0.0290, 0.0400), pow(smoothstep(0.34, 0.76, cloud), 1.6)) * (0.45 + 0.55 * z);
        g += (vec3<f32>(0.060, 0.012, 0.003) * gap * (0.3 + wisp) + vec3<f32>(0.80, 0.26, 0.055) * gap * gap * seam) * mix(0.18, 0.9, calm) * (1.0 - smoothstep(0.88, 0.99, u));
        g += vec3<f32>(0.012, 0.040, 0.050) * jet * (0.35 + 0.9 * wisp) * (1.0 + 4.0 * flare);
        g += vec3<f32>(0.10, 0.42, 0.60) * front * cloud;
        // the sickle, and the air
        let mu = u * toward * 0.27 - z * 0.963;
        g += mix(vec3<f32>(0.95, 0.22, 0.04), vec3<f32>(1.0, 0.83, 0.58), smoothstep(0.0, 0.2, mu)) * smoothstep(-0.02, 0.17, mu) * (0.6 + 0.6 * cloud) * 2.4;
        let deep = (1.0 - u) * RG;
        let arc = exp((toward - 1.0) * 3.6);
        g += vec3<f32>(0.10, 0.34, 0.46) * exp(-deep / 3.2) * (0.03 + 0.30 * arc + 0.5 * flare);
        g += vec3<f32>(1.0, 0.50, 0.18) * exp(-deep / 1.2) * arc * arc * (2.6 + 3.0 * flare);
        c = mix(c, g, inside);
    }

    // --- the rings
    if (d > RG) {
        // the two moonlets: how far this pixel is round from each, and the waves they raise
        var dd = d - push;
        var lit = vec3<f32>(0.0);
        var bodies = vec4<f32>(0.0);
        var umbra = 0.0;
        for (var k = 0; k < upto(2u); k++) {
            let fk = f32(k);
            let rm = mix(R0 + (1.905 - 1.235) / 1.075 * (R1 - R0), R0 + (2.136 - 1.235) / 1.075 * (R1 - R0), fk);
            let am = fract(t / mix(60.0, 83.0, fk) + 0.62 + 0.45 * fk) * TAU;
            let mp = rm * vec2<f32>(cos(am), sin(am));
            let ro = mix(2.3, 1.45, fk);
            // the inner edge is ahead of the moonlet, the outer one behind it
            let side = sign(d - rm);
            let way = fract((am - ang) * side / TAU) * TAU;
            dd += mix(1.7, 1.1, fk) * sin(way * rm * 0.42) * exp(-way * 4.2) * exp(-abs(d - rm) / 4.0) * smoothstep(0.0, 0.05, way);
            let o = v - mp;
            let ol = length(o);
            let n = vec3<f32>(o / ro, sqrt(max(1.0 - ol * ol / (ro * ro), 0.0)));
            let l = sat(dot(n, normalize(vec3<f32>(SD, 0.35))));
            let body = clamp(ro - ol + 0.5, 0.0, 1.0);
            let dark = smoothstep(RG - 1.0, RG + 3.0, abs(dot(mp, vec2<f32>(-SD.y, SD.x))));
            let on = select(dark, 1.0, dot(mp, SD) > 0.0);
            bodies = mix(bodies, vec4<f32>(vec3<f32>(1.0, 0.84, 0.64) * (0.03 + 1.3 * l * on), 1.0), body);
            // its shadow over the ice
            let back = dot(o, -SD);
            let off = abs(dot(o, vec2<f32>(-SD.y, SD.x)));
            umbra = max(umbra, clamp(ro * (1.0 - back / 17.0) - off + 0.5, 0.0, 1.0) * step(0.0, back) * step(back, 17.0) * on);
        }
        let r = ring_r(dd);
        let fw = 1.075 / (R1 - R0);
        var prof = rings(r, fw * 0.75);
        // the gaps the moonlets keep are drawn wide enough to be seen
        let open1 = band(r, 1.866, 1.944, fw * 0.4);
        let open2 = band(r, 2.112, 2.160, fw * 0.4);
        let tau = prof.x * (1.0 - 0.92 * max(open1, open2)) * smoothstep(1.24, 1.42, r) * (1.0 - smoothstep(2.27, 2.31, r));
        let row = r * 26.0;
        let i0 = floor(row);
        // one pace for the whole ringlet: with the pixel's own radius the clumps wind up into noise in an hour
            let pace = 0.0125 * pow(vec2<f32>(1.6 * 26.0) / vec2<f32>(i0 + 0.5, i0 + 1.5), vec2<f32>(1.5));
        let s0 = ringnoise(turn - fract(t * (pace.x + 0.0030 * hash(vec2<f32>(i0, 1.0)))), 52.0, i0);
        let s1 = ringnoise(turn - fract(t * (pace.y + 0.0030 * hash(vec2<f32>(i0 + 1.0, 1.0)))), 52.0, i0 + 1.0);
        let clump = mix(s0, s1, smoothstep(0.2, 0.8, row - i0));
        // the globe's shadow, straight away from the star
        let across = abs(dot(v, vec2<f32>(-SD.y, SD.x)));
        let open = select(smoothstep(RG - 2.5, RG + 1.5, across), 1.0, dot(v, SD) > 0.0);
        let blush = select(g2((across - RG - 0.2) / 1.3), 0.0, dot(v, SD) > 0.0);
        let through = 0.10 + 1.15 * exp((toward - 1.0) * 6.0) + 0.16 * (0.5 + 0.5 * toward);
        let y = prof.y;
        let ice = mix(vec3<f32>(0.46, 0.120, 0.028), vec3<f32>(1.0, 0.71, 0.38), smoothstep(0.15, 0.85, y));
        lit = ice * tau * (1.25 - 0.45 * tau) * through * (0.05 + 3.1 * y * y * y + 0.25 * y) * (0.45 + 1.0 * clump) * open * (1.0 - 0.85 * umbra);
        lit += vec3<f32>(0.9, 0.24, 0.07) * blush * tau * 0.07;
        lit += mix(vec3<f32>(0.0070, 0.0036, 0.0020), vec3<f32>(0.0140, 0.0420, 0.0560), y * y) * tau * (0.5 + 0.9 * clump);
        // grains
        let gr = floor(r * 36.0);
        let ga = fract(turn - fract(t * (0.0125 * pow(1.6 * 36.0 / (gr + 0.5), 1.5) + 0.0040 * hash(vec2<f32>(gr, 9.0))))) * 300.0;
        let gi = floor(ga);
        let gh = hash(vec2<f32>(gi, gr + 211.0));
        let gx = (ga - gi - 0.5) / 300.0 * TAU * d;
        let gy = (r * 36.0 - gr - 0.5) / 36.0 / fw;
        let grain = exp(-(gx * gx * 1.3 + gy * gy * 1.6)) * tau;
        lit += vec3<f32>(1.0, 0.86, 0.66) * grain * pow(gh, 110.0) * (0.10 + through) * (0.10 + 0.90 * open) * 3.4;
        lit += mix(vec3<f32>(1.0, 0.60, 0.28), vec3<f32>(0.30, 0.85, 1.0), front) * tau * (front * (0.03 + 1.7 * y * y * y + 0.10 * clump) + (front * 1.6 + after * 1.1) * grain * pow(gh, 7.0));
        c = mix(c * (1.0 - sat(tau * 1.12) * 0.97) + lit, c, inside);
        c = mix(c, bodies.xyz, bodies.w);
        // air above the edge
        let up = max(d - RG, 0.0);
        let arc = exp((toward - 1.0) * 3.6);
        let air = (1.0 - inside) * (1.0 + 2.5 * flare);
        c += ((vec3<f32>(1.0, 0.72, 0.42) * exp(-up / 1.0) * 3.0 + vec3<f32>(1.0, 0.36, 0.085) * exp(-up / 2.6) * 1.2) * (0.012 + arc * arc) + vec3<f32>(0.16, 0.50, 0.66) * exp(-up / 3.2) * (0.03 + 0.36 * arc)) * air;
    }
    // the star over the edge
    let o = v - SD * (RG + 1.8 + 0.8 * sin(t * TAU / 97.0));
    let sr = length(o);
    let sa = atan2(o.y, o.x);
    let rays = pow(abs(cos(sa * 3.0 + 0.5)), 90.0) + 0.5 * pow(abs(cos(sa * 2.0 - 0.6)), 160.0);
    c += (vec3<f32>(1.0, 0.93, 0.82) * exp(-sr * sr / 5.0) * 4.5 + vec3<f32>(1.0, 0.70, 0.40) * 0.7 * exp(-sr / 4.5) + vec3<f32>(1.0, 0.62, 0.32) * rays * 0.45 * exp(-sr / 9.0) + vec3<f32>(0.9, 0.42, 0.18) * 0.035 * exp(-sr / 20.0)) * mix(1.0, 0.5, inside) * (1.0 + 0.7 * flare);

    let L = luma(c);
    let mid = (1.0 - 0.96 * exp(-sr * sr / 260.0)) * (1.0 - smoothstep(74.0, 98.0, abs(v.x))) * (1.0 - smoothstep(42.0, 74.0, abs(v.y)));
    c *= 1.0 / (1.0 + L * mix(0.15, 15.0, mid));
    c = vec3<f32>(1.0) - exp(-c * 1.7);
    c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    c = mix(c, c * c * (3.0 - 2.0 * c), 0.45);
    return c * clamp(121.0 - d, 0.0, 1.0);
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let m = vec2<f32>(f32(id.x) + 0.5 - 240.0, f32(id.y) + 0.5 - 136.0);
    if (dot(m, m) > 14900.0) { put(id.xy, vec3<f32>(0.0)); return; }
    // four looks into every pixel: the finest seams and ringlets stay lines, not dots
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < upto(4u); i++) {
        let k = f32(i);
        sum += look(m + vec2<f32>((k - 1.5) * 0.25, (fract(k * 0.5 + 0.25) - 0.5) * 0.75 + (floor(k * 0.5) - 0.5) * 0.25));
    }
    put(id.xy, sum * 0.25);
}
