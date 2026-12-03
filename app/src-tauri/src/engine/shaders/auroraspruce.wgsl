// x-aurora: northern lights over a snowy forest
// Drawn in the 480x480 world square: landscape sees y 104..376, upright x 104..376.

fn hex(v: u32) -> vec3<f32> {
    return vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}
fn fbm_n(p: vec2<f32>, oct: i32) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    let rot = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    for (var i = 0; i < 7; i++) {
        if (i >= oct) { break; }
        v += a * vnoise(q);
        q = rot * q * 2.02 + vec2<f32>(17.3, 9.1);
        a *= 0.5;
    }
    return v;
}
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}
// a ceiling for brightness: above `knee` the light is compressed toward `top` and never passes it,
// its hue kept (the hero hem stays pale mint, a press's flash pink, never white)
fn cap_light(c: vec3<f32>, knee: f32, top: f32) -> vec3<f32> {
    let l = luma(c);
    if (l <= knee) { return c; }
    let span = top - knee;
    let nl = knee + span * (1.0 - exp(-(l - knee) / span));
    return c * nl / l;
}

const HORIZON: f32 = 300.0;
const HERO_X: f32 = 228.0;

// the curtain's hem height at x
fn hem_y(x: f32, t: f32) -> f32 {
    return 214.0 + 22.0 * sin(x * 0.011 + 0.6 + t * 0.02) + 10.0 * sin(x * 0.029 - t * 0.05);
}

// the curtain at x: (the ribbon's own coordinate u, how bright its fold makes it)
fn fold(x: f32, t: f32) -> vec2<f32> {
    let k1 = 0.021;
    let k2 = 0.047;
    let a1 = 30.0;
    let a2 = 9.0;
    let ph1 = x * k1 + t * 0.07;
    let ph2 = x * k2 - t * 0.11 + 1.3;
    let u = x + a1 * sin(ph1) + a2 * sin(ph2);
    // u is the length along the ribbon; where it turns away (a fold) much of it is packed into
    // each pixel: du/dx large, the rays crowd together and the light adds up
    let du = 1.0 + a1 * k1 * cos(ph1) + a2 * k2 * cos(ph2);
    let c = clamp(du * 0.5, 0.0, 1.05);
    let bright = 0.45 + 2.4 * c * c * c;
    return vec2<f32>(u, bright);
}

// the hero: the curtain's brightest stretch stays a little left of centre, seen in both turns
fn hero_at(u: f32, t: f32) -> f32 {
    let z = (u - 205.0 - 18.0 * sin(t * 0.05)) / 62.0;
    return exp(-z * z);
}

// how strong the curtain is along its ribbon (0.15..1.45)
fn curtain_along(u: f32, t: f32) -> f32 {
    let n = 0.15 + 1.0 * smoothstep(0.28, 0.68, fbm_n(vec2<f32>(u * 0.008 - t * 0.02, 2.0), 3));
    let hero = hero_at(u, t);
    return n * (1.0 - 0.4 * hero) + 1.15 * hero;
}

