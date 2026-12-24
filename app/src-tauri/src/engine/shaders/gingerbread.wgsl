// Gingerbread village: a ray-marched village of gingerbread and royal icing round an ice pond, at the
// blue hour. Every object is marched only inside its own bounding sphere, nearest first.

const FOCAL = 620.0;
const N = 24;
const HOUSE = 0.0;
const CHURCH = 1.0;
const TREE = 2.0;
const CANE = 3.0;
const SNOWMAN = 4.0;
const SKATER = 5.0;
const GUM = 6.0;

// a: x, z, yaw, kind; b: house: half width, half depth, wall, roof; others: size, seed
struct Ob { a: vec4<f32>, b: vec4<f32> }

var<workgroup> obs: array<Ob, 24>;
var<workgroup> base_y: array<f32, 24>;
var<private> upright: bool;
var<private> pond: vec4<f32>; // centre x, z, half axes
var<private> T: f32;
var<private> rough: f32;
var<private> cam: vec2<f32>; // the camera's height and pitch
var<private> ray_dir: vec3<f32>;
var<private> pix: f32;
var<private> scene_t: f32;
var<private> edge: f32;
var<private> first_id: i32;
var<private> first_sh: f32;
var<workgroup> lamps: array<vec3<f32>, 22>; // 20 bulbs and the two star lamps
var<private> P: f32; // the clock the presses are told in
// the skaters: 0 the old baker, 1 the dancer, 2 the kid. Each has its hands (right, left) and its feet
var<workgroup> hands: array<vec4<f32>, 3>;
var<workgroup> feet: array<vec4<f32>, 3>;
var<workgroup> down_t: f32; // seconds since the kid slipped (it lies from 0.3 to 3.2)
var<workgroup> hat_y: f32; // the snowman's hat, off its head when he sneezes
var<workgroup> look: vec2<f32>; // where the snowman looks, in his own space

// Nine things in ten that a ray asks never move: the land, the houses, the trees, the canes, the sweets. What each ray meets of
// them, whether it grazed an edge and what of them keeps the moon off is worked out once (`step`) and kept, three rays a pixel;
// after that only the skaters and the snowman are asked. Where a press bends the picture everything is asked again.
const KEPT: u32 = 1175040u;        // 480 x 272 pixels, 3 rays, 3 numbers; behind them the turn they were worked out for
const ALL = 0;
const STILL = 1;
const MOVING = 2;
var<private> asked: i32 = 0;       // which things a ray asks now: ALL, STILL or MOVING
var<private> kept: vec3<f32>;      // of the ray in hand: distance; thing, and 100 more at an edge; the moon's light past what stands
// `step` by another name: a scene that keeps something has an entry called so
fn past(edge: f32, x: f32) -> f32 { return select(0.0, 1.0, x >= edge); }
fn turn() -> f32 { return 10.0 + 3.0 * f.down.x + f.down.y; }
fn passed_over(i: i32) -> bool {
    if (asked == ALL) { return false; }
    return ((i >= 2 && i <= 4) || i == 10) != (asked == MOVING);
}

fn ob(i: i32, x: f32, z: f32, yaw: f32, kind: f32, b: vec4<f32>) {
    obs[i] = Ob(vec4<f32>(x, z, yaw, kind), b);
    base_y[i] = ground(vec2<f32>(x, z));
}

