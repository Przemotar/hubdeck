// The same reef from above: a blue hole in it. Corals stand round the rim in the sun, the middle falls away into the
// deep, and a turtle, a parrotfish and the school go round the edge. A circle of 120 round pixel (240,136).
const TAU: f32 = 6.2831853;
var<private> tw: f32;
fn ph(hz: f32) -> f32 { return TAU * fract(tw * round(hz * 4096.0) / 4096.0); }
fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn rot(p: vec2<f32>, a: f32) -> vec2<f32> { let c = cos(a); let s = sin(a); return vec2<f32>(c * p.x + s * p.y, c * p.y - s * p.x); }
fn fbm(p: vec2<f32>) -> f32 { return 0.55 * vnoise(p) + 0.3 * vnoise(p * 2.1 + 7.3) + 0.15 * vnoise(p * 4.3 + 3.1); }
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

// a fish from above: x along its way, y across; the back lit, the tail beating from side to side
fn fishtop(q: vec2<f32>, L: f32, beat: f32, big: bool) -> Fish {
    let x = q.x / L;
    let b = clamp((1.0 - x) * 0.5, 0.0, 1.3);
    let y = q.y / L - 0.17 * b * b * sin(beat + x * 2.6);
    let s = clamp((x + 0.95) / 1.95, 0.001, 0.999);
    let h = select(0.22, 0.25, big) * pow(sin(3.14159 * pow(s, 1.55)), 0.75) + 0.035 * (1.0 - s);
    let d = max(abs(y) - h, abs(x) - 1.0) * L;
    let v = clamp(y / h, -1.0, 1.0);
    var c = mix(vec3<f32>(1.0, 0.47, 0.17), vec3<f32>(0.95, 0.42, 0.55), abs(v));
    var fc = vec3<f32>(1.0, 0.62, 0.35);
    if (big) {
        c = mix(vec3<f32>(0.05, 0.36, 0.62), vec3<f32>(0.10, 0.74, 0.70), smoothstep(0.1, 0.8, abs(v)));
        let g = vec2<f32>(x * 15.0, asin(v) * h * 15.0);
        let r = floor(g.y);
        let fr = vec2<f32>(fract(g.x + 0.5 * (r - 2.0 * floor(r * 0.5))), fract(g.y) - 0.5);
        c = mix(vec3<f32>(0.80, 0.38, 0.52), c, 0.35 + 0.65 * smoothstep(0.0, 0.45, fr.x - fr.y * fr.y));
        c = mix(c, vec3<f32>(0.90, 0.60, 0.55), smoothstep(0.82, 0.90, x) * 0.8);
        c = mix(c, vec3<f32>(0.02), aa((length(vec2<f32>(x - 0.74, abs(y) - 0.135)) - 0.045) * L));
        fc = vec3<f32>(0.85, 0.42, 0.60);
    }
    let n = normalize(vec3<f32>(0.0, v, sqrt(1.0 - v * v) + 0.2));
    let li = max(dot(n, normalize(vec3<f32>(0.0, -0.5, 0.8))), 0.0);
    c = c * (0.35 + 0.80 * li) + vec3<f32>(0.7, 0.85, 0.9) * pow(li, 22.0) * 0.45;
    // the breast fins, spread, half clear; the tail a thin blade
    let pe = rot(vec2<f32>(x - 0.34, abs(y) - 0.16), 2.25 + 0.30 * sin(beat * 0.5));
    let pu = clamp(pe.x / 0.46, 0.0, 1.0);
    let pd = max(abs(pe.y) - 0.03 - 0.10 * sin(pu * 2.7), max(-pe.x, pe.x - 0.46)) * L;
    let ty = q.y / L - 0.17 * b * b * sin(beat + x * 2.6);
    let td = max(abs(ty) - 0.035 - 0.05 * smoothstep(-0.9, -1.4, x), max(x + 0.85, -1.42 - x)) * L;
    let fa = max(aa(pd) * 0.60, aa(td) * 0.85);
    let ba = aa(d);
    return Fish(mix(fc * 0.8 * fa, c, ba), mix(fa, 1.0, ba));
}