// the aurora's light at p: rgb. `fo` the fold at p.x, `along` the curtain's strength there
fn aurora(p: vec2<f32>, t: f32, surge: f32, fo: vec2<f32>, along: f32) -> vec3<f32> {
    let u = fo.x;
    // rays: fine vertical streaks drifting along the ribbon
    let r1 = vnoise(vec2<f32>(u * 0.22 - t * 0.35, t * 0.05));
    let r2 = vnoise(vec2<f32>(u * 0.61 + t * 0.6, 7.0 + t * 0.07));
    let rays = 0.45 + 0.9 * r1 * r1 + 0.45 * r2 * r2;
    // the hem: a slow wave, kinked by the folds (which hang a little lower), each ray ending on its own
    let hy = hem_y(p.x, t) + 5.0 * sin(u * 0.05 + t * 0.1) + 4.0 * (min(fo.y, 2.5) - 1.0) + 2.5 * (r1 - 0.5) + surge * 14.0;
    let d = hy - p.y;                       // height above the hem
    // a diffuse teal haze the curtain lights in the air beneath it: the sky under the hem stays
    // one sky with the sky above (no dark "hill" under the curtain)
    let hz = exp(-abs(d) / select(70.0, 50.0, d < 0.0));
    let haze = hex(0x0F3A3Au) * hz * (0.42 + 0.4 * along);
    if (d < -12.0) { return haze; }
    // each ray's own length
    let len = 70.0 + 110.0 * fbm_n(vec2<f32>(u * 0.035 - t * 0.04, 4.0), 3) + surge * 60.0;
    let fade_up = exp(-max(d, 0.0) / (len * 0.55)) * (1.0 - smoothstep(len * 0.6, len * 1.25, d));
    // crisp at the folds, frayed and soft elsewhere
    let crisp = smoothstep(0.8, 1.7, fo.y);
    let edge = smoothstep(-3.0, 4.5 + 22.0 * (1.0 - crisp) * (0.4 + r2), d);
    // at rest: slow waves of brightness run along the ribbon, and the whole curtain breathes
    let pulse = 1.0 + 0.22 * sin(u * 0.035 - t * 0.8) + 0.1 * sin(u * 0.011 + t * 0.3);
    let breath = 0.88 + 0.12 * sin(t * 0.42);
    let k = edge * fade_up * rays * (along + surge * 0.9) * (0.55 + 0.45 * fo.y) * pulse * breath * (1.0 + surge * 0.8);
    // colour along the height: pale at the hem, green body, violet crown
    let h01 = clamp(d / len, 0.0, 1.0);
    let hero = hero_at(u, t);
    let hem_c = mix(mix(hex(0x6CF2AEu), hex(0xC6FFE0u), hero), hex(0xFFB3DCu), clamp(surge * 0.9, 0.0, 0.9));
    var c = mix(hem_c, hex(0x2EE88Au), smoothstep(0.0, 0.18, h01));
    c = mix(c, mix(hex(0x9A3FD0u), hex(0xE04FB0u), clamp(surge, 0.0, 1.0)), smoothstep(0.45, 0.95, h01));
    var light = c * k * 0.85 + haze;
    // the hem: a thin bright seam where the curtain's bottom edge folds
    let seam = exp(-abs(d - 1.5) / 2.2) * along * fo.y * crisp * (0.6 + 0.6 * r1);
    light += hem_c * (seam * (0.12 + 0.3 * hero) + exp(-abs(d - 1.5) / 3.0) * surge * 0.6);
    return light;
}

// stars: sparse, in small groups, twinkling slowly; a few brighter ones
fn stars(p: vec2<f32>, t: f32) -> vec3<f32> {
    let g = floor(p / 5.0);
    let h = hash(g + 3.1);
    if (h > 0.125) { return vec3<f32>(0.0); }
    let cluster = smoothstep(0.35, 0.8, fbm_n(p * 0.018 + 4.0, 3));
    if (h > 0.035 + 0.09 * cluster) { return vec3<f32>(0.0); }
    let o = vec2<f32>(hash(g + 11.7), hash(g + 23.3)) * 3.0 + 1.0;
    let r = length(p - g * 5.0 - o);
    let big = step(h, 0.008);
    let tw = 0.65 + 0.35 * sin(t * (0.8 + 2.0 * hash(g + 5.5)) + h * 400.0);
    let k = exp(-r * r / (0.35 + 0.5 * big)) * (0.35 + 0.65 * hash(g + 41.0) + big) * tw;
    return hex(0xD6E2FFu) * k * 0.8;
}

// a far, faint second arc high in the sky
fn far_arc(p: vec2<f32>, t: f32) -> vec3<f32> {
    let hy = 92.0 + 16.0 * sin(p.x * 0.008 + 2.0 + t * 0.015);
    let d = hy - p.y;
    if (d < -16.0) { return vec3<f32>(0.0); }
    let r = vnoise(vec2<f32>(p.x * 0.3 + t * 0.2, 3.0));
    let k = smoothstep(-16.0, 8.0, d) * exp(-max(d, 0.0) / 30.0) * (0.5 + 0.7 * r) * (0.4 + 0.8 * fbm_n(vec2<f32>(p.x * 0.01, 9.0), 2));
    return mix(hex(0x2EE88Au), hex(0x9A3FD0u), 0.35) * k * 0.16;
}

