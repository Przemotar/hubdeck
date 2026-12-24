// Code rain: signs fall in the dark and land on black water. Five planes, each with its own size, pace and
// place on the water: two far (small, dim, slow), a middle one, a near one of thick glass signs that runs in
// the strips beside the icons, and a few drops out of focus right before the eye. The heads are lamps: they
// light the mist, the sleeping signs near them, the under-edges of their own trail, and ring the water where
// they land. Now and then all signs of a region change at once and a whale swims through the rain.
// A press (`aux[0..3]`: x, y, start, 1 when on): `under` a ring of waking signs and a cascade beside the icons
// below, down to the water; `over` the icon itself breaks into signs and comes back.
const TAU: f32 = 6.2831853;
const TURN: f32 = 1024.0;   // every phase makes a whole number of turns in this time, so a day changes nothing
// <signs>
var<private> SIGNS: array<u32, 52> = array<u32, 52>(377817152u, 587776619u, 510890017u, 584627599u, 580232288u, 272896625u, 43298147u, 654950924u, 77930752u, 590925415u, 378831969u, 658063880u, 372344832u, 623386891u, 344165472u, 556288586u, 517375108u, 104448239u, 649437442u, 561u, 476255328u, 657994126u, 377588769u, 584560008u, 377587968u, 654950755u, 506561572u, 621363497u, 203489292u, 242859501u, 379887712u, 615066153u, 240288803u, 545836647u, 378831904u, 489275499u, 313887840u, 549991024u, 272863298u, 654783847u, 545531169u, 346394224u, 108236928u, 556288582u, 508724288u, 549991023u, 640778248u, 446080563u, 216478084u, 641305734u, 581279840u, 658099827u);
// </signs>

// a sign of the table: from q (grid units, 0..3 by 0..4) to its nearest stroke (x, y) and how far that is (z)
fn sign_at(q0: vec2<f32>, id: f32) -> vec3<f32> {
    let n = u32(id * 51.99);
    var q = q0;
    if (n >= 26u) { q.x = 3.0 - q.x; }
    let k = (n % 26u) * 2u;
    var best = vec3<f32>(9.0, 0.0, 81.0);
    for (var i = 0u; i < 6u; i++) {
        let w = SIGNS[k + i / 3u] >> ((i % 3u) * 10u);
        let ia = w & 31u;
        let ib = (w >> 5u) & 31u;
        let a = vec2<f32>(f32(ia & 3u), f32(ia >> 2u));
        let b = vec2<f32>(f32(ib & 3u), f32(ib >> 2u));
        let pa = q - a;
        let ba = b - a;
        let v = pa - ba * clamp(dot(pa, ba) / max(dot(ba, ba), 0.01), 0.0, 1.0);
        let l = dot(v, v);
        if (l < best.z) { best = vec3<f32>(v, l); }
    }
    if (n >= 26u) { best.x = -best.x; }
    return vec3<f32>(best.xy, sqrt(best.z));
}
fn turns(n: f32, tw: f32) -> f32 { return tw * n / TURN; }

// the planes: grid pitch, cell w, cell h, stroke half width / speed, trail (signs), light, water line above the bottom
var<private> PA: array<vec4<f32>, 5> = array<vec4<f32>, 5>(
    vec4<f32>(1.5, 7.0, 9.0, 0.50), vec4<f32>(2.0, 10.0, 12.0, 0.62), vec4<f32>(3.0, 25.0, 18.0, 1.00), vec4<f32>(4.0, 50.0, 24.0, 1.55), vec4<f32>(7.5, 137.0, 43.0, 2.6));
var<private> PB: array<vec4<f32>, 5> = array<vec4<f32>, 5>(
    vec4<f32>(26.0, 15.0, 0.42, 62.0), vec4<f32>(46.0, 14.0, 0.74, 52.0), vec4<f32>(72.0, 9.0, 0.88, 38.0), vec4<f32>(118.0, 8.0, 1.08, 20.0), vec4<f32>(210.0, 3.0, 0.30, -60.0));

