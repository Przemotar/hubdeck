// Inside the knob, from above: the small motor that gives it its clicks. Twelve copper coils on a star of steel,
// the ring of magnets that turns round them, a ball bearing in the middle; the same lamp, metals and presses as
// under the keys. 240 px round (240,136), always upright. One loop marches, finds the normal and the shadow.
const TAU: f32 = 6.2831853;
const EP: f32 = 0.6;
const N: f32 = 12.0;
const M: f32 = 28.0;                        // magnets
var<private> turn: f32;                     // where the magnet ring stands
var<private> balls: f32;
var<private> lamp: vec3<f32>;
var<private> since: f32;                    // seconds since the last press arrived
var<private> leaf: f32;
var<private> puff: f32;

fn ph(period: f32) -> f32 { return fract(f.time / period); }
fn osc(period: f32, o: f32) -> f32 { return sin(TAU * (ph(period) + o)); }
fn box2(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - h + r;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}
fn box3(p: vec3<f32>, h: vec3<f32>, r: f32) -> f32 {
    let d = abs(p) - h + r;
    return length(max(d, vec3<f32>(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0) - r;
}
fn near(m: vec2<f32>, d: f32, id: f32) -> vec2<f32> { if (d < m.x) { return vec2<f32>(d, id); } return m; }
fn luma3(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }

// materials: 0 board, 1 copper, 2 laminated steel, 3 magnet, 4 rotor steel, 5 case, 6 hub, 7 balls, 8 brass, 9 insulation
fn map(p: vec3<f32>) -> vec2<f32> {
    let r = max(length(p.xy), 0.01);
    let a = atan2(p.y, p.x) / TAU;
    var m = vec2<f32>(p.z, 0.0);
    if (r > 58.0 && r < 104.0) {
        let k = round(a * N);
        let an = k / N * TAU;
        let u = p.x * cos(an) + p.y * sin(an);
        let v = p.y * cos(an) - p.x * sin(an);
        // the tooth and its shoe, which follows the round
        m = near(m, box3(vec3<f32>(u - 78.0, v, p.z - 11.0), vec3<f32>(20.0, 6.5, 6.5), 0.6), 2.0);
        m = near(m, max(box2(vec2<f32>(r - 97.0, p.z - 11.0), vec2<f32>(2.2, 8.5), 0.8), abs(v) - 21.0), 2.0);
        // insulation at both ends of the coil
        let fl = min(abs(u - 66.0), abs(u - 93.2)) - 1.0;
        let w = (u - 66.0) / 27.0;
        let hv = 9.0 + 5.5 * w;
        let c = box2(vec2<f32>(v, p.z - 11.5), vec2<f32>(hv, 7.5), 4.0);
        m = near(m, max(fl, c - 3.6), 9.0);
        // the turns
        let t = clamp(round((u - 70.2) / 4.7), 0.0, 4.0);
        let slant = 1.7 * clamp(v / 14.0, -1.0, 1.0) * sign(p.z - 11.5);
        m = near(m, length(vec2<f32>(c - 2.2 - puff * sin(t * 1.4 + k), u - 70.2 - 4.7 * t - slant * 0.5)) - 2.4, 1.0);
    }
    if (r > 98.0) {
        // magnets in their ring, and the case
        let b = (a - turn) * M;
        let x = (b - round(b)) / M * TAU * r;
        m = near(m, box3(vec3<f32>(r - 105.2, x, p.z - 10.0), vec3<f32>(3.4, 10.7, 10.0), 1.0), 3.0);
        m = near(m, box2(vec2<f32>(r - 110.6, p.z - 9.0), vec2<f32>(1.9, 14.0), 1.4), 4.0);
        m = near(m, box2(vec2<f32>(r - 118.8, p.z - 7.0), vec2<f32>(4.6, 16.0), 3.0), 5.0);
    }
    if (r < 66.0) {
        m = near(m, box2(vec2<f32>(r - 55.0, p.z - 5.0), vec2<f32>(6.5, 9.5), 1.4), 6.0);
        m = near(m, box2(vec2<f32>(r - 46.5, p.z - 6.0), vec2<f32>(2.2, 7.0), 1.2), 4.0);
        m = near(m, box2(vec2<f32>(r - 26.5, p.z - 6.0), vec2<f32>(2.6, 7.0), 1.2), 4.0);
        let g = (a - balls) * 11.0;
        let x = (g - round(g)) / 11.0 * TAU;
        m = near(m, length(vec3<f32>(r * cos(x) - 36.7, r * sin(x), p.z - 6.0)) - 7.2, 7.0);
        m = near(m, box2(vec2<f32>(r, p.z - 5.0), vec2<f32>(21.0, 9.0), 1.6), 6.0);
        m = near(m, box2(vec2<f32>(r, p.z - 12.0), vec2<f32>(6.0, 5.0), 1.6), 8.0);
    }
    return m;
}
fn window(s: vec2<f32>, a: vec2<f32>, b: vec2<f32>, w: f32) -> f32 {
    let u = smoothstep(a - w, a + w, s) * (1.0 - smoothstep(b - w, b + w, s));
    return u.x * u.y;
}
fn room(r: vec3<f32>, rough: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.030, 0.024, 0.022), vec3<f32>(0.115, 0.095, 0.080), smoothstep(-0.2, 0.9, r.z));
    let s = r.xy / max(r.z, 0.08);
    let w = 0.10 + rough * 1.3;
    let up = step(0.0, r.z);
    c += vec3<f32>(0.42, 0.62, 0.95) * window(s, vec2<f32>(0.75, -1.7), vec2<f32>(2.6, 0.7), w) * up * leaf;
    c += vec3<f32>(1.0, 0.62, 0.34) * window(s, vec2<f32>(-4.5, -3.0), vec2<f32>(-1.5, 2.0), w) * up * 0.55;
    return c;
}