// the distant mountains' ridge line at x: two broad, low snowy ranges with a sharper crest
fn range_top(x: f32) -> f32 {
    let broad = fbm_n(vec2<f32>(x * 0.006 + 1.3, 5.0), 3);
    let sharp = 1.0 - abs(vnoise(vec2<f32>(x * 0.022, 8.0)) * 2.0 - 1.0);
    let east = (x - 405.0) / 55.0;
    return 296.0 - 50.0 * smoothstep(0.25, 0.75, broad) - 9.0 * sharp - 24.0 * exp(-east * east);
}

// a snow-laden spruce, built tier by tier: each tier a drooping skirt with rounded tips, a lumpy
// snow pad on its upper surface and dark needles underneath. `lump` a noise value at p (shared).
// out: x coverage, y snow, z depth in the pad (0 its top .. 1 its foot), w needle shade
fn spruce(p: vec2<f32>, cx: f32, ty: f32, n: f32, sl: f32, seed: f32, lump: f32) -> vec4<f32> {
    let s = p.y - ty;
    if (s < -8.0) { return vec4<f32>(0.0); }
    let dx = p.x - cx;
    let adx = abs(dx);
    if (adx > sl * 1.45 * max(s, 0.0) + 10.0) { return vec4<f32>(0.0); }
    let len = 500.0 - ty;
    let sd = select(-1.0, 1.0, dx > 0.0);
    let ex = 1.3;
    let i0 = floor(n * pow(max(s, 0.0) / len + 1e-6, 1.0 / ex));
    // the trunk's core behind the tiers
    var out = vec4<f32>(clamp(1.8 - adx, 0.0, 1.0) * step(6.0, s), 0.0, 0.0, 0.0);
    for (var k = 0; k >= -1; k--) {
        let i = i0 + f32(k);
        if (i < 0.0) { continue; }
        let hi = hash(vec2<f32>(i * 1.3 + 0.7, seed * 17.0));
        let a0 = len * pow(i / n + 1e-6, ex);
        let a1 = len * pow((i + 1.0) / n, ex);
        let sp = a1 - a0;
        let a = a0 + select((hi - 0.5) * 0.3 * sp, 0.0, i < 0.5);
        let hgt = sp * (1.55 + 0.3 * hi);
        let reach = sl * (a + hgt) * (0.82 + 0.34 * hash(vec2<f32>(i * 1.7 + sd * 31.0, seed * 7.0 + 3.0)));
        let yl = s - a;
        let xn = adx / reach;
        if (yl < -8.0 || xn > 1.2 || yl > hgt * 1.25) { continue; }
        let xc = min(xn, 1.0);
        let ph = i * 7.3 + seed * 11.0 + sd * 3.0;
        // the upper surface: a cone's slope, bending down toward the drooping tip
        let yt = hgt * (0.42 * xc + 0.4 * xc * xc);
        // the lower lip: tucked up by the trunk, hanging at the tip, in ragged needle clumps
        let lipn = 0.5 + 0.3 * sin(adx * 0.55 + ph) + 0.2 * sin(adx * 1.37 + ph * 1.7);
        let clumps = 0.5 + 0.5 * sin(adx * 2.3 + ph * 2.1 + 1.7 * sin(adx * 0.9));
        let yb = hgt * (0.6 + 0.4 * pow(xc, 1.4)) + (lipn - 0.5) * 0.28 * hgt * xc - clumps * min(0.09 * hgt, 3.0) * xc;
        // the snow pad: thick lumps with gaps between them (no long line), rounded at their
        // ends, gone before the tip
        let padn = 0.5 + 0.3 * sin(adx * 0.19 + ph * 0.43) + 0.2 * sin(adx * 0.53 + ph);
        let pads = smoothstep(0.3, 0.62, padn) * (1.0 - smoothstep(0.58, 0.86, xn));
        let psc = clamp(hgt / 24.0, 0.5, 1.2);
        let padh = pads * mix(4.0, 7.0, lump) * psc;
        let e_top = (yl - yt + padh) * 0.82;
        let e_bot = (yb - yl) * 0.88;
        let e_side = reach - adx;
        let ins = smin(smin(e_top, e_bot, 1.2), e_side, 1.0 + 0.05 * hgt);
        let cov = clamp(ins + 0.5, 0.0, 1.0);
        if (cov <= 0.0) { continue; }
        let into = yl - yt + padh;
        let snow = clamp((padh - into) / 2.2 + 0.5, 0.0, 1.0) * smoothstep(1.2, 2.5, padh);
        let sg = clamp(into / max(padh, 1.0), 0.0, 1.0);
        // needles: catching light near the tier's top, falling into shade toward the lip
        let below = max(into - padh, 0.0) / max(hgt * 0.5, 1.0);
        let shade = clamp(1.0 - below, 0.0, 1.0) * (0.75 + 0.5 * lump);
        out = vec4<f32>(out.x + (1.0 - out.x) * cov, mix(out.yzw, vec3<f32>(snow, sg, shade), cov));
    }
    return out;
}