fn rot(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
fn box3(p: vec3<f32>, h: vec3<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec3<f32>(r);
    return length(max(d, vec3<f32>(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0) - r;
}
fn box2(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec2<f32>(r);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}
fn seg2(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}

// --- the land
fn pond_e(q: vec2<f32>) -> f32 {
    let d = (q - pond.xy) / pond.zw;
    let far = dot(d, d);
    if (far > 2.8) { return 2.0; }
    let a = atan2(d.y, d.x);
    return length(d) * (1.0 + 0.05 * sin(a * 3.0 + 1.0) + 0.03 * sin(a * 5.0));
}
fn ground(q: vec2<f32>) -> f32 {
    let e = pond_e(q);
    var h = 0.07 * sin(q.x * 1.3 + 0.6) * sin(q.y * 1.1 + 0.4) + 0.06;
    if (upright) {
        h += 1.5 * smoothstep(9.0, 18.0, q.y) + 0.12 * smoothstep(0.8, 2.2, abs(q.x));
    } else {
        h += 0.55 * smoothstep(9.5, 17.0, q.y) + 0.22 * smoothstep(1.8, 4.0, abs(q.x));
    }
    // near the eye the snow lies in low drifts
    let nz = select(smoothstep(7.1, 6.1, q.y), smoothstep(6.3, 5.3, q.y), upright);
    h += nz * (0.07 * sin(q.x * 1.9 + q.y * 3.1) + 0.035 * sin(q.x * 4.3 - q.y * 2.6 + 1.0));
    // the snow swept off the ice lies round it in a soft bank
    let bank = (e - 1.16) / 0.11;
    return h * smoothstep(0.95, 1.5, e) + 0.06 * smoothstep(0.96, 1.10, e) + 0.06 * exp(-bank * bank) - 0.03;
}

// --- the houses: x across the gable, z along the ridge, the front at -z. Returns distance, material:
// 1 gingerbread wall, 2 gingerbread roof edge, 3 icing, 4 chimney
fn house(p: vec3<f32>, b: vec4<f32>) -> vec2<f32> {
    let w = b.x;
    let d = b.y;
    let top = b.z + b.w;
    let len = length(vec2<f32>(w, b.w));
    let sl = vec2<f32>(w, -b.w) / len;
    let nn = vec2<f32>(-sl.y, sl.x);
    let q = vec2<f32>(abs(p.x), p.y - top);
    let e = dot(q, nn);
    let s = dot(q, sl);
    var r = vec2<f32>(max(max(q.x - w, abs(p.z) - d), e), 1.0);
    // the slab
    let l2 = (len + 0.16) * 0.5;
    let slab = box3(vec3<f32>(s - l2, e - 0.035, p.z), vec3<f32>(l2, 0.04, d + 0.12), 0.02);
    if (slab < r.x) { r = vec2<f32>(slab, 2.0); }
    // the icing on it: soft ridge, edges that ran a little before they set
    let qs = vec2<f32>(sqrt(p.x * p.x + 0.006), q.y);
    let es = dot(qs, nn);
    let ss = dot(qs, sl);
    let run = 0.035 * sin(p.z * 9.0 + b.x * 20.0) + 0.02 * sin(p.z * 17.0);
    let side = 0.02 * sin(ss * 13.0);
    var ice = box3(vec3<f32>(ss - l2, es - 0.11, p.z), vec3<f32>(l2 + 0.02 + run, 0.055, d + 0.15 + side), 0.05);
    // drips at the eaves
    let zc = clamp(round(p.z / 0.17), -floor(d / 0.17), floor(d / 0.17));
    let dl = 0.05 + 0.13 * fract(zc * 0.618 + b.x * 7.0);
    let ep = sl * (len + 0.15) + nn * 0.08;
    let dp = vec3<f32>(q.x - ep.x, q.y - ep.y, p.z - zc * 0.17);
    let dy = clamp(dp.y, -dl, 0.0);
    ice = smin(ice, length(vec3<f32>(dp.x, dp.y - dy, dp.z)) - 0.042 * (1.0 + 0.7 * dy / dl), 0.05);
    // a piped row of beads down the front edge
    let sc = clamp(round(s / 0.125), 0.0, floor(len / 0.125) + 1.0) * 0.125;
    ice = min(ice, length(vec3<f32>(s - sc, e - 0.04, p.z + d + 0.13)) - 0.055);
    if (ice < r.x) { r = vec2<f32>(ice, 3.0); }
    // gumdrops pressed into the icing of the roof, in staggered rows
    let gr = clamp(floor((s - 0.14) / 0.3), 0.0, floor((len - 0.30) / 0.3));
    let go = 0.21 * (gr - 2.0 * floor(gr * 0.5));
    let gz = clamp(round((p.z - go) / 0.42), -2.0, 2.0) * 0.42 + go;
    if (upright && abs(gz) < d) {
        let gd = length(vec3<f32>(s - 0.29 - gr * 0.3, e - 0.205, p.z - gz)) - 0.066;
        if (gd < r.x) { r = vec2<f32>(gd, 8.0); }
    }
    // the chimney
    let cp = p - vec3<f32>(w * 0.45, top - 0.02, d * 0.2);
    let ch = box3(cp, vec3<f32>(0.12, 0.3, 0.12), 0.02);
    if (ch < r.x) { r = vec2<f32>(ch, 4.0); }
    let cap = box3(cp - vec3<f32>(0.0, 0.31, 0.0), vec3<f32>(0.155, 0.05, 0.155), 0.045);
    if (cap < r.x) { r = vec2<f32>(cap, 3.0); }
    return r;
}
// the church: the same house with a tower before it; 5 the spire's icing
fn church(p: vec3<f32>, b: vec4<f32>) -> vec2<f32> {
    var r = house(p - vec3<f32>(0.0, 0.0, 0.5), b);
    let th = 1.72;
    let q = p - vec3<f32>(0.0, 0.0, -b.y + 0.35);
    let tw = box3(q - vec3<f32>(0.0, th * 0.5, 0.0), vec3<f32>(0.36, th * 0.5, 0.36), 0.02);
    if (tw < r.x) { r = vec2<f32>(tw, 6.0); }
    let y = q.y - th;
    let m = max(abs(q.x), abs(q.z));
    let sp = max((m - 0.46 * (1.0 - y / 1.05)) * 0.9, -y - 0.03);
    if (sp - 0.03 < r.x) { r = vec2<f32>(sp - 0.03, 5.0); }
    // beads round the spire's foot
    let bx = clamp(round(q.x / 0.15), -3.0, 3.0) * 0.15;
    let bz = clamp(round(q.z / 0.15), -3.0, 3.0) * 0.15;
    let bd = min(length(vec3<f32>(q.x - bx, y, abs(q.z) - 0.47)), length(vec3<f32>(abs(q.x) - 0.47, y, q.z - bz))) - 0.07;
    if (bd < r.x) { r = vec2<f32>(bd, 3.0); }
    let ball = length(q - vec3<f32>(0.0, th + 1.1, 0.0)) - 0.07;
    if (ball < r.x) { r = vec2<f32>(ball, 7.0); }
    return r;
}
// a tree of piped green icing on a cone, unit height. 1 leaves, 2 bauble, 3 the star on top
fn tree(p: vec3<f32>) -> vec2<f32> {
    let y = clamp(p.y, 0.0, 0.999);
    let k = y * 6.0;
    let tier = floor(k);
    let ft = fract(k);
    let a = atan2(p.z, p.x);
    let cnt = 11.0 - tier;
    let sc = abs(sin(a * cnt * 0.5 + tier * 1.7));
    let cone = 0.40 * (1.04 - y);
    let rr = cone * (1.0 - 0.42 * ft * ft - 0.06 * ft) + 0.05 * (sc - 0.5) * (1.0 - ft) * (1.15 - y);
    var r = vec2<f32>(max((length(p.xz) - rr) * 0.60, max(p.y - 1.0, 0.05 - p.y)), 1.0);
    // a bauble under every second tip
    let st = 6.28318 * 2.0 / cnt;
    let ac = (floor((a + tier * 0.9) / st) + 0.5) * st - tier * 0.9;
    let br = 0.40 * (1.04 - (tier + 0.1) / 6.0);
    let q = p - vec3<f32>(cos(ac) * br, (tier + 0.17) / 6.0, sin(ac) * br);
    let bd = length(q) - 0.036;
    if (bd < r.x) { r = vec2<f32>(bd, 2.0); }
    let s2 = star5(vec2<f32>(p.x, -(p.y - 1.06)), 0.085);
    let sd = max(s2, abs(p.z) - 0.02);
    if (sd < r.x) { r = vec2<f32>(sd, 3.0); }
    return r;
}
fn cane(p: vec3<f32>) -> vec2<f32> {
    let h = 1.62;
    let y = clamp(p.y, 0.0, h);
    var d = length(vec3<f32>(p.x, p.y - y, p.z));
    let q = vec2<f32>(p.x - 0.23, p.y - h);
    if (q.y > 0.0) {
        d = length(vec2<f32>(length(q) - 0.23, p.z));
    } else {
        let y2 = clamp(q.y, -0.16, 0.0);
        d = min(d, length(vec3<f32>(q.x - 0.23, q.y - y2, p.z)));
    }
    return vec2<f32>(d - 0.075, 1.0);
}
// his head turns after the skaters
fn turned(p: vec3<f32>) -> vec3<f32> {
    if (p.y < 0.74) { return p; }
    return vec3<f32>(dot(p.xz, vec2<f32>(-look.y, look.x)), p.y, -dot(p.xz, look));
}
// marshmallows: 1 body, 2 scarf, 3 hat, 4 carrot, 5 coal, 6 arms
fn snowman(p0: vec3<f32>) -> vec2<f32> {
    let p = turned(p0);
    var d = box3(p - vec3<f32>(0.0, 0.2, 0.0), vec3<f32>(0.27, 0.2, 0.27), 0.13);
    d = min(d, box3(p - vec3<f32>(0.0, 0.53, 0.0), vec3<f32>(0.21, 0.16, 0.21), 0.11));
    d = min(d, box3(p - vec3<f32>(0.0, 0.83, 0.0), vec3<f32>(0.165, 0.14, 0.165), 0.1));
    var r = vec2<f32>(d, 1.0);
    let sc = length(vec2<f32>(length(p.xz) - 0.15, (p.y - 0.69) * 1.0)) - 0.05;
    let tail = box3(p - vec3<f32>(0.1, 0.55, -0.22), vec3<f32>(0.045, 0.13, 0.025), 0.02);
    if (min(sc, tail) < r.x) { r = vec2<f32>(min(sc, tail), 2.0); }
    let hy = p.y - hat_y;
    let hat = min(max(length(p.xz) - 0.2, abs(hy - 0.98) - 0.02), max(length(p.xz) - 0.125, abs(hy - 1.07) - 0.1)) - 0.012;
    if (hat < r.x) { r = vec2<f32>(hat, 3.0); }
    let cz = clamp(-p.z - 0.15, 0.0, 0.16);
    let nose = length(vec3<f32>(p.x, p.y - 0.82, p.z + 0.15 + cz)) - 0.035 * (1.0 - cz * 5.0);
    if (nose < r.x) { r = vec2<f32>(nose, 4.0); }
    return r;
}
// a gingerbread person: an extruded cut-out, 1 tall
fn man2(p: vec2<f32>, who: i32) -> f32 {
    let h = hands[who];
    let l = feet[who];
    var d = length(p - vec2<f32>(0.0, 0.78)) - 0.2;
    let body = seg2(p, vec2<f32>(0.0, 0.36), vec2<f32>(0.0, 0.5)) - select(0.145, 0.185, who == 0);
    d = smin(d, body, 0.06);
    if (who == 1) {
        // her skirt
        d = smin(d, max(abs(p.x) - 0.11 - 0.62 * (0.50 - p.y), abs(p.y - 0.36) - 0.12) - 0.015, 0.03);
    }
    d = smin(d, seg2(p, vec2<f32>(0.1, 0.5), h.xy) - 0.08, 0.05);
    d = smin(d, seg2(p, vec2<f32>(-0.1, 0.5), h.zw) - 0.08, 0.05);
    d = smin(d, seg2(p, vec2<f32>(0.07, 0.3), l.xy) - 0.088, 0.05);
    d = smin(d, seg2(p, vec2<f32>(-0.07, 0.3), l.zw) - 0.088, 0.05);
    // somebody has had a bite of the baker
    if (who == 0) { d = max(d, 0.085 - min(length(p - vec2<f32>(0.10, 0.99)), length(p - vec2<f32>(0.19, 0.91)))); }
    return d;
}
// 1 dough, 2 the kid's cap, 3 its wool, 4 the dancer's bow
fn man(p: vec3<f32>, who: i32) -> vec2<f32> {
    let d2 = man2(p.xy, who) + 0.035;
    let w = vec2<f32>(d2, abs(p.z) - 0.02);
    var r = vec2<f32>(min(max(w.x, w.y), 0.0) + length(max(w, vec2<f32>(0.0))) - 0.035, 1.0);
    if (who == 2) {
        let c = max(length((p - vec3<f32>(0.0, 0.84, 0.0)) * vec3<f32>(1.0, 0.9, 1.9)) - 0.215, 0.88 - p.y) * 0.75;
        if (c < r.x) { r = vec2<f32>(c, 2.0); }
        let b = min(box3(p - vec3<f32>(0.0, 0.895, 0.0), vec3<f32>(0.215, 0.036, 0.15), 0.034), length(p - vec3<f32>(0.0, 1.10, 0.0)) - 0.07);
        if (b < r.x) { r = vec2<f32>(b, 3.0); }
    } else if (who == 1) {
        let q = p - vec3<f32>(0.10, 0.965, -0.03);
        let b = min(length(vec3<f32>(abs(q.x) - 0.068, q.y - abs(q.x) * 0.25, q.z)) - 0.056, length(q) - 0.034);
        if (b < r.x) { r = vec2<f32>(b, 4.0); }
    }
    return r;
}

fn scale_of(i: i32) -> f32 {
    return select(1.0, obs[i].b.x, obs[i].a.w > 1.5);
}
fn local(i: i32, p: vec3<f32>) -> vec3<f32> {
    let o = obs[i];
    var q = p - vec3<f32>(o.a.x, base_y[i], o.a.y);
    let h = rot(q.xz, o.a.z);
    q = vec3<f32>(h.x, q.y, h.y) / scale_of(i);
    if (o.a.w == SKATER) {
        let l = rot(q.xy, o.b.w);
        q = vec3<f32>(l, q.z);
    }
    return q;
}
fn eval(i: i32, q: vec3<f32>) -> vec2<f32> {
    let o = obs[i];
    let k = o.a.w;
    if (k == HOUSE) { return house(q, o.b); }
    if (k == TREE) { return tree(q); }
    if (k == SKATER) { return man(q, i - 2); }
    if (k == CANE) { return cane(q); }
    if (k == CHURCH) { return church(q, o.b); }
    if (k == SNOWMAN) { return snowman(q); }
    return vec2<f32>(length(q * vec3<f32>(1.0, 0.72, 1.0)) - 1.0, 1.0);
}
// centre height and radius of the bounding sphere
fn bound(i: i32) -> vec2<f32> {
    let o = obs[i];
    let k = o.a.w;
    if (k == HOUSE) {
        let t = o.b.z + o.b.w + 0.35;
        return vec2<f32>(t * 0.5, length(vec3<f32>(o.b.x + 0.2, t * 0.5, o.b.y + 0.18)));
    }
    if (k == CHURCH) { return vec2<f32>(1.6, 1.85); }
    if (k == TREE) { return vec2<f32>(0.52, 0.68) * o.b.x; }
    if (k == CANE) { return vec2<f32>(0.95, 1.08) * o.b.x; }
    if (k == SNOWMAN) { return vec2<f32>(0.56 + 0.5 * hat_y, 0.66 + 0.5 * hat_y) * o.b.x; }
    if (k == SKATER) { return vec2<f32>(0.52 - 0.3 * smoothstep(0.5, 1.4, o.b.w), 0.70 + 0.50 * smoothstep(0.5, 1.4, o.b.w)) * o.b.x; }
    return vec2<f32>(0.2, 1.3) * o.b.x;
}

struct Hit { t: f32, id: i32 } // id -1 sky, -2 snow, -3 ice

fn trace(ro: vec3<f32>, rd: vec3<f32>, skip_land: bool) -> Hit {
    var best = Hit(40.0, -1);
    if (asked == MOVING) {
        let grazed = kept.y > 50.0;
        best = Hit(kept.x, i32(round(kept.y - select(0.0, 100.0, grazed))));
        if (grazed) { edge = 1.0; }
    }
    if (asked != MOVING && !skip_land && rd.y < 0.04) {
        // the land, as a height field
        var t = max((1.9 - ro.y) / min(rd.y, -0.0001), 3.0);
        if (ro.y < 1.9 || rd.y >= 0.0) { t = 3.0; }
        for (var i = 0; i < 40; i++) {
            let p = ro + rd * t;
            let h = p.y - ground(p.xz);
            if (h < 0.004 * t * 0.3) { best = Hit(t, -2); break; }
            t += h * 0.85 / (0.35 - min(rd.y, 0.0));
            if (t > 24.0) { break; }
        }
        let ti = -ro.y / rd.y;
        if (ti > 0.0 && ti < best.t + 0.25) {
            let q = ro + rd * ti;
            if (pond_e(q.xz) < 1.0) { best = Hit(ti, -3); }
        }
    }
    for (var i = 0; i < N; i++) {
        if (passed_over(i)) { continue; }
        let bd = bound(i);
        let c = vec3<f32>(obs[i].a.x, base_y[i] + bd.x, obs[i].a.y) - ro;
        let tc = dot(c, rd);
        let h2 = bd.y * bd.y - dot(c, c) + tc * tc;
        if (h2 <= 0.0) { continue; }
        let hh = sqrt(h2);
        var t = max(tc - hh, 0.02);
        let te = min(tc + hh, best.t);
        if (t >= te) { continue; }
        let s = scale_of(i);
        var was = 1.0;
        for (var j = 0; j < 48; j++) {
            let d = eval(i, local(i, ro + rd * t)).x * s;
            // the ray came within a pixel of something and went on: an edge
            if (d > was && was < 0.0017 * t) { edge = 1.0; }
            was = d;
            if (d < 0.0008 * t) { best = Hit(t, i); break; }
            t += d * 0.9;
            if (t > te) { if (d < 0.004 * t && te == best.t) { edge = 1.0; } break; }
        }
    }
    return best;
}
fn shadow(p: vec3<f32>, l: vec3<f32>, me: i32) -> f32 {
    var sh = 1.0;
    for (var i = 0; i < N; i++) {
        if (i == me || obs[i].a.w == GUM || passed_over(i)) { continue; }
        let bd = bound(i);
        let c = vec3<f32>(obs[i].a.x, base_y[i] + bd.x, obs[i].a.y) - p;
        let tc = dot(c, l);
        let h2 = bd.y * bd.y - dot(c, c) + tc * tc;
        if (h2 <= 0.0 || tc < -bd.y) { continue; }
        let hh = sqrt(h2);
        var t = max(tc - hh, 0.03);
        let te = tc + hh;
        let s = scale_of(i);
        var one = 1.0;
        for (var j = 0; j < 14; j++) {
            if (t > te) { break; }
            let d = eval(i, local(i, p + l * t)).x * s;
            one = min(one, 9.0 * d / t);
            if (one < 0.03) { one = 0.0; break; }
            t += max(d, 0.05);
        }
        sh = min(sh, mix(1.0, one, smoothstep(0.0, 0.45 * bd.y * bd.y, h2)));
        if (sh < 0.03) { return 0.0; }
    }
    return clamp(sh, 0.0, 1.0);
}

// --- what things are made of
struct Mat { alb: vec3<f32>, n: vec3<f32>, emi: vec3<f32>, spec: f32, soft: f32 }

// a piped line of icing: how much of it covers, and the slope of its round top, along the gradient
fn piped(d: f32, w: f32) -> f32 {
    return smoothstep(w + pix, w - pix, abs(d));
}
fn dough(p: vec3<f32>) -> vec3<f32> {
    let m = vnoise(p.xy * 5.0 + p.z * 4.0) * 0.75 + vnoise(p.zy * 14.0 + p.x * 9.0) * 0.25;
    return mix(vec3<f32>(0.27, 0.085, 0.022), vec3<f32>(0.42, 0.150, 0.042), m);
}
const GLOW = vec3<f32>(1.0, 0.43, 0.085);
const ICING = vec3<f32>(0.86, 0.87, 0.92);
const RED = vec3<f32>(0.62, 0.025, 0.03);

fn pane(q: vec2<f32>, h: vec2<f32>, seed: f32) -> vec3<f32> {
    let fl = 0.9 + 0.1 * sin(T * (1.1 + seed) + seed * 9.0) * sin(T * 0.73 + seed * 4.0);
    let g = 1.0 - 0.45 * dot(q / h, q / h) * 0.5 + 0.1 * q.y / h.y;
    return GLOW * vec3<f32>(1.0, 0.95 + 0.15 * g, 0.9 + 0.5 * g) * g * fl * 1.0;
}
// the front or the side of a house, drawn flat with icing (d: outline distances)
fn wall(m: Mat, uv: vec2<f32>, b: vec4<f32>, front: bool, seed: f32) -> Mat {
    var r = m;
    var ice = 0.0;
    if (front) {
        let w = b.x;
        let door = box2(uv - vec2<f32>(0.0, 0.2), vec2<f32>(0.155, 0.33), 0.15);
        if (door < 0.0) {
            r.alb = mix(RED, vec3<f32>(0.03, 0.2, 0.08), past(0.5, fract(seed * 1.7)));
            r.spec = 0.4;
            let knob = length(uv - vec2<f32>(0.09, 0.24));
            r.alb = mix(r.alb, vec3<f32>(0.9, 0.6, 0.15), smoothstep(0.035, 0.02, knob));
            let wq = uv - vec2<f32>(0.0, 0.37);
            let wa = atan2(wq.y, wq.x);
            let wr = abs(length(wq) - 0.072) - 0.030 - 0.006 * sin(wa * 9.0);
            r.alb = mix(r.alb, vec3<f32>(0.02, 0.14, 0.05) * (1.0 + 0.8 * sin(wa * 9.0)) + 0.01, smoothstep(pix, -pix, wr));
            let bow = length(vec2<f32>(abs(wq.x) - 0.026, wq.y + 0.075)) - 0.026;
            r.alb = mix(r.alb, vec3<f32>(0.85, 0.42, 0.05), smoothstep(pix, -pix, bow));
        }
        ice = max(ice, piped(door - 0.012, 0.024));
        let q = vec2<f32>(abs(uv.x) - w * 0.60, uv.y - 0.62);
        let hw = vec2<f32>(0.135, 0.14);
        let win = box2(q, hw, 0.03);
        if (win < 0.0) { r.emi = pane(q, hw, seed); r.alb = vec3<f32>(0.1); }
        ice = max(ice, max(piped(win - 0.012, 0.024), past(win, 0.0) * max(piped(q.x, 0.011), piped(q.y, 0.011))));
        let gq = uv - vec2<f32>(0.0, b.z + b.w * 0.28);
        let rw = length(gq) - 0.125;
        if (rw < 0.0) { r.emi = pane(gq, vec2<f32>(0.125), seed + 2.0); r.alb = vec3<f32>(0.1); }
        ice = max(ice, max(piped(rw - 0.012, 0.024), past(rw, 0.0) * max(piped(gq.x, 0.01), piped(gq.y, 0.01))));
        // corners, and a wave of icing between the floors
        ice = max(ice, piped(abs(uv.x) - w + 0.035, 0.026) * past(uv.y, b.z));
        ice = max(ice, piped(uv.y - b.z + 0.02 - 0.03 * sin(uv.x * 26.0), 0.017));
    } else {
        let q = vec2<f32>(abs(uv.x) - b.y * 0.48, uv.y - 0.60);
        let hw = vec2<f32>(0.135, 0.14);
        let win = box2(q, hw, 0.03);
        if (win < 0.0) { r.emi = pane(q, hw, seed + 1.0); r.alb = vec3<f32>(0.1); }
        ice = max(ice, max(piped(win - 0.012, 0.024), past(win, 0.0) * max(piped(q.x, 0.011), piped(q.y, 0.011))));
        ice = max(ice, piped(abs(uv.x) - b.y + 0.035, 0.026));
    }
    // the foot of the wall stands in the dusk: the piping pales and the dough deepens toward the snow
    let low = smoothstep(0.62, 0.12, uv.y);
    ice *= 1.0 - 0.72 * low;
    r.alb = mix(r.alb, ICING, ice) * (1.0 - 0.45 * low);
    r.emi *= 1.0 - ice * 0.92;
    r.spec = max(r.spec, ice * 0.3);
    return r;
}

fn material(i: i32, p: vec3<f32>, t: f32) -> Mat {
    pix = t * 0.00085;
    let q = local(i, p);
    let o = obs[i];
    let k = o.a.w;
    let seed = fract(o.a.x * 3.17 + o.a.y * 1.31);
    let mt = eval(i, q).y;
    // normal in the object's own space, then turned back
    let e = 0.006 + 0.0006 * t;
    var sum = vec3<f32>(0.0);
    let corners = i32(min(f.size.x, 4u)); // not known when compiling, as the passes in `under`
    for (var c = 0; c < corners; c++) {
        let k4 = array<vec3<f32>, 4>(vec3<f32>(1.0, -1.0, -1.0), vec3<f32>(-1.0, -1.0, 1.0), vec3<f32>(-1.0, 1.0, -1.0), vec3<f32>(1.0))[c];
        sum += k4 * eval(i, q + k4 * e).x;
    }
    let ln = normalize(sum);
    var m = Mat(dough(q), ln, vec3<f32>(0.0), 0.04, 0.0);
    if (k == HOUSE || k == CHURCH) {
        let cq = select(q, q - vec3<f32>(0.0, 0.0, 0.5), k == CHURCH);
        if (mt == 1.0) {
            if (abs(ln.z) > 0.7) { m = wall(m, cq.xy, o.b, true, seed); }
            else if (abs(ln.x) > 0.7) { m = wall(m, cq.zy, o.b, false, seed); }
        } else if (mt == 6.0) {
            // the tower: a tall arched window, a peppermint clock
            let uv = select(q.zy + vec2<f32>(o.b.y - 0.35, 0.0), q.xy, abs(ln.z) > 0.7);
            let win = box2(uv - vec2<f32>(0.0, 0.89), vec2<f32>(0.11, 0.25), 0.11);
            if (win < 0.0) { m.emi = pane(uv - vec2<f32>(0.0, 0.89), vec2<f32>(0.11, 0.25), seed); }
            var ice = max(piped(win - 0.012, 0.022), piped(abs(uv.x) - 0.33, 0.026));
            ice = max(ice, past(win, 0.0) * max(piped(uv.x, 0.01), piped(uv.y - 0.89, 0.01)));
            let cq2 = uv - vec2<f32>(0.0, 1.40);
            let cl = length(cq2);
            if (cl < 0.2) {
                let sw = past(0.0, sin(atan2(cq2.y, cq2.x) * 6.0 + cl * 14.0));
                m.alb = mix(ICING, RED, sw);
                m.spec = 0.5;
            }
            ice = max(ice, piped(cl - 0.2, 0.022));
            let door = box2(uv - vec2<f32>(0.0, 0.2), vec2<f32>(0.15, 0.33), 0.15);
            if (door < 0.0) { m.alb = RED; }
            ice = max(ice, piped(door, 0.024));
            m.alb = mix(m.alb, ICING, ice);
            m.emi *= 1.0 - ice * 0.92;
        } else if (mt == 3.0 || mt == 5.0) {
            m.alb = ICING;
            m.spec = 0.25;
            m.soft = 1.0;
            if (mt == 5.0) {
                // the spire: shingles of icing on dough
                let sy = fract((q.y - 1.72) * 6.0 + 0.12 * abs(sin((q.x + q.z) * 18.0)));
                m.alb = mix(dough(q) * 0.9, ICING, smoothstep(0.45, 0.6, sy));
                m.soft = smoothstep(0.45, 0.6, sy);
            }
        } else if (mt == 4.0) {
            let br = fract(vec2<f32>((q.x + q.z) * 7.0 + 0.5 * floor(q.y * 9.0), q.y * 9.0));
            m.alb = mix(RED * 0.6 + 0.02, ICING * 0.7, past(0.82, max(br.x, br.y)));
        } else if (mt == 8.0) {
            // a gumdrop on the roof: light goes through it and it keeps a wet glint
            let glen = length(vec2<f32>(o.b.x, o.b.w));
            let gs = dot(vec2<f32>(abs(cq.x), cq.y - o.b.z - o.b.w), vec2<f32>(o.b.x, -o.b.w)) / glen;
            let gr = clamp(floor((gs - 0.14) / 0.3), 0.0, floor((glen - 0.30) / 0.3));
            let gz = round((cq.z - 0.21 * (gr - 2.0 * floor(gr * 0.5))) / 0.42);
            let h = fract(gz * 0.37 + gr * 0.61 + seed + 0.3 * past(0.0, cq.x));
            var sweet = vec3<f32>(0.80, 0.06, 0.07);
            if (h > 0.25) { sweet = vec3<f32>(0.10, 0.55, 0.20); }
            if (h > 0.5) { sweet = vec3<f32>(0.95, 0.50, 0.07); }
            if (h > 0.75) { sweet = vec3<f32>(0.95, 0.35, 0.42); }
            m.alb = mix(sweet, ICING, 0.22);
            m.emi = sweet * 0.11;
            m.spec = 1.6;
            m.soft = 1.0;
        } else if (mt == 7.0) {
            m.alb = vec3<f32>(0.9, 0.5, 0.1);
            m.emi = vec3<f32>(1.1, 0.75, 0.3);
        } else {
            m.alb *= 0.8;
        }
    } else if (k == TREE) {
        let kk = clamp(q.y, 0.0, 0.999) * 6.0;
        let ft = fract(kk);
        let a = atan2(q.z, q.x);
        if (mt == 2.0) {
            let cnt = 11.0 - floor(kk);
            let h = hash(vec2<f32>(floor((a + floor(kk) * 0.9) / (12.56637 / cnt)), floor(kk) + seed * 40.0));
            m.alb = select(select(vec3<f32>(0.85, 0.42, 0.05), RED * 1.2, h > 0.35), vec3<f32>(0.75, 0.78, 0.9), h > 0.8);
            m.spec = 1.0;
            m.emi = m.alb * 0.10;
        } else if (mt == 3.0) {
            m.alb = vec3<f32>(0.9, 0.5, 0.1);
            m.emi = vec3<f32>(0.95, 0.50, 0.11);
        } else {
            let sc = abs(sin(a * (11.0 - floor(kk)) * 0.5 + floor(kk) * 1.7));
            m.alb = mix(vec3<f32>(0.008, 0.060, 0.030), vec3<f32>(0.040, 0.20, 0.085), (1.0 - ft) * (0.45 + 0.55 * sc));
            // sugar lies on the tips and runs up between them
            m.alb = mix(m.alb, ICING * 0.95, smoothstep(0.34, 0.10, ft + 0.26 * (1.0 - sc) + 0.16 * vnoise(vec2<f32>(a * 9.0, kk * 3.0))) * smoothstep(-0.25, 0.2, ln.y));
            m.spec = 0.15;
        }
    } else if (k == CANE) {
        // a twist of red round white: by the length along the rod and the angle round it
        let h = 1.62;
        var along = q.y;
        var ang = atan2(q.z, q.x);
        let c = vec2<f32>(q.x - 0.23, q.y - h);
        if (c.y > 0.0) {
            along = h + (3.14159 - atan2(c.y, c.x)) * 0.23;
            ang = atan2(q.z, 0.23 - length(c));
        } else if (q.x > 0.23) {
            along = h + 0.72 - c.y;
            ang = atan2(q.z, 0.46 - q.x);
        }
        let st = fract(along * 4.2 + ang / 6.28318);
        m.alb = mix(ICING, RED, smoothstep(0.46, 0.5, st) * smoothstep(1.0, 0.96, st));
        m.alb = mix(m.alb, RED, smoothstep(0.17, 0.2, st) * smoothstep(0.29, 0.26, st));
        m.spec = 0.8;
    } else if (k == SNOWMAN) {
        m.alb = ICING;
        m.soft = 1.0;
        m.spec = 0.06;
        if (mt == 2.0) { m.alb = mix(RED, ICING * 0.8, past(0.6, fract(q.y * 12.0 + atan2(q.z, q.x) * 2.0))); m.soft = 0.0; }
        if (mt == 3.0) { m.alb = vec3<f32>(0.035, 0.03, 0.04); m.spec = 0.3; m.soft = 0.0;
            if (abs(q.y - hat_y - 1.015) < 0.022) { m.alb = RED; } }
        if (mt == 4.0) { m.alb = vec3<f32>(0.85, 0.25, 0.03); m.soft = 0.0; }
        let face = turned(q);
        if (mt == 1.0 && face.z < 0.0) {
            let eye = length(vec2<f32>(abs(face.x) - 0.06, q.y - 0.88)) - 0.022;
            let bt = min(length(q.xy - vec2<f32>(0.0, 0.58)), length(q.xy - vec2<f32>(0.0, 0.47))) - 0.026;
            if (min(eye, bt) < 0.0) { m.alb = vec3<f32>(0.02); m.spec = 0.6; m.soft = 0.0; }
        }
    } else if (k == SKATER) {
        let who = i - 2;
        let wool = array<vec3<f32>, 3>(vec3<f32>(0.04, 0.34, 0.13), vec3<f32>(0.80, 0.22, 0.32), vec3<f32>(0.85, 0.42, 0.04))[who];
        // baked longer, or not so long
        m.alb *= array<f32, 3>(0.92, 1.18, 1.45)[who];
        if (mt == 2.0) { m.alb = RED * (0.85 + 0.35 * past(0.5, fract(q.x * 9.0))); m.soft = 0.6; }
        else if (mt == 3.0) { m.alb = ICING; m.soft = 1.0; }
        else if (mt == 4.0) { m.alb = wool; m.spec = 0.5; m.soft = 0.4; }
        else if (abs(ln.z) > 0.35) {
            let d2 = man2(q.xy, who);
            let f2 = q.xy - vec2<f32>(0.0, 0.78);
            let ax = abs(f2.x);
            var ice = piped(d2 + 0.045, 0.016) * smoothstep(0.1, 0.16, abs(q.y - 0.66) + 0.08);
            if (q.z < 0.0) {
                if (who == 0) {
                    // small eyes under heavy brows, and a great moustache
                    ice = max(ice, smoothstep(0.030, 0.020, length(vec2<f32>(ax - 0.07, f2.y - 0.030))));
                    ice *= past(q.y, 0.6);
                    ice = max(ice, smoothstep(0.034, 0.024, length(vec2<f32>(ax - 0.07, f2.y - 0.040))));
                    let mo = vec2<f32>(ax, f2.y + 0.055 - 4.5 * (ax - 0.045) * (ax - 0.045));
                    ice = max(ice, smoothstep(0.008, -0.004, abs(mo.y) - 0.034 * (1.0 - ax * 6.2)) * past(ax, 0.15));
                } else if (who == 1) {
                    // eyes closed with joy, a smile, red cheeks
                    ice = max(ice, smoothstep(0.018, 0.009, abs(length(vec2<f32>(ax - 0.075, f2.y - 0.015)) - 0.035)) * past(0.015, f2.y));
                    ice = max(ice, smoothstep(0.018, 0.009, abs(length(f2 - vec2<f32>(0.0, -0.02)) - 0.065)) * past(f2.y, -0.045));
                    m.alb = mix(m.alb, vec3<f32>(0.75, 0.12, 0.12), 0.7 * smoothstep(0.045, 0.020, length(vec2<f32>(ax - 0.125, f2.y + 0.035))));
                } else {
                    // wide eyes; the mouth is put in below
                    ice *= past(q.y, 0.6);
                    let e = length(vec2<f32>(ax - 0.078, f2.y - 0.012));
                    ice = max(ice, smoothstep(0.066, 0.054, e));
                }
            }
            if (who == 1) {
                // lace on the hem
                ice = max(ice, piped(q.y - 0.275 - 0.018 * sin(q.x * 42.0), 0.014));
                ice = max(ice, piped(q.y - 0.43, 0.010) * past(abs(q.x), 0.14));
            }
            m.alb = mix(m.alb * 1.15, ICING, ice);
            if (who == 2 && q.z < 0.0 && min(length(vec2<f32>(ax - 0.078, f2.y - 0.016)) - 0.029, length((f2 + vec2<f32>(0.0, 0.092)) * vec2<f32>(1.0, 0.8)) - 0.030) < 0.0) { m.alb = vec3<f32>(0.05, 0.015, 0.01); }
            let bt = min(length(q.xy - vec2<f32>(0.0, 0.48)), length(q.xy - vec2<f32>(0.0, 0.35))) - 0.033;
            if (bt < 0.0 && who != 1) { m.alb = select(wool, RED, who == 0); m.spec = 0.8; }
            m.spec = max(m.spec, ice * 0.3);
        }
        // a scarf, and its end over the shoulder
        if (mt == 1.0 && who != 1) {
            let sc = abs(q.y - 0.592 - 0.02 * cos(q.x * 9.0)) - 0.045;
            let end = box2(q.xy - vec2<f32>(-0.10, 0.50), vec2<f32>(0.038, 0.09), 0.01);
            if ((sc < 0.0 && abs(q.x) < 0.17) || (end < 0.0 && q.z < 0.0)) {
                m.alb = mix(wool, ICING, 0.75 * past(0.66, fract((q.x + q.y * select(0.0, 1.0, end < 0.0)) * 14.0)));
            }
        }
    } else {
        m.alb = scarf(seed * 3.0);
        // a gumdrop: light goes through it, sugar sits on it
        m.spec = 0.25;
        m.soft = 1.0;
        m.emi = m.alb * (0.10 + 0.25 * smoothstep(0.1, 0.9, 1.0 - abs(ln.z)));
        m.alb = mix(m.alb * 1.2, ICING, 0.10 + 0.35 * smoothstep(0.55, 0.9, vnoise(q.xy * 11.0 + q.z * 7.0)) * (0.4 + 0.6 * ln.y));
    }
    let wn = rot(m.n.xz, -o.a.z);
    if (k == SKATER) {
        let l = rot(m.n.xy, -o.b.w);
        let w2 = rot(vec2<f32>(l.x, m.n.z), -o.a.z);
        m.n = normalize(vec3<f32>(w2.x, l.y, w2.y));
    } else {
        m.n = normalize(vec3<f32>(wn.x, m.n.y, wn.y));
    }
    return m;
}
// the roof keeps the light off the top of the wall
fn eaves(i: i32, p: vec3<f32>, m0: Mat) -> Mat {
    var m = m0;
    let o = obs[i];
    if (o.a.w > 1.5 || abs(m.n.y) > 0.3) { return m; }
    var q = local(i, p);
    if (o.a.w == CHURCH) { q.z -= 0.5; }
    let under_roof = (o.b.z + o.b.w * (1.0 - abs(q.x) / o.b.x)) - q.y;
    if (under_roof > -0.02 && !(o.a.w == CHURCH && q.z < -o.b.y - 0.02)) {
        m.alb *= mix(vec3<f32>(0.34, 0.26, 0.30), vec3<f32>(1.0), smoothstep(-0.02, 0.42, under_roof));
    }
    return m;
}
fn scarf(i: f32) -> vec3<f32> {
    if (i < 1.0) { return RED; }
    if (i < 2.0) { return vec3<f32>(0.04, 0.34, 0.13); }
    return vec3<f32>(0.8, 0.4, 0.04);
}

// --- the strings of bulbs: two of them, from the canes to the church
const NB = 10;
fn bulb(s: i32, i: i32) -> vec3<f32> {
    let u = (f32(i) + 0.5) / f32(NB);
    var a: vec3<f32>;
    var b: vec3<f32>;
    var sag = 0.55;
    if (upright) {
        a = select(vec3<f32>(1.1, 1.95, 7.4), vec3<f32>(-0.75, 1.95, 6.3), s == 0);
        b = vec3<f32>(0.45, 3.2, 14.3);
        sag = 0.7;
    } else {
        a = select(vec3<f32>(1.79, 1.95, 6.65), vec3<f32>(-1.75, 1.95, 6.65), s == 0);
        b = vec3<f32>(0.25, 2.5, 12.6);
    }
    var p = mix(a, b, u);
    p.y -= sag * 4.0 * u * (1.0 - u);
    p.x += 0.02 * sin(T * 0.8 + u * 5.0 + f32(s) * 2.0);
    return p;
}
fn bulb_col(i: i32) -> vec3<f32> {
    let k = i % 4;
    if (k == 0) { return vec3<f32>(1.0, 0.55, 0.16); }
    if (k == 1) { return vec3<f32>(1.0, 0.10, 0.06); }
    if (k == 2) { return vec3<f32>(1.0, 0.62, 0.25); }
    return vec3<f32>(0.14, 0.85, 0.25);
}

const MOON_L = vec3<f32>(0.36, 0.62, 0.70);
const MOON_C = vec3<f32>(0.21, 0.37, 0.80);
const SKY_C = vec3<f32>(0.028, 0.050, 0.150);

fn light(p: vec3<f32>, m: Mat, rd: vec3<f32>, sh: f32, ao: f32) -> vec3<f32> {
    let l = normalize(MOON_L);
    let nl = dot(m.n, l);
    let lam = mix(max(nl, 0.0), max((nl + 0.45) / 1.45, 0.0), m.soft);
    var c = MOON_C * lam * sh * 0.62;
    c += SKY_C * (0.55 + 0.45 * m.n.y) * ao;
    // the bulbs' light: every second bulb of both strings
    var warm = vec3<f32>(0.0);
    for (var i = 1; i < 20; i += 2) {
        let v = lamps[i] - p;
        let d2 = dot(v, v);
        let w = max(dot(m.n, v) / sqrt(d2) * 0.75 + 0.25, 0.0);
        warm += mix(vec3<f32>(1.0, 0.46, 0.15), bulb_col(i), 0.4) * w / (0.55 + 1.15 * d2);
    }
    for (var i = 20; i < 22; i++) {
        let v = lamps[i] - p;
        let d2 = dot(v, v);
        let w = max(dot(m.n, v) / sqrt(d2) * 0.7 + 0.3, 0.0);
        warm += vec3<f32>(1.0, 0.47, 0.14) * 1.5 * w / (0.30 + d2);
    }
    c += warm * 0.62 * mix(ao, 1.0, 0.3);
    var col = m.alb * c + m.emi;
    let hv = normalize(l - rd);
    col += MOON_C * pow(max(dot(m.n, hv), 0.0), 40.0) * m.spec * sh * 1.2;
    return col;
}

// --- the far country, painted: sky, moon, hills
fn moon_at() -> vec2<f32> {
    return select(vec2<f32>(368.0, 23.0), vec2<f32>(62.0, 29.0), upright);
}
// the moon is a butter cookie, and somebody is at it: a bite every half a minute or so, until a crescent
// is left; that sets behind the hills, and a whole one comes up from the oven
const BITES = array<vec3<f32>, 5>(vec3<f32>(14.5, -8.0, 8.5), vec3<f32>(14.0, 6.5, 9.0), vec3<f32>(8.5, -1.5, 9.0), vec3<f32>(6.0, -12.0, 8.5), vec3<f32>(5.5, 10.5, 9.0));
const BITE_S = 34.0;
fn moon(v: vec2<f32>, c0: vec3<f32>, horizon: f32) -> vec3<f32> {
    var c = c0;
    let u = T + 76.0 - floor((T + 76.0) / 238.0) * 238.0;
    let gone = smoothstep(203.0, 213.0, u) * (1.0 - smoothstep(216.0, 229.0, u));
    var at = moon_at();
    at.y = mix(at.y, horizon + 24.0, gone);
    let q = v - at;
    let md = length(q);
    c += vec3<f32>(0.26, 0.25, 0.32) * exp(-max(md - 15.0, 0.0) / 20.0) * 0.55 * (1.0 - gone);
    if (md < 60.0) {
        let a = atan2(q.y, q.x);
        var d = md - 15.6 - 0.55 * cos(a * 22.0);
        var rim = d;
        for (var i = 0; i < 5; i++) {
            let t = u - BITE_S * f32(i + 1);
            if (t < 0.0 || u > 214.0) { continue; }
            let b = array<vec3<f32>, 5>(BITES[0], BITES[1], BITES[2], BITES[3], BITES[4])[i];
            let w = q - b.xy;
            let teeth = 0.8 * abs(sin(atan2(w.y, w.x) * 3.0 + f32(i)));
            d = max(d, b.z * smoothstep(0.0, 0.16, t) - teeth - length(w));
            // crumbs
            if (t < 2.6) {
                for (var k = 0; k < 6; k++) {
                    let r1 = hash(vec2<f32>(f32(k) + 2.0, f32(i)));
                    let r2 = hash(vec2<f32>(f32(k) + 19.0, f32(i)));
                    let cp = w * 1.0 - vec2<f32>((r1 - 0.5) * 12.0 + (r1 - 0.4) * 9.0 * t, (r2 - 0.5) * 9.0 - 7.0 * t + 20.0 * t * t);
                    let rr = 0.8 + 0.9 * r2;
                    c = mix(c, vec3<f32>(0.75, 0.58, 0.34), smoothstep(rr + 0.5, rr - 0.5, length(cp)) * smoothstep(2.6, 1.6, t));
                }
            }
        }
        // pale in the middle, toasted at the rim, pricked with a fork; a sugar crystal here and there
        let cr = vnoise(v * 0.21 - at * 0.21) * 0.6 + vnoise((v - at) * 0.55 + 9.0) * 0.4;
        var alb = mix(vec3<f32>(0.78, 0.68, 0.49), vec3<f32>(0.62, 0.40, 0.19), smoothstep(-5.0, 0.0, rim)) * (0.80 + 0.36 * cr);
        let ring = abs(md - 11.2);
        alb *= 1.0 - 0.16 * smoothstep(1.0, 0.2, ring);
        let sa = 6.28318 / 6.0;
        let aa1 = a - (floor(a / sa) + 0.5) * sa;
        let hole = min(length(md * vec2<f32>(cos(aa1), sin(aa1)) - vec2<f32>(6.6, 0.0)), md);
        alb *= 1.0 - 0.50 * smoothstep(1.35, 0.45, hole);
        // the broken edge shows its crumb
        alb *= mix(vec3<f32>(1.0), vec3<f32>(0.80, 0.62, 0.42), smoothstep(-1.8, -0.2, d) * past(rim, d - 0.01));
        c = mix(c, alb, smoothstep(0.6, -0.6, d));
    }
    return c;
}
fn hill(x0: f32, k: f32, horizon: f32) -> f32 {
    let x = x0 + k * 133.0;
    return horizon - 13.0 + k * 9.0 - 9.0 * sin(x * 0.017 + k * 2.1) - 4.0 * sin(x * 0.041 + k);
}
// a small sweet-box train: it crosses in most of a minute, and is away for as long
fn train(v: vec2<f32>, c0: vec3<f32>, horizon: f32) -> vec3<f32> {
    var c = c0;
    let head = (fract(T / 96.0 + 0.10) * 960.0) - 60.0;
    let S = 1.6;
    // its lamp on the snow and the haze before it
    let hl = vec2<f32>(v.x - head - 9.0, v.y - hill(head + 9.0, 1.0, horizon) + 5.0);
    if (hl.x > 0.0) { c += vec3<f32>(0.62, 0.38, 0.14) * exp(-hl.x / 17.0) * smoothstep(2.0 + hl.x * 0.34, 0.0, abs(hl.y)) * 0.7; }
    for (var i = 0; i < 5; i++) {
        let fi = f32(i);
        let x = head - fi * 13.5 * S;
        if (abs(v.x - x) > 12.0 * S) { continue; }
        let y = hill(x, 1.0, horizon);
        let sl = (hill(x + 3.0, 1.0, horizon) - hill(x - 3.0, 1.0, horizon)) / 6.0;
        let q = vec2<f32>(v.x - x, y - v.y + sl * (v.x - x) + 0.5) / S;
        var d = box2(q - vec2<f32>(0.0, 4.0), vec2<f32>(5.6, 2.9), 1.0);
        if (i == 0) {
            d = min(box2(q - vec2<f32>(0.0, 3.3), vec2<f32>(5.8, 2.2), 1.5), box2(q - vec2<f32>(-3.2, 5.0), vec2<f32>(2.6, 4.0), 0.6));
            d = min(d, box2(q - vec2<f32>(3.4, 6.6), vec2<f32>(1.0, 2.2), 0.3));
        }
        let paint = select(select(vec3<f32>(0.05, 0.20, 0.10), vec3<f32>(0.42, 0.025, 0.03), i % 2 == 0), vec3<f32>(0.42, 0.18, 0.03), i == 3);
        c = mix(c, paint, smoothstep(0.35, -0.35, d));
        c = mix(c, vec3<f32>(0.38, 0.45, 0.68), smoothstep(0.35, -0.35, max(d, 5.9 - q.y)) * f32(i > 0));
        // wheels of liquorice
        let wl = length(vec2<f32>(abs(abs(q.x) - 3.0), q.y - 1.0)) - 1.15;
        c = mix(c, vec3<f32>(0.015, 0.014, 0.03), smoothstep(0.35, -0.35, wl));
        let wx = select(abs(abs(q.x) - 2.4), abs(q.x + 3.2), i == 0);
        let wd = box2(vec2<f32>(wx, q.y - select(4.2, 6.2, i == 0)), vec2<f32>(1.2, 1.1), 0.3);
        c = mix(c, vec3<f32>(1.15, 0.66, 0.20), smoothstep(0.4, -0.35, wd));
        c += GLOW * 0.12 * exp(-max(wd, 0.0) * 0.5);
        if (i == 0) { c += vec3<f32>(1.0, 0.75, 0.35) * exp(-dot(q - vec2<f32>(5.8, 3.6), q - vec2<f32>(5.8, 3.6)) * 0.9); }
    }
    // its steam
    for (var i = 0; i < 6; i++) {
        let age = fract(T * 0.22 + f32(i) / 6.0);
        let x = head + 5.4 - age * 46.0;
        let q = v - vec2<f32>(x, hill(head, 1.0, horizon) - 15.0 - 13.0 * sqrt(age));
        c = mix(c, mix(vec3<f32>(0.50, 0.40, 0.42), vec3<f32>(0.24, 0.27, 0.46), smoothstep(0.0, 0.35, age)), 0.70 * (1.0 - age) * smoothstep(0.0, 0.08, age) * exp(-dot(q, q) / (5.0 + 52.0 * age)));
    }
    return c;
}
fn far_land(v: vec2<f32>, horizon: f32) -> vec3<f32> {
    let vs = view_size();
    let up = clamp((horizon - v.y) / (horizon + 10.0), 0.0, 1.0);
    var c = mix(vec3<f32>(0.060, 0.090, 0.24), vec3<f32>(0.005, 0.013, 0.055), pow(up, 0.6));
    c += vec3<f32>(0.07, 0.030, 0.030) * exp(-abs(v.y - horizon) / 16.0);
    // stars
    let g = floor(v / 13.0);
    let h = hash(g + 3.0);
    if (h > 0.6) {
        let sp = (g + 0.2 + 0.6 * vec2<f32>(hash(g + 11.0), hash(g + 23.0))) * 13.0;
        let d = length(v - sp);
        c += vec3<f32>(0.6, 0.7, 1.0) * exp(-d * d * 1.6) * (h - 0.55) * (0.75 + 0.25 * sin(T * (0.5 + h) + h * 60.0)) * smoothstep(0.0, 0.3, up);
    }
    c = moon(v, c, horizon);
    // the lights of the village stand in the haze behind it, over the church most of all
    let dome = (v - vec2<f32>(vs.x * 0.5 + 10.0, horizon + 22.0)) / select(vec2<f32>(190.0, 34.0), vec2<f32>(120.0, 44.0), upright);
    let warm = vec3<f32>(0.30, 0.125, 0.065) * exp(-dot(dome, dome));
    c += warm * 0.35;
    // three lines of hills, each with its small iced trees; a few lit houses; a toy train on the middle one
    for (var k = 0; k < 3; k++) {
        let fk = f32(k);
        let hy = hill(v.x, fk, horizon);
        let w = 9.0 + fk * 5.0;
        // the farther a hill the more air lies before it
        let air = mix(vec3<f32>(0.095, 0.110, 0.265), vec3<f32>(0.036, 0.052, 0.155), fk * 0.5) + warm * (0.75 - 0.15 * fk);
        let cx = floor((v.x + fk * 133.0) / w);
        let r = hash(vec2<f32>(cx, fk * 7.0 + 2.0));
        let tx = (cx + 0.5 + (r - 0.5) * 0.5) * w - fk * 133.0;
        let th = (7.0 + 8.0 * r) * (0.70 + fk * 0.38);
        let ty = hy + 1.5 - v.y;
        let ft = fract(ty / th * 4.0);
        let tr = abs(v.x - tx) - (1.0 - ty / th) * th * 0.36 * (1.0 - 0.3 * ft);
        if (r > 0.42 && ty > 0.0 && ty < th) {
            let sn = smoothstep(0.5, 0.0, ft) * smoothstep(-1.0, 1.5, v.x - tx) * 0.75;
            c = mix(c, mix(mix(vec3<f32>(0.010, 0.030, 0.06), air, 0.62 - 0.28 * fk), vec3<f32>(0.14, 0.19, 0.38), sn), smoothstep(0.7, -0.3, tr));
        }
        if (k > 0) {
            let hw = 74.0;
            let hc = floor((v.x + fk * 71.0) / hw);
            let hr = hash(vec2<f32>(hc, fk * 3.0 + 40.0));
            if (hr > 0.25) {
                let hx = (hc + 0.3 + 0.4 * hr) * hw - fk * 71.0;
                let q = vec2<f32>(v.x - hx, hill(hx, fk, horizon) + 2.0 - v.y) / (1.05 + 0.2 * fk);
                let roof = abs(q.x) * 0.75 + q.y - 10.0;
                c = mix(c, vec3<f32>(0.075, 0.032, 0.030), smoothstep(0.5, -0.5, max(abs(q.x) - 4.5, roof)) * past(0.0, q.y));
                c = mix(c, vec3<f32>(0.15, 0.20, 0.40), smoothstep(0.6, -0.6, max(abs(roof) - 0.9, abs(q.x) - 6.2)) * past(0.0, q.y));
                let wd = length(vec2<f32>(abs(q.x) - 2.0, q.y - 3.8));
                c += GLOW * (smoothstep(1.4, 0.7, wd) * 0.9 + 0.16 * exp(-wd * 0.35)) * (0.9 + 0.1 * sin(T * 0.7 + hr * 40.0));
            }
        }
        if (k == 1) { c = train(v, c, horizon); }
        c = mix(c, air + vec3<f32>(0.055, 0.075, 0.130) * exp(-max(v.y - hy, 0.0) / 3.2), smoothstep(-0.6, 0.6, v.y - hy));
    }
    return c;
}

// a five-pointed star with soft tips, point up in screen axes
fn star5(p0: vec2<f32>, r: f32) -> f32 {
    let k1 = vec2<f32>(0.809016994, -0.587785252);
    let k2 = vec2<f32>(-k1.x, k1.y);
    var p = vec2<f32>(abs(p0.x), -p0.y);
    p -= 2.0 * max(dot(k1, p), 0.0) * k1;
    p -= 2.0 * max(dot(k2, p), 0.0) * k2;
    p.x = abs(p.x);
    p.y -= r;
    let ba = 0.5 * vec2<f32>(-k1.y, k1.x) - vec2<f32>(0.0, 1.0);
    let h = clamp(dot(p, ba) / dot(ba, ba), 0.0, r);
    return length(p - ba * h) * sign(p.y * ba.x - p.x * ba.y) - 0.012;
}
// the light of the whole village falls toward us over the snow, and what stands in it throws a long
// shadow that fans out from the square
fn village(p: vec3<f32>) -> vec2<f32> { // how much of it arrives past what stands there; how strong it is
    let L = select(vec3<f32>(0.05, 2.3, 11.8), vec3<f32>(0.1, 3.0, 12.2), upright);
    let v = L.xz - p.xz;
    let len2 = dot(v, v);
    let len = sqrt(len2);
    var sh = 1.0;
    for (var i = 0; i < N; i++) {
        let o = obs[i];
        let k = o.a.w;
        if (k < 1.5 || k == TREE) { continue; }
        var r = 0.075;
        var tall = 1.75;
        if (k == SKATER) { r = 0.17 * o.b.x; tall = base_y[i] + 0.95 * o.b.x; }
        else if (k == SNOWMAN) { r = 0.24; tall = 1.1; }
        else if (k == GUM) { r = 0.95 * o.b.x; tall = base_y[i] + 1.35 * o.b.x; }
        let w = o.a.xy - p.xz;
        let s = dot(w, v) / len2;
        if (s < 0.0 || s > 1.0) { continue; }
        let side = abs(w.x * v.y - w.y * v.x) / len;
        let away = s * len;
        let soft = 0.02 + 0.07 * away;
        let over = mix(p.y, L.y, s) - tall;
        sh *= 1.0 - 0.92 * smoothstep(r + soft, r - soft * 0.8, side) * smoothstep(0.08 + 0.1 * away, -0.05, over) * smoothstep(3.2, 0.6, away);
    }
    return vec2<f32>(sh, 1.0 / (1.0 + 0.045 * len2));
}
// small footprints from the two near doors to the ice
fn steps(q: vec2<f32>) -> f32 {
    var r = 0.0;
    for (var i = 5; i < 7; i++) {
        let hb = obs[i];
        let a = hb.a.xy + vec2<f32>(-sin(hb.a.z) * -1.0, -cos(hb.a.z)) * vec2<f32>(-1.0, 1.0) * (hb.b.y + 0.12);
        let dir0 = pond.xy - a;
        let len = length(dir0);
        let dir = dir0 / len;
        let side = vec2<f32>(-dir.y, dir.x);
        let s = dot(q - a, dir);
        if (s < 0.0 || s > len) { continue; }
        let u = dot(q - a, side) - 0.10 * sin(s * 2.2);
        let c = floor(s / 0.17);
        let lr = (c - 2.0 * floor(c * 0.5)) * 2.0 - 1.0;
        let e = vec2<f32>((s - (c + 0.5) * 0.17) / 0.062, (u - lr * 0.062) / 0.040);
        r = max(r, smoothstep(1.2, 0.55, length(e)));
    }
    return r;
}
// --- the ice. What stands round it is laid in it as soft flat shapes, not traced: the farther a thing is
// from the ice the softer and the longer its picture, as in real ice
fn skater_at(i: i32, t: f32) -> vec2<f32> { // the angle and the share of the radius
    let fi = f32(i);
    return vec2<f32>(t * 0.21 + 0.75 + fi * 2.0944 + 0.24 * sin(t * 0.13 + fi * 2.0) + 0.5 * sin(t * 0.031),
        0.66 - 0.05 * fi + 0.13 * sin(t * 0.17 + fi * 1.7));
}
fn mirror(p: vec3<f32>, rd: vec3<f32>, sky: vec3<f32>) -> vec3<f32> {
    let g = vec2<f32>(rd.x, -rd.y) / rd.z; // how x and height grow with z
    var c = sky;
    var order = array<i32, 11>(8, 7, 9, 15, 12, 13, 5, 6, 14, 10, 11); // far to near
    if (upright) { order = array<i32, 11>(9, 8, 16, 13, 7, 6, 11, 5, 12, 10, 15); }
    for (var n = 0; n < 11; n++) {
        let i = order[n];
        let o = obs[i];
        let k = o.a.w;
        var at = o.a.xy;
        if (k < 1.5) { at += rot(vec2<f32>(0.0, -o.b.y), -o.a.z); }
        let dz = at.y - p.z;
        if (dz <= 0.0) { continue; }
        let s = 0.06 + 0.05 * dz;
        let q = vec2<f32>(p.x + g.x * dz - at.x, g.y * dz - base_y[i]);
        if (k < 1.5) {
            let x = q.x / cos(o.a.z);
            let d = max(abs(x) - o.b.x, (q.y - o.b.z - o.b.w * (1.0 - abs(x) / o.b.x)) * 0.7);
            let wall_c = mix(vec3<f32>(0.10, 0.045, 0.035), vec3<f32>(0.20, 0.085, 0.035), smoothstep(0.0, 0.9, q.y));
            c = mix(c, wall_c, smoothstep(s * 1.6, -s * 1.6, d) * 0.9);
            let w = vec2<f32>(0.11 + 0.03 * dz, 0.18 + 0.12 * dz);
            let a = vec2<f32>(abs(x) - o.b.x * 0.6, q.y - 0.62) / w;
            let b = vec2<f32>(x, q.y - o.b.z - o.b.w * 0.28) / w;
            c += GLOW * 0.62 * (exp(-dot(a, a)) + 0.8 * exp(-dot(b, b)));
        } else if (k == TREE) {
            let d = max(abs(q.x) - 0.38 * (o.b.x - q.y), q.y - o.b.x);
            c = mix(c, vec3<f32>(0.018, 0.060, 0.045), smoothstep(s * 1.4, -s, d) * 0.85);
        } else {
            let d = length(vec2<f32>(q.x, q.y - clamp(q.y, 0.2, 0.75))) - 0.22;
            c = mix(c, vec3<f32>(0.34, 0.30, 0.34), smoothstep(s, -s, d) * 0.8);
        }
    }
    for (var i = 0; i < 22; i++) {
        let dz = lamps[i].z - p.z;
        if (dz <= 0.0) { continue; }
        let big = f32(i > 19);
        let q = vec2<f32>(p.x + g.x * dz - lamps[i].x, g.y * dz - lamps[i].y) / vec2<f32>(0.05 + 0.025 * dz + 0.08 * big, 0.14 + 0.09 * dz);
        let e = dot(q, q);
        if (e < 8.0) { c += mix(bulb_col(i % 10 + i / 10), vec3<f32>(1.0, 0.5, 0.12), big) * 0.55 * exp(-e); }
    }
    for (var i = 2; i < 5; i++) {
        let o = obs[i];
        let dz = o.a.y - p.z;
        if (dz <= -0.02) { continue; }
        let turn = cos(o.a.z);
        let q = rot(vec2<f32>((p.x + g.x * dz - o.a.x) / (sign(turn) * max(abs(turn), 0.15)), g.y * dz - base_y[i]) / o.b.x, o.b.w);
        if (abs(q.x) > 0.8 || q.y > 1.4) { continue; }
        let s = 0.02 + 0.14 * max(q.y, 0.0);
        let d = man2(q, i - 2);
        c = mix(c, mix(vec3<f32>(0.33, 0.105, 0.030), vec3<f32>(0.58, 0.40, 0.28), 0.40 * smoothstep(0.05, 0.0, abs(d + 0.045)) * smoothstep(0.7, 0.1, q.y)), smoothstep(s, -s, d) * (0.95 - 0.40 * clamp(q.y, 0.0, 1.0)));
    }
    return c;
}
// the scores the blades leave: each skater's own line, fresh behind the heels and filling with snow
fn marks(q: vec2<f32>, px1: f32) -> f32 {
    let d = (q - pond.xy) / pond.zw;
    let r = length(d);
    let a = atan2(d.y, d.x);
    var m = 0.0;
    let w = max(px1, 0.008);
    let thin = min(0.011 / w, 1.0);
    for (var i = 0; i < 3; i++) {
        let nowa = skater_at(i, T).x;
        var lag = fract((nowa - a) / 6.28318) * 6.28318 / 0.21;
        lag += (skater_at(i, T - lag).x - nowa + fract((nowa - a) / 6.28318) * 6.28318) / 0.21;
        let e = abs(r - skater_at(i, T - lag).y) * length(d * pond.zw) / max(r, 0.01);
        m = max(m, smoothstep(w * 1.7, w * 0.3, e) * exp(-max(lag, 0.0) * 0.16));
    }
    // and a few old swoops across the ice
    for (var i = 0; i < 4; i++) {
        let fi = f32(i);
        let c = pond.xy + vec2<f32>(array<f32, 4>(-1.6, 1.9, 0.6, -0.4)[i], array<f32, 4>(1.9, 1.5, -2.6, 3.4)[i]);
        let e = abs(length(q - c) - array<f32, 4>(1.9, 2.1, 2.7, 3.0)[i]);
        m = max(m, 0.5 * smoothstep(w * 1.7, w * 0.3, e) * smoothstep(0.42, 0.75, vnoise(q * 1.1 + fi * 7.0)));
    }
    return m * thin;
}
fn ice(p: vec3<f32>, rd: vec3<f32>, t: f32, sh: f32, ao: f32) -> vec3<f32> {
    let e = pond_e(p.xz);
    let far = (p.z - pond.y) / pond.w; // -1 the near edge, 1 the far one
    let fr = 0.46 + 0.5 * pow(1.0 + rd.y, 3.0);
    // the cold sheen of the low sky, broad, strongest at the far edge
    let cloud = vnoise(p.xz * vec2<f32>(0.9, 2.2) + 3.0);
    let sheen = vec3<f32>(0.13, 0.23, 0.46) * (0.30 + 0.70 * smoothstep(-0.6, 0.95, far)) * (0.65 + 0.5 * cloud);
    var c = vec3<f32>(0.014, 0.036, 0.085) * ao + mirror(p, rd, sheen) * fr;
    c += sheen * 0.30 * smoothstep(0.1, 1.0, far) * mix(0.55, 1.0, sh);
    c += vec3<f32>(0.30, 0.35, 0.48) * 0.55 * marks(p.xz, t * 0.0016 / max(-rd.y, 0.05) * 0.6);
    // powder blown over the edge of the ice
    let pw = smoothstep(0.80, 1.0, e + 0.16 * (vnoise(p.xz * vec2<f32>(3.0, 6.0)) - 0.5));
    return mix(c, vec3<f32>(0.20, 0.23, 0.36) * (0.6 + 0.4 * sh), pw * 0.75);
}
fn aa_disc(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }

// one ray's colour; sets `rough` where an edge runs through the pixel
fn picture(v: vec2<f32>, ctr: vec2<f32>, fw: vec3<f32>, upv: vec3<f32>, ro: vec3<f32>, horizon: f32, first: bool) -> vec3<f32> {
    var q = v - ctr;
    var rd = normalize(fw * FOCAL + vec3<f32>(1.0, 0.0, 0.0) * q.x - upv * q.y);
    var o = ro;
    var col = vec3<f32>(0.0);
    var thr = vec3<f32>(1.0);
    var depth = 40.0;
    let l = normalize(MOON_L);
    for (var bounce = 0; bounce < 2; bounce++) {
        edge = 0.0;
        let h = trace(o, rd, bounce == 1);
        if (bounce == 0) {
            depth = h.t;
            if (first) { first_id = h.id; }
            if (edge > 0.5 || (h.id == -3 && pond_e((o + rd * h.t).xz) > 0.95) || (h.id == -2 && pond_e((o + rd * h.t).xz) < 1.24)) { rough = 1.0; }
        }
        let p = o + rd * h.t;
        if (h.id == -1) {
            if (asked == STILL) { kept = vec3<f32>(h.t, -1.0 + select(0.0, 100.0, edge > 0.5), 1.0); return col; }
            if (bounce == 0) { col = far_land(v, horizon); }
            else { col += thr * vec3<f32>(0.05, 0.075, 0.19); }
            break;
        }
        var m: Mat;
        var ao = 1.0;
        if (h.id < 0) {
            let e = 0.05;
            let g0 = ground(p.xz);
            var n = normalize(vec3<f32>(g0 - ground(p.xz + vec2<f32>(e, 0.0)), e, g0 - ground(p.xz + vec2<f32>(0.0, e))));
            // what stands on the snow darkens it round its foot
            for (var i = 0; i < N; i++) {
                let ob1 = obs[i];
                var d = 0.0;
                let r = rot(p.xz - ob1.a.xy, ob1.a.z);
                if (ob1.a.w < 1.5) { d = max(box2(r, ob1.b.xy, 0.05), 0.0) / 0.35; }
                else {
                    var fr = 0.3 * ob1.b.x;
                    if (ob1.a.w == GUM) { fr = 0.9 * ob1.b.x; }
                    if (ob1.a.w == CANE) { fr = 0.08; }
                    if (ob1.a.w == SKATER) { fr = 0.12; }
                    d = max(length(r) - fr, 0.0) / (0.1 + fr * 0.5);
                }
                ao *= 1.0 - 0.6 * exp(-d * 1.6);
            }
            if (h.id == -3) {
                // ice: dark, blue, scored by the blades, with the village in it
                n = vec3<f32>(0.0, 1.0, 0.0);
                let sc = vnoise(p.xz * vec2<f32>(3.0, 5.0)) * 0.6 + vnoise(p.xz * 9.0) * 0.4;
                var lines = 0.0;
                for (var i = 0; i < 4; i++) {
                    let fi = f32(i);
                    let c = pond.xy + vec2<f32>(sin(fi * 2.4), cos(fi * 1.7) * 0.4) * 0.7;
                    let dd = abs(length((p.xz - c) * vec2<f32>(1.0, 1.5)) - 0.75 - 0.22 * fi);
                    lines = max(lines, smoothstep(0.018, 0.004, dd) * smoothstep(0.4, 0.7, vnoise(p.xz * 1.6 + fi * 7.0)));
                }
                let edge = smoothstep(0.82, 1.0, pond_e(p.xz) + 0.1 * (sc - 0.5));
                m = Mat(mix(vec3<f32>(0.035, 0.085, 0.17), ICING * 0.7, max(edge, 0.35 * lines + 0.10 * sc)), n, vec3<f32>(0.0), 0.0, 0.0);
            } else {
                let dr = vnoise(p.xz * vec2<f32>(1.1, 3.2) + vec2<f32>(p.z * 0.4, 0.0)) - vnoise((p.xz + vec2<f32>(0.0, 0.16)) * vec2<f32>(1.1, 3.2) + vec2<f32>(p.z * 0.4, 0.0));
                n = normalize(n + vec3<f32>(0.0, 0.0, dr * 0.5));
                let bump = vec2<f32>(vnoise(p.xz * 5.0), vnoise(p.xz * 5.0 + 40.0)) - 0.5;
                n = normalize(n + 0.16 * vec3<f32>(bump.x, 0.0, bump.y));
                let bank = (pond_e(p.xz) - 1.13) / 0.12;
                m = Mat(vec3<f32>(0.46, 0.53, 0.68) * (1.0 - 0.62 * steps(p.xz)) * (1.0 + 0.55 * exp(-bank * bank)), n, vec3<f32>(0.0), 0.05, 0.45);
            }
        } else {
            ray_dir = rd;
            m = material(h.id, p, h.t);
            if (bounce == 0 && (dot(m.n, rd) > -0.33 || obs[h.id].a.w == TREE || obs[h.id].a.w == SKATER)) { rough = 1.0; }
            ao = 0.45 + 0.55 * clamp((p.y - base_y[h.id]) / 0.5 + 0.2, 0.0, 1.0);
            ao *= 0.75 + 0.25 * m.n.y;
            m = eaves(h.id, p, m);
        }
        var sh = 1.0;
        if (bounce == 0) {
            if (first || h.id != first_id) {
                // what stands still throws its shadow on what stands still: kept
                let was = asked;
                let of_kept = was == MOVING && (h.id < 2 || (h.id > 4 && h.id != 10));
                if (was == MOVING && !of_kept) { asked = ALL; }
                sh = shadow(p + m.n * 0.02, l, h.id);
                if (of_kept) { sh = min(sh, kept.z); }
                asked = was;
            } else { sh = first_sh; }
            if (first) { first_sh = sh; }
            if (asked == STILL) {
                kept = vec3<f32>(h.t, f32(h.id) + select(0.0, 100.0, edge > 0.5), sh);
                return col;
            }
        }
        if (h.id == -3) { col = ice(p, rd, h.t, sh, ao); break; }
        var c = light(p, m, rd, sh, ao);
        // the windows' light on the snow before them
        if (h.id < 0) {
            let vl = village(p);
            c = c * vec3<f32>(0.66, 0.74, 0.92) * (0.55 + 0.45 * vl.x) + m.alb * vec3<f32>(1.0, 0.45, 0.17) * 0.95 * vl.x * vl.y * (0.40 + 2.2 * max(m.n.z, 0.0));
            for (var i = 5; i < 10; i++) {
                let hb = obs[i];
                let r = rot(p.xz - hb.a.xy, hb.a.z);
                let dz = -hb.b.y - r.y;
                if (dz > 0.0 && dz < 2.5) {
                    let sp2 = 0.14 + dz * 0.3;
                    let wx = abs(abs(r.x) - hb.b.x * 0.6);
                    c += m.alb * GLOW * 0.75 * smoothstep(sp2, sp2 * 0.3, wx) * exp(-dz * 1.3) * smoothstep(0.0, 0.2, dz);
                }
            }
        }
        // air: the far houses sink into the blue, warmed by the lights
        let fog = max(1.0 - exp(-max(h.t - 10.0, 0.0) * 0.062), smoothstep(16.0, 23.0, h.t));
        c = mix(c, vec3<f32>(0.088, 0.078, 0.165), fog);
        if (h.id == -2 && bounce == 0 && h.t > 15.5) { c = mix(c, far_land(v, horizon), smoothstep(15.5, 20.5, h.t)); }
        col += thr * c;
        if (h.id != -3 || bounce == 1) { break; }
        // the mirror
        let fr = 0.34 + 0.5 * pow(1.0 + rd.y, 4.0);
        thr *= fr;
        let rp = vnoise(p.xz * vec2<f32>(14.0, 5.0)) - 0.5;
        rd = normalize(vec3<f32>(rd.x + rp * 0.02, -rd.y, rd.z));
        o = p + vec3<f32>(0.0, 0.01, 0.0);
    }

    if (first) { scene_t = depth; }
    return min(col, vec3<f32>(1.6));
}

// where a point of the village falls on the picture; z: its distance
fn place(p: vec3<f32>, ctr: vec2<f32>, ro: vec3<f32>, fw: vec3<f32>, upv: vec3<f32>) -> vec3<f32> {
    let w = p - ro;
    let z = dot(w, fw);
    return vec3<f32>(ctr + vec2<f32>(w.x, -dot(w, upv)) * FOCAL / z, z);
}
// a puff of icing sugar: a few soft lumps that swell and thin out
fn puff(v: vec2<f32>, c0: vec3<f32>, at: vec2<f32>, t: f32, size: f32, seed: f32) -> vec3<f32> {
    if (t < 0.0 || t > 1.1) { return c0; }
    var c = c0;
    let grow = 1.0 - exp(-5.0 * t);
    for (var i = 0; i < 6; i++) {
        let a = (f32(i) + hash(vec2<f32>(f32(i), seed))) * 1.0472;
        let q = v - at - vec2<f32>(cos(a), sin(a) * 0.55 - 0.35) * size * grow;
        let r = size * (0.35 + 0.45 * grow);
        c = mix(c, vec3<f32>(0.62, 0.62, 0.78), 0.24 * exp(-dot(q, q) / (r * r)) * (1.0 - t / 1.1) * smoothstep(0.0, 0.05, t));
    }
    return c;
}
// the handful of sweets that jumps from under the finger: up, down on the near snow, two bounces, and in
fn sweets(v: vec2<f32>, c0: vec3<f32>, at: vec2<f32>, t: f32, vs: vec2<f32>, seed: f32) -> vec3<f32> {
    var c = puff(v, c0, at, t, 27.0, seed);
    if (t < 1.5) {
        for (var i = 0; i < 22; i++) {
            let r1 = hash(vec2<f32>(f32(i) + 3.0, seed));
            let r2 = hash(vec2<f32>(f32(i) + 47.0, seed));
            let a = f32(i) * 2.39996;
            let s = (40.0 + 95.0 * r1) * (1.0 - exp(-2.2 * t)) / 2.2;
            let q = v - at - vec2<f32>(cos(a), sin(a) - 0.5) * s - vec2<f32>(0.0, 75.0 * t * t);
            let r = 0.7 + 1.1 * r2;
            c = mix(c, vec3<f32>(0.85, 0.83, 0.90), smoothstep(r + 0.5, r - 0.5, length(q)) * smoothstep(1.5, 0.7, t + 0.4 * r2) * 0.85);
        }
    }
    let g = select(430.0, 620.0, upright);
    let s0 = fract(seed * 0.731) * 50.0;
    for (var i = 0; i < 7; i++) {
        let fi = f32(i);
        let r1 = hash(vec2<f32>(fi + 1.0, s0));
        let r2 = hash(vec2<f32>(fi + 11.0, s0 + 3.0));
        let t0 = t - 0.03 * fi;
        if (t0 < 0.0) { continue; }
        let r3 = hash(vec2<f32>(fi + 29.0, s0 + 7.0));
        var land = vs.y - 21.0 + 13.0 * r2;
        var far = 1.0;
        let gx = at.x + (fi - 3.0) * 22.0 - vs.x * 0.5;
        let top = select(mix(160.0, 188.0, smoothstep(40.0, 120.0, abs(gx))), mix(300.0, 338.0, smoothstep(15.0, 70.0, abs(gx))), upright);
        let near_pond = select(196.0, 364.0, upright);
        let l2 = mix(top, near_pond, r3);
        if (i % 2 == 0 && l2 > at.y + 12.0) { land = l2; far = select(0.74, 0.8, upright); }
        let h = land - at.y;
        let up = 130.0 + 75.0 * r1 + select(0.0, 40.0, h < 90.0);
        let vi = sqrt(up * up + 2.0 * g * h);
        let t1 = (up + vi) / g;
        let b1 = vi * 0.30;
        let t2 = t1 + 2.0 * b1 / g;
        let b2 = vi * 0.11;
        let t3 = t2 + 2.0 * b2 / g;
        var vx = (fi - 3.0) * 25.0 + 20.0 * (r2 - 0.5);
        // none leaves the screen
        let x1 = clamp(at.x + vx * t1, 14.0, vs.x - 14.0);
        vx = (x1 - at.x) / t1;
        let dir = select(1.0, -1.0, x1 < 15.0 || x1 > vs.x - 15.0);
        var p = vec2<f32>(0.0);
        if (t0 < t1) { p = vec2<f32>(at.x + vx * t0, at.y - up * t0 + 0.5 * g * t0 * t0); }
        else if (t0 < t2) { let u = t0 - t1; p = vec2<f32>(x1 + dir * vx * 0.4 * u, land - b1 * u + 0.5 * g * u * u); }
        else if (t0 < t3) { let u = t0 - t2; p = vec2<f32>(x1 + dir * vx * (0.4 * (t2 - t1) + 0.2 * u), land - b2 * u + 0.5 * g * u * u); }
        else { p = vec2<f32>(x1 + dir * vx * (0.4 * (t2 - t1) + 0.2 * (t3 - t2)), land); }
        let R = far * (7.5 + 2.5 * r2) * smoothstep(-0.02, 0.14, t0);
        let sink = smoothstep(t3 + 0.35, t3 + 1.0, t0);
        // its shadow, and the dust where it hits
        let sh = (v - vec2<f32>(p.x, land + R * 0.8)) / vec2<f32>(R * 1.2, R * 0.4);
        let near_g = clamp(1.0 - (land - p.y) / 60.0, 0.0, 1.0);
        c *= 1.0 - 0.55 * near_g * (1.0 - sink) * exp(-dot(sh, sh) * 1.2);
        p.y += sink * R * 2.3;
        let line = land + R * 0.85;
        let spin = (t0 * (5.0 + 5.0 * r1) * (1.0 - 0.4 * smoothstep(0.0, t3, t0)) * sign(vx + 0.01));
        let q = rot(v - p, -spin * past(t0, t3) - past(t3, t0) * t3 * (5.0 + 5.0 * r1) * 0.6 * sign(vx + 0.01));
        // once it comes down it is as far as the snow it falls on: nearer things hide it
        let away = cam.x / sin(cam.y + atan((land + R - vs.y * 0.5) / FOCAL));
        let above = clamp(line - v.y + 0.5, 0.0, 1.0) * select(1.0, 0.0, t0 > t1 * 0.72 && scene_t < away - 0.3);
        c = sweet(v - p, q, R, i, c, above);
        c = puff(v, c, vec2<f32>(x1, land + R * 0.5), t0 - t1, 10.0 * far, fi);
    }
    return c;
}
// one sweet: s its place, q the same turned with it, R its radius
fn sweet(s: vec2<f32>, q: vec2<f32>, R: f32, i: i32, c0: vec3<f32>, above: f32) -> vec3<f32> {
    if (dot(s, s) > R * R * 5.0 || R < 0.5) { return c0; }
    var d = length(q) - R;
    var alb = ICING * 0.9;
    let k = i % 4;
    var n = vec3<f32>(s / R, 0.0);
    n.z = sqrt(max(1.0 - dot(n.xy, n.xy), 0.0));
    if (k == 0) {
        // peppermint
        let sw = sin(atan2(q.y, q.x) * 5.0 + length(q) / R * 2.6);
        alb = mix(ICING * 0.9, RED, smoothstep(-0.2, 0.2, sw));
        n = normalize(vec3<f32>(n.xy * 0.75, 1.0));
    } else if (k == 1) {
        // a wrapped sweet, its paper fanned at both ends
        let fan = max(abs(q.y) - (abs(q.x) - R * 0.7) * 0.95, max(abs(q.x) - R * 1.75, R * 0.8 - abs(q.x)));
        let ball = length(q * vec2<f32>(0.9, 1.15)) - R * 0.9;
        d = min(ball, fan);
        alb = mix(vec3<f32>(0.80, 0.42, 0.04), ICING * 0.8, past(0.45, fract(q.x / R * 1.1 + 0.2)));
        if (fan < ball) { alb = vec3<f32>(0.80, 0.42, 0.04) * (0.7 + 0.3 * sin(q.y * 2.4)); n = normalize(vec3<f32>(0.0, -0.4, 0.8)); }
    } else if (k == 2) {
        // a little star of gingerbread, iced
        d = star5(q, R * 1.25) - 1.6;
        alb = mix(vec3<f32>(0.40, 0.145, 0.04), ICING * 0.9, smoothstep(0.75, 0.2, abs(d + 2.6)));
        n = normalize(vec3<f32>(s / R * 0.5 * smoothstep(-3.0, 0.0, d), 1.0));
    } else {
        alb = vec3<f32>(0.03, 0.34, 0.12);
    }
    let warm = max(dot(n, normalize(vec3<f32>(0.2, -0.55, 0.6))), 0.0);
    let cold = max(dot(n, normalize(vec3<f32>(0.5, -0.8, -0.1))), 0.0);
    var l = alb * (vec3<f32>(1.0, 0.72, 0.45) * warm * 1.05 + MOON_C * cold * 0.9 + vec3<f32>(0.10, 0.10, 0.17));
    let glen = length(n.xy - vec2<f32>(-0.25, -0.42));
    l += vec3<f32>(0.8, 0.7, 0.6) * smoothstep(0.24, 0.05, glen) * select(0.7, 0.0, k == 2);
    return mix(c0, l, clamp(0.5 - d, 0.0, 1.0) * above);
}

var<private> horizon: f32;
var<private> ctr: vec2<f32>;
var<private> ro: vec3<f32>;
var<private> fw: vec3<f32>;
var<private> upv: vec3<f32>;
var<workgroup> sneeze: f32;
var<workgroup> sm: vec4<f32>;
const RAYS = array<vec2<f32>, 3>(vec2<f32>(-0.27, -0.23), vec2<f32>(0.30, -0.10), vec2<f32>(-0.03, 0.33));

// the village at this moment. The camera is every pixel's own; where the things stand and hang is worked out by one pixel for its
// 256 neighbours (each for itself, it was half of the whole picture's cost)
fn set_out(vs: vec2<f32>, hop: f32, one: bool) {
    // the camera: at x 0, z 0, looking along z and a little down
    let cam_h = select(2.2, 3.55, upright);
    horizon = select(52.0, 93.0, upright);
    ctr = vs * 0.5;
    let pitch = atan((ctr.y - horizon) / FOCAL);
    cam = vec2<f32>(cam_h, pitch);
    let cp = cos(pitch);
    let sp = sin(pitch);
    ro = vec3<f32>(0.0, cam_h, 0.0);
    fw = vec3<f32>(0.0, -sp, cp);
    upv = vec3<f32>(0.0, cp, sp);

    pond = select(vec4<f32>(0.0, 7.7, 2.1, 1.2), vec4<f32>(0.05, 7.0, 1.4, 1.05), upright);
    if (!one) { return; }

    // the village
    if (upright) {
        ob(0, -1.15, 6.3, 0.0, CANE, vec4<f32>(1.0, 0.0, 0.0, 0.0));
        ob(1, 1.5, 7.4, 3.14159, CANE, vec4<f32>(1.0, 0.0, 0.0, 0.0));
        ob(5, -1.25, 9.8, -0.42, HOUSE, vec4<f32>(0.78, 0.8, 0.9, 0.8));
        ob(6, 1.4, 11.3, 0.45, HOUSE, vec4<f32>(0.8, 0.8, 0.95, 0.85));
        ob(7, -1.5, 13.6, -0.3, HOUSE, vec4<f32>(0.75, 0.7, 0.9, 0.8));
        ob(8, 0.55, 15.2, 0.1, CHURCH, vec4<f32>(0.75, 0.85, 1.0, 0.85));
        ob(9, 2.3, 16.0, 0.4, HOUSE, vec4<f32>(0.7, 0.7, 0.85, 0.8));
        ob(10, 0.85, 8.9, 0.15, SNOWMAN, vec4<f32>(0.95, 0.0, 0.0, 0.0));
        ob(11, 0.15, 11.2, 0.0, TREE, vec4<f32>(1.3, 0.0, 0.0, 0.0));
        ob(12, 1.75, 9.0, 0.5, TREE, vec4<f32>(1.35, 0.0, 0.0, 0.0));
        ob(13, -0.45, 13.6, 0.9, TREE, vec4<f32>(1.4, 0.0, 0.0, 0.0));
        ob(14, -2.6, 16.0, 0.9, TREE, vec4<f32>(1.6, 0.0, 0.0, 0.0));
        ob(15, -1.95, 8.0, 0.2, TREE, vec4<f32>(1.3, 0.0, 0.0, 0.0));
        ob(16, 1.5, 14.0, 0.2, TREE, vec4<f32>(1.2, 0.0, 0.0, 0.0));
        ob(17, -0.9, 5.6, 0.0, GUM, vec4<f32>(0.13, 0.0, 0.0, 0.0));
        ob(18, -0.62, 5.5, 0.0, GUM, vec4<f32>(0.11, 0.0, 0.0, 0.0));
        ob(19, 0.75, 5.5, 0.0, GUM, vec4<f32>(0.13, 0.0, 0.0, 0.0));
        ob(20, 1.05, 5.65, 0.0, GUM, vec4<f32>(0.12, 0.0, 0.0, 0.0));
        ob(21, 0.0, 5.45, 0.0, GUM, vec4<f32>(0.1, 0.0, 0.0, 0.0));
        ob(22, 1.35, 6.2, 0.0, GUM, vec4<f32>(0.13, 0.0, 0.0, 0.0));
        ob(23, -0.75, 8.6, 0.0, GUM, vec4<f32>(0.12, 0.0, 0.0, 0.0));
    } else {
        ob(0, -1.98, 6.65, 0.0, CANE, vec4<f32>(1.0, 0.0, 0.0, 0.0));
        ob(1, 2.02, 6.65, 3.14159, CANE, vec4<f32>(1.0, 0.0, 0.0, 0.0));
        ob(5, -2.75, 10.2, -0.45, HOUSE, vec4<f32>(0.85, 0.85, 0.95, 0.85));
        ob(6, 2.95, 10.0, 0.45, HOUSE, vec4<f32>(0.85, 0.85, 0.95, 0.85));
        ob(7, -1.4, 12.6, -0.2, HOUSE, vec4<f32>(0.75, 0.7, 0.9, 0.8));
        ob(8, 0.22, 13.7, 0.08, CHURCH, vec4<f32>(0.75, 0.85, 1.0, 0.85));
        ob(9, 1.85, 12.4, 0.3, HOUSE, vec4<f32>(0.75, 0.7, 0.9, 0.8));
        ob(10, -1.75, 9.0, -0.25, SNOWMAN, vec4<f32>(0.95, 0.0, 0.0, 0.0));
        ob(11, -3.45, 8.4, 0.0, TREE, vec4<f32>(1.5, 0.0, 0.0, 0.0));
        ob(12, -2.1, 11.6, 0.5, TREE, vec4<f32>(1.4, 0.0, 0.0, 0.0));
        ob(13, 0.95, 11.6, 0.9, TREE, vec4<f32>(1.2, 0.0, 0.0, 0.0));
        ob(14, 1.95, 9.6, 0.9, TREE, vec4<f32>(1.15, 0.0, 0.0, 0.0));
        ob(15, -0.65, 12.0, 0.2, TREE, vec4<f32>(1.1, 0.0, 0.0, 0.0));
        ob(16, 3.1, 8.0, 0.2, TREE, vec4<f32>(1.25, 0.0, 0.0, 0.0));
        ob(17, -1.9, 6.35, 0.0, GUM, vec4<f32>(0.14, 0.0, 0.0, 0.0));
        ob(18, -1.55, 6.2, 0.0, GUM, vec4<f32>(0.12, 0.0, 0.0, 0.0));
        ob(19, 1.5, 6.25, 0.0, GUM, vec4<f32>(0.14, 0.0, 0.0, 0.0));
        ob(20, 1.85, 6.4, 0.0, GUM, vec4<f32>(0.12, 0.0, 0.0, 0.0));
        ob(21, -0.6, 6.1, 0.0, GUM, vec4<f32>(0.1, 0.0, 0.0, 0.0));
        ob(22, 0.5, 6.1, 0.0, GUM, vec4<f32>(0.11, 0.0, 0.0, 0.0));
        ob(23, 2.25, 8.6, 0.0, GUM, vec4<f32>(0.14, 0.0, 0.0, 0.0));
    }
    // the skaters, each on a loop of its own that never closes on the others'
    for (var i = 0; i < 3; i++) {
        let fi = f32(i);
        let way = skater_at(i, T);
        let a = way.x;
        let rr = way.y;
        let pos = pond.xy + pond.zw * rr * vec2<f32>(cos(a), sin(a));
        let vx = -sin(a);
        var yaw = 0.45 * vx;
        var roll = 0.0;
        if (i == 0) {
            // the baker pushes off from one foot, then the other, and leans into the turn
            let s = sin(T * 1.5);
            roll = 0.27 * vx + 0.05 * s;
            hands[0] = vec4<f32>(0.37, 0.50 - 0.10 * s, -0.37, 0.50 + 0.10 * s);
            feet[0] = vec4<f32>(0.11 + 0.17 * max(s, 0.0), 0.1 + 0.07 * max(s, 0.0), -0.11 - 0.17 * max(-s, 0.0), 0.1 + 0.07 * max(-s, 0.0));
        } else if (i == 1) {
            // the dancer glides backwards, and once in a while spins on one foot
            let u = T + 31.0 - floor((T + 31.0) / 47.0) * 47.0;
            let sp3 = smoothstep(0.0, 2.6, u);
            let in_spin = smoothstep(0.0, 0.3, u) * smoothstep(2.9, 2.4, u);
            yaw = -0.6 * vx + 18.84956 * sp3;
            roll = -0.07 * vx * (1.0 - in_spin) + 0.03 * sin(T * 1.2);
            let s = sin(T * 1.9);
            hands[1] = mix(vec4<f32>(0.33, 0.66 + 0.04 * s, -0.36, 0.48 - 0.04 * s), vec4<f32>(0.24, 0.94, -0.24, 0.94), in_spin);
            feet[1] = mix(vec4<f32>(0.10 + 0.04 * s, 0.1, -0.10 - 0.04 * s, 0.1), vec4<f32>(0.0, 0.1, -0.17, 0.20), in_spin);
        } else {
            // the kid wobbles, arms going round; every minute or so it ends as it must
            down_t = T + 17.0 - floor((T + 17.0) / 71.0) * 71.0;
            let lie = smoothstep(0.0, 0.28, down_t) * smoothstep(3.7, 3.2, down_t);
            let worse = 1.0 + 1.2 * smoothstep(69.0, 71.0, down_t);
            roll = (0.11 * sin(T * 2.3) + 0.07 * sin(T * 3.7)) * worse * (1.0 - lie) + 1.5 * lie + 0.10 * lie * sin(down_t * 22.0) * exp(-3.0 * down_t);
            hands[2] = mix(vec4<f32>(0.33, 0.56 + 0.17 * sin(T * 5.1), -0.33, 0.56 + 0.17 * sin(T * 4.3 + 1.0)), vec4<f32>(0.14, 0.42, -0.30, 0.62 + 0.05 * sin(T * 3.0)), lie);
            feet[2] = mix(vec4<f32>(0.14 + 0.05 * sin(T * 3.7), 0.1, -0.14 + 0.05 * sin(T * 3.1), 0.1), vec4<f32>(0.08, 0.1, -0.20, 0.13 + 0.07 * sin(T * 8.0)), lie);
        }
        let size = array<f32, 3>(0.86, 0.74, 0.56)[i];
        ob(2 + i, pos.x, pos.y, yaw, SKATER, vec4<f32>(size, fi + 0.2, 0.0, roll));
        base_y[2 + i] = hop * (0.75 + 0.25 * fi);
        if (i == 2) { base_y[4] += 0.18 * size * smoothstep(0.1, 1.4, abs(roll)) + 0.35 * max(1.0 - pow(abs(down_t - 3.6) / 0.3, 2.0), 0.0) * 0.5; }
    }
    // the snowman keeps an eye on the kid; now and then he sneezes, and his hat goes up
    sm = obs[10].a;
    let to_kid = normalize(rot(obs[4].a.xy - sm.xy, sm.z) + vec2<f32>(0.0001, 0.0));
    look = normalize(to_kid + vec2<f32>(0.0, -0.9));
    sneeze = T + 52.0 - floor((T + 52.0) / 89.0) * 89.0;
    hat_y = 0.30 * max(1.0 - pow(abs(sneeze - 0.36) / 0.36, 2.0), 0.0) + 0.05 * max(1.0 - pow(abs(sneeze - 0.86) / 0.14, 2.0), 0.0);

    for (var i = 0; i < 20; i++) { lamps[i] = bulb(i / 10, i % 10); }
    for (var i = 0; i < 2; i++) {
        let c = obs[i];
        let sw = 0.035 * sin(T * 0.9 + f32(i) * 1.8);
        lamps[20 + i] = vec3<f32>(c.a.x + select(0.46, -0.46, i == 1) + sw, base_y[i] + 1.13, c.a.y);
    }
}

// what stands still, once for a turn of the deck (`KEEPS` in canvas.rs runs it)
@compute @workgroup_size(16, 16)
fn step(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    T = f.time;
    P = f.time;
    let vs = view_size();
    upright = vs.y > vs.x;
    set_out(vs, 0.0, li == 0u);
    workgroupBarrier();
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let at = (id.y * f.size.x + id.x) * 9u;
    if (id.x == 0u && id.y == 0u) { next[KEPT] = turn(); }
    let v = to_view(vec2<f32>(id.xy) + 0.5);
    asked = STILL;
    for (var s = 0u; s < min(f.size.x, 3u); s++) {
        let c = picture(v + array<vec2<f32>, 3>(RAYS[0], RAYS[1], RAYS[2])[s], ctr, fw, upv, ro, horizon, true);
        next[at + s * 3u] = kept.x + 0.0 * c.x;
        next[at + s * 3u + 1u] = kept.y;
        next[at + s * 3u + 2u] = kept.z;
    }
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    P = f.time;
    T = f.time;
    let vs = view_size();
    upright = vs.y > vs.x;
    let v0 = to_view(vec2<f32>(id.xy) + 0.5);
    // a press dents the place like soft dough, and it springs back; the skaters hop
    var v = v0;
    var hop = 0.0;
    for (var i = 0; i < 4; i++) {
        let a = f.aux[i];
        let t = P - a.z;
        if (a.w < 0.5 || t < 0.0 || t > 2.0) { continue; }
        let d = v0 - to_view(a.xy);
        let s = exp(-3.2 * t) * sin(t * 15.0);
        let g = exp(-dot(d, d) / 2600.0);
        v += (d * 0.30 - vec2<f32>(0.0, 7.0)) * s * g;
        let th = t - 0.22;
        hop += 0.30 * max(1.0 - pow(abs(th - 0.26) / 0.26, 2.0), 0.0) + 0.09 * max(1.0 - pow(abs(th - 0.66) / 0.14, 2.0), 0.0);
    }

    set_out(vs, hop, li == 0u);
    workgroupBarrier();
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let still = now[KEPT] == turn() && distance(v, v0) < 0.002;
    if (still) { asked = MOVING; }
    // one pass, two more where the first met an edge. A loop whose length the driver cannot know: each
    // picture() written out is compiled whole again (7.5 s the first time on an RTX 3060 Ti, 2 s this way)
    var col = vec3<f32>(0.0);
    let passes = i32(min(f.size.x, 3u));
    for (var s = 0; s < passes; s++) {
        if (s > 0 && rough < 0.5) { break; }
        let off = array<vec2<f32>, 3>(RAYS[0], RAYS[1], RAYS[2])[s];
        if (still) {
            let k = (id.y * f.size.x + id.x) * 9u + u32(s) * 3u;
            kept = vec3<f32>(now[k], now[k + 1u], now[k + 2u]);
        }
        col += picture(v + off, ctr, fw, upv, ro, horizon, s == 0);
    }
    if (rough > 0.5) { col /= 3.0; }
    let depth = scene_t;

    // mist lying between the village and the hills
    let mist = exp(-pow(abs(v.y - horizon - 20.0) / 22.0, 2.0)) * smoothstep(13.5, 17.0, depth);
    col = mix(col, vec3<f32>(0.115, 0.125, 0.29), mist * (0.16 + 0.42 * vnoise(vec2<f32>(v.x * 0.016 - T * 0.035, v.y * 0.05 + T * 0.012))));

    // smoke from the chimneys, lit from under by the village and from above by the moon
    for (var i = 5; i < 10; i++) {
        let hb = obs[i];
        let lp = vec3<f32>(hb.b.x * 0.45, hb.b.z + hb.b.w + 0.30, hb.b.y * 0.2 + select(0.0, 0.5, hb.a.w == CHURCH));
        if (hb.a.w == CHURCH) { continue; }
        let c = cos(hb.a.z);
        let sn = sin(hb.a.z);
        let w = vec3<f32>(hb.a.x + c * lp.x + sn * lp.z, base_y[i] + lp.y, hb.a.y - sn * lp.x + c * lp.z) - ro;
        let u = FOCAL / dot(w, fw);
        let q = (v - ctr - vec2<f32>(w.x, -dot(w, upv)) * u) / u;
        let up = -q.y;
        if (up < -0.05 || up > 3.2) { continue; }
        let ph = f32(i) * 3.7;
        let mid = 0.16 * up * sin(up * 2.6 - T * 0.55 + ph) + 0.16 * up * (1.0 + 0.5 * sin(T * 0.11 + ph)) * min(up, 1.0);
        let wd = 0.07 + 0.15 * up;
        if (abs(q.x - mid) > wd * 3.0 + 0.15) { continue; }
        let nn = vnoise(vec2<f32>((q.x - mid) * 5.0 + ph, up * 4.0 - T * 0.75)) * 0.65 + vnoise(vec2<f32>((q.x - mid) * 11.0, up * 9.0 - T * 1.3 + ph)) * 0.35;
        let dx = (q.x - mid + (nn - 0.5) * 0.22 * min(up * 2.0, 1.0)) / wd;
        let den = exp(-dx * dx) * smoothstep(0.18, 0.75, nn + 0.22) * smoothstep(-0.03, 0.10, up) * exp(-up * 0.95) * smoothstep(3.2, 2.0, up) * 0.62;
        let vis = smoothstep(-0.2, 0.1, depth - length(w));
        col = mix(col, mix(vec3<f32>(0.46, 0.30, 0.26), vec3<f32>(0.20, 0.24, 0.44), smoothstep(0.0, 0.6, up)), den * vis);
    }

    // the strings of bulbs, over what is behind them
    for (var s = 0; s < 2; s++) {
        var prev = vec2<f32>(0.0);
        for (var i = 0; i < NB; i++) {
            let b = lamps[s * 10 + i] - ro;
            let bz = dot(b, fw);
            let sp2 = ctr + vec2<f32>(b.x, -dot(b, upv)) * FOCAL / bz;
            let vis = f32(length(b) < depth + 0.1);
            if (i > 0) {
                let wd = seg2(v, prev, sp2 - vec2<f32>(0.0, 0.06 * FOCAL / bz));
                col = mix(col, vec3<f32>(0.01, 0.02, 0.018), vis * clamp(1.0 - wd, 0.0, 1.0) * 0.8);
            }
            prev = sp2 - vec2<f32>(0.0, 0.06 * FOCAL / bz);
            let r = 0.05 * FOCAL / bz;
            let d = length((v - sp2) * vec2<f32>(1.0, 0.85));
            let bc = bulb_col(i + s);
            let br = 0.85 + 0.15 * sin(T * 0.9 + f32(i) * 2.1 + f32(s));
            col += bc * br * vis * 0.34 * exp(-d / (r * 1.9));
            col = mix(col, (bc * 1.1 + vec3<f32>(0.5, 0.35, 0.15) * smoothstep(r, 0.0, d)) * br, vis * aa_disc(d - r));
        }
    }

    // the two stars of amber sugar, and the same in the ice
    for (var i = 0; i < 2; i++) {
        for (var k = 0; k < 1; k++) {
            var b = lamps[20 + i];
            b -= ro;
            let bz = dot(b, fw);
            let c = ctr + vec2<f32>(b.x, -dot(b, upv)) * FOCAL / bz;
            let u = FOCAL / bz;
            var w = (v - c) / u;
            var vis = f32(length(b) < depth + 0.1);
            {
                let st = seg2(w, vec2<f32>(0.0, -0.13), vec2<f32>(0.0, -0.27));
                col = mix(col, vec3<f32>(0.5, 0.2, 0.05), vis * clamp(1.0 - st * u, 0.0, 1.0) * 0.8);
            }
            let sd = star5(rot(w, 0.25 * sin(T * 0.6 + f32(i) * 2.0)), 0.155);
            let lit = 0.94 + 0.06 * sin(T * 1.3 + f32(i) * 2.6);
            col += GLOW * vis * lit * (0.30 * exp(-max(sd, 0.0) * 11.0) + 0.05 * exp(-max(sd, 0.0) * 3.0));
            let body = mix(vec3<f32>(1.15, 0.80, 0.34), vec3<f32>(1.0, 0.40, 0.06), smoothstep(-0.07, 0.0, sd)) * lit;
            col = mix(col, body, vis * clamp(0.5 - sd * u, 0.0, 1.0));
        }
    }
    // the glow in the air before the lit windows
    for (var i = 5; i < 10; i++) {
        let hb = obs[i];
        let c = cos(hb.a.z);
        let sn = sin(hb.a.z);
        for (var k = -1; k < 2; k++) {
            let lx = f32(k) * hb.b.x * 0.6;
            var y0 = 0.5;
            if (k == 0) { y0 = hb.b.z + hb.b.w * 0.28; }
            if (k == 0 && hb.a.w == CHURCH) { y0 = 0.89; }
            let lz = -hb.b.y - 0.02;
            let w = vec3<f32>(hb.a.x + c * lx + sn * lz, base_y[i] + y0, hb.a.y - sn * lx + c * lz) - ro;
            let wz = dot(w, fw);
            let d = length(v - ctr - vec2<f32>(w.x, -dot(w, upv)) * FOCAL / wz) / (FOCAL / wz);
            let vis = smoothstep(-0.5, 0.1, depth - length(w));
            col += GLOW * vis * (0.13 * exp(-d * d * 18.0) + 0.018 * exp(-d * 2.6));
        }
    }

    // the kid on the ice: a puff where it landed, and three stars round its head
    let ks = obs[4].b.x;
    let kid = vec3<f32>(obs[4].a.x, 0.0, obs[4].a.y);
    if (down_t < 4.0) {
        let a = place(kid + vec3<f32>(0.5 * ks, 0.05, 0.0), ctr, ro, fw, upv);
        col = puff(v, col, a.xy, down_t - 0.22, 15.0, 5.0);
        let hd = place(kid + vec3<f32>(0.82 * ks, 0.60 * ks, 0.0), ctr, ro, fw, upv);
        let on = smoothstep(0.45, 0.8, down_t) * smoothstep(3.3, 2.9, down_t);
        for (var i = 0; i < 3; i++) {
            let a1 = T * 3.2 + f32(i) * 2.0944;
            let q = v - hd.xy - vec2<f32>(cos(a1) * 10.0, sin(a1) * 3.2);
            let sd = star5(rot(q, T * 2.0), 2.7 + 0.6 * sin(a1));
            col = mix(col, vec3<f32>(1.1, 0.78, 0.25) * (0.8 + 0.25 * sin(a1)), on * clamp(0.7 - sd, 0.0, 1.0));
            col += GLOW * 0.10 * on * exp(-max(sd, 0.0) * 0.6);
        }
    }
    if (sneeze < 1.4) {
        let nose = place(vec3<f32>(sm.x, base_y[10] + 0.78, sm.y) + vec3<f32>(0.22 * sign(-sm.x), 0.0, -0.3), ctr, ro, fw, upv);
        if (nose.z < depth + 0.6) { col = puff(v, col, nose.xy, sneeze - 0.05, 12.0, 9.0); }
    }

    // glints of sugar on the snow
    if (first_id == -2) {
        let g = floor(v / 13.0);
        let h = hash(g + 7.0);
        let c = (g + 0.2 + 0.6 * vec2<f32>(hash(g + 17.0), hash(g + 29.0))) * 13.0;
        let d = v - c;
        let tw = max(sin(T * (0.35 + 0.5 * h) + h * 90.0), 0.0);
        let close = smoothstep(vs.y * 0.80, vs.y * 0.97, v.y);
        let tint = mix(vec3<f32>(0.70, 0.76, 0.95), vec3<f32>(1.0, 0.72, 0.40), past(0.5, fract(h * 7.3)));
        // a grain, and on the nearest snow now and then a crystal with four rays
        col += tint * tw * tw * tw * exp(-dot(d, d) * 1.8) * past(0.40, h) * (0.8 + 0.5 * close);
        let ray = exp(-abs(d.x) * 2.6 - abs(d.y) * 0.75) + exp(-abs(d.y) * 2.6 - abs(d.x) * 0.75);
        col += tint * 0.55 * close * past(0.80, h) * pow(tw, 8.0) * ray;
    }
    // the snow: four depths, each behind what is nearer
    for (var k = 0; k < 4; k++) {
        let fk = f32(k);
        let size = array<f32, 4>(13.0, 21.0, 37.0, 74.0)[k];
        let rad = array<f32, 4>(0.62, 0.95, 1.45, 2.7)[k];
        let z = array<f32, 4>(17.0, 11.0, 7.6, 4.5)[k];
        let cx = v.x - T * (1.5 + fk * 1.4) + fk * 31.0;
        let column = floor(cx / size);
        let hc = hash(vec2<f32>(column, fk * 11.0 + 5.0));
        let cy = v.y - T * array<f32, 4>(6.0, 11.0, 18.0, 30.0)[k] * (0.8 + 0.4 * hc) + hc * 400.0;
        let row = floor(cy / size);
        let h = hash(vec2<f32>(column * 1.7 + fk * 50.0, row));
        let h2 = hash(vec2<f32>(row * 1.3 + 9.0, column + fk * 20.0));
        let sway = 0.16 * sin(T * (0.5 + 0.5 * h) + h * 50.0);
        let c = vec2<f32>(0.3 + 0.4 * h + sway, 0.25 + 0.5 * h2) * size;
        let d = length(vec2<f32>(cx - column * size, cy - row * size) - c);
        let a = smoothstep(rad * (1.0 + fk * 0.15), rad * (0.45 - fk * 0.1), d) * past(array<f32, 4>(0.55, 0.34, 0.28, 0.28)[k], h2);
        let warm = smoothstep(0.75, 0.2, abs(v.y - ctr.y * 1.1) / ctr.y) * 0.6 * f32(k == 1 || k == 2);
        col = mix(col, mix(vec3<f32>(0.48, 0.55, 0.82), vec3<f32>(0.95, 0.68, 0.42), warm), a * array<f32, 4>(0.42, 0.62, 0.72, 0.34)[k] * f32(depth > z));
    }

    for (var i = 0; i < 4; i++) {
        let a = f.aux[i];
        let t = P - a.z;
        if (a.w > 0.5 && t >= 0.0 && t < 4.2) { col = sweets(v0, col, to_view(a.xy), t, vs, a.z); }
    }

    // behind a label or an icon the picture sinks a little, softly, wherever the owner's keys put it
    var near_text = 0.0;
    for (var i = 0; i < 14; i++) {
        let a = f32(i) * 2.39996;
        let r = 2.0 + 0.62 * f32(i);
        near_text += cover(i32(id.x) + i32(round(cos(a) * r)), i32(id.y) + i32(round(sin(a) * r))) * (1.0 - f32(i) * 0.045);
    }
    let hush = smoothstep(0.0, 4.2, near_text);
    let grey = dot(col, vec3<f32>(0.299, 0.587, 0.114));
    col = col * mix(1.0, 0.50 / (0.80 + grey * 0.9), hush);

    // grade: a soft shoulder, and back to the screen's curve
    col = col * 1.06;
    col = col * (1.0 + col * 0.10) / (1.0 + col * 0.80);
    col = sqrt(max(col, vec3<f32>(0.0)));
    col = mix(col, col * col * (3.0 - 2.0 * col), 0.42);
    let bg = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(bg, mix(col, bg, keep_bg(bg)), smoothstep(0.0, 0.5, f.strength)));
}