fn ray(w: vec2<f32>) -> vec3<f32> {
    let v = vec3<f32>(w / 620.0 - vec2<f32>(0.0, 0.10), -1.0);
    let rd = normalize(v);
    let top = 28.0;
    let ro = vec3<f32>(w + v.xy * (14.0 - top), top);
    var p = ro;
    var t = 0.0;
    var phase = 0;
    var hit = ro;
    var mt = 0.0;
    var n = vec3<f32>(0.0);
    var edge = 0.0;
    var ao = 0.0;
    var sh = 1.0;
    var st = 1.5;
    var ld = vec3<f32>(0.0, 0.0, 1.0);
    for (var i = 0; i < 80; i++) {
        let m = map(p);
        if (phase == 0) {
            if (m.x < 0.07 || i > 48) { hit = p; mt = m.y; phase = 1; p = hit + vec3<f32>(EP, -EP, -EP); }
            else { t += m.x * 0.86; p = ro + rd * t; }
        } else if (phase < 5) {
            n += m.x * vec3<f32>(select(-1.0, 1.0, phase == 1 || phase == 4), select(-1.0, 1.0, phase >= 3), select(-1.0, 1.0, phase == 2 || phase == 4));
            phase += 1;
            if (phase == 2) { p = hit + vec3<f32>(-EP, -EP, EP); }
            else if (phase == 3) { p = hit + vec3<f32>(-EP, EP, -EP); }
            else if (phase == 4) { p = hit + vec3<f32>(EP, EP, EP); }
            else { edge = clamp(1.0 - length(n) / (4.0 * EP), 0.0, 1.0); n = normalize(n + vec3<f32>(0.0, 0.0, 1e-5)); p = hit + n * 2.0; }
        } else if (phase == 5) { ao += clamp(m.x / 2.0, 0.0, 1.0) * 0.5; p = hit + n * 6.0; phase = 6; }
        else if (phase == 6) {
            ao += clamp(m.x / 6.0, 0.0, 1.0) * 0.5; phase = 7;
            ld = normalize(lamp - hit);
            if (dot(ld, n) <= 0.0) { sh = 0.0; break; }
            p = hit + n * 0.4 + ld * st;
        } else {
            sh = min(sh, 9.0 * m.x / st + 0.05);
            st += clamp(m.x, 0.9, 8.0);
            p = hit + n * 0.4 + ld * st;
            if (sh < 0.06 || p.z > top) { break; }
        }
    }
    sh = clamp((sh - 0.05) / 0.95, 0.0, 1.0);

    // what it is made of
    let r = max(length(hit.xy), 0.01);
    let a = atan2(hit.y, hit.x) / TAU;
    let er = vec3<f32>(hit.xy / r, 0.0);
    var al = vec3<f32>(0.0045, 0.0155, 0.0185);
    var me = 0.0;
    var ro1 = 0.40;
    var e = vec3<f32>(0.0);
    let k = round(a * N);
    let back = fract(0.75 + since * 0.95 - a);                  // the press runs once round the coils
    let ran = exp(-back * 5.5) * exp(-since * 1.1) * step(since, 5.0) * smoothstep(0.0, 0.1, since);
    switch i32(mt + 0.5) {
        case 0: {
            // under the gap a light shines through the turning slots
            let slot = 0.5 + 0.5 * cos((a - turn) * TAU * M);
            e = vec3<f32>(1.0, 0.40, 0.09) * exp(-abs(r - 100.6) * 0.55) * (0.10 + 1.1 * slot * slot) * (0.8 + 0.2 * osc(3.1, 0.0) + 2.0 * ran);
        }
        case 1: {
            al = vec3<f32>(0.98, 0.42, 0.20); me = 1.0; ro1 = 0.26;
            // three phases: the current wanders from coil to coil
            let q = 0.5 + 0.5 * cos(TAU * (k / 3.0 - ph(4.8)));
            e = vec3<f32>(1.0, 0.24, 0.04) * (0.10 * q * q + 2.1 * ran);
        }
        case 2: { al = vec3<f32>(0.10, 0.105, 0.12); me = 1.0; ro1 = 0.42; }
        case 3: {
            let b = (a - turn) * M;
            let id = round(b);
            al = select(vec3<f32>(0.17, 0.175, 0.20), vec3<f32>(0.070, 0.075, 0.095), fract(id * 0.5) > 0.25);
            me = 1.0; ro1 = 0.40;
        }
        case 4: { al = vec3<f32>(0.30, 0.30, 0.32); me = 1.0; ro1 = 0.36;
            // the mark that shows how the ring stands
            if (r > 100.0) { let x = abs(fract((a - turn) * 7.0 + 0.5) - 0.5) / 7.0 * TAU * r; if (x < 1.3) { al = vec3<f32>(0.60, 0.05, 0.02); me = 0.0; } } }
        case 5: {
            // the grip's teeth, cut across the rim
            al = vec3<f32>(0.26, 0.26, 0.28); me = 1.0; ro1 = 0.40;
            let g = fract(a * 90.0) - 0.5;
            let on = smoothstep(115.6, 116.8, r);
            n = normalize(n + on * vec3<f32>(-er.y, er.x, 0.0) * sin(g * TAU) * 0.42);
            al *= 1.0 - 0.75 * on * smoothstep(0.32, 0.46, abs(g));
        }
        case 6: { al = vec3<f32>(0.013, 0.015, 0.021); ro1 = 0.36; n = normalize(n + er * (vnoise(vec2<f32>(r * 1.5, 4.0)) - 0.5) * 0.22); }
        case 7: { al = vec3<f32>(0.62, 0.62, 0.62); me = 1.0; ro1 = 0.16; }
        case 8: { al = vec3<f32>(0.78, 0.52, 0.24); me = 1.0; ro1 = 0.30; }
        default: { al = vec3<f32>(0.022, 0.018, 0.016); ro1 = 0.4; }
    }
    ro1 = min(ro1 + 1.3 * edge, 0.8);
    let vv = -rd;
    let nv = clamp(dot(n, vv), 0.0, 1.0);
    let f0 = mix(vec3<f32>(0.04), al, me);
    let fr = f0 + (max(vec3<f32>(1.0 - ro1), f0) - f0) * pow(1.0 - nv, 5.0);
    let dif = al * (1.0 - me);
    let far = length(lamp - hit);
    let nl = clamp(dot(n, ld), 0.0, 1.0);
    let nh = clamp(dot(n, normalize(ld + vv)), 0.0, 1.0);
    let ar = ro1 * ro1 + 0.035;
    let dd = nh * nh * (ar * ar - 1.0) + 1.0;
    let spec = min(ar * ar / (dd * dd * 4.0 * (0.25 + 0.75 * max(nl, nv))), mix(select(2.0, 0.6, mt < 0.5), 9.0, me));
    let occ = mix(0.22, 1.0, ao);
    var col = vec3<f32>(1.0, 0.72, 0.44) * 2.5 * 40000.0 / (far * far) * sh * nl * (dif + fr * spec);
    col += (dif * mix(vec3<f32>(0.10, 0.12, 0.17), vec3<f32>(0.30, 0.30, 0.34), 0.5 + 0.5 * n.z) + fr * room(reflect(rd, n), ro1) * 1.35) * occ;
    // the light under the gap warms the feet of what stands beside it
    let gd = abs(r - 100.6);
    col += vec3<f32>(1.0, 0.36, 0.08) * (dif + 0.35 * fr) * exp(-gd * 0.16) * smoothstep(20.0, 2.0, hit.z) * (0.9 + 2.0 * ran) * occ;
    return col + e;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let w0 = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    let r0 = length(w0);
    if (r0 > 121.0) { put(id.xy, vec3<f32>(0.0)); return; }
    since = 99.0;
    var knock = 0.0;
    var push = 0.0;
    for (var k = 0; k < 4; k++) {
        let b = f.aux[k];
        let t = f.time - b.z - 0.12;
        if (b.w > 0.5 && t > 0.0 && t < 8.0) {
            since = min(since, t);
            knock += exp(-t * 1.1) * sin(t * 6.5) * smoothstep(0.0, 0.1, t);
            push += exp(-t * 1.6) * sin(t * 9.0);
        }
    }
    turn = ph(97.0) + 0.05 * osc(11.0, 0.0) + 0.050 * push;
    balls = 0.42 * (0.05 * osc(11.0, 0.0) + 0.050 * push) + ph(231.0);
    puff = 0.5 * exp(-since * 1.8) * sin(since * 24.0) * step(since, 5.0);
    leaf = 1.30 + 0.45 * osc(3.7, 0.0) + 0.35 * osc(5.9, 0.4);
    lamp = vec3<f32>(-70.0 + 45.0 * osc(29.0, 0.1) + 30.0 * osc(4.0, 0.0) + 60.0 * knock, -115.0 + 30.0 * osc(17.0, 0.35) + 15.0 * osc(4.0, 0.21) + 25.0 * knock, 170.0);

    var col = vec3<f32>(0.0);
    var n = 0.0;
    var least = vec3<f32>(9.0);
    var most = vec3<f32>(0.0);
    for (var s = 0; s < 4; s++) {
        // eight places in the pixel, no two in one row or column; four of them are taken
        let i = f32(s);
        let o = vec2<f32>((i + 0.5) / 8.0 - 0.5, fract(i * 0.375 + 0.0625) - 0.5);
        let c = max(ray(w0 + select(vec2<f32>(o.x, o.y), vec2<f32>(fract(o.x * 2.0 + 0.5 + 0.0625) - 0.5, o.y), s < 4)), vec3<f32>(0.0));
        let cc = c / (1.0 + luma3(c));
        col += cc;
        n += 1.0;
        least = min(least, cc); most = max(most, cc);
        if (s == 3 && all(most - least < vec3<f32>(0.010) + 0.05 * least)) { break; }
    }
    col = col / n;
    col = col / (1.0 - min(luma3(col), 0.9));
    // under the digits the light is low and even; toward the rim it opens
    let b = abs(w0 - vec2<f32>(0.0, 3.0)) - vec2<f32>(80.0, 60.0) + 34.0;
    let d = length(max(b, vec2<f32>(0.0))) + min(max(b.x, b.y), 0.0) - 34.0;
    let calm = 1.0 - smoothstep(1.0, 17.0, d);
    let lu = max(luma3(col), 1e-4);
    let low = min(lu, mix(min(lu, 0.075), 0.019, 0.66));
    col = mix(col, mix(col, vec3<f32>(lu), 0.10) * vec3<f32>(0.88, 0.99, 1.14) * low / lu, calm);
    col = col * 1.25;
    col = (col * (2.51 * col + 0.03)) / (col * (2.43 * col + 0.59) + 0.14);
    col = pow(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2)) * clamp(120.5 - r0, 0.0, 1.0);
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(col, base, keep_bg(base)));
}
