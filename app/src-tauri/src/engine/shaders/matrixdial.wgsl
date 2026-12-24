// The same rain seen from above, down a well: rings of dark glass, a sign cut into each of their blocks, turn
// against each other and sink inward to the black water at the bottom. The drops run down the wall from ring to
// ring, light the signs they pass and the lips of the rings, and ring the water. A press sends a bright ring
// down the well and wakes the water. 240 px round (240,136), always upright.
const TAU: f32 = 6.2831853;
const TURN: f32 = 1024.0;   // every phase makes a whole number of turns in this time
const N: f32 = 40.0;        // blocks in a ring, and lanes for the drops
const RIM: f32 = 119.0;
const Q: f32 = 0.822;       // each ring that much smaller than the one above
const DEEP: f32 = 5.0;      // rings down to the water
const L2: vec2<f32> = vec2<f32>(-0.6, -0.8);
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
fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn green(e: f32, far: f32) -> vec3<f32> {
    let lo = mix(vec3<f32>(0.04, 0.80, 0.34), vec3<f32>(0.02, 0.52, 0.38), far);
    return mix(lo * min(e, 1.0) * 1.15, vec3<f32>(0.74, 1.0, 0.82), smoothstep(0.75, 1.5, e));
}
fn amber(e: f32) -> vec3<f32> {
    return mix(vec3<f32>(0.80, 0.36, 0.05) * min(e, 1.0) * 1.15, vec3<f32>(1.0, 0.93, 0.74), smoothstep(0.70, 1.5, e));
}
// the drop of a lane at the depth u (rings): its light there, how much of that is the head, 1 when golden
fn lane(j0: f32, u: f32, tw: f32) -> vec3<f32> {
    let j = j0 - N * floor(j0 / N);
    let a = hash(vec2<f32>(j * 3.17 + 2.0, 7.7));
    let b = hash(vec2<f32>(j * 5.3 + 31.0, 1.9));
    let span = 7.0 + 6.0 * b;
    let n = round(TURN * (1.5 + 1.7 * a) / span);
    let c = tw * n / TURN + a * 5.0 + b * 3.0 - (u - 0.8) / span;
    let k = floor(c);
    let own = hash(vec2<f32>(j * 1.9 + 5.0, (k - n * floor(k / n)) * 2.3));
    let beh = (c - k) * span - 0.8;
    let rise = smoothstep(-0.7, 0.2, beh);
    let head = rise * exp(-max(beh - 0.2, 0.0) * 1.9);
    return vec3<f32>(rise * exp(-max(beh, 0.0) * (0.35 + 0.4 * own)) * 0.8 + head * 0.7, head, step(0.965, own));
}
fn turned(k: f32, tw: f32) -> f32 {
    let odd = k - 2.0 * floor(k * 0.5);
    let n = (11.0 + 3.0 * k) * (1.0 - 2.0 * odd);
    return fract(tw * n / TURN + hash(vec2<f32>(k, 3.0))) * TAU;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let v = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    let r = max(length(v), 0.01);
    if (r > 122.0) { put(id.xy, vec3<f32>(0.0)); return; }
    let en = v / r;
    let a = atan2(v.y, v.x);
    let t = f.time * f.speed;
    let tw = t - TURN * floor(t / TURN);
    let pool = RIM * pow(Q, DEEP);                      // 44.7: the water's edge

    // --- a press: the ring falls down the well, then the water answers
    var ring = 0.0;
    var wave = 0.0;
    for (var k = 0; k < 4; k++) {
        let b = f.aux[k];
        let age = f.time - b.z - 0.25;
        if (b.w < 0.5 || age < 0.0 || age > 3.4) { continue; }
        let at = 126.0 * exp(-age * 1.55);
        ring = max(ring, exp(-(r - at) * (r - at) / (22.0 + at * 0.7)) * smoothstep(0.0, 0.08, age) * smoothstep(32.0, 46.0, at) * 1.5);
        let s = age - 0.68;
        if (s > 0.0) {
            let u = (r - 42.0 * s) / 5.0;
            wave += sin(u * 2.4) * exp(-u * u * 0.35) * exp(-s * 1.1) * 1.8;
        }
    }
    // --- order, at the moment it crosses the keys: every sign the same, a soft light goes down
    let ot = fract(tw * 24.0 / TURN) * TURN / 24.0;
    let front = (ot - 31.5) * 2.2;

    var c = vec3<f32>(0.0);
    let z = log(RIM / r) / -log(Q);                     // depth in rings
    if (z < DEEP) {
        let k = clamp(floor(z), 0.0, DEEP - 1.0);
        let r0 = RIM * pow(Q, k);
        let r1 = r0 * Q;
        let rm = (r0 + r1) * 0.5 + 0.2;
        let spin = turned(k, tw);
        let cellf = fract((a - spin) / TAU) * N;
        let i = floor(cellf);
        let ac = spin + (i + 0.5) / N * TAU;            // where the block is now
        let x = (fract(cellf) - 0.5) / N * TAU * r;
        let far = k / DEEP;
        let dim = pow(1.0 - 0.80 * far, 1.35);
        // the two lanes it stands between
        let lf = ac / TAU * N;
        let mixv = smoothstep(0.0, 1.0, fract(lf));
        let l0 = lane(floor(lf), k, tw);
        let l1 = lane(floor(lf) + 1.0, k, tw);
        let gold = max(l0.z * (1.0 - mixv) * step(0.02, l0.x), l1.z * mixv * step(0.02, l1.x));
        let own = hash(vec2<f32>(i * 2.3 + 1.0, k * 3.1 + 7.0));
        let u = front - k;
        let ord = select(0.0, 1.0, u > 0.0 && u < 3.0);
        var e = mix(l0.x, l1.x, mixv) + ring * 1.2 + ord * (1.0 - u / 3.0) * 0.7;
        // the light the heads throw on the ring here: smooth over the lanes, not per block
        let gf = a / TAU * N - 0.5;
        let zc = z - 0.5;
        let p0 = lane(floor(gf + 0.5), zc, tw);
        let p1 = lane(floor(gf + 0.5) + 1.0, zc, tw);
        let gm = smoothstep(0.0, 1.0, fract(gf + 0.5));
        let glow = mix(p0.x * 0.35 + p0.y * 0.8, p1.x * 0.35 + p1.y * 0.8, gm) + ring * 1.3;
        let warm = mix(p0.z * p0.x, p1.z * p1.x, gm);
        let ray = mix(vec3<f32>(0.06, 0.78, 0.40), vec3<f32>(0.95, 0.50, 0.12), min(warm, 1.0));

        // the ring: a turned band of dark glass, a shadow under the ring above, a polished lip at its inner edge
        let down = (r0 - r) / (r0 - r1);                // 0 its outer edge, 1 the lip
        let key = dot(en, L2);                          // day falls in from the upper left: the far wall takes it
        let brushed = 0.85 + 0.3 * vnoise(vec2<f32>(r * 1.7, k * 9.0));
        c = vec3<f32>(0.018, 0.066, 0.054) * brushed * (0.75 - 0.55 * key + 0.5 * pow(abs(key), 10.0));
        c += ray * glow * 0.115 * brushed;
        c *= smoothstep(-0.10, 0.34, down);
        // the gap between two blocks
        let gap = abs(abs(x) - TAU * r / N * 0.5);
        c *= 1.0 - 0.55 * aa(gap - 0.35);
        c += (vec3<f32>(0.03, 0.07, 0.06) * (0.6 - 0.5 * key) + ray * glow * 0.12) * aa(abs(gap - 1.2) - 0.1);
        let lip = r - r1;
        let lp = aa(abs(lip - 1.0) - 0.8);
        let shine = 0.30 - 0.55 * key + 0.6 * pow(max(dot(en, vec2<f32>(0.80, 0.60)), 0.0), 14.0);
        c = mix(c, vec3<f32>(0.15, 0.31, 0.26) * max(shine, 0.10) + ray * glow * 0.62, lp);

        // the sign cut into the block
        let g = rm * 0.0318;
        let tick = floor(tw * (90.0 + floor(300.0 * own * own)) / TURN + own * 31.0);
        var which = hash(vec2<f32>(i * 1.7 + k * 7.9, tick * 1.31 + 2.0));
        if (ord > 0.5) { which = hash(vec2<f32>(floor(ot * 1.6), 5.5)); }
        if (ring > 0.25) { which = fract(which + 0.37); }
        let s = sign_at(vec2<f32>(x, rm - r) / g + vec2<f32>(1.5, 2.0), which);
        let d = s.z * g;
        let hw = 0.22 + 0.36 * g;
        let ink = aa(d - hw);
        // the cut: a dark bed, its lower edge catching the light
        let nn = s.xy / max(s.z, 0.05);
        let world_y = dot(nn, vec2<f32>(dot(vec2<f32>(-en.y, en.x), L2), -dot(en, L2)));
        c *= 1.0 - 0.6 * aa(d - hw - 0.9);
        c += (vec3<f32>(0.05, 0.11, 0.09) + ray * glow * 0.2) * max(-world_y, 0.0) * aa(abs(d - hw - 0.4) - 0.4);
        e = (e + 0.06) * mix(1.0, dim, 0.75);
        var tone = green(e, far);
        if (gold > 0.3) { tone = amber(e); }
        let spine = clamp(1.0 - d / (hw * 0.8), 0.0, 1.0);
        tone += vec3<f32>(0.32, 0.50, 0.38) * spine * min(e, 1.0) * 0.5;
        c = mix(c, max(c, tone), ink);
        c += select(vec3<f32>(0.03, 0.42, 0.22), vec3<f32>(0.5, 0.24, 0.04), gold > 0.3) * exp(-max(d - hw, 0.0) / (0.8 + 0.5 * g)) * (1.0 - ink) * e * 0.40;
        c *= mix(1.0, dim, 0.45);
    } else {
        // --- the water: black, the mouth of the well mirrored in it, rings from the drops
        var h = wave;
        for (var j = 0; j < 4; j++) {
            let fj = f32(j);
            let n = 157.0 + 23.0 * fj;
            let cc = tw * n / TURN + fj * 0.27;
            let kk = floor(cc);
            let kn = kk - n * floor(kk / n);
            let s = (cc - kk) * TURN / n;
            let an = TAU * hash(vec2<f32>(kn, fj + 2.0));
            let q = v - vec2<f32>(cos(an), sin(an)) * pool * (0.45 + 0.5 * hash(vec2<f32>(kn * 1.3, fj)));
            let u = (length(q) - 11.0 * s) / 2.6;
            h += sin(u * 2.2) * exp(-u * u * 0.4) * exp(-s * 0.75) * 0.8;
        }
        let m = v * (1.0 + 0.05 * h);
        let mr = length(m);
        // mirrored: the rings again, upside down and faint, and the pale sky far up
        let sky = exp(-dot(m - vec2<f32>(-6.0, -8.0), m - vec2<f32>(-6.0, -8.0)) / 420.0);
        let ghost = 0.5 + 0.5 * cos((mr + h * 1.5) * 0.9);
        let le = lane(floor(a / TAU * N), DEEP - 0.5, tw);
        c = vec3<f32>(0.004, 0.026, 0.021) + vec3<f32>(0.020, 0.100, 0.082) * sky + vec3<f32>(0.004, 0.030, 0.022) * ghost * smoothstep(14.0, pool, mr);
        c += vec3<f32>(0.03, 0.22, 0.14) * max(h, 0.0) * 0.55;
        c *= smoothstep(pool + 0.5, pool - 5.0, r) * 0.7 + 0.3;
    }
    // the outermost edge, a rim of steel
    let lamp0 = lane(floor(a / TAU * N + 0.5), 0.0, tw).y;
    c = mix(c, vec3<f32>(0.16, 0.32, 0.27) * (0.60 + 0.45 * dot(en, L2)) + vec3<f32>(0.03, 0.40, 0.20) * (lamp0 * 0.5 + ring), aa(117.6 - r));
    // calm under the content
    let b = abs(v - vec2<f32>(0.0, 12.0)) - vec2<f32>(80.0, 50.0) + 24.0;
    let box = length(max(b, vec2<f32>(0.0))) + min(max(b.x, b.y), 0.0) - 24.0;
    c *= 1.0 - 0.52 * (1.0 - smoothstep(-10.0, 10.0, box)) * smoothstep(30.0, 60.0, r);
    c = select(c, 1.0 - exp(-(c - 0.7) / 0.3) * 0.3, c > vec3<f32>(0.7));
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(c, base, keep_bg(base)) * aa(r - 119.6));
}