// a band of far forest standing on `base`: overlapping narrow spruces in clumps, with clearings.
// out: x coverage, y how near the top of a tall tree (for its green rim)
fn forest(p: vec2<f32>, base: f32, cw: f32, hmin: f32, hmax: f32, seed: f32) -> vec2<f32> {
    if (p.y < base - hmax - 2.0 || p.y > base + 1.0) { return vec2<f32>(0.0); }
    let c = floor(p.x / cw);
    var best = vec2<f32>(0.0);
    for (var k = -2; k <= 2; k++) {
        let ci = c + f32(k);
        let r = hash(vec2<f32>(ci, seed));
        let cx = (ci + 0.5 + (hash(vec2<f32>(ci, seed + 7.0)) - 0.5) * 0.9) * cw;
        let clump = smoothstep(0.15, 0.85, vnoise(vec2<f32>(cx * 0.03, seed * 3.0)));
        // clearings: the track's gap a little left of centre, and one to the right
        let gx1 = (cx - 236.0) / 20.0;
        let gx2 = (cx - 372.0) / 16.0;
        let clear = (1.0 - 0.92 * exp(-gx1 * gx1)) * (1.0 - 0.8 * exp(-gx2 * gx2));
        let h = mix(hmin, hmax, clump * (0.45 + 0.55 * r)) * clear;
        let ty = base - h;
        let s = p.y - ty;
        let w = s * (0.3 + 0.08 * r) + 0.8 * sin(s * 1.9 + r * 20.0) * min(s / 6.0, 1.0);
        let e = w - abs(p.x - cx);
        let cov = clamp(e + 0.5, 0.0, 1.0) * clamp(s + 0.5, 0.0, 1.0);
        let rim = (1.0 - smoothstep(0.3, 1.8, e)) * exp(-s / 10.0) * smoothstep(0.6, 0.9, h / hmax);
        if (cov > best.x) { best = vec2<f32>(cov, rim); }
    }
    // the undergrowth: the band's foot is one dark mass
    let foot = clamp(p.y - (base - 3.0 - 2.0 * sin(p.x * 0.21 + seed) - 2.5 * sin(p.x * 0.05 + seed * 2.0)) + 0.5, 0.0, 1.0);
    return vec2<f32>(max(best.x, foot), best.y * (1.0 - foot));
}

// a press: an auroral surge. From the pressed key's place along the curtain a bright wave runs
// both ways; where it passes the rays flare and reach higher and lower, the hem flashes pink.
// 0..~1.5 at world x.
fn surge_at(x: f32) -> f32 {
    var s = 0.0;
    for (var i = 0; i < 4; i++) {
        let a = f.aux[i];
        if (a.w < 0.5) { continue; }
        let age = f.time - a.z;
        if (age < 0.0 || age > 4.0) { continue; }
        let wp = world(a.xy);
        let dx = abs(x - wp.x);
        let env = smoothstep(0.0, 0.12, age) * exp(-age / 1.0);
        // the flare where the key was pressed, and the front running out from it
        let front = age * 230.0;
        let z = (dx - front) / 45.0;
        let flare = exp(-dx * dx / 4200.0) * env;
        let wave = exp(-z * z) * exp(-age / 1.3) * smoothstep(0.0, 0.08, age);
        s += flare * 1.2 + wave * 0.9;
    }
    return min(s, 1.6);
}

