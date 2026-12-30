// The deck with its lid off: fifteen windows over one board, seen close from the user's side, a warm lamp
// swaying above it. A true scene in depth: a ray a sample, twelve parts as distance fields, one part a cell
// (three of them run through two cells). x right, y towards the viewer, z up from the board; one unit a pixel.
// One loop does it all (march, normal, occlusion, shadow), so that `map` stands in the code once: D3D12 compiles it quickly.
const TAU: f32 = 6.2831853;
const ZF: f32 = 14.0;                       // the height that is seen where it stands; above leans out, below in
const EP: f32 = 0.6;
const TILT: f32 = 0.24;                     // how far the viewer sits towards us

const CAN: i32 = 1; const CONE: i32 = 2; const TUNER: i32 = 3; const RELAY: i32 = 4; const RING: i32 = 5;
const TUBE: i32 = 6; const CHIP: i32 = 7; const DIP: i32 = 8; const FLEX: i32 = 9; const POWER: i32 = 10;
const QUARTZ: i32 = 11; const BANDS: i32 = 12;

var<private> P: vec2<f32>;                  // the pitch of the windows, for the deck's turn
var<private> UP: bool;
// seconds since a press reached a part (99: long ago): 1-4, 5-8, 9-12. No array: D3D12 takes minutes over one written in a loop
var<private> K1: vec4<f32>; var<private> K2: vec4<f32>; var<private> K3: vec4<f32>;
var<private> S: vec4<f32>;                  // the slow movers: cone, tuner's angle, relay, flex phase
var<private> lamp: vec3<f32>;
var<private> tubeAt: vec3<f32>;
var<private> tubeGlow: f32;
var<private> wave: f32;                     // the hop of a cell's part
var<private> spark: vec4<f32>;
var<private> idNow: i32;
var<private> leaf: f32;
var<private> shown: f32;
var<private> cellNow: vec2<f32>;