// --- a press reaches the hole a moment later. `pg`: where over the hole, its age here; `pn` how many live
var<private> pn: i32;
fn pg(i: i32) -> vec3<f32> {
    let a = f.aux[i];
    let t = f.time - a.z - 0.18;
    return vec3<f32>((world(a.xy) - 240.0) * select(vec2<f32>(0.20, 0.36), vec2<f32>(0.36, 0.20), abs(f.down.x) > 0.5), select(99.0, t, a.w > 0.5 && t >= 0.0));
}
fn ss(a: f32, b: f32, t: f32) -> f32 { let x = clamp((t - a) / (b - a), 0.0, 1.0); return x * x * (3.0 - 2.0 * x); }
// the ring of air: it comes up out of the deep and opens until it breaks on the rim
fn ringr(t: f32) -> f32 { let x = clamp(t / 1.25, 0.0, 1.0); return 3.0 + 90.0 * x * (0.45 + 0.55 * x); }

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let r0 = length(vec2<f32>(f32(id.x), f32(id.y)) + 0.5 - vec2<f32>(240.0, 136.0));
    if (r0 > 121.5) { put(id.xy, vec3<f32>(0.0)); return; }

    pn = 0;
    for (var i = 0; i < 4; i++) {
        let age = f.time - f.aux[i].z - 0.18;
        if (f.aux[i].w > 0.5 && age >= 0.0 && age < 3.8) { pn = i + 1; }
    }
    // the ring bends what lies behind it; when it breaks on the rim the fish dart and the light net flares
    let p0 = vec2<f32>(f32(id.x), f32(id.y)) + 0.5 - vec2<f32>(240.0, 136.0);
    var p = p0;
    var flare = 0.0;
    var dart = 0.0;
    var hurry = 0.0;
    for (var i = 0; i < pn; i++) {
        let t = pg(i).z;
        let e = p0 - pg(i).xy * (1.0 - ss(0.0, 1.2, t));
        let l = length(e);
        let s = l - ringr(t);
        p -= e / (l + 4.0) * 6.0 * sin(clamp(s / 11.0, -3.14159, 3.14159)) * ss(0.0, 0.2, t) * (1.0 - ss(1.15, 1.6, t));
        let k = ss(0.85, 1.2, t);
        flare += k * (1.0 - ss(1.3, 3.0, t));
        dart += k * (1.0 - ss(1.5, 3.7, t));
        hurry += ss(0.85, 2.4, t);
        p += 1.6 * vec2<f32>(sin(p0.y * 0.17 + t * 14.0), cos(p0.x * 0.15 + t * 12.0)) * k * (1.0 - ss(1.2, 2.8, t)) * smoothstep(60.0, 90.0, length(p0));
    }
    dart = dart / sqrt(1.0 + 0.4 * dart * dart);
    let r = length(p);
    tw = f.time - 4096.0 * floor(f.time / 4096.0);
    let u = p / max(r, 0.01);
    let a = atan2(p.y, p.x);

    // the deep: darkest a little below the middle, with light that falls in from the upper left
    let edge = 87.0 + 9.0 * (fbm(u * 1.9 + 4.0) - 0.5) + 6.0 * (vnoise(u * 5.0 + 9.0) - 0.5);
    let dep = clamp((edge - r) / edge, 0.0, 1.0);
    var c = mix(vec3<f32>(0.020, 0.17, 0.29), vec3<f32>(0.006, 0.032, 0.095), smoothstep(0.0, 0.55, dep));
    let to = p - vec2<f32>(-70.0, -170.0);
    let ang = to.x / to.y;
    let ray = vnoise(vec2<f32>(ang * 9.0 + 1.3 * sin(ph(0.0071)), 3.0 + 2.0 * sin(ph(0.012)))) * 0.6 + vnoise(vec2<f32>(ang * 23.0 - 1.5 * sin(ph(0.0093)), 8.0 + 2.0 * cos(ph(0.017)))) * 0.4;
    let shaft = smoothstep(0.38, 0.85, ray);
    c += vec3<f32>(0.035, 0.13, 0.17) * shaft * (0.35 + 0.65 * smoothstep(70.0, -90.0, p.y));
    // the wall: ledges that sink into the blue, lit where they face the sun
    let face = 0.5 + 0.5 * dot(u, normalize(vec2<f32>(0.45, 0.85)));
    let ledge = fbm(vec2<f32>(dep * 13.0, 3.0) + u * 3.5);
    let wall = mix(vec3<f32>(0.05, 0.10, 0.16), vec3<f32>(0.26, 0.31, 0.34), smoothstep(0.40, 0.66, ledge)) * (0.35 + 0.9 * face);
    c = mix(c, wall, exp(-dep * 9.5) * 0.85);

    // the reef's top: sand and stone, corals on it
    if (r > 66.0) {
        let st = fbm(p * 0.09);
        var top = mix(vec3<f32>(0.20, 0.17, 0.25), vec3<f32>(0.44, 0.22, 0.38), smoothstep(0.42, 0.62, st));
        top = mix(top, vec3<f32>(0.90, 0.74, 0.50), smoothstep(0.30, 0.44, vnoise(p * 0.05 + 3.0)));
        top *= 0.92 + 0.08 * sin(p.x * 0.55 + p.y * 0.75 + 9.0 * vnoise(p * 0.045)) + 0.22 * (vnoise(p * 0.5) - 0.5);
        var alpha = smoothstep(-1.5, 1.0, r - edge);
        var ao = 1.0;
        var bz = -1.0;
        var hit = -1;
        var be = vec2<f32>(0.0);
        var br = 1.0;
        for (var i = 0; i < 30; i++) {
            let fi = f32(i);
            let h2 = hash(vec2<f32>(fi, 4.0));
            let an = (fi + 2.4 * (h2 - 0.5)) / 30.0 * TAU + 0.12 * sin(fi * 1.1);
            let far = an - a;
            if (abs(far - TAU * round(far / TAU)) > 0.42) { continue; }
            let h1 = hash(vec2<f32>(fi, 3.0));
            let inner = i % 2 == 0;
            let rr = select(115.0, 100.0, inner) + 7.0 * (hash(vec2<f32>(fi, 5.0)) - 0.5);
            let sz = select(8.0 + 13.0 * h1 * h1, 4.5 + 8.0 * h1 * h1, inner);
            let e = p - rr * vec2<f32>(cos(an), sin(an));
            let l = length(e) / sz;
            if (l > 1.6) { continue; }
            let ea = atan2(e.y, e.x);
            let l2 = l + 0.08 * sin(ea * 5.0 + fi) + 0.05 * sin(ea * 9.0 + fi * 2.0);
            ao = min(ao, 0.40 + 0.6 * smoothstep(0.9, 1.5, length(e - vec2<f32>(1.5, 3.0)) / sz));
            if (l2 < 1.0) {
                let z = h2 * 6.0 + sz * sqrt(1.0 - l2 * l2);
                if (z > bz) { bz = z; hit = i; be = e / sz; br = sz; }
            }
        }
        top *= ao;
        if (hit >= 0) {
            let fi = f32(hit);
            let k = hit % 5;
            let sph = be * br * (1.0 + 0.35 * dot(be, be)) + fi * 13.0;
            var n = vec3<f32>(be, sqrt(max(1.0 - dot(be, be), 0.02)));
            var al = vec3<f32>(0.0);
            if (k == 0 || k == 3) {
                let m = sin((sph.x * 0.55 + sph.y * 0.35) * 0.7 + vnoise(sph * 0.15) * 13.0 + vnoise(sph * 0.31) * 4.0);
                al = select(mix(vec3<f32>(0.10, 0.36, 0.36), vec3<f32>(0.34, 0.78, 0.66), smoothstep(-0.95, 0.1, m)), mix(vec3<f32>(0.34, 0.36, 0.12), vec3<f32>(0.84, 0.76, 0.34), smoothstep(-0.95, 0.1, m)), k == 0);
            } else if (k == 2) {                             // an anemone: arms from the middle, swaying
                let ea = atan2(be.y, be.x) + 0.30 * sin(ph(0.11) + fi + length(be) * 2.5);
                let l = length(be);
                let arms = 0.5 + 0.5 * cos(ea * select(9.0, 17.0, l > 0.5) + l * 2.0);
                al = mix(vec3<f32>(0.16, 0.26, 0.18), mix(vec3<f32>(0.50, 0.74, 0.52), vec3<f32>(1.0, 0.52, 0.80), smoothstep(0.55, 0.85, l)), 0.15 + 0.85 * smoothstep(0.25, 0.75, arms));
                n = vec3<f32>(be * 0.5, 0.85);
            } else {
                let s2 = sph / 4.6;
                let ic = floor(s2);
                var bd = 9.0;
                var bo = vec2<f32>(0.0);
                for (var j = 0; j < 9; j++) {
                    let cc = ic + vec2<f32>(f32(j % 3) - 1.0, f32(j / 3) - 1.0);
                    let o = s2 - cc - 0.06 - 0.88 * vec2<f32>(hash(cc * 1.37 + 5.1), hash(cc.yx * 2.11 + 31.7));
                    let dd = dot(o, o);
                    if (dd < bd) { bd = dd; bo = o; }
                }
                bd = sqrt(bd);
                n += vec3<f32>(bo * 1.0, 0.0);
                let a1 = select(vec3<f32>(0.90, 0.36, 0.52), vec3<f32>(0.94, 0.52, 0.20), k == 1);
                al = mix(a1, a1 * 0.4 + 0.52, smoothstep(0.34, 0.08, bd) * 0.75) * (1.12 - 0.72 * smoothstep(0.25, 0.85, bd));
            }
            n = normalize(n);
            let li = max(dot(n, normalize(vec3<f32>(-0.45, -0.70, 0.60))), 0.0);
            top = al * (vec3<f32>(0.10, 0.17, 0.27) + vec3<f32>(0.90, 0.93, 0.80) * li);
            alpha = 1.0;
        }
        top *= 0.90 + (1.3 + 1.5 * min(flare, 1.3)) * net(p * 0.085 + 3.0);
        top *= 0.62 + 0.38 * smoothstep(-0.9, 0.7, -dot(u, vec2<f32>(-0.45, -0.85)) + 0.3);
        c = mix(c, mix(top, vec3<f32>(0.03, 0.26, 0.36), 0.16), alpha);
    }

    let q1 = p - vec2<f32>(3.5, 7.0);
    let pol = array<vec2<f32>, 2>(vec2<f32>(length(q1), atan2(q1.y, q1.x)), vec2<f32>(r, a));
    var ways = array<vec2<f32>, 2>(pol[0], pol[1]);
    // who goes round: arc coordinates, so each bends with the rim
    let way = vec4<f32>(ph(0.0166) + 0.22 * sin(ph(0.031)) + 2.45, ph(0.09), ph(0.05), 3.0 * sin(ph(0.021)));
    for (var i = 0; i < 18; i++) {
        if (r < 40.0) { break; }
        if (r < 58.0 && i > 0 && i < 17) { continue; }
        let fi = f32(i);
        let h1 = hash(vec2<f32>(fi, 21.0));
        let h2 = hash(vec2<f32>(fi, 22.0));
        var at = way.x + (fi - 8.0) * 0.062 + 0.05 * (h1 - 0.5) + 0.03 * sin(way.y + fi);
        at += dart * (0.16 + 0.42 * (h2 - 0.3));
        if (i > 0 && i < 17) { let o = at - a; if (abs(o - TAU * round(o / TAU)) > 0.36) { continue; } }
        var rr = 88.0 + 21.0 * (hash(vec2<f32>(fi, 23.0)) - 0.5) + 3.0 * sin(way.z + h2 * TAU) + way.w + dart * 16.0 * (h1 - 0.4);
        var L = 7.0 + 2.5 * h1;
        if (i == 0) { at = ph(0.0122) + 0.18 * sin(ph(0.023)) + 4.4 + 0.34 * dart; rr = 93.0 + 3.0 * sin(ph(0.029)); L = 27.0; }
        if (i == 17) { at = ph(0.0122) + 0.15 * sin(ph(0.019)) + 0.55 + 0.16 * dart; rr = 86.0 + 3.0 * sin(ph(0.017)); L = 21.0; }
        let ext = L * 1.75;
        // its shadow first, below and to the right
        for (var m = 0; m < 2; m++) {
            let rq = ways[m].x;
            if (abs(rq - rr) > ext) { continue; }
            var da = ways[m].y - at;
            da -= TAU * round(da / TAU);
            let e = vec2<f32>(da * rr, rr - rq);
            if (abs(e.x) > ext) { continue; }
            if (m == 0) {
                let sd = length(e / vec2<f32>(L * 1.05, L * select(0.32, 0.85, i == 17)));
                c *= 1.0 - 0.58 * smoothstep(1.15, 0.6, sd) * smoothstep(edge - 14.0, edge, r);
            } else {
                var fs = Fish(vec3<f32>(0.0), 0.0);
                // light from above the picture, in its own frame
                if (i == 17) { fs = turtle(e, L, ph(0.26) + TAU * 2.0 * hurry); } else { fs = fishtop(e, L, -ph(select(1.3, 0.5, i == 0) + 0.15 * h1) + h2 * TAU - TAU * 4.0 * hurry, i == 0); }
                c = c * (1.0 - fs.a) + fs.c * (0.85 + 0.35 * shaft);
            }
        }
    }
    // under the clock's digits everything is a little deeper in the water
    c = mix(c * vec3<f32>(0.50, 0.58, 0.66), c, max(smoothstep(74.0, 92.0, r), smoothstep(56.0, 74.0, abs(p.y))));
    // bubbles rising out of the deep towards us
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let age = fract(tw / 16.0 + fi * 0.045) * 2.2;
        if (age > 1.0) { continue; }
        let b = vec2<f32>(-34.0 + 9.0 * sin(fi * 2.4 + age * 5.0), 66.0 + 6.0 * cos(fi * 1.9)) * (0.85 + 0.35 * age);
        let rb = 1.0 + 3.2 * age;
        let bd = length(p - b);
        c += vec3<f32>(0.40, 0.68, 0.75) * aa(bd - rb) * (0.10 + 0.6 * smoothstep(rb - 1.6, rb, bd)) * smoothstep(1.0, 0.85, age);
    }

    // --- a press: food that sinks into the deep, the ring of air, what is left of it
    for (var j = 0; j < pn; j++) {
        let t = pg(j).z;
        let d = p0 - pg(j).xy;
        if (dot(d, d) < 2500.0) {
            for (var i = 0; i < 10; i++) {
                let fi = f32(i);
                let h1 = hash(vec2<f32>(fi, 81.0));
                let an = fi * 2.4 + h1;
                let out = (12.0 + 26.0 * hash(vec2<f32>(fi, 82.0))) * (1.0 - exp(-4.0 * t)) * (1.0 - 0.10 * t);
                let e = rot(d - vec2<f32>(cos(an), sin(an)) * out - 2.0 * sin(vec2<f32>(2.6, 2.1) * t + fi), t * (1.0 + 2.0 * h1) + fi);
                let sz = (3.4 - 0.62 * t) * smoothstep(0.0, 0.12, t);
                let fd = length(vec2<f32>(e.x, e.y / (0.45 + 0.55 * abs(cos(t * 2.0 + fi))))) - sz;
                c = mix(c, mix(vec3<f32>(1.0, 0.36, 0.14), vec3<f32>(1.0, 0.80, 0.26), h1) * exp(-0.42 * t), aa(fd * 0.8) * (1.0 - ss(1.6 + h1, 3.2, t)));
            }
        }
        let e = p0 - pg(j).xy * (1.0 - ss(0.0, 1.2, t));
        let l = length(e);
        let R = ringr(t);
        let th = 2.4 + 4.6 * ss(0.0, 1.0, t);
        if (t < 1.6 && abs(l - R) < th + 9.0) {
            let ea = atan2(e.y, e.x);
            let s = (l - R - 1.6 * sin(ea * 5.0 + t * 6.0) * ss(0.3, 1.1, t) - 0.9 * sin(ea * 11.0 - t * 9.0) * ss(0.4, 1.0, t)) / th;
            let al = ss(0.0, 0.15, t) * (1.0 - ss(1.12, 1.5, t));
            let sun = 0.5 + 0.5 * dot(e / max(l, 0.1), vec2<f32>(-0.45, -0.89)) * sign(s);
            let tube = aa((abs(s) - 1.0) * th);
            c += vec3<f32>(0.40, 0.72, 0.80) * al * tube * (0.10 + 0.85 * smoothstep(0.35, 0.95, abs(s)) * (0.30 + 0.70 * sun));
            c += vec3<f32>(0.85, 0.95, 0.95) * al * smoothstep(0.30, 0.0, abs(s + 0.35)) * smoothstep(0.45, 0.95, 0.5 + 0.5 * cos(ea + 2.1)) * 0.8;
        }
        if (t > 1.0 && r > 52.0) {
            for (var i = 0; i < 16; i++) {
                let fi = f32(i);
                let h1 = hash(vec2<f32>(fi, 91.0));
                let b0 = t - 1.02 - 0.25 * h1;
                let life = 0.9 + 1.3 * hash(vec2<f32>(fi, 92.0));
                if (b0 < 0.0 || b0 > life) { continue; }
                let an = (fi + 0.8 * h1) / 16.0 * TAU + 0.10 * sin(b0 * 4.0 + fi);
                let rb = (1.6 + 3.4 * h1) * smoothstep(0.0, 0.15, b0) * (1.0 + 0.15 * b0);
                let q = p0 - vec2<f32>(cos(an), sin(an)) * (86.0 + 14.0 * h1 - 16.0 * b0 * h1);
                let bd = length(q);
                let al = smoothstep(life, life - 0.2, b0);
                c += vec3<f32>(0.42, 0.72, 0.78) * aa(bd - rb) * al * (0.10 + 0.75 * smoothstep(rb - 1.8, rb, bd));
                c += vec3<f32>(0.9) * al * aa(length(q + rb * 0.38) - rb * 0.24);
            }
        }
        // sand lifted all round the rim
        if (r > 60.0) {
            let k = ss(0.95, 1.4, t) * (1.0 - ss(1.5, 3.6, t));
            if (k > 0.0) {
                let n = vnoise(p0 * 0.075 - u * t * 1.6 + 5.0) * 0.6 + vnoise(p0 * 0.17 - u * t * 2.4) * 0.4;
                c = mix(c, vec3<f32>(0.80, 0.68, 0.48) * (0.45 + 0.7 * n), k * 0.62 * smoothstep(0.42, 0.80, n) * smoothstep(64.0, 92.0, r));
            }
        }
    }
    c += vec3<f32>(0.05, 0.12, 0.12) * shaft * 0.3 * smoothstep(60.0, 110.0, r);
    c *= 1.0 - 0.45 * smoothstep(108.0, 121.0, r0);
    put(id.xy, c * aa(r0 - 120.0));
}