// one layer of falling snow: a flake in some cells of a grid that falls with time, swaying;
// a flake that reaches its own landing place on the snow glints once and is gone (settled).
// out: how much flake covers p
fn flakes(p: vec2<f32>, t: f32, cell: f32, fall: f32, sway: f32, rad: f32, dens: f32, land0: f32, land1: f32, seed: f32) -> f32 {
    let q = vec2<f32>(p.x, p.y - t * fall);
    let c = floor(q / cell);
    let h = hash(c + seed);
    if (h > dens) { return 0.0; }
    let m = 3.0 + sway;
    var o = vec2<f32>(hash(c + seed + 13.1), hash(c + seed + 29.7)) * (cell - 2.0 * m) + m;
    o.x += sway * sin(t * (0.5 + 0.5 * hash(c + seed + 5.3)) + h * 60.0);
    let r = length(q - c * cell - o);
    let wy = p.y - (q.y - c.y * cell - o.y);
    let land = mix(land0, land1, hash(c + seed + 41.3));
    return exp(-r * r / rad) * (1.0 + 1.2 * smoothstep(land - 5.0, land, wy)) * (1.0 - smoothstep(land, land + 1.5, wy));
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let p = world(vec2<f32>(id.xy) + 0.5);
    let t = f.time * f.speed;
    let surge = surge_at(p.x);

    // how strong the curtain is at this x (its light falls on the land below too)
    let fo = fold(p.x, t);
    let along = curtain_along(fo.x, t);
    let lightn = clamp(along / 1.45, 0.0, 1.0);

    var col = vec3<f32>(0.0);
    if (p.y <= HORIZON + 0.5) {
        // the distant range's ridge (the stars give way above it)
        var mtop = 400.0;
        if (p.y > 225.0) { mtop = range_top(p.x); }

        // sky: deep navy above, a faint teal airglow low down
        let sky_t = clamp(p.y / HORIZON, 0.0, 1.0);
        col = mix(hex(0x040817u), hex(0x081422u), sky_t * sky_t);
        col += hex(0x0F4A44u) * 0.2 * smoothstep(mtop - 60.0, mtop + 10.0, p.y);
        if (p.y < mtop - 2.0) { col += stars(p, t) * smoothstep(mtop - 2.0, mtop - 22.0, p.y); }

        // the aurora, its brightness capped: the hem pale mint at most, never white
        col += far_arc(p, t);
        col += aurora(p, t, surge, fo, along);
        col = cap_light(col, 0.46, 0.6);

        // distant mountains: low snowy slopes in blue-grey, the ridge faintly lit green
        if (p.y > mtop - 1.0) {
            let md = p.y - mtop;
            let mcov = clamp(md + 0.5, 0.0, 1.0);
            // slanted facets and gullies on the snow
            let fac = vnoise(vec2<f32>(p.x * 0.05 - md * 0.05, 2.0 + md * 0.012));
            let gul = 0.5 + 0.5 * sin(p.x * 0.4 + md * 0.35 + 3.0 * fac);
            let lit = smoothstep(0.35, 0.7, fac) * (0.75 + 0.25 * gul);
            var mc = mix(hex(0x14233Au), hex(0x28425Au), lit);
            mc = mix(mc, hex(0x102030u), smoothstep(0.0, 40.0, md) * 0.6);       // air at the foot
            mc += hex(0x2EE88Au) * 0.2 * exp(-md / 1.6) * (0.3 + 0.7 * lightn);    // the lit ridge
            mc += hex(0x0F3A3Au) * 0.2 * lightn;
            col = mix(col, mc, mcov);
        }
    } else {
        // snow floor: dark, lit faintly green only under the hero, cooling to blue toward the
        // front; a few broad drifts, each with a soft crest and a long lee shadow; a ski track
        let gy = p.y - HORIZON;
        let depth = clamp(gy / 180.0, 0.0, 1.0);
        var v = 0.42 - 0.14 * depth + 0.1 * lightn * (1.0 - depth);
        var crest_sum = 0.0;
        for (var j = 0; j < 3; j++) {
            let fj = f32(j);
            let cy = 322.0 + 22.0 * fj + 12.0 * fj * fj;
            let amp = 9.0 + 20.0 * fj;
            let xw = p.x * (0.012 - 0.0035 * fj) + fj * 7.1;
            let yc = cy + amp * (sin(xw) * 0.7 + (vnoise(vec2<f32>(xw * 2.3, fj * 3.0)) - 0.5) * 1.2);
            let str = 0.35 + 0.65 * smoothstep(-0.6, 0.5, sin(p.x * 0.0095 + fj * 2.6));
            let dd = p.y - yc;
            let lee_len = 11.0 + 20.0 * fj;
            // the windward face rising to the crest, lit; the lee falling away in long soft shade
            let rise = smoothstep(-lee_len * 1.6, 0.0, dd) * step(dd, 0.0);
            let crest = exp(-dd * dd / (2.0 + 3.0 * fj));
            let lee = smoothstep(-0.5, 3.0 + 2.0 * fj, dd) * exp(-max(dd, 0.0) / lee_len);
            v += str * (0.2 * rise + 0.08 * crest - 0.36 * lee);
            crest_sum += str * crest;
        }
        v += (vnoise(vec2<f32>(p.x * 0.06, gy * 0.15)) - 0.5) * 0.05;
        v += surge * 0.1 * (1.0 - depth * 0.6);
        v = clamp(v, 0.0, 1.0);
        var fc = mix(hex(0x0B1323u), hex(0x3E5876u), v);
        // a faint green under the hero, far off
        let hz = (p.x - HERO_X) / 75.0;
        fc = mix(fc, fc * vec3<f32>(0.85, 1.18, 1.05), exp(-hz * hz) * (1.0 - depth) * lightn);

        // the ski track: two grooves from the bottom edge curving left into the forest's gap
        let tv = clamp((p.y - 312.0) / 168.0, 0.0, 1.0);
        let tcx = 230.0 + 70.0 * pow(tv, 1.7) - 5.0 * sin(tv * 3.14159);
        let ths = 1.0 + 6.0 * pow(tv, 1.3);
        let tw = 0.45 + 0.9 * tv;
        let tfade = smoothstep(306.0, 322.0, p.y);
        if (abs(p.x - tcx) < ths + tw + 3.0) {
            for (var g = -1; g <= 1; g += 2) {
                let gxd = p.x - (tcx + f32(g) * ths);
                let groove = clamp(tw + 0.5 - abs(gxd), 0.0, 1.0);
                let lip = clamp(0.9 - abs(gxd + tw + 0.6), 0.0, 1.0) * smoothstep(0.15, 0.5, tv);
                fc = mix(fc, hex(0x14203Au), groove * 0.75 * tfade);
                fc += hex(0x4E7A86u) * lip * 0.22 * tfade;
            }
        }

        // the forest's shadow just in front of it
        fc *= 1.0 - 0.3 * (1.0 - smoothstep(12.0, 30.0, gy));
        col = fc;
        // glints: a few still crystals catching the light, slowly blinking (the settling snow)
        let gg = floor(p / 4.0);
        let gh = hash(gg + 91.0);
        if (gh < 0.012 * (0.5 + crest_sum * 2.0)) {
            let go = vec2<f32>(hash(gg + 13.0), hash(gg + 29.0)) * 3.0 + 0.5;
            let gr = length(p - gg * 4.0 - go);
            let blink = 0.5 + 0.5 * sin(t * (1.0 + 2.0 * hash(gg + 7.0)) + gh * 900.0);
            col += hex(0xD6FFF0u) * exp(-gr * gr * 2.5) * blink * blink * 0.45 * (1.0 - depth * 0.5);
        }
    }

    // the forest band at the plain's far edge: a back row in the air, a darker front row
    if (p.y > 250.0 && p.y < 316.0) {
        let fb = forest(p, HORIZON + 5.0, 5.0, 9.0, 28.0, 3.0);
        col = mix(col, mix(hex(0x13222Eu), hex(0x1B343Cu), 0.3 * lightn), fb.x);
        let ff = forest(p, HORIZON + 13.0, 6.5, 13.0, 45.0, 1.0);
        var ffc = mix(hex(0x09121Au), hex(0x0F1C25u), smoothstep(HORIZON + 13.0, HORIZON - 25.0, p.y) * 0.6);
        ffc += hex(0x2EE88Au) * ff.y * 0.3 * (0.3 + 0.7 * lightn);
        col = mix(col, ffc, ff.x);
    }

    // ground mist: a thin lit veil drifting over the clearing at the forest's foot
    let my = p.y - HORIZON - 10.0;
    if (abs(my) < 40.0) {
        let mist_band = exp(-my * my / 160.0);
        let mist_n = fbm_n(vec2<f32>(p.x * 0.012 - t * 0.06, my * 0.05 + t * 0.01), 3);
        let mist = mist_band * smoothstep(0.3, 0.75, mist_n) * 0.2;
        col = mix(col, mix(hex(0x234C50u), hex(0x5FAF98u), lightn * 0.5), mist);
    }

    // near spruces, back to front: x of the trunk, y of the tip, tiers, reach
    var nx = array<f32, 6>(152.0, 346.0, 96.0, 410.0, 22.0, 466.0);
    var ny = array<f32, 6>(262.0, 252.0, 150.0, 172.0, 96.0, 60.0);
    var nn = array<f32, 6>(8.0, 9.0, 11.0, 10.0, 13.0, 12.0);
    var nsl = array<f32, 6>(0.27, 0.25, 0.28, 0.26, 0.29, 0.27);
    let lump = vnoise(vec2<f32>(p.x * 0.32, p.y * 0.24));
    for (var i = 0; i < 6; i++) {
        let sp = spruce(p, nx[i], ny[i], nn[i], nsl[i], f32(i) * 0.37 + 0.11, lump);
        if (sp.x > 0.0) {
            // the pad's side facing the hero's light is lit mint-white, the far side shadow blue
            let face = clamp((p.x - nx[i]) * sign(HERO_X - nx[i]) / 14.0, -1.0, 1.0) * 0.5 + 0.5;
            let lk = clamp(face * (0.42 + 0.48 * lightn + 0.3 * surge), 0.0, 1.0);
            let snow_c = mix(hex(0x3E5A78u), hex(0x9FDCCBu), lk) * (1.1 - 0.3 * sp.z);
            // needles: dark blue-green, the upper part of each tier on the lit side catching a
            // little light (volume); the two back trees stand a little in the air
            var needle = mix(hex(0x071217u), hex(0x16303Au), sp.w * (0.3 + 0.7 * face) * (0.6 + 0.4 * lightn));
            needle = mix(needle, hex(0x15272Fu), select(0.0, 0.3, i < 2));
            let c = mix(needle, snow_c, sp.y);
            col = mix(col, c, sp.x);
        }
    }

    // falling snow over everything: a far layer of fine flakes and a nearer, swaying one
    let fl1 = flakes(p, t, 20.0, 7.0, 0.0, 0.45, 0.25, 305.0, 340.0, 5.0);
    col = mix(col, hex(0xD6E2FFu), clamp(fl1, 0.0, 1.0) * 0.3);
    let fl2 = flakes(p, t, 28.0, 17.0, 3.0, 1.0, 0.5, 330.0, 500.0, 17.0);
    col = mix(col, hex(0xD6E2FFu), clamp(fl2, 0.0, 1.0) * 0.55);

    let base = px(i32(id.x), i32(id.y)).rgb;
    col = mix(col, base, keep_bg(base));
    put(id.xy, col);
}