fn ph(period: f32) -> f32 { return fract(f.time / period); }
fn osc(period: f32, o: f32) -> f32 { return sin(TAU * (ph(period) + o)); }
fn rot(p: vec2<f32>, a: f32) -> vec2<f32> { let c = cos(a); let s = sin(a); return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c); }
fn box2(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - h + r;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}
fn box3(p: vec3<f32>, h: vec3<f32>, r: f32) -> f32 {
    let d = abs(p) - h + r;
    return length(max(d, vec3<f32>(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0) - r;
}
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a; let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
fn slab(d: f32, z: f32, h: f32) -> f32 { let w = vec2<f32>(d, abs(z) - h); return min(max(w.x, w.y), 0.0) + length(max(w, vec2<f32>(0.0))); }
fn near(m: vec2<f32>, d: f32, id: f32) -> vec2<f32> { if (d < m.x) { return vec2<f32>(d, id); } return m; }

// --- which part stands in a cell (column, row 0..4 of the world square; upright the outer columns lie above and below)
fn cell_of(w: vec2<f32>) -> vec2<f32> { return clamp(floor((w - 240.0) / P + 2.5), vec2<f32>(0.0), vec2<f32>(4.0)); }
fn part_of(c0: vec2<f32>) -> i32 {
    var c = vec2<i32>(c0);
    if (UP && (c.y == 0 || c.y == 4)) { c = vec2<i32>(c.y, c.x); }
    var row = 0x000000u;
    if (c.y == 1) { row = 0xA9441u; }
    if (c.y == 2) { row = 0xB9752u; }
    if (c.y == 3) { row = 0xC8863u; }
    return i32((row >> u32(c.x * 4)) & 15u);
}
// from the middle of the cell to the middle of its part
fn shift(c: vec2<f32>, id: i32) -> vec2<f32> {
    var o = vec2<f32>(0.0);
    if (id == RELAY) { o.x = select(0.5, -0.5, c.x > 1.5) * P.x; }
    if (id == DIP) { o.x = select(0.5, -0.5, c.x > 2.5) * P.x; }
    if (id == FLEX) { o.y = select(0.5, -0.5, c.y > 1.5) * P.y; }
    // a tall part steps back, so that its head, not its foot, stands in the window
    var h = 0.0;
    if (id == CAN) { h = 26.0; }
    if (id == TUBE) { h = 24.0; }
    if (id == POWER) { h = 12.0; }
    let mid = (c - 2.0) * P;
    return o - h * (mid / 900.0 - vec2<f32>(0.0, TILT));
}

// --- the parts: distance and material. q from the part's middle
// materials: 1 enamelled copper, 2 ferrite, 3 dark ceramic, 4 gold, 5 die, 6 sleeve, 7 aluminium lid, 8 tape, 9 black plastic,
// 10 spring bronze, 11 silver, 12 phenolic, 13 steel, 14 rubber, 15 paper, 16 polyimide, 17 glass bulb, 18 white ceramic,
// 19 black anodised, 20 nickel, 21 quartz, 22 brass plate, 23 resistor, 24 solder, 25 chip capacitor, 26 lens
fn chipcap(q: vec3<f32>, at: vec2<f32>, a: f32) -> f32 {
    let u = rot(q.xy - at, a);
    return box3(vec3<f32>(u, q.z - 2.4), vec3<f32>(5.0, 2.9, 2.4), 0.7);
}
fn part(id: i32, q: vec3<f32>, sd: f32) -> vec2<f32> {
    var m = vec2<f32>(1e3, 0.0);
    let r = length(q.xy);
    switch id {
        case 1: {
            let b = vec2<f32>(r, q.z - 23.0);
            var d = box2(b, vec2<f32>(32.0, 23.0), 3.2);
            d = max(d, -box2(vec2<f32>(r, q.z - 47.0), vec2<f32>(26.6, 2.0), 1.2));
            m = vec2<f32>(d, select(6.0, 7.0, r < 27.3 && q.z > 42.0));
            m = near(m, chipcap(q, vec2<f32>(33.0, 31.0), 0.785), 25.0);
        }
        case 2: {
            let z = S.x;
            let u = vec2<f32>(r, q.z);
            m = vec2<f32>(box3(q - vec3<f32>(0.0, 0.0, 4.0), vec3<f32>(37.0, 37.0, 1.4), 1.2), 13.0);
            m = near(m, box2(u - vec2<f32>(34.4, 7.5), vec2<f32>(2.6, 7.6), 2.3), 13.0);
            m = near(m, length(u - vec2<f32>(29.6, 12.5 + z * 0.4)) - 4.1, 14.0);
            var d = seg(u, vec2<f32>(26.0, 13.0 + z), vec2<f32>(11.0, 5.0 + z)) - 0.8;
            d = smin(d, length(u - vec2<f32>(0.0, z - 5.5)) - 15.0, 1.2);
            m = near(m, d, 15.0);
            let s = abs(q.xy) - 31.3;
            m = near(m, box2(vec2<f32>(length(s), q.z - 6.0), vec2<f32>(3.9, 1.7), 1.0), 20.0);
        }
        case 3: {
            m = vec2<f32>(box3(q - vec3<f32>(0.0, 0.0, 3.5), vec3<f32>(36.0, 36.0, 3.5), 2.5), 3.0);
            // three plates that stand, three that turn between them
            let zs = q.z - 9.0 - 5.0 * clamp(round((q.z - 9.0) / 5.0), 0.0, 2.0);
            let zr = q.z - 11.5 - 5.0 * clamp(round((q.z - 11.5) / 5.0), 0.0, 2.0);
            let a = S.y;
            let t = vec2<f32>(cos(a), sin(a));
            m = near(m, slab(max(r - 33.0, -q.y + 1.0), zs, 0.95), 20.0);
            m = near(m, slab(max(r - 31.5, dot(q.xy, t)), zr, 0.95), 22.0);
            m = near(m, box2(vec2<f32>(r, q.z - 13.0), vec2<f32>(7.0, 13.5), 1.0), 22.0);
            let s = vec2<f32>(abs(q.x) - 30.0, abs(q.y) - 30.0);
            m = near(m, box2(vec2<f32>(length(s), q.z - 8.0), vec2<f32>(4.3, 4.0), 1.2), 22.0);
        }
        case 4: {
            m = vec2<f32>(box3(q - vec3<f32>(0.0, 0.0, 3.0), vec3<f32>(87.0, 36.0, 3.0), 1.5), 12.0);
            if (q.x < 4.0) {
                let u = q - vec3<f32>(-50.0, 0.0, 24.0);
                let ry = length(u.yz);
                var d = box2(vec2<f32>(u.x, ry), vec2<f32>(31.0, 19.0), 0.6);
                m = near(m, d, 1.0);
                m = near(m, box2(vec2<f32>(u.x, ry), vec2<f32>(18.5, 20.0), 0.8), 8.0);
                let fx = abs(u.x) - 32.0;
                m = near(m, box3(vec3<f32>(fx, u.y, u.z + 1.0), vec3<f32>(1.8, 27.0, 23.0), 1.4), 9.0);
                m = near(m, box2(vec2<f32>(u.x + 34.0, ry), vec2<f32>(3.0, 8.0), 1.0), 13.0);
            } else {
                // two pairs of springs on edge; the card carries the inner ones to and fro
                let sgn = select(-1.0, 1.0, q.y > 0.0);
                let bend = S.z * smoothstep(4.0, 74.0, q.x);
                let y1 = q.y - sgn * 30.5;
                let y2 = q.y - (sgn * 24.5 + bend);
                let lx = abs(q.x - 44.0) - 39.0;
                m = near(m, max(box2(vec2<f32>(y1, q.z - 15.0), vec2<f32>(0.75, 7.0), 0.5), lx), 10.0);
                m = near(m, max(box2(vec2<f32>(y2, q.z - 15.0), vec2<f32>(0.75, 7.0), 0.5), lx), 10.0);
                let c = length(vec2<f32>(q.x - 67.0, q.z - 18.0));
                m = near(m, box2(vec2<f32>(c, y1 + sgn * 1.4), vec2<f32>(3.6, 1.3), 0.6), 11.0);
                m = near(m, box2(vec2<f32>(c, y2 - sgn * 1.2), vec2<f32>(3.6, 1.3), 0.6), 11.0);
                m = near(m, box3(vec3<f32>(q.x - 78.0, q.y - bend, q.z - 17.0), vec3<f32>(3.2, 23.0, 7.0), 1.0), 18.0);
                m = near(m, box3(vec3<f32>(q.x - 12.0, abs(q.y) - 27.5, q.z - 13.0), vec3<f32>(5.0, 6.2, 11.0), 1.2), 9.0);
                m = near(m, box3(vec3<f32>(q.x - 42.0, q.y - bend * 0.5, q.z - 12.0), vec3<f32>(34.0, 5.0, 1.4), 0.8), 13.0);
            }
        }
        case 5: {
            let c = vec2<f32>(r - 27.4, q.z - 13.0);
            let core = box2(c, vec2<f32>(5.0, 8.0), 2.6);
            m = vec2<f32>(core, 2.0);
            let s = atan2(q.y, q.x) / TAU * 24.0 + atan2(c.y, c.x) / TAU;
            let k = round(s);
            let hot = K2.x;
            let puff = 0.9 * exp(-hot * 1.7) * sin(hot * 17.0 - k * 0.9) * step(hot, 5.0);
            let w = length(vec2<f32>(core - 2.7 - puff, (s - k) * TAU / 24.0 * r)) - 2.55;
            let gap = abs(k + 3.0);
            if (gap < 0.6) { m = near(m, max(w, 1.5), 1.0); } else { m = near(m, w, 1.0); }
            // the two ends come down to their pads in the corner
            let u = rot(q.xy, 0.785);
            let e = abs(u.y) - 4.0;
            m = near(m, length(vec2<f32>(e, seg(vec2<f32>(u.x, q.z), vec2<f32>(34.0, 12.0), vec2<f32>(43.0, 1.0)))) - 1.9, 1.0);
            m = near(m, chipcap(q, vec2<f32>(-33.0, 31.5), -0.785), 25.0);
            m = near(m, chipcap(q, vec2<f32>(-33.0, -31.5), 0.785), 25.0);
        }
        case 6: {
            m = vec2<f32>(box2(vec2<f32>(r, q.z - 5.0), vec2<f32>(36.5, 5.0), 2.0), 18.0);
            m = near(m, length(vec2<f32>(r - 32.3, q.z - 10.0)) - 1.7, 22.0);
            m = near(m, box2(vec2<f32>(r, q.z - 28.0), vec2<f32>(29.0, 26.0), 17.0), 17.0);
        }
        case 7: {
            let e = max(abs(q.x), abs(q.y));
            var d = box3(q - vec3<f32>(0.0, 0.0, 6.0), vec3<f32>(37.0, 37.0, 6.0), 1.6);
            d = max(d, -box3(q - vec3<f32>(0.0, 0.0, 13.0), vec3<f32>(29.0, 29.0, 6.0), 1.0));
            d = max(d, -box3(q - vec3<f32>(0.0, 0.0, 9.0), vec3<f32>(21.5, 21.5, 6.0), 1.0));
            m = vec2<f32>(d, 3.0);
            m = near(m, box3(q - vec3<f32>(0.0, 0.0, 4.5), vec3<f32>(18.0, 18.0, 2.0), 0.3), 5.0);
            // the seal's gold frame on the step
            m = near(m, max(box2(vec2<f32>(e - 32.6, q.z - 12.0), vec2<f32>(1.9, 0.7), 0.4), -100.0), 4.0);
            // nine bond wires a side, fanned from the die to the step
            let v = select(q.x * sign(q.y), q.y * sign(q.x), abs(q.x) > abs(q.y));
            let s = v / max(e, 1.0) * 4.6;
            let k = clamp(round(s), -4.0, 4.0);
            let x = clamp((e - 16.6) / 9.4, 0.0, 1.0);
            let h = 6.8 + 0.6 * x + 22.0 * x * (1.0 - x) * (1.15 - 0.5 * x);
            let sl = (22.0 * (1.0 - 2.0 * x)) / 9.4;
            let w = length(vec3<f32>((q.z - h) / sqrt(1.0 + sl * sl), (s - k) / 4.6 * e, e - 16.6 - 9.4 * x)) - 0.85;
            m = near(m, w, 4.0);
        }
        case 8: {
            let hop = 0.0;
            var d = box3(q - vec3<f32>(0.0, 0.0, 12.5), vec3<f32>(85.0, 19.5, 6.0), 1.3);
            d = max(d, -(length(q.xy - vec2<f32>(-86.0, 0.0)) - 6.0));
            d = max(d, -box2(vec2<f32>(abs(q.y) - 19.8, q.z - 11.5), vec2<f32>(0.7, 0.5), 0.1));
            m = vec2<f32>(d, 3.0);
            m = near(m, box3(vec3<f32>(q.x, q.y, q.z - 18.6), vec3<f32>(20.0, 13.0, 0.9), 0.5), 4.0);
            let k = clamp(round((q.x - 5.0) / 10.0), -8.0, 7.0);
            let x = abs(q.x - 5.0 - 10.0 * k);
            let y = abs(q.y);
            let top = box3(vec3<f32>(x, y - 23.5, q.z - 11.5), vec3<f32>(2.9, 6.0, 0.8), 0.5);
            let leg = box3(vec3<f32>(x, y - 28.8, q.z - 5.5), vec3<f32>(mix(1.5, 2.9, smoothstep(5.0, 6.5, q.z)), 0.8, 6.6), 0.5);
            m = near(m, smin(top, leg, 1.2), 4.0);
            m = near(m, max(length(vec2<f32>(x, y - 29.0)) - 4.4 + min(q.z, 4.0) * 0.8, q.z - 4.0) * 0.75, 24.0);
        }
        case 9: {
            let y = q.y;
            let fr = smoothstep(80.0, 58.0, abs(y));
            let since = K3.x;
            let run = exp(-pow((y + 95.0 - since * 170.0) / 17.0, 2.0)) * 9.0 * exp(-since * 0.5) + 5.0 * exp(-since * 1.6) * sin(since * 13.0 - y * 0.06);
            let h = 7.0 + fr * (6.0 + 3.2 * sin(y * 0.075 + S.w) + run);
            m = vec2<f32>(box3(vec3<f32>(q.x, y, (q.z - h) * 0.8), vec3<f32>(27.0, 82.0, 0.55), 0.3), 16.0);
            let c = abs(y) - 79.0;
            m = near(m, box3(vec3<f32>(q.x, c, q.z - 6.0), vec3<f32>(34.0, 6.5, 6.0), 1.0), 9.0);
            let k = clamp(round(q.x / 6.0), -4.0, 4.0);
            m = near(m, box3(vec3<f32>(q.x - k * 6.0, c + 5.0, q.z - 12.0), vec3<f32>(1.5, 4.5, 0.8), 0.4), 4.0);
            m = near(m, box3(vec3<f32>(abs(q.x) - 34.0, c, q.z - 4.0), vec3<f32>(2.6, 4.0, 4.0), 0.8), 24.0);
        }
        case 10: {
            m = vec2<f32>(box3(q - vec3<f32>(0.0, 0.0, 3.0), vec3<f32>(37.0, 37.0, 3.0), 1.0), 19.0);
            let sway = 1.6 * exp(-K3.y * 1.5) * sin(K3.y * 30.0 - q.y * 0.05) * smoothstep(5.0, 24.0, q.z) * step(K3.y, 5.0);
            let u = rot(q.xy, 0.70);
            let a = abs(u.x);
            let fl = smin(length(u) - 23.0, length(vec2<f32>(a - 33.0, u.y)) - 7.5, 16.0);
            let k = clamp(round((q.x - sway) / 8.0), -4.0, 4.0);
            var d = box3(vec3<f32>(q.x - sway - k * 8.0 - sign(k) * 0.0, q.y, q.z - 13.0), vec3<f32>(1.4, 36.5, 11.5), 0.8);
            d = max(d, -(fl - 1.6));
            m = near(m, d, 19.0);
            m = near(m, slab(fl + 1.1, q.z - 15.0, 1.0) - 1.1, 20.0);
            let cap = length(u);
            m = near(m, smin(box2(vec2<f32>(cap, q.z - 24.0), vec2<f32>(17.5, 9.5), 3.5), box2(vec2<f32>(cap, q.z - 18.0), vec2<f32>(20.0, 1.0), 0.8), 1.2), 13.0);
            m = near(m, box2(vec2<f32>(length(vec2<f32>(a - 33.0, u.y)), q.z - 18.5), vec2<f32>(5.0, 2.4), 1.4), 20.0);
        }
        case 11: {
            let u = vec2<f32>(r, q.z);
            m = vec2<f32>(box2(u - vec2<f32>(0.0, 2.0), vec2<f32>(37.0, 2.0), 1.0), 13.0);
            m = near(m, box2(u - vec2<f32>(34.8, 6.0), vec2<f32>(2.2, 6.8), 2.0), 20.0);
            let b = K3.z;
            let ring = 0.8 * exp(-b * 1.3) * sin(b * 26.0) * cos(r * 0.32) * step(b, 5.0);
            m = near(m, box2(u - vec2<f32>(0.0, 15.0 + ring), vec2<f32>(28.5, 1.3), 0.9), 21.0);
            let g = rot(q.xy, 0.55);
            m = near(m, box3(vec3<f32>(abs(g.x) - 30.0, g.y, q.z - 11.0), vec3<f32>(2.4, 4.6, 8.0), 0.9), 10.0);
            m = near(m, chipcap(q, vec2<f32>(33.5, -32.0), -0.785), 25.0);
        }
        case 12: {
            // two resistors in the strips, a lamp in the corner, the middle bare board
            let a = vec3<f32>(q.x + 3.0, q.y + 30.0, q.z - 6.0);
            let b = vec3<f32>(q.y - 6.0, q.x - 31.0, q.z - 6.0);
            let e = select(a, b, abs(b.y) < abs(a.y));
            let bulge = 4.6 + 1.1 * smoothstep(9.0, 11.5, abs(e.x));
            m = vec2<f32>((box2(vec2<f32>(e.x, length(e.yz)), vec2<f32>(16.0, bulge), 2.6)) * 0.9, 23.0);
            let zl = 6.0 - 6.0 * smoothstep(21.0, 26.0, abs(e.x));
            m = near(m, max(length(vec2<f32>(e.y, (e.z + 6.0 - zl) * 0.75)) - 0.9, abs(e.x) - 25.5) * 0.9, 24.0);
            m = near(m, box2(vec2<f32>(length(q.xy - vec2<f32>(-29.0, 24.0)), q.z - 4.0), vec2<f32>(6.0, 7.0), 5.0), 26.0);
        }
        default: {}
    }
    return m;
}
fn map(p: vec3<f32>) -> vec2<f32> {
    let c = cell_of(p.xy);
    let l = p.xy - 240.0 - (c - 2.0) * P;
    let id = part_of(c);
    let e = P * 0.5 - abs(l);
    var z = p.z;
    if (id == idNow) { z -= wave; }
    var m = part(id, vec3<f32>(l - shift(c, id), z), 0.0);
    if (wave > 0.0) { m.x = m.x * 0.95; }
    m = near(m, p.z, 0.0);
    let far = min(e.x, e.y) + 5.0;
    if (far < m.x) { return vec2<f32>(far, -1.0); }
    return m;
}

// --- light
fn window(s: vec2<f32>, a: vec2<f32>, b: vec2<f32>, w: f32) -> f32 {
    let u = smoothstep(a - w, a + w, s) * (1.0 - smoothstep(b - w, b + w, s));
    return u.x * u.y;
}
// the room as a metal sees it: a dim warm ceiling, a cool window to the right, a lit wall far to the left
fn room(r: vec3<f32>, rough: f32) -> vec3<f32> {
    let u = clamp(r.z, -0.2, 1.0);
    var c = mix(vec3<f32>(0.030, 0.024, 0.022), vec3<f32>(0.115, 0.095, 0.080), smoothstep(-0.2, 0.9, u));
    let s = r.xy / max(r.z, 0.08);
    let w = 0.10 + rough * 1.3;
    c += vec3<f32>(0.42, 0.62, 0.95) * window(s, vec2<f32>(0.75, -1.7), vec2<f32>(2.6, 0.7), w) * step(0.0, r.z) * leaf * mix(1.0, 0.45 + 1.1 * vnoise(s * 2.6 + vec2<f32>(1.3 * osc(7.0, 0.0), 1.1 * osc(9.0, 0.3)) + 9.0), 1.0 - rough);
    c += vec3<f32>(1.0, 0.62, 0.34) * window(s, vec2<f32>(-4.5, -3.0), vec2<f32>(-1.5, 2.0), w) * step(0.0, r.z) * 0.55;
    return c;
}
struct Mat { a: vec3<f32>, m: f32, r: f32, e: vec3<f32>, n: vec3<f32>, s: f32 }

// octagon round a cell's middle: the traces run at right angles and cut the corners
fn oct(p: vec2<f32>) -> f32 { let a = abs(p); return max(max(a.x, a.y), (a.x + a.y) * 0.7071); }

fn press_front(w: vec2<f32>) -> f32 {
    var e = 0.0;
    for (var k = 0; k < 4; k++) {
        let a = f.aux[k];
        let t = f.time - a.z;
        if (a.w > 0.5 && t > 0.0 && t < 3.0) {
            let x = length(w - world(a.xy)) - t * 150.0;
            e = max(e, exp(-x * x / 260.0) * (1.0 - smoothstep(0.5, 1.5, t)) + 0.35 * exp(min(x, 0.0) / 60.0) * step(x, 0.0) * (1.0 - smoothstep(0.4, 1.7, t)));
        }
    }
    return e;
}

fn board(p: vec2<f32>, l: vec2<f32>, c: vec2<f32>, id: i32) -> Mat {
    var o: Mat;
    o.n = vec3<f32>(0.0, 0.0, 1.0);
    o.a = vec3<f32>(0.0042, 0.0150, 0.0185);
    o.m = 0.0; o.r = 0.40; o.s = 0.40; o.e = vec3<f32>(0.0);
    let hc = hash(c * 3.7 + 1.3);
    var u = l;
    if (id == BANDS) { u = l - vec2<f32>(46.0, 48.0); }
    let k = oct(u);
    let g = k / 4.3;
    let line = floor(g);
    let x = (fract(g) - 0.5) * 4.3;
    let h1 = hash(c * 7.3 + vec2<f32>(line, 3.0));
    let side = normalize(vec2<f32>(select(-1.0, 1.0, hc > 0.5), select(-1.0, 1.0, fract(hc * 7.0) > 0.5)));
    let along = dot(u, side) + 9.0 * h1;
    var here = select(line >= 9.0 && line < 12.0 && along > 0.0, line >= 7.0 && line < 15.0, id == BANDS);
    // the lacquer is never quite even; a hairline of light where the copper pour ends
    o.a *= 0.8 + 0.4 * vnoise(p * 0.045);
    if (!here && oct(l) > 38.0) { o.a *= 1.35; }
    if (here) {
        let w = clamp(1.5 - abs(x), 0.0, 1.0);
        o.a = mix(o.a, vec3<f32>(0.020, 0.074, 0.066), w);
        let grad = normalize(select(vec2<f32>(sign(u.x), sign(u.y)), select(vec2<f32>(0.0, sign(u.y)), vec2<f32>(sign(u.x), 0.0), abs(u.x) > abs(u.y)), max(abs(u.x), abs(u.y)) > k - 0.01));
        o.n = normalize(vec3<f32>(grad * sign(x) * exp(-pow((abs(x) - 1.3) / 0.5, 2.0)) * 0.5, 1.0));
        // what runs in them
        let a = atan2(u.y, u.x) / TAU;
        let run = fract(a * 2.0 * select(-1.0, 1.0, h1 > 0.5) + ph(2.0 + 1.5 * floor(h1 * 3.0)) + h1 * 7.0);
        let head = exp(-run * 8.0) * smoothstep(0.0, 0.012, run);
        let tint = select(vec3<f32>(1.0, 0.42, 0.10), vec3<f32>(0.14, 0.80, 0.62), h1 > 0.85);
        o.e += tint * w * head * 0.70;
        o.e += vec3<f32>(1.0, 0.48, 0.13) * w * press_front(p) * 1.6;
    }
    if (id == BANDS) { o.e += vec3<f32>(1.0, 0.36, 0.06) * (0.35 + 0.9 * (0.55 + 0.45 * osc(5.0, 0.0)) + 7.0 * exp(-K3.w * 1.4)) * 0.10 * exp(-length(l - vec2<f32>(-29.0, 24.0)) / 11.0); }
    // vias: gold, a dark hole
    var dv = length(vec2<f32>(abs(l.x) - 36.5, abs(l.y) - 36.0));
    if (hash(c * 5.1 + sign(l)) > 0.55) { dv = 99.0; }
    if (id == BANDS) { dv = min(length(l - vec2<f32>(-31.0, -11.0)), min(length(l - vec2<f32>(-22.0, 0.0)), length(l - vec2<f32>(-31.0, 8.0)))); }
    let ring = clamp(3.7 - dv, 0.0, 1.0);
    if (ring > 0.0) {
        o.a = mix(o.a, vec3<f32>(1.0, 0.66, 0.28), ring);
        o.m = ring; o.r = 0.34; o.s = 1.0; o.e *= 1.0 - ring;
        if (dv < 1.7) { o.a = vec3<f32>(0.01); o.m = 0.0; o.s = 0.2; }
    }
    return o;
}

// turned metal throws the lamp back as a fan of two rays; it wanders with the lamp
fn fan(q: vec2<f32>, o: f32) -> f32 {
    let a = atan2(q.y, q.x) - 0.9 * osc(5.3, o) - 0.5 * osc(8.9, o);
    let c = 0.5 + 0.5 * cos(2.0 * a);
    return 0.55 + 1.0 * c * c * c;
}

fn surface(id: i32, mt: f32, p: vec3<f32>, q: vec3<f32>, n0: vec3<f32>, rd: vec3<f32>) -> Mat {
    var o: Mat;
    o.n = n0; o.s = 1.0; o.m = 0.0; o.r = 0.4; o.e = vec3<f32>(0.0); o.a = vec3<f32>(0.03);
    let r = length(q.xy);
    let er = q.xy / max(r, 0.01);
    switch i32(mt + 0.5) {
        case 1: {
            o.a = vec3<f32>(0.98, 0.42, 0.20); o.m = 1.0; o.r = 0.26;
            if (id == RELAY) {
                let x = fract(q.x / 2.6) - 0.5;
                o.n = normalize(n0 + vec3<f32>(x * 1.7, 0.0, 0.0));
                o.a *= 1.0 - 1.3 * max(abs(x) - 0.32, 0.0) / 0.18 * 0.6;
                let t = K1.w;
                o.e = vec3<f32>(1.0, 0.26, 0.05) * (exp(-pow((abs(q.x + 50.0) - 30.0 + t * 14.0) / 5.0, 2.0)) * 1.1 + 0.30) * exp(-t * 1.5) * step(t, 5.0);
            } else {
                // a press heats the turns one after the other
                let t = K2.x;
                let a = fract(atan2(q.y, q.x) / TAU - t * 1.1);
                o.e = vec3<f32>(1.0, 0.24, 0.04) * (1.5 * exp(-(1.0 - a) * 6.0) * exp(-t * 0.9) + 0.35 * exp(-t * 1.1)) * step(t, 6.0);
            }
        }
        case 2: { o.a = vec3<f32>(0.020, 0.024, 0.026); o.r = 0.55; }
        case 3: {
            o.a = vec3<f32>(0.036, 0.028, 0.040); o.r = 0.46;
            if (id == TUNER) { o.a = vec3<f32>(0.050, 0.022, 0.014); o.r = 0.2; }
            if (id == CHIP && q.z < 10.0) {
                // gold fingers on the step
                let e = max(abs(q.x), abs(q.y));
                let v = min(abs(q.x), abs(q.y));
                let s = v / max(e, 1.0) * 4.6;
                let w = clamp(1.6 - abs(s - round(s)) / 4.6 * e, 0.0, 1.0) * step(22.3, e) * step(e, 28.2) * step(round(s), 4.5) * step(5.0, q.z);
                o.a = mix(o.a, vec3<f32>(1.0, 0.68, 0.28), w); o.m = w; o.r = mix(o.r, 0.3, w);
            }
        }
        case 4: { o.a = vec3<f32>(1.0, 0.70, 0.30); o.m = 1.0; o.r = 0.24;
            if (id == CHIP) {
                let t = K2.z;
                o.e = vec3<f32>(1.0, 0.55, 0.16) * exp(-pow((max(abs(q.x), abs(q.y)) - 12.0 - t * 26.0) / 5.0, 2.0)) * step(t, 3.0) * 1.6;
            }
            if (id == DIP) {
                if (q.z > 17.0) { o.a = vec3<f32>(0.55, 0.36, 0.17); o.r = 0.4; }
                // the press counts along the legs
                let t = K2.w;
                let k = floor(q.x / 10.0);
                let on = step(0.5, hash(vec2<f32>(k + select(0.0, 40.0, q.y > 0.0), floor(t * 9.0))));
                let walk = abs(fract(ph(7.0) * sign(q.y) - (q.x + 90.0) / 180.0) - 0.5) * 180.0;
                o.e = vec3<f32>(1.0, 0.50, 0.14) * (on * exp(-t * 1.3) * step(t, 3.5) * 1.2 + 0.40 * exp(-walk * walk / 200.0)) * step(q.z, 17.0);
            }
        }
        case 5: {
            // the die: blocks of memory and logic, colours that hang on the angle of the light
            let g = q.xy / 18.0;
            let b = floor(g * vec2<f32>(3.0, 2.0) + vec2<f32>(0.4, 0.0));
            let u = fract(g * vec2<f32>(3.0, 2.0) + vec2<f32>(0.4, 0.0));
            let hb = hash(b + 11.0);
            let fine = 0.5 + 0.5 * sin(q.x * select(1.2, 0.0, hb > 0.5) + q.y * select(0.0, 1.2, hb > 0.5));
            let lane = clamp(min(min(u.x, 1.0 - u.x) * 6.0, min(u.y, 1.0 - u.y) * 9.0) * 1.5, 0.0, 1.0);
            let hue = 0.55 + 0.35 * hb + (q.x - q.y) * 0.008 + 0.0006 * (lamp.x - lamp.y);
            let c = 0.5 + 0.5 * cos(TAU * (vec3<f32>(0.0, 0.33, 0.67) + hue));
            o.a = vec3<f32>(0.02);
            o.r = 0.25;
            let t = K2.z;
            let hit = exp(-t * 1.3) * step(t, 4.0);
            o.e = c * c * mix(0.012, 0.055, lane) * (0.75 + 0.25 * fine) * (1.0 + 8.0 * hit * smoothstep(0.0, 0.15, t));
        }
        case 6: {
            o.a = vec3<f32>(0.010, 0.016, 0.040); o.r = 0.26;
            let a = atan2(q.y, q.x);
            if (abs(a - 1.15) < 0.30) {
                o.a = vec3<f32>(0.42, 0.42, 0.44);
                if (abs(a - 1.15) < 0.17 && abs(fract(q.z / 13.0) - 0.5) < 0.09) { o.a = vec3<f32>(0.01, 0.016, 0.04); }
            }
        }
        case 7: {
            // spun aluminium with the score it may open along
            o.a = vec3<f32>(0.34, 0.35, 0.38); o.m = 1.0; o.r = 0.48;
            if (r > 25.0) { o.a *= 1.8 * fan(q.xy, 0.15); }
            let c = rot(q.xy, 0.5);
            let k = min(abs(c.x), min(abs(c.y - 0.6 * abs(c.x) * step(0.0, c.x)), 9.0));
            let cut = clamp(1.4 - k, 0.0, 1.0) * step(r, 22.0);
            o.a *= 1.0 - 0.75 * cut;
            o.n = normalize(n0 + vec3<f32>(er * (vnoise(vec2<f32>(r * 1.6, 3.0)) - 0.5) * 0.16, 0.0));
            // it gives its charge back: a ring of light runs in from the rim, along the score it goes last
            let t = K1.x;
            let go = r - 28.0 + t * 34.0;
            o.e = vec3<f32>(0.55, 0.75, 1.0) * step(t, 4.0) * (1.1 * exp(-go * go / 14.0) * exp(-t * 0.8) + cut * 1.6 * exp(-t * 1.6) * smoothstep(0.3, 0.7, t));
        }
        case 8: { o.a = vec3<f32>(0.030, 0.034, 0.022); o.r = 0.36; o.n = normalize(n0 + vec3<f32>(0.10 * sin(q.x * 0.9), 0.0, 0.0)); }
        case 9: { o.a = vec3<f32>(0.018, 0.018, 0.020); o.r = 0.38; }
        case 10: { o.a = vec3<f32>(0.95, 0.60, 0.30); o.m = 1.0; o.r = 0.28; }
        case 11: { o.a = vec3<f32>(0.92, 0.90, 0.86); o.m = 1.0; o.r = 0.22; }
        case 12: { o.a = vec3<f32>(0.036, 0.012, 0.007); o.r = 0.50; o.s = 0.45; }
        case 13: { o.a = vec3<f32>(0.30, 0.31, 0.33); o.m = 1.0; o.r = 0.36;
            if (id == RELAY) { o.a *= 0.36; o.r = 0.46; }
            if (id == QUARTZ) { o.a *= 0.6; }
            if (id == CONE && q.z > 6.5) { o.a *= 1.25 * fan(q.xy, 0.6); }
            if (id == POWER) { o.n = normalize(n0 + vec3<f32>(er * (vnoise(vec2<f32>(r * 1.4, 8.0)) - 0.5) * 0.10, 0.0)); } }
        case 14: { o.a = vec3<f32>(0.014); o.r = 0.30; }
        case 15: {
            o.a = vec3<f32>(0.034, 0.031, 0.030); o.r = 0.62;
            let fib = vnoise(vec2<f32>(atan2(q.y, q.x) * 26.0, r * 0.35));
            o.a *= 0.6 + 0.8 * fib;
            o.n = normalize(n0 + vec3<f32>(er * 0.22 * sin(r * 1.55) * step(12.5, r), 0.0));
        }
        case 16: {
            // copper lines under amber film
            let x = abs(fract(q.x / 6.0 + 0.5) - 0.5) * 6.0;
            let w = clamp(2.2 - x, 0.0, 1.0) * step(abs(q.x), 26.5);
            o.a = mix(vec3<f32>(0.032, 0.010, 0.004), vec3<f32>(0.135, 0.044, 0.013), w);
            o.m = 0.35 * w; o.r = 0.24;
            let t = K3.x;
            let k = round(q.x / 6.0);
            o.e = vec3<f32>(1.0, 0.45, 0.10) * w * exp(-pow((q.y + 95.0 - t * 170.0 + abs(k) * 6.0) / 12.0, 2.0)) * step(t, 2.5) * 0.9;
            let idle = fract(ph(5.0) + hash(vec2<f32>(k, 5.0)) - q.y / 420.0);
            o.e += vec3<f32>(1.0, 0.50, 0.14) * w * exp(-idle * 26.0) * 0.16;
        }
        case 18: { o.a = vec3<f32>(0.27, 0.225, 0.17); o.r = 0.36; o.s = 0.7; }
        case 19: { o.a = vec3<f32>(0.016, 0.016, 0.019); o.r = 0.34;
            let g = q.y + 26.0 * osc(4.1, 0.0) + 9.0 * sin(q.x * 0.10 + TAU * ph(5.3));
            o.e = vec3<f32>(0.26, 0.20, 0.15) * exp(-g * g / 90.0) * smoothstep(19.0, 24.0, q.z) * 0.8;
            // the fins take the heat, red from the root, and let it go
            let t = K3.y;
            o.e += vec3<f32>(1.0, 0.13, 0.02) * step(t, 5.0) * exp(-t * 0.9) * smoothstep(0.0, 0.25, t) * (0.10 + 0.9 * smoothstep(26.0, 7.0, q.z)) * exp(-r * r / 1100.0) * 1.7; }
        case 20: { o.a = vec3<f32>(0.60, 0.59, 0.56); o.m = 1.0; o.r = 0.28;
            if (id == TUNER || id == QUARTZ) { o.a *= fan(q.xy, 0.3); }
            if (id == CONE || id == POWER) {
                // a slot in each screw
                var s = abs(q.xy) - 31.3;
                if (id == POWER) { let u = rot(q.xy, 0.70); s = vec2<f32>(abs(u.x) - 33.0, u.y); }
                let v = rot(s, 0.6 + 1.3 * sign(q.x));
                if (length(s) < 3.6 && abs(v.x) < 0.8 && n0.z > 0.8) { o.a = vec3<f32>(0.02); o.m = 0.0; }
            }
        }
        case 21: {
            // clear quartz, its gold electrode, a tab each way
            let g = rot(q.xy, 0.55);
            let e = min(r - 17.0, max(abs(g.y) - 2.6, -(r - 16.0)));
            let w = clamp(0.5 - e, 0.0, 1.0);
            o.a = mix(vec3<f32>(0.026, 0.034, 0.040), vec3<f32>(0.46, 0.29, 0.12), w);
            o.m = w; o.r = mix(0.10, 0.34, w);
            let t = K3.z;
            let ring = exp(-t * 1.2) * step(t, 5.0);
            o.n = normalize(n0 + vec3<f32>(er * 0.35 * ring * sin(r * 0.9 - t * 24.0), 0.0));
            o.e = vec3<f32>(0.35, 0.75, 1.0) * (0.05 * (1.0 - w) * smoothstep(21.0, 28.0, r) * (1.0 + 1.0 * sin(atan2(q.y, q.x) * 2.0 + TAU * ph(4.0))) + 0.6 * ring * (1.0 - w) * pow(0.5 + 0.5 * sin(r * 0.9 - t * 24.0), 4.0));
        }
        case 22: { o.a = vec3<f32>(0.78, 0.52, 0.24); o.m = 1.0; o.r = 0.34;
            if (id == TUNER) { o.a *= fan(rot(q.xy, -S.y), 0.0); }
            if (id == TUNER && q.z > 25.5 && abs(rot(q.xy, S.y).x) < 1.2) { o.a *= 0.05; }
            if (id == TUBE) { o.r = 0.25; } }
        case 23: {
            let a = vec3<f32>(q.x + 3.0, q.y + 30.0, 0.0);
            let b = vec3<f32>(q.y - 6.0, q.x - 31.0, 0.0);
            let second = abs(b.y) < abs(a.y);
            let x = select(a.x, b.x, second);
            o.a = vec3<f32>(0.44, 0.29, 0.16); o.r = 0.30;
            if (abs(x + 11.5) < 1.6) { o.a = select(vec3<f32>(0.50, 0.03, 0.02), vec3<f32>(0.55, 0.36, 0.03), second); }
            if (abs(x + 5.5) < 1.5) { o.a = select(vec3<f32>(0.10, 0.02, 0.22), vec3<f32>(0.12, 0.02, 0.20), second); }
            if (abs(x) < 1.5) { o.a = select(vec3<f32>(0.60, 0.13, 0.01), vec3<f32>(0.42, 0.02, 0.02), second); }
            if (abs(x - 11.5) < 1.5) { o.a = vec3<f32>(0.85, 0.55, 0.20); o.m = 0.8; }
        }
        case 24: { o.a = vec3<f32>(0.50, 0.50, 0.52); o.m = 1.0; o.r = 0.40;
            if (id == DIP) { o.a = vec3<f32>(0.20, 0.17, 0.13); o.r = 0.55; } }
        case 25: {
            // ends of tin, a tan body
            var at = vec2<f32>(33.0, 31.0); var a = 0.785;
            if (id == RING) { at = vec2<f32>(-33.0, sign(q.y) * 31.5); a = -0.785 * sign(q.y); }
            if (id == QUARTZ) { at = vec2<f32>(33.5, -32.0); a = -0.785; }
            let x = abs(rot(q.xy - at, a).x);
            if (x > 3.0) { o.a = vec3<f32>(0.70, 0.69, 0.67); o.m = 1.0; o.r = 0.3; } else { o.a = vec3<f32>(0.20, 0.12, 0.065); }
        }
        case 26: {
            let b = 0.55 + 0.45 * osc(5.0, 0.0);
            let d = length(q.xy - vec2<f32>(-29.0, 24.0));
            o.a = vec3<f32>(0.20, 0.05, 0.01); o.r = 0.15;
            o.e = vec3<f32>(1.0, 0.36, 0.05) * (0.25 + b + 3.0 * exp(-K3.w * 1.4)) * mix(1.3, 0.35, smoothstep(0.0, 6.0, d));
        }
        default: {}
    }
    return o;
}

// what stands in the bulb: a mirror of getter in its crown, the mica, the glowing works below
fn bulb(q: vec3<f32>, n: vec3<f32>, rd: vec3<f32>) -> vec3<f32> {
    let rr = normalize(rd + n * 0.12);
    let a = q.xy + rr.xy / -rr.z * (q.z - 36.0);
    let b = q.xy + rr.xy / -rr.z * (q.z - 18.0);
    let ra = length(a); let rb = length(b);
    var c = vec3<f32>(0.010, 0.006, 0.005);
    // the works: four plates round the cathode, light in the gaps
    let u = abs(rot(b, 0.35));
    let gap = min(u.x, u.y);
    let fire = tubeGlow * (2.6 * exp(-gap * 0.45) + 2.6 * exp(-abs(rb - 24.0) * 0.36) * (0.22 + 0.78 * smoothstep(-0.35, 0.45, cos(atan2(b.y, b.x) * 8.0))));
    c += vec3<f32>(1.0, 0.30, 0.045) * fire * (1.0 - smoothstep(26.5, 30.0, rb));
    // mica: a toothed disc that hides the middle
    let teeth = 20.0 + 1.3 * smoothstep(-0.2, 0.2, sin(atan2(a.y, a.x) * 14.0));
    let mica = clamp(teeth - ra + 0.5, 0.0, 1.0);
    c = mix(c, vec3<f32>(0.050, 0.030, 0.020) + vec3<f32>(1.0, 0.32, 0.06) * tubeGlow * 0.22 * smoothstep(11.0, 20.5, ra), mica * 0.94);
    // four posts through the mica
    let po = length(abs(rot(a, 0.35)) - 12.5);
    c = mix(c, vec3<f32>(0.30, 0.20, 0.13), clamp(2.2 - po, 0.0, 1.0) * 0.6);
    return c;
}

fn ray(w: vec2<f32>) -> vec3<f32> {
    let v = vec3<f32>((w - 240.0) / 900.0 - vec2<f32>(0.0, TILT), -1.0);
    let rd = normalize(v);
    let id0 = idNow;
    var top = 26.0;
    if (id0 == CAN || id0 == TUBE || id0 == RELAY) { top = 56.0; }
    if (id0 == POWER || id0 == TUNER) { top = 36.0; }
    top += wave;
    let ro = vec3<f32>(w + v.xy * (ZF - top), top);
    var t = 0.0;
    var p = ro;
    var phase = 0;
    var hit = vec3<f32>(0.0);
    var mt = 0.0;
    var n = vec3<f32>(0.0);
    var edge = 0.0;
    var ao = 0.0;
    var sh = 1.0;
    var st = 1.5;
    var ld = vec3<f32>(0.0, 0.0, 1.0);
    // 0 the march, 1-4 the normal, 5-6 occlusion, 7 the lamp's shadow
    for (var i = 0; i < 96; i++) {
        let m = map(p);
        if (phase == 0) {
            if (m.x < 0.07 || i > 58) {
                hit = p; mt = max(m.y, 0.0); phase = 1;
                p = hit + vec3<f32>(EP, -EP, -EP);
            } else { t += m.x * 0.86; p = ro + rd * t; }
        } else if (phase < 5) {
            let e = vec3<f32>(select(-1.0, 1.0, phase == 1 || phase == 4), select(-1.0, 1.0, phase == 3 || phase == 4), select(-1.0, 1.0, phase == 2 || phase == 4));
            n += e * m.x;
            phase += 1;
            if (phase == 2) { p = hit + vec3<f32>(-EP, -EP, EP); }
            else if (phase == 3) { p = hit + vec3<f32>(-EP, EP, -EP); }
            else if (phase == 4) { p = hit + vec3<f32>(EP, EP, EP); }
            else { edge = clamp(1.0 - length(n) / (4.0 * EP), 0.0, 1.0); n = normalize(n + vec3<f32>(0.0, 0.0, 1e-5)); p = hit + n * 2.5; }
        } else if (phase == 5) { ao += clamp(m.x / 2.5, 0.0, 1.0) * 0.5; p = hit + n * 8.0; phase = 6; }
        else if (phase == 6) {
            ao += clamp(m.x / 8.0, 0.0, 1.0) * 0.5; phase = 7;
            ld = normalize(lamp - hit);
            if (dot(ld, n) <= 0.0) { sh = 0.0; break; }
            p = hit + n * 0.4 + ld * st;
        } else {
            if (m.y > -0.5) { sh = min(sh, 9.0 * m.x / st + 0.05); }
            st += clamp(m.x, 0.9, 9.0);
            p = hit + n * 0.4 + ld * st;
            if (sh < 0.06 || p.z > 56.0) { break; }
        }
    }
    sh = clamp((sh - 0.05) / 0.95, 0.0, 1.0);
    sh = sh * sh * (3.0 - 2.0 * sh);

    let c = cell_of(hit.xy);
    let l = hit.xy - 240.0 - (c - 2.0) * P;
    let id = part_of(c);
    var q = vec3<f32>(l - shift(c, id), hit.z);
    if (mt > 0.5) { q.z -= wave; }
    var o: Mat;
    if (mt < 0.5) { o = board(hit.xy, l, c, id); } else { o = surface(id, mt, hit, q, n, rd); }
    o.r = min(o.r + 1.3 * edge, 0.8);
    let vv = -rd;
    let nv = clamp(dot(o.n, vv), 0.0, 1.0);
    let f0 = mix(vec3<f32>(0.04), o.a, o.m);
    let fr = f0 + (max(vec3<f32>(1.0 - o.r), f0) - f0) * pow(1.0 - nv, 5.0);
    let dif = o.a * (1.0 - o.m);
    // the lamp
    let far = length(lamp - hit);
    let lit = vec3<f32>(1.0, 0.72, 0.44) * 2.3 * 52000.0 / (far * far) * sh;
    var col0 = vec3<f32>(0.0);
    let nl = clamp(dot(o.n, ld), 0.0, 1.0);
    let hv = normalize(ld + vv);
    let nh = clamp(dot(o.n, hv), 0.0, 1.0);
    let al = o.r * o.r + 0.035;
    let dd = nh * nh * (al * al - 1.0) + 1.0;
    let spec = min(al * al / (dd * dd * 4.0 * (0.25 + 0.75 * max(nl, nv))), mix(4.5, 14.0, o.m));
    if (id == idNow) { col0 = vec3<f32>(1.0, 0.72, 0.42) * shown * (dif * 1.3 + fr * 0.5) * (0.35 + 0.65 * clamp(dot(o.n, vv), 0.0, 1.0)); }
    var col = col0 + lit * nl * (dif + fr * spec * o.s);
    // the room
    let rf = reflect(rd, o.n);
    let occ = mix(0.25, 1.0, ao);
    col += (dif * mix(vec3<f32>(0.10, 0.12, 0.17), vec3<f32>(0.30, 0.30, 0.34), 0.5 + 0.5 * o.n.z) + fr * room(rf, o.r) * o.s * 1.35) * occ;
    // the tube's own light on what stands round it
    if (id != TUBE || mt < 17.5 && mt > 18.5 || mt == 18.0 || mt == 22.0 || mt < 0.5) {
        let tl = tubeAt - hit;
        let td = dot(tl, tl);
        let tn = tl / sqrt(td);
        let th = clamp(dot(o.n, normalize(tn + vv)), 0.0, 1.0);
        col += vec3<f32>(1.0, 0.33, 0.07) * tubeGlow * 2100.0 / (td + 420.0) * (dif * clamp(dot(o.n, tn) * 0.7 + 0.3, 0.0, 1.0) + fr * pow(th, 24.0) * 2.2) * occ;
    }
    if (spark.w > 0.01) {
        let sl = spark.xyz - hit;
        let sd = dot(sl, sl);
        let sn = sl / sqrt(sd);
        col += vec3<f32>(0.45, 0.68, 1.0) * spark.w * (2600.0 / (sd + 60.0) * (dif + 0.02) * clamp(dot(o.n, sn) * 0.7 + 0.3, 0.0, 1.0) + fr * pow(clamp(dot(o.n, normalize(sn + vv)), 0.0, 1.0), 40.0) * 2500.0 / (sd + 900.0)) * occ;
        let sx = length(w + v.xy * (ZF - spark.z) - spark.xy);
        col += vec3<f32>(0.62, 0.80, 1.0) * spark.w * (3.5 * exp(-sx * sx / 9.0) + 0.30 * exp(-sx / 9.0));
    }
    col += o.e;
    if (mt > 16.5 && mt < 17.5) {
        // glass: what is in it, and the room on its skin
        let fg = 0.04 + 0.96 * pow(1.0 - nv, 4.0);
        let crown = smoothstep(17.0, 10.0, length(q.xy));
        let inside = bulb(q, n, rd);
        let mirror = vec3<f32>(0.16, 0.14, 0.13) * room(rf, 0.25) * 1.2 + vec3<f32>(0.016, 0.012, 0.011);
        col = mix(inside, mirror, crown * 0.93) * (1.0 - fg * 0.6) + room(rf, 0.03) * (fg * 2.4 + 0.13) + lit * nl * spec * 0.03;
    }
    return col;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    UP = abs(f.down.x) > 0.5;
    P = select(vec2<f32>(100.0, 99.0), vec2<f32>(99.0, 100.0), UP);
    let w0 = world(vec2<f32>(id.xy) + 0.5);
    cellNow = cell_of(w0);
    idNow = part_of(cellNow);
    var mid = 240.0 + (cellNow - 2.0) * P;
    if (idNow == RELAY || idNow == DIP || idNow == FLEX) { mid += shift(cellNow, idNow); }

    // presses: when each part was reached, and how high this cell's part is thrown by the knock
    K1 = vec4<f32>(99.0); K2 = K1; K3 = K1;
    var knock = 0.0;
    shown = 0.0;
    wave = 0.0;
    for (var k = 0; k < 4; k++) {
        let a = f.aux[k];
        let t = f.time - a.z;
        if (a.w > 0.5 && t >= 0.0 && t < 8.0) {
            let at = world(a.xy);
            let i = part_of(cell_of(at));
            let one = vec4<i32>(1, 2, 3, 4);
            K1 = select(K1, min(K1, vec4<f32>(t)), one == vec4<i32>(i));
            K2 = select(K2, min(K2, vec4<f32>(t)), one + 4 == vec4<i32>(i));
            K3 = select(K3, min(K3, vec4<f32>(t)), one + 8 == vec4<i32>(i));
            let far = max(length(mid - at) - select(0.0, 50.0, idNow == RELAY || idNow == DIP || idNow == FLEX), 0.0) / 100.0;
            let tt = t - far * 0.11;
            if (tt > 0.0) { wave = max(wave, 11.0 * exp(-far * 1.1) * exp(-tt * 2.6) * abs(sin(tt * 8.5))); }
            if (i == idNow) { shown = max(shown, exp(-t * 1.3) * smoothstep(0.0, 0.10, t)); }
            knock += exp(-t * 1.1) * sin(t * 6.5) * smoothstep(0.0, 0.1, t);
        }
    }
    // the lamp on its cord: a slow walk, a gentle sway, a swing when the bench is struck
    lamp = vec3<f32>(240.0 - 95.0 + 95.0 * osc(29.0, 0.1) + 37.0 * osc(4.0, 0.0) + 70.0 * knock, 240.0 - 150.0 + 60.0 * osc(17.0, 0.35) + 15.0 * osc(4.0, 0.21) + 30.0 * knock, 205.0);
    let tb = K2.y;
    tubeGlow = 1.20 + 0.24 * osc(2.9, 0.0) + 0.08 * osc(1.7, 0.4) + 4.2 * exp(-tb * 1.2) * smoothstep(0.0, 0.08, tb) * step(tb, 6.0);
    let tc = vec2<f32>(1.0, 3.0);
    tubeAt = vec3<f32>(240.0 + (tc - 2.0) * P, 24.0);
    let kc = K1.y;
    S.x = 0.5 * osc(1.7, 0.0) + 8.0 * exp(-kc * 1.3) * sin(kc * 21.0) * step(kc, 5.0);
    let ku = K1.z;
    S.y = TAU * ph(19.0) + 3.1 * exp(-ku * 1.3) * (1.0 - cos(ku * 5.0)) * step(ku, 6.0);
    let kr = K1.w;
    S.z = 3.0 * (smoothstep(0.0, 0.05, kr) - smoothstep(0.75, 0.80, kr)) * step(kr, 2.0) - 0.0 + 0.5 * exp(-kr * 4.0) * sin(kr * 60.0) * step(kr, 2.0);
    S.w = TAU * ph(6.0);
    leaf = 1.30 + 0.45 * osc(3.7, 0.0) + 0.35 * osc(5.9, 0.4);
    let kb = abs(kr - 0.78);
    let arc = (exp(-kr * 9.0) + step(0.76, kr) * exp(-kb * 9.0)) * step(kr, 1.6) * (0.65 + 0.35 * sin(kr * 90.0));
    spark = vec4<f32>(240.0 + vec2<f32>(-0.5, -1.0) * P + vec2<f32>(66.0, select(27.5, -27.5, kr > 0.5)), 19.0, arc);

    // up to eight samples where a window is, four under the grille
    let l0 = abs(w0 - 240.0 - (cellNow - 2.0) * P);
    shown *= 0.8 * (1.0 - smoothstep(32.0, 49.0, length(max(l0 - 8.0, vec2<f32>(0.0))) + 8.0));
    var col = vec3<f32>(0.0);
    var n = 0.0;
    let ns = select(8, 4, max(l0.x, l0.y) > 41.0);
    var least = vec3<f32>(9.0);
    var most = vec3<f32>(0.0);
    for (var s = 0; s < ns; s++) {
        // eight places in the pixel, no two in one row or column; the last four only where the first four differ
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
    // the light keeps to the strips: the middle of a window bows its bright things
    let wl = w0 - 240.0 - (cellNow - 2.0) * P;
    let cb = abs(wl + vec2<f32>(0.0, 1.0)) - vec2<f32>(17.0);
    let calm = 1.0 - smoothstep(7.0, 16.0, length(max(cb, vec2<f32>(0.0))));
    let lu = max(luma3(col), 1e-4);
    // light and dark both drawn in towards one low tone, so that a passing shadow hardly shows there
    let even = mix(min(lu, 0.028 + 0.31 * shown), 0.0145 + 0.03 * shown, 0.90 - 0.64 * shown);
    let low = clamp(lu, 0.62 * even, even);
    col = mix(col, mix(col, vec3<f32>(lu), 0.12) * vec3<f32>(0.94, 1.0, 1.08) * low / lu, calm);
    col = moth(w0, col);
    // film: a soft shoulder, sRGB
    col = col * 1.25;
    col = (col * (2.51 * col + 0.03)) / (col * (2.43 * col + 0.59) + 0.14);
    col = pow(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(col, base, keep_bg(base)));
}
// the first bug ever found in a computer was a moth in a relay; this one likes the lamp. It sits in a corner of a
// window, opens its wings now and then, flies on after a while, and at once when the bench is struck near it
fn perch(i: f32) -> vec2<f32> {
    let k = i - 6.0 * floor(i / 6.0);
    var c = vec4<f32>(1.0, 1.0, 31.0, 28.0);
    if (k > 0.5) { c = vec4<f32>(3.0, 2.0, 32.0, -20.0); }
    if (k > 1.5) { c = vec4<f32>(1.0, 2.0, 29.0, 29.0); }
    if (k > 2.5) { c = vec4<f32>(3.0, 3.0, 28.0, -4.0); }
    if (k > 3.5) { c = vec4<f32>(2.0, 2.0, -29.0, -29.0); }
    if (k > 4.5) { c = vec4<f32>(2.0, 1.0, -28.0, -13.0); }
    return 240.0 + (c.xy - 2.0) * P + c.zw;
}
fn wings(p: vec2<f32>, open: f32) -> f32 {
    // half a moth, p.x outward, p.y towards the tail; `open` 0 folded .. 1 spread
    let q = vec2<f32>(abs(p.x), p.y);
    // the fore wing: root, tip, and the corner towards the tail; it swings from the back out to the side
    let root = vec2<f32>(0.4, -3.6);
    let tip = mix(vec2<f32>(7.4, 8.2), vec2<f32>(14.0, -6.6), open);
    let low = mix(vec2<f32>(1.6, 9.6), vec2<f32>(9.6, 3.0), open);
    let e0 = tip - root; let e1 = low - tip; let e2 = root - low;
    let n0 = vec2<f32>(e0.y, -e0.x) / length(e0); let n1 = vec2<f32>(e1.y, -e1.x) / length(e1); let n2 = vec2<f32>(e2.y, -e2.x) / length(e2);
    let bow = 1.1 * clamp(dot(q - root, e0) / dot(e0, e0), 0.0, 1.0);
    let fore = max(max(dot(q - root, n0) - 1.3 * bow, dot(q - tip, n1) - 0.6), dot(q - low, n2) - 0.8);
    let hind = length((q - mix(vec2<f32>(2.0, 4.6), vec2<f32>(5.4, 3.6), open)) * vec2<f32>(1.0, 0.82)) - mix(2.6, 5.0, open);
    return min(fore, hind);
}
fn moth(w: vec2<f32>, c0: vec3<f32>) -> vec3<f32> {
    let T = 19.0;
    let n = floor(f.time / T);
    let u = f.time - n * T;
    var a = perch(n); var b = perch(n + 1.0);
    let go = smoothstep(0.0, 1.0, (u - (T - 3.4)) / 3.4);
    var at = mix(a, b, go);
    var air = sin(go * 3.14159);
    for (var k = 0; k < 4; k++) {
        let e = f.aux[k];
        let t = f.time - e.z;
        if (e.w > 0.5 && t > 0.0 && t < 3.0 && length(world(e.xy) - a) < 150.0) {
            let g = smoothstep(0.0, 0.25, t) * (1.0 - smoothstep(2.0, 3.0, t));
            air = max(air, g);
            at += g * vec2<f32>(26.0 * sin(t * 3.1), -30.0 * sin(t * 2.2) - 8.0);
        }
    }
    at += air * vec2<f32>(9.0 * sin(u * 5.3), 7.0 * sin(u * 7.1 + 1.0));
    let d0 = w - at;
    if (dot(d0, d0) > 5200.0) { return c0; }
    var head = 0.6 + 0.9 * sin(n * 2.4);
    let way = b - a;
    head = mix(head, atan2(way.y, way.x) + 1.5708, smoothstep(0.0, 0.3, go) * (1.0 - smoothstep(0.9, 1.0, go)));
    let flap = 0.5 + 0.5 * sin(TAU * 6.0 * fract(f.time));
    let rest = 0.10 + 0.55 * pow(0.5 + 0.5 * sin(u * 0.66), 6.0);
    let open = mix(rest, 0.25 + 0.75 * flap, smoothstep(0.02, 0.15, air));
    let size = 1.05 + 0.22 * air;
    var c = c0;
    let z = 3.0 + 34.0 * air;
    let ld = (vec2<f32>(at) - lamp.xy) / 190.0;
    let sp = rot(d0 - ld * z, -head) / size;
    c *= 1.0 - 0.62 * (1.0 - smoothstep(-0.8 - air, 0.8 + 3.5 * air, wings(sp, open)));
    let q = rot(d0, -head) / size;
    let d = wings(q, open) * size;
    let cov = clamp(0.5 - d, 0.0, 1.0);
    if (cov > 0.0) {
        // dusty wings: bands along the edge, an eye spot, veins
        let ax = abs(q.x);
        let r = length(vec2<f32>(ax, q.y + 3.0));
        var t = vec3<f32>(0.30, 0.205, 0.115) * (0.75 + 0.35 * vnoise(vec2<f32>(ax * 1.1, q.y * 1.1 + 40.0)));
        t = mix(t, vec3<f32>(0.085, 0.045, 0.026), 0.85 * smoothstep(0.5, 1.0, sin(r * 0.95 - 1.2 + 0.5 * sin(ax * 0.9))));
        t = mix(t, vec3<f32>(0.44, 0.33, 0.21), 0.8 * smoothstep(-1.8, -0.5, d));
        let lamp1 = normalize(lamp.xy - at);
        let side = sign(q.x) * dot(rot(vec2<f32>(1.0, 0.0), head), lamp1);
        t *= 0.72 + 0.30 * side * (1.0 - open) + 0.12 * open;
        c = mix(c, t, cov);
    }
    // a furred body, two feelers
    let bd = (length(q * vec2<f32>(1.0, 0.36) - vec2<f32>(0.0, 0.2)) - 1.55) * size;
    c = mix(c, vec3<f32>(0.20, 0.13, 0.08) * (0.6 + 0.5 * clamp(1.0 - abs(q.x + 0.5), 0.0, 1.0)), clamp(0.5 - bd, 0.0, 1.0));
    let fe = seg(vec2<f32>(abs(q.x), q.y), vec2<f32>(0.5, -4.0), vec2<f32>(3.6, -8.2)) - 0.18;
    return mix(c, vec3<f32>(0.42, 0.31, 0.20), clamp(0.5 - fe, 0.0, 1.0) * 0.8);
}
fn luma3(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