// how far apart the drops of a column are: at least, and up to so much more
var<private> PC: array<vec2<f32>, 5> = array<vec2<f32>, 5>(vec2<f32>(130.0, 150.0), vec2<f32>(170.0, 190.0), vec2<f32>(260.0, 260.0), vec2<f32>(200.0, 150.0), vec2<f32>(700.0, 500.0));
// the drop whose trail (or head) covers the height y of a column: how far its head is below y (from -0.6 of a
// sign on), its pace, how many signs its trail has, a number of its own. Several drops share a column.
fn drop(i: i32, col: f32, y: f32, tw: f32) -> vec4<f32> {
    let fi = f32(i);
    let a = hash(vec2<f32>(col * 3.17 + 17.0, fi * 7.3 + 3.1));
    let b = hash(vec2<f32>(fi * 3.7 + 1.3, col * 5.31 + 91.7));
    let span = PC[i].x + PC[i].y * b;
    let n = max(round(TURN * PB[i].x * (0.62 + 0.76 * a) / span), 1.0);
    let c = turns(n, tw) + a * 7.0 + b * 5.0 - (y - 0.6 * PA[i].z) / span;
    let k = floor(c);
    let own = hash(vec2<f32>(col * 1.9 + 5.0, (k - n * floor(k / n)) * 2.3 + fi * 11.0));
    return vec4<f32>((c - k) * span - 0.6 * PA[i].z, n * span / TURN, PB[i].y * (0.55 + 0.9 * own), own);
}
fn green(e: f32, far: f32) -> vec3<f32> {
    // cool and blue when far or dying, emerald, then almost white
    let lo = mix(vec3<f32>(0.04, 0.80, 0.34), vec3<f32>(0.02, 0.52, 0.38), far);
    return mix(lo * min(e, 1.0) * 1.15, vec3<f32>(0.74, 1.0, 0.82), smoothstep(0.75, 1.5, e));
}
fn amber(e: f32) -> vec3<f32> {
    return mix(vec3<f32>(0.80, 0.36, 0.05) * min(e, 1.0) * 1.15, vec3<f32>(1.0, 0.93, 0.74), smoothstep(0.70, 1.5, e));
}
// where the icon and the label of a key stand: 1 behind them, 0 in the strips between
fn quiet(v: vec2<f32>, P: vec2<f32>, W: vec2<f32>, soft: f32) -> f32 {
    let l = v - floor(v / P) * P - W * 0.5;
    let q = abs(l - vec2<f32>(0.0, 0.0)) - vec2<f32>(28.0, 28.0) + 10.0;
    let icon = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - 10.0;
    let b = abs(l - vec2<f32>(0.0, W.y * 0.5 - 12.0)) - vec2<f32>(24.0, 6.0);
    return 1.0 - smoothstep(-soft, 4.0 + soft * 0.5, min(icon, max(b.x, b.y)));
}
// the whale: how deep inside it a place is, 0 outside; y grows brighter to its outline
fn whale(o: vec2<f32>, t: f32) -> f32 {
    let s = (o.x + 150.0) / 300.0;                      // 0 the brow, 1 the root of the tail
    let bend = 13.0 * sin(t * 1.52171 - s * 3.0) * s * s;
    let y = o.y - bend;
    let half = 47.0 * pow(clamp(s * 5.0, 0.0, 1.0), 0.45) * (1.0 - smoothstep(0.22, 1.08, s) * 0.90);
    let belly = select(1.0, 0.80, y > 0.0);
    var d = max(abs(y) - half * belly, max(-o.x - 150.0, o.x - 158.0));
    // the flukes, the fin
    let e = vec2<f32>(o.x - 146.0, o.y - 13.0 * sin(t * 1.52171 - 3.0));
    let lift = 5.0 * cos(t * 1.52171 - 3.0);
    let h1 = clamp((e.x) / 46.0, 0.0, 1.0);
    d = min(d, max(abs(abs(e.y - lift) - 34.0 * h1 * (0.55 + 0.45 * h1)) - 8.0 * (1.0 - 0.7 * h1), max(-e.x, e.x - 46.0)));
    let g = vec2<f32>(o.x + 62.0, y - 30.0);
    let h2 = clamp(dot(g, vec2<f32>(0.68, 0.73)) / 58.0, 0.0, 1.0);
    d = min(d, length(g - vec2<f32>(0.68, 0.73) * 58.0 * h2) - 11.0 * (1.0 - 0.72 * h2));
    if (d > 0.0) { return 0.0; }
    let groove = 0.30 * step(6.0, y) * step(s, 0.5) * (0.5 + 0.5 * cos(y * 0.55));
    let eye = 1.0 - smoothstep(4.0, 7.0, length(vec2<f32>(o.x + 104.0, y - 9.0)));
    return (0.34 + groove + 0.66 * smoothstep(-15.0, -3.0, d)) * (1.0 - eye) * (1.0 - smoothstep(-3.5, 0.0, d));
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let base = px(i32(id.x), i32(id.y)).rgb;
    let v = to_view(vec2<f32>(id.xy) + 0.5);
    let S = view_size();
    let lying = S.x > S.y;
    let P = select(vec2<f32>(99.0, 100.0), vec2<f32>(100.0, 99.0), lying);
    let W = select(vec2<f32>(75.0, 79.0), vec2<f32>(79.0, 75.0), lying);
    let t = f.time * f.speed;
    let tw = t - TURN * floor(t / TURN);
    let shore = S.y - 69.0;                             // the horizon
    let hush = quiet(v, P, W, 6.0) * filled(vec2<f32>(id.xy));

    // --- presses: a ring that wakes the signs, and what falls from the key
    var ring = 0.0;
    for (var k = 0; k < 4; k++) {
        let a = f.aux[k];
        let age = f.time - a.z;
        if (a.w < 0.5 || age < 0.0 || age > 2.4) { continue; }
        let d = length(v - to_view(a.xy));
        let R = 14.0 + 125.0 * (1.0 - exp(-age * 2.1));
        ring = max(ring, exp(-(d - R) * (d - R) / 170.0) * exp(-age * 1.5) * 1.5);
        ring = max(ring, 0.8 * exp(-d * d / 2600.0) * exp(-age * 3.0));
    }

    // --- the water: rings where the near drops land, long low waves, how they bend what is mirrored
    var tilt = vec2<f32>(0.0);
    var crest = vec3<f32>(0.0);
    let deep = max(v.y - shore, 0.0);
    if (deep > 0.0) {
        let z = 14.0 / (deep + 5.0);                    // far 2.8 .. near 0.2
        let w1 = vnoise(vec2<f32>(v.x * 0.055 * z + sin(turns(163.0, tw) * TAU) * 0.4, 21.0 * z + turns(1024.0, tw) * 0.0 + 0.7 * sin(turns(97.0, tw) * TAU)));
        let w2 = vnoise(vec2<f32>(v.x * 0.16 * z - 1.5 * sin(turns(71.0, tw) * TAU), 60.0 * z + 1.1 * sin(turns(131.0, tw) * TAU)));
        tilt = vec2<f32>((w1 - 0.5) * 5.0 + (w2 - 0.5) * 3.0, (w2 - 0.5) * 5.0) * min(deep / 30.0, 1.0);
        for (var j = 0; j < 8; j++) {
            let i = 2 + j / 4;
            let pitch = select(PA[i].y, P.x * 0.5, i == 3);
            let col = floor(v.x / pitch) + f32(j % 4) - 1.0 - step(fract(v.x / pitch), 0.5);
            let line = S.y - PB[i].w;
            let w = drop(i, col, line, tw);
            var cx = (col + 0.5) * pitch;
            if (i == 3) { let kc = floor(col * 0.5); cx = kc * P.x + select(7.5, W.x - 7.5, col - kc * 2.0 > 0.5); }
            var since = w.x / w.y;
            var amp = 1.0;
            if (i == 3) {
                for (var k = 0; k < 4; k++) {
                    let a = f.aux[k];
                    let c = to_view(a.xy);
                    let s2 = f.time - a.z - 0.12 - (line - c.y) / 260.0;
                    if (a.w > 0.5 && abs(cx - c.x) < 40.0 && s2 > 0.0 && s2 < 2.4 && (since < 0.0 || s2 < since)) { since = s2; amp = 1.7; }
                }
            }
            if (since < 0.0 || since > 2.6) { continue; }
            let o = vec2<f32>(v.x - cx, (v.y - line) * 3.1);
            let d = max(length(o), 0.5);
            let R = 4.0 + 27.0 * since;
            let u = (d - R) / (3.0 + 1.6 * since);
            let env0 = exp(-u * u * 0.6) * exp(-since * 1.25) * amp * PB[i].z;
            let wv = sin(u * 2.6);
            tilt += o / d * wv * env0 * 4.0;
            let tone = select(vec3<f32>(0.10, 0.85, 0.52), vec3<f32>(0.95, 0.55, 0.14), i == 3 && w.w > 0.955);
            crest += tone * max(wv, 0.0) * env0 * 1.15;
            crest += tone * exp(-dot(o, o) / 60.0) * exp(-since * 7.0) * amp * 0.8;
            if (i == 3 && since < 0.45) {
                // three beads leap up and fall back
                for (var b = 0; b < 3; b++) {
                    let fb = f32(b) - 1.0;
                    let at = vec2<f32>(cx + fb * (26.0 + 9.0 * w.w) * since, line - (52.0 - 14.0 * abs(fb) + 16.0 * w.w) * since + 135.0 * since * since);
                    let r = v - at;
                    crest += (tone + 0.3) * exp(-dot(r, r) / 1.1) * (1.0 - since * 2.0);
                }
            }
        }
    }

    // --- mist: a deep green dark, light far off over the water, slow banks drifting
    let up = (shore - v.y) / S.y;
    let bank = vnoise(vec2<f32>(v.x * 0.011 + 1.3 * sin(turns(9.0, tw) * TAU), v.y * 0.016 + 0.9 * cos(turns(7.0, tw) * TAU)));
    let bank2 = vnoise(vec2<f32>(v.x * 0.027 - 1.7 * sin(turns(13.0, tw) * TAU), v.y * 0.03 + 4.0));
    let fog = 0.55 * bank + 0.45 * bank2;
    var c = vec3<f32>(0.002, 0.016, 0.014) + vec3<f32>(0.002, 0.058, 0.042) * fog * fog * 1.9;
    if (deep <= 0.0) {
        c += vec3<f32>(0.012, 0.26, 0.17) * exp(-up * 14.0) * (0.45 + 0.8 * fog);
    } else {
        c = c * 0.55 + vec3<f32>(0.010, 0.24, 0.155) * exp(-max(deep + tilt.y * 2.0, 0.0) * 0.075) * (0.6 + 0.5 * fog);
        c += crest * (1.0 - 0.94 * hush);
        c += vec3<f32>(0.10, 0.60, 0.44) * smoothstep(1.5, 4.5, tilt.x + tilt.y) * 0.13 * (1.0 - hush);
    }
    // --- order: a front that crosses the rain, and the whale
    let ct = turns(24.0, tw);
    let round_no = floor(ct);
    let ot = (ct - round_no) * TURN / 24.0;             // 0..42.7 s
    let way = select(-1.0, 1.0, round_no - 2.0 * floor(round_no * 0.5) > 0.5);
    let swim = (ot - 9.0) / 13.0;
    let whale_on = swim > 0.0 && swim < 1.0;
    let whale_at = vec2<f32>(S.x * 0.5 - way * (swim - 0.5) * (S.x * 0.75 + 240.0), S.y * 0.40 - 16.0 + 14.0 * sin(swim * 5.0));
    let front = (ot - 31.0) * 170.0;
    let hold = smoothstep(0.0, 0.14, swim) * (1.0 - smoothstep(0.84, 1.0, swim));

    // --- the lamps: what the heads of the middle and near drops throw on the mist and the signs behind
    var lamp = vec3<f32>(0.0);
    for (var j = 0; j < 6; j++) {
        let i = 2 + j / 3;
        let pitch = select(PA[i].y, P.x * 0.5, i == 3);
        let col = floor(v.x / pitch) + f32(j % 3) - 1.0;
        let line = S.y - PB[i].w;
        let ly = select(v.y, 2.0 * line - v.y + tilt.y, v.y > line);
        let span = 0.5 * PC[i].x;
        let w = drop(i, col, ly - span, tw);        // the head nearest to here
        let hy = ly - span + w.x;
        var cx = (col + 0.5) * pitch;
        if (i == 3) { let kc = floor(col * 0.5); cx = kc * P.x + select(7.5, W.x - 7.5, col - kc * 2.0 > 0.5); }
        let fade = (1.0 - smoothstep(line - 4.0, line + 8.0, hy)) * smoothstep(span, span * 0.7, abs(ly - hy)) * select(1.0, 0.75, v.y > line);
        var o = vec2<f32>(v.x - cx + tilt.x, ly - hy + 6.0);
        if (o.y < 0.0) { o.y *= 0.55; }                 // the trail above glows too
        let l2 = dot(o, o);
        let g = (exp(-l2 / 260.0) * 0.55 + exp(-l2 / 1900.0) * 0.30) * fade * PB[i].z;
        lamp += select(vec3<f32>(0.10, 1.0, 0.55), vec3<f32>(1.0, 0.55, 0.14), i == 3 && w.w > 0.955) * g;
    }
    c += lamp * vec3<f32>(0.34, 0.31, 0.28) * (0.5 + 0.8 * fog) * (1.0 - 0.94 * hush) * (1.0 - 0.45 * hold);
    let lit = dot(lamp, vec3<f32>(0.3, 0.6, 0.1));

    // the whale's own body, a light in the mist behind the signs
    if (whale_on) {
        let m = whale((v - whale_at) * vec2<f32>(way, 1.0), t - 128.0 * floor(t / 128.0)) * hold;
        c += vec3<f32>(0.016, 0.250, 0.165) * m * mix(1.0, 0.5, hush);
    }

    // --- the rain, far to near
    for (var i = 0; i < 5; i++) {
        let A = PA[i];
        let B = PB[i];
        let line = S.y - B.w;
        let wet = v.y > line;
        var p = v;
        if (wet) { p = vec2<f32>(v.x + tilt.x * (0.4 + 0.15 * f32(i)), 2.0 * line - v.y + tilt.y * 0.8); }
        var col = floor(p.x / A.y);
        var cx = (col + 0.5) * A.y;
        if (i == 3) {
            let kc = floor(p.x / P.x);
            let side = select(0.0, 1.0, p.x - kc * P.x > W.x * 0.5);
            col = kc * 2.0 + side;
            cx = kc * P.x + select(7.5, W.x - 7.5, side > 0.5);
        }
        if (i == 2) { cx += floor((hash(vec2<f32>(col, 4.4)) - 0.5) * 8.0); }
        cx = floor(cx) + select(0.0, 0.5, i != 0);
        var row = floor(p.y / A.z);
        var cy = floor((row + 0.5) * A.z) + 0.5;
        var w = drop(i, col, cy, tw);
        if (i == 4) { w = drop(i, col, p.y - 90.0, tw); let hy = p.y - 90.0 + w.x; row = floor((p.y - hy) / A.z); cy = hy + (row + 0.5) * A.z; if (row > -0.5) { continue; } }
        let o = vec2<f32>(p.x - cx, p.y - cy);
        if (abs(o.x) > A.x * 1.5 + A.w + 2.5 || (wet && i == 4)) { continue; }
        if (cy > line - 2.0) { continue; }
        // how bright this sign is
        let beh = select(w.x / A.z, -row, i == 4);
        let rise = smoothstep(-0.55, 0.25, beh);
        let tail = exp(-max(beh, 0.0) / (w.z * 0.42)) * (1.0 - smoothstep(w.z * 0.8, w.z * 1.6, beh));
        let head = rise * exp(-max(beh - 0.25, 0.0) * 1.5);
        let grain0 = hash(vec2<f32>(col * 2.3 + 1.0, row * 3.1 + f32(i) * 17.0));
        var e = rise * tail * (0.66 + 0.38 * grain0) + head * 0.95;
        // the cascade of a press runs in the near and the middle columns of its key
        if (i == 3 || i == 1) {
            for (var k = 0; k < 4; k++) {
                let a = f.aux[k];
                let age = f.time - a.z;
                if (a.w < 0.5 || age < 0.0 || age > 3.2) { continue; }
                let kp = to_view(a.xy);
                if (abs(cx - kp.x) > 40.0 || cy < kp.y - 24.0) { continue; }
                let late = 0.12 + select(0.55 * hash(vec2<f32>(col, a.z)), 0.0, i == 3);
                let b2 = (kp.y + (age - late) * 260.0 - cy) / A.z;
                let r2 = smoothstep(-0.6, 0.3, b2);
                e = max(e, r2 * (1.1 * exp(-max(b2, 0.0) * 0.16) + 0.6 * exp(-max(b2, 0.0) * 1.2)) * (1.0 - smoothstep(1.6, 3.0, age)));
            }
        }
        // its sign: changes at its own time, quicker near the head; in order all change together
        var calm = quiet(vec2<f32>(cx, cy), P, W, 3.0) * filled(vec2<f32>(id.xy));
        if (wet) { calm = hush; }
        let slow = 90.0 + floor(400.0 * grain0 * grain0);
        var tick = floor(turns(slow, tw) + grain0 * 31.0);
        var same = 0.0;
        var trace = 0.0;
        if (i < 3) {
            if (whale_on) {
                let m = whale((vec2<f32>(cx, cy) - whale_at) * vec2<f32>(way, 1.0), t - 128.0 * floor(t / 128.0)) * hold;
                same = m;
                e = max(e * (1.0 - 0.55 * hold), m * select(1.05, 2.1, i == 0));
                trace = 0.34 * min(m * 2.0, 1.0);
            }
            let u = (front - (cx * 0.8 + cy * 0.6)) / 90.0;
            if (u > 0.0 && u < 1.0) { same = 1.0; e = max(e, (1.0 - u) * (1.0 - u) * 0.75); }
        }
        var which = hash(vec2<f32>(col * 1.7 + row * 7.9 + f32(i) * 3.0, tick * 1.31 + 2.0));
        if (same > 0.0) { which = hash(vec2<f32>(select(floor(ot * 1.6), round_no, calm > 0.5), 5.5)); }
        // asleep, a sign is a dark shape that only a lamp or the ring of a press shows
        e += (0.035 + 0.75 * lit * select(0.5, 1.0, i < 2)) * (0.5 + 0.5 * grain0) * select(1.0, 0.0, i > 2) + ring * select(0.7, 0.35, i > 2) * (0.6 + 0.6 * grain0);
        if (i == 3 && whale_on) { e *= 1.0 - 0.30 * hold; }
        e *= B.z * mix(1.0, max(select(0.06, 0.02, i > 1), trace), calm);
        if (wet) { e *= 1.15 * exp(-(v.y - line) / 48.0); }
        if (e < 0.006) { continue; }
        let s = sign_at(o / A.x + vec2<f32>(1.5, 2.0), which);
        let d = s.z * A.x;
        let far = clamp(1.0 - f32(i) * 0.4, 0.0, 1.0);
        let gold = i == 3 && w.w > 0.955;
        if (i == 4) {
            // out of focus: a soft wide sign with the lens's brighter edge
            let b = 1.0 - smoothstep(-1.0, 9.0, d);
            c += vec3<f32>(0.05, 0.60, 0.32) * b * b * e;
            continue;
        }
        let blur = select(0.5, 1.1, wet);
        let ink = clamp((A.w - d) / (2.0 * blur) + 0.5, 0.0, 1.0);
        var tone = green(e, far);
        if (gold) { tone = amber(e); }
        if (i >= 2 && !wet) {
            // thick glass: dark round it, its under-edge lit by the head below, the rod's bright spine
            c *= 1.0 - 0.75 * clamp((A.w + 1.6 - d) / 2.0, 0.0, 1.0) * min(e * 2.0, 1.0);
            let n = s.xy / max(s.z, 0.05) * clamp(d / A.w, 0.0, 1.0);
            let shade = mix(0.76 + 0.42 * n.y - 0.18 * n.x, 1.0 + 0.10 * n.y, smoothstep(0.9, 1.4, e));
            tone *= shade;
            let spine = clamp(1.0 - d / (A.w * 0.75), 0.0, 1.0);
            tone += select(vec3<f32>(0.32, 0.55, 0.40), vec3<f32>(0.6, 0.45, 0.2), gold) * spine * min(e, 1.0) * 0.55;
        }
        c = mix(c, max(c, tone), ink);
        // the light it gives off
        let halo = exp(-max(d - A.w, 0.0) / (0.9 + 0.35 * A.x)) * (1.0 - ink) * e * (1.0 - 0.8 * hush);
        c += select(vec3<f32>(0.03, 0.42, 0.22), vec3<f32>(0.5, 0.24, 0.04), gold) * halo * 0.42;
    }
    c = c * mix(1.0, 0.70, hush) + vec3<f32>(0.002, 0.042, 0.028) * hush;
    c = select(c, 1.0 - exp(-(c - 0.7) / 0.3) * 0.3, c > vec3<f32>(0.7));
    put(id.xy, mix(base, c, clamp(f.strength / 0.6, 0.0, 1.0) * (1.0 - keep_bg(base))));
}

@compute @workgroup_size(16, 16)
fn over(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let v = to_view(vec2<f32>(id.xy) + 0.5);
    var c = px(i32(id.x), i32(id.y)).rgb;
    for (var k = 0; k < 4; k++) {
        let a = f.aux[k];
        let age = f.time - a.z;
        if (a.w < 0.5 || age < 0.0 || age > 2.2) { continue; }
        let o = v - to_view(a.xy);
        if (abs(o.x) > 130.0 || abs(o.y) > 150.0) { continue; }
        // sign 0: the icon itself, cell by cell; signs 1..11: thrown out of it
        for (var j = 0; j < 12; j++) {
            var q = vec2<f32>(9.0);
            var g = 1.5;
            var e = 0.0;
            var which = 0.0;
            var solid = 0.0;
            if (j == 0) {
                if (abs(o.x) > 39.0 || abs(o.y) > 38.0) { continue; }
                let cell = floor(o / vec2<f32>(6.0, 8.0));
                let mid = (cell + 0.5) * vec2<f32>(6.0, 8.0);
                let own = hash(cell + vec2<f32>(41.0, 7.0));
                // it goes from the finger outward and comes back from the top down
                let gone = smoothstep(0.0, 0.10, age - length(mid) * 0.004 - own * 0.05);
                let back = smoothstep(0.0, 0.28, age - 0.70 - (mid.y + 36.0) * 0.007 - own * 0.22);
                solid = gone * (1.0 - back);
                if (solid < 0.01) { continue; }
                let slip = floor(9.0 * smoothstep(0.1, 0.7, age) * own * (1.0 - back));
                let at = from_view(v - vec2<f32>(0.0, slip));
                let was = cover(i32(at.x), i32(at.y));
                let here = cover(i32(id.x), i32(id.y));
                which = hash(cell * 1.7 + floor(age * (4.0 + 4.0 * own)) * 3.1);
                let dd = sign_at((o - mid) / 1.25 + vec2<f32>(1.5, 2.0), which).z * 1.25;
                let grown = clamp(mix(7.0, 0.15, solid) - dd + 0.5, 0.0, 1.0);
                let icon = c;
                let own_col = px(i32(at.x), i32(at.y)).rgb;
                let glowing = mix(green(0.55 + 0.6 * own + 1.2 * exp(-age * 4.0), 0.0), own_col, 0.18 + 0.5 * back) * was;
                let bare = mix(icon, vec3<f32>(0.006, 0.062, 0.041), here);
                let ink0 = clamp(0.62 - dd + 0.5, 0.0, 1.0);
                c = mix(mix(bare, max(bare, glowing), ink0) + vec3<f32>(0.01, 0.12, 0.06) * was, icon, grown);
                continue;
            } else {
                let fj = f32(j);
                let h1 = hash(vec2<f32>(fj * 3.3, 8.0 + f32(k)));
                let h2 = hash(vec2<f32>(fj * 7.1, 2.0 + f32(k)));
                let an = (fj + h1 * 0.8) / 11.0 * TAU;
                let far = (1.0 - exp(-age * 2.6)) * (34.0 + 46.0 * h2);
                let at = vec2<f32>(cos(an) * far, sin(an) * far * 0.8 - 26.0 * age + 62.0 * age * age);
                g = 1.8 + 1.7 * h1;
                let r = o - at;
                if (dot(r, r) > 30.0 * g * g) { continue; }
                let sp = (h2 - 0.5) * 5.0 * age;
                q = vec2<f32>(r.x * cos(sp) + r.y * sin(sp), r.y * cos(sp) - r.x * sin(sp)) / g + vec2<f32>(1.5, 2.0);
                e = smoothstep(0.02, 0.10, age) * (1.0 - smoothstep(0.9 + 0.7 * h2, 1.5 + 0.7 * h2, age)) * (0.7 + 1.1 * exp(-age * 2.0));
                which = hash(vec2<f32>(fj, floor(age * 7.0) + 3.0));
            }
            if (e < 0.01) { continue; }
            let d = sign_at(q, which).z * g;
            let hw = 0.45 + 0.22 * g;
            let ink = clamp(hw - d + 0.5, 0.0, 1.0);
            c = mix(c, green(e, 0.0), ink * min(e * 1.5, 1.0));
            c += vec3<f32>(0.04, 0.50, 0.26) * exp(-max(d - hw, 0.0) / (0.8 + 0.4 * g)) * (1.0 - ink) * e * 0.5;
        }
    }
    put(id.xy, c);
}
