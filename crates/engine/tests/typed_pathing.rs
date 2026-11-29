//! The differential test of every typed function of the pathing family (`engine_typed::pathing`)
//! against its translation: here because the translations live in the part crates, and this crate
//! registers them all. One world serves the tests: two navmeshes (six vertices and four triangles, one
//! edge leading to the other mesh, whose triangle leads back), their infos and grid, a search with a
//! goal, pathing locations, arrays with a vtable, spheres and arcs. The float cases sweep the
//! harness's operand classes through coordinates, radii and scales under both control words (the
//! family's row is `Threads::Both`).
//!
//! What stands in: the callees that reach far outside the family (the info's mesh, the heights in a
//! triangle, the water, the map lookups, the pathing singleton's map, the dynamic cast, the cell and
//! world-space getters, the heap, the scrap heap) and the interlocked imports. Everything else runs
//! translated.

use engine as _;
use engine_core::prelude::*;
use engine_core::typed::diff::{Case, Diff, Input};
use engine_core::typed::{MAIN_THREAD, OTHER_THREADS};
use engine_typed::extra_data::EXTRA_DATA;
use engine_typed::pathing::layout::SimpleArray;
use engine_typed::pathing::{
    self, activation_listener, arrays, circle, covered_move, element_array, geometry, loadsave,
    location, mark_set, navmesh, navmeshmath, navsearch, pathbuilder, point, pov, raycast,
    requests, search, slpoint, smoother, teleport,
};
use std::cell::Cell;

/// Where the test's virtual functions are registered: past `.text`, one per vtable slot.
const VT_FN: u32 = 0x00ff_2000;
/// The log the stand-ins write (a count, then `(tag, word)` pairs).
const LOG: u32 = 0x0300_0000;
/// The most calls one run makes here is a few hundred.
const MAX_CALLS: usize = 5_000;
/// Swept cases per float test.
const FLOAT_SWEEP: usize = 32;

const ONE: u32 = 0x3f80_0000;
const TWO: u32 = 0x4000_0000;
const TEN: u32 = 0x4120_0000;
const HALF: u32 = 0x3f00_0000;
const MINUS_ONE: u32 = 0xbf80_0000;

fn ret(eax: u32) -> Ret {
    Ret {
        eax,
        ..Ret::default()
    }
}

fn ret_f(st0: f64) -> Ret {
    Ret {
        st0,
        ..Ret::default()
    }
}

fn log(e: &mut Engine, tag: u32, word: u32) {
    let n = e.mem.u32(LOG);
    e.mem.set_u32(LOG + 4 + 8 * n, tag);
    e.mem.set_u32(LOG + 8 + 8 * n, word);
    e.mem.set_u32(LOG, n + 1);
}

thread_local! {
    /// Whether the comparison being run feeds its floats as play has them ([`play`]): set by
    /// [`BY_THREAD`]'s main thread run, cleared by every other ([`Common::common`] clears it first).
    /// Each comparison is built and run on one thread, one after the other, so the setup it runs
    /// reads the setting its own chain made.
    static AS_PLAY: Cell<bool> = const { Cell::new(false) };
}

/// The case's float `i`, as the comparison feeds it: a NaN is the quiet NaN 0x7fc00000 (the exe quiets
/// a signalling NaN it moves through the x87 stack where native code copies it as it is, and two NaNs
/// meeting keep the larger payload on the x87 and the first on native code: the float rule accepts
/// both, and a NaN in a stack word or local compares by its bits), and under [`AS_PLAY`] the float as
/// play has it ([`play`]).
fn bits(case: &Case, i: usize) -> u32 {
    let b = case.f32(i).to_bits();
    if AS_PLAY.with(Cell::get) {
        play(b)
    } else if f32::from_bits(b).is_nan() {
        0x7fc0_0000
    } else {
        b
    }
}

/// A float as play has it, as the shader family's tests take it: its magnitude folded into 2^-12 to
/// 2^12, its sign and mantissa kept; zeros and infinities as they come; a NaN the quiet NaN
/// 0x7fc00000. On the main thread the native maths is plain `f32`, which rounds as the exe's 24-bit
/// x87 code does while every step stays inside the float range, where the x87 keeps a wider exponent
/// (a product overflowing a float, or a result rounded twice into a denormal, would part): from these
/// values no step of the family leaves it.
fn play(bits: u32) -> u32 {
    let exponent = (bits >> 23) & 0xff;
    if exponent == 0xff && bits & 0x007f_ffff != 0 {
        return 0x7fc0_0000;
    }
    if exponent == 0xff || bits & 0x7fff_ffff == 0 || (115..139).contains(&exponent) {
        return bits;
    }
    (bits & 0x807f_ffff) | ((115 + exponent % 24) << 23)
}

/// The exe's constants these functions read, and the stand-ins.
fn stand_ins(e: &mut Engine) {
    e.map(LOG, 0x3000);
    for page in [
        0x0101_1000,
        0x0101_2000,
        0x0101_5000,
        0x0101_6000,
        0x0101_7000,
        0x0101_e000,
        0x0102_4000,
        0x0102_9000,
        0x0102_f000,
        0x0103_5000,
        0x0106_b000,
        0x010a_2000,
        0x011d_e000,
        0x011c_1000,
        0x011f_6000,
        0x0106_a000,
    ] {
        e.map(page, 0x1000);
    }
    let doubles: [(u32, f64); 9] = [
        (0x0103_56e8, 19.0),
        (0x0101_7a40, 100.0),
        (0x0102_90b0, 0.25),
        (0x0101_2060, 0.0),
        (0x0101_e2c0, 50.0),
        (0x0106_b160, -180.0),
        (0x0102_40c0, 64.0),
        (0x0103_5810, 40.0),
        (0x0101_6978, f64::from(0.001f32)),
    ];
    for (a, v) in doubles {
        e.mem.set_u64(a, v.to_bits());
    }
    let floats: [(u32, u32); 6] = [
        (0x0102_f200, 0x3eaa_aa9f),
        (0x0101_6970, 0x7f7f_ffff),
        (0x0101_5f5c, 0xff7f_ffff),
        (0x0101_2054, MINUS_ONE),
        (0x0101_e6ec, 0x4280_0000),
        (0x0106_b158, 0x4334_0000),
    ];
    for (a, v) in floats {
        e.mem.set_u32(a, v);
    }
    e.mem.set_u32(0x010a_2720, 4);
    // The pathing singleton and its info map.
    let map = e.mem.alloc(0x40);
    let pathing = e.mem.alloc(0x40);
    e.mem.set_u32(pathing + 0x10, map);
    e.mem.set_u32(0x011d_ea10, pathing);
    e.register(0x0045_af00, |e, a| ret(e.mem.u32(a[0] + 0x10)));
    // An info's mesh: its word at +0x54 into the slot.
    e.register(0x0068_f2e0, |e, a| {
        let m = e.mem.u32(a[0] + 0x54);
        e.mem.set_u32(a[1], m);
        ret(u32::from(m != 0))
    });
    // The heights in and near a triangle: a float from the triangle's index, found for all but every
    // third.
    e.register(0x0069_7810, |e, a| height(e, a[1] & 0xffff, a[3]));
    e.register(0x0069_7730, |e, a| height(e, (a[1] & 0xffff) + 1, a[3]));
    // The water's height.
    e.register(0x0054_7250, |e, a| {
        e.mem.set_u32(a[2], TEN);
        ret(1)
    });
    // A map lookup: the map's word at +0x10 is the value, found when the key is odd.
    e.register(0x0085_3130, |e, a| {
        log(e, 0x3130, a[1]);
        e.mem.set_u32(a[2], e.mem.u32(a[0] + 0x10));
        ret(a[1] & 1)
    });
    e.register(0x0046_4f30, |_, a| ret(a[0] | 1));
    e.register(0x00ec_43fb, |_, a| ret(a[0]));
    e.register(0x0048_39c0, |_, a| ret(a[0] ^ 0x100));
    e.register(0x0058_7630, |e, a| {
        log(e, 0x7630, a[1]);
        ret(a[1] & 0xff0)
    });
    e.register(0x006b_77b0, |_, a| ret(a[0] + 0x40));
    e.register(0x0054_4c60, |_, a| ret(a[0] & 0xff));
    e.register(0x0054_4c30, |_, a| ret(a[0] >> 8 & 0xff));
    e.register(0x0058_7410, |_, a| ret(a[0] << 16 | a[1] | 1));
    e.register(0x0054_ddd0, |e, a| ret(e.mem.u32(a[0] + 0x20)));
    e.register(0x0042_5fd0, |e, a| ret(e.mem.u32(a[0] + 0x24) & 1));
    // The scrap heap, the location set-up and the open list's heap.
    e.register(0x006d_d280, |e, a| {
        log(e, 0xd280, a[1]);
        ret(a[0])
    });
    // The open list's scrap heap set-up (it reserves memory from the system), logged.
    e.register(0x00aa_5410, |e, a| {
        log(e, 0x5410, a[1]);
        ret(a[0])
    });
    e.register(0x00aa_54a0, |e, a| {
        log(e, 0x54a0, a[2]);
        ret(e.mem.alloc(a[1].max(4)))
    });
    // The holders' interlocked counts.
    e.register(0x00fd_f1c0, |e, a| {
        let n = e.mem.u32(a[0]).wrapping_add(1);
        e.mem.set_u32(a[0], n);
        ret(n)
    });
    e.register(0x00fd_f1c4, |e, a| {
        let n = e.mem.u32(a[0]).wrapping_sub(1);
        e.mem.set_u32(a[0], n);
        ret(n)
    });
    e.register(0x00ed_1165, |_, _| ret(0));
    // A vtable's slots: allocate (slot 1) and free (slot 2), logged.
    e.register(VT_FN + 4, |e, a| {
        log(e, 4, a[1]);
        ret(e.mem.alloc(a[1].max(1) * 4))
    });
    e.register(VT_FN + 8, |e, a| {
        log(e, 8, a[1]);
        ret(0)
    });
    // A vtable's slot 3 (a reallocation), logged.
    e.register(VT_FN + 0xc, |e, a| {
        log(e, 0xc, a[1]);
        ret(e.mem.alloc(0x100))
    });
    // The arrays' vtables in the exe's data, each slot the stand-in for it.
    for vt in [0x0106_abe4u32, 0x0106_b1e0] {
        for slot in (0..0x20).step_by(4) {
            e.mem.set_u32(vt + slot, VT_FN + slot);
        }
    }
    // The C runtime's square root, sine and cosine (their tables aren't mapped here).
    e.register(0x00ec_6054, |_, a| {
        ret_f(f64::from_bits(u64::from(a[0]) | u64::from(a[1]) << 32).sqrt())
    });
    e.register(0x004e_4470, |_, a| {
        ret_f(f64::from(f32::from_bits(a[0])).sin())
    });
    e.register(0x004e_44b0, |_, a| {
        ret_f(f64::from(f32::from_bits(a[0])).cos())
    });
    // The request's radius.
    e.register(0x009b_0bd0, |e, a| {
        ret_f(f64::from(f32::from_bits(e.mem.u32(a[0] + 0x74))))
    });
}

/// A height for triangle `t` into `out`: a float from its index, found for all but every third.
fn height(e: &mut Engine, t: u32, out: u32) -> Ret {
    let h = [0x4100_0000u32, 0xc348_0000, 0x4220_0000, 0x42a0_0000][(t & 3) as usize];
    e.mem.set_u32(out, h);
    ret(u32::from(t % 3 != 2))
}

/// A vtable of 0x40 slots, each the stand-in for its slot.
fn vtable(e: &mut Engine) -> u32 {
    let vt = e.mem.alloc(0x40);
    for slot in (0..0x40).step_by(4) {
        e.mem.set_u32(vt + slot, VT_FN + slot);
    }
    vt
}

/// An array header: vtable, data, size, capacity.
fn array(e: &mut Engine, data: u32, size: u32, capacity: u32) -> u32 {
    let a = e.mem.alloc(0x10);
    let vt = vtable(e);
    e.mem.set_u32(a, vt);
    e.mem.set_u32(a + 4, data);
    e.mem.set_u32(a + 8, size);
    e.mem.set_u32(a + 0xc, capacity);
    a
}

fn point_at(e: &mut Engine, at: u32, p: [u32; 3]) {
    for (i, w) in p.iter().enumerate() {
        e.mem.set_u32(at + 4 * i as u32, *w);
    }
}

fn point(e: &mut Engine, p: [u32; 3]) -> u32 {
    let a = e.mem.alloc(0x10);
    point_at(e, a, p);
    a
}

/// The world's parts.
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct World {
    mesh: u32,
    other: u32,
    info: u32,
    other_info: u32,
    /// A triangle list of the grid (triangles 0 to 3).
    list: u32,
    /// The pathing location on triangle 1 of `mesh`.
    location: u32,
    /// A search whose goal is triangle 2 of `mesh`, with a request.
    search: u32,
    /// A node whose location (at +8) is on triangle `n` of `mesh`.
    node: u32,
}

/// Vertex floats of the first mesh (x, y, z).
const VERTICES: [[f32; 3]; 6] = [
    [0.0, 0.0, 0.0],
    [10.0, 0.0, 1.0],
    [0.0, 10.0, 2.0],
    [10.0, 10.0, 3.0],
    [20.0, 0.0, 0.0],
    [20.0, 10.0, 1.0],
];

/// Builds a mesh: vertices, triangles `(vertices, links, flags)`, edge infos `(info, triangle)`.
fn mesh(
    e: &mut Engine,
    vertices: &[[f32; 3]],
    triangles: &[([u16; 3], [u16; 3], u32)],
    infos: &[(u32, u16)],
    info: u32,
) -> u32 {
    let m = e.mem.alloc(0x108);
    let vt = vtable(e);
    let vdata = e.mem.alloc(0xc * vertices.len() as u32);
    for (i, v) in vertices.iter().enumerate() {
        point_at(e, vdata + 0xc * i as u32, v.map(f32::to_bits));
    }
    let tdata = e.mem.alloc(0x10 * triangles.len() as u32);
    for (i, (vs, ls, flags)) in triangles.iter().enumerate() {
        let t = tdata + 0x10 * i as u32;
        for j in 0..3 {
            e.mem.set_u16(t + 2 * j as u32, vs[j]);
            e.mem.set_u16(t + 6 + 2 * j as u32, ls[j]);
        }
        e.mem.set_u32(t + 0xc, *flags);
    }
    let idata = e.mem.alloc(0xc * infos.len().max(1) as u32);
    for (i, (inf, t)) in infos.iter().enumerate() {
        e.mem.set_u32(idata + 0xc * i as u32 + 4, *inf);
        e.mem.set_u16(idata + 0xc * i as u32 + 8, *t);
    }
    for (off, data, n) in [
        (0x28, vdata, vertices.len()),
        (0x38, tdata, triangles.len()),
        (0x48, idata, infos.len()),
    ] {
        e.mem.set_u32(m + off, vt);
        e.mem.set_u32(m + off + 4, data);
        e.mem.set_u32(m + off + 8, n as u32);
        e.mem.set_u32(m + off + 0xc, n as u32);
    }
    // The grid: 2 x 2 cells of 10, from (0, 0) to (20, 20); every cell lists triangles 0 to 3.
    let g = m + 0xa8;
    e.mem.set_u32(g, 2);
    point_at(e, g + 4, [TEN, TEN, 0]);
    point_at(e, g + 0x10, [0, 0, 0]);
    point_at(e, g + 0x18, [0x41a0_0000, 0x41a0_0000, TEN]);
    let cells = e.mem.alloc(0x40);
    let entries = e.mem.alloc(8);
    for i in 0..4 {
        e.mem.set_u16(entries + 2 * i, i as u16);
    }
    for c in 0..4 {
        e.mem.set_u32(cells + 0x10 * c, vt);
        e.mem.set_u32(cells + 0x10 * c + 4, entries);
        e.mem.set_u32(cells + 0x10 * c + 8, 4 - c);
        e.mem.set_u32(cells + 0x10 * c + 0xc, 4);
    }
    e.mem.set_u32(g + 0x24, cells);
    e.mem.set_u32(m + 0x104, info);
    // The mesh's form id (+0xc) for the node keys.
    e.mem.set_u32(m + 0xc, 0x0012_3456);
    m
}

fn world(e: &mut Engine) -> World {
    stand_ins(e);
    let info = e.mem.alloc(0x58);
    let other_info = e.mem.alloc(0x58);
    let mesh_a = mesh(
        e,
        &VERTICES,
        &[
            ([0, 1, 2], [0xffff, 1, 0xffff], 0),
            ([1, 3, 2], [2, 0xffff, 0], 0x20),
            ([1, 4, 3], [0xffff, 3, 1], 0x10),
            ([4, 5, 3], [0, 0xffff, 2], 0x1),
        ],
        &[(other_info, 0)],
        info,
    );
    let mesh_b = mesh(
        e,
        &[[20.0, 0.0, 0.0], [30.0, 0.0, 0.0], [20.0, 10.0, 0.0]],
        &[([0, 1, 2], [0xffff, 0xffff, 0], 0x4)],
        &[(info, 3)],
        other_info,
    );
    e.mem.set_u32(info + 0x54, mesh_a);
    e.mem.set_u32(info + 0x4, 0x0001_0203);
    e.mem.set_u32(info + 0xc, 0x0000_0506);
    e.mem.set_u32(other_info + 0x54, mesh_b);
    e.mem.set_u32(other_info + 0x1c, 0x0400_0000);
    let list = e.mem.u32(mesh_a + 0xa8 + 0x24);
    let location = e.mem.alloc(0x28);
    e.mem.set_u32(location, 0x0102_583c);
    point_at(e, location + 4, [ONE, TWO, HALF]);
    e.mem.set_u32(location + 0x10, info);
    e.mem.set_u32(location + 0x1c, 0x0400_0000);
    e.mem.set_u32(location + 0x20, 0x0000_0123);
    e.mem.set_u16(location + 0x24, 1);
    e.mem.set_u8(location + 0x26, 2);
    let search = e.mem.alloc(0x2084);
    let request = e.mem.alloc(0x80);
    e.mem.set_u32(request + 0x68, 0x42c8_0000 + 0x0010_0000);
    e.mem.set_u32(request + 0x74, 0x4120_0000);
    e.mem.set_u32(search + 0x2058, request);
    e.mem.set_u32(search + 0x2070, mesh_a);
    e.mem.set_u16(search + 0x2074, 2);
    point_at(e, search + 0x2078, [ONE, ONE, ONE]);
    let node = e.mem.alloc(0x20);
    e.mem.set_u32(node + 8, mesh_a);
    e.mem.set_u16(node + 0xc, 2);
    point_at(e, node + 0x10, [TWO, HALF, TEN]);
    World {
        mesh: mesh_a,
        other: mesh_b,
        info,
        other_info,
        list,
        location,
        search,
        node,
    }
}

/// Functions whose translations compute in plain `f64` (the other threads' rounding), so they differ from
/// the exe under the main thread's 24-bit word: compared under the other threads' word only, and checked
/// on the main thread against hand-worked bits (`*_main_thread` tests). The typed versions round as the
/// exe does under both. Translation bugs, each checkable in the exe's x87 code, which rounds every
/// step to the thread's precision:
/// - the crossing test `006b9e90`: the side tests' FSUB/FMULP/FSUBP and FSTP float (006b9e9e..006b9ec8,
///   006b9ed3..006b9efd, 006b9f1f..006b9f49), the sum FADD/FSUB (006b9f4f, 006b9f52) and the fraction
///   FSUB/FDIVR (006b9fbf, 006b9fc2), where the translation takes each in `f64` and rounds once;
/// - the triangle edge test `00698060`: through the crossing test;
/// - the relative direction `00698620`: FMUL, FMUL, FADDP and FSTP float (00698639..00698649), likewise
///   the second (00698655..00698664);
/// - `Arc::Contains` `006a0660`: through the relative direction;
/// - the goal test `006a79c0`: FMUL float (006a7a37), FMUL double 0.25 (006a7a4b) and FMUL double
///   (006a7a62) before the FCOMPP (006a7a68);
/// - the crossed edge `00698320`: the side tests' FSUB/FMULP/FSUBP and FSTP float (00698409..00698440,
///   00698450..00698487), found by `crossed_edge_rounding`.
const MAIN_WORD_DIFFERS: &[u32] = &[
    0x006b_9e90,
    0x0069_8060,
    0x0069_8620,
    0x006a_0660,
    0x006a_79c0,
    0x0069_8320,
];

/// Functions whose translations pick another NaN than the exe's x87 (a signalling one passed on
/// unquieted, the sign of a NaN): translation bugs, listed in the batch notes.
const NAN_PAYLOADS_DIFFER: &[u32] = &[0x0045_79e0, 0x0069_8620];

/// The holder locals of the counted-pointer helpers.
const HOLDER: [LocalAt; 6] = [
    (0x0042_fdc0, 1, 4),
    (0x0042_fd70, 0, 4),
    (0x0046_4ff0, 0, 4),
    (0x0042_f4c0, 1, 4),
    (0x0042_fa40, 0, 4),
    (0x0042_fda0, 0, 4),
];

/// Stack locals the typed version places in other frames than the translation, by function under
/// test: `(callee, word, size)`.
/// `(callee, word, size)` of a `local_at`.
type LocalAt = (u32, usize, u32);

const LOCALS: &[(u32, &[LocalAt])] = &[
    (0x0069_0890, &HOLDER),
    (0x0069_ad00, &HOLDER),
    (0x006d_d610, &HOLDER),
    (0x006d_d640, &HOLDER),
    (0x006d_f230, &HOLDER),
    (0x006d_f440, &HOLDER),
    (0x006d_f5f0, &HOLDER),
    (0x006d_f780, &HOLDER),
    (
        0x0069_6a50,
        &[
            (0x0069_d370, 2, 4),
            (0x0069_7810, 3, 4),
            (0x0054_7250, 2, 4),
        ],
    ),
    (
        0x006b_9b10,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x0043_9ef0, 2, 0xc),
            (0x004b_6190, 0, 0xc),
            (0x004b_6190, 1, 0xc),
            (0x004a_3760, 0, 0xc),
            (0x004a_3760, 2, 0xc),
            (0x0043_9e90, 1, 0xc),
            (0x0043_9e90, 2, 0xc),
            (0x0045_7990, 0, 0xc),
        ],
    ),
    (
        0x006b_ab00,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x0043_9ef0, 2, 0xc),
            (0x004b_6190, 0, 0xc),
            (0x004b_6190, 1, 0xc),
            (0x004a_3760, 0, 0xc),
            (0x004a_3760, 2, 0xc),
            (0x0043_9e90, 1, 0xc),
            (0x0043_9e90, 2, 0xc),
            (0x0068_15c0, 0, 0xc),
            (0x004a_7290, 0, 0xc),
        ],
    ),
    (
        0x006b_b570,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x0049_41c0, 0, 0xc),
            (0x0059_5c80, 0, 0xc),
        ],
    ),
    (
        0x006b_a240,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x004a_3760, 0, 0xc),
            (0x004a_3760, 2, 0xc),
            (0x0043_9e90, 1, 0xc),
            (0x0043_9e90, 2, 0xc),
        ],
    ),
    (
        0x006b_9e90,
        &[
            (0x004e_8880, 1, 8),
            (0x0053_2fd0, 0, 8),
            (0x0053_2fd0, 2, 8),
            (0x004d_fe30, 1, 8),
            (0x004d_fe30, 2, 8),
        ],
    ),
    (0x0055_8220, &[(0x0063_c8a0, 0, 0xc), (0x0043_9180, 0, 0xc)]),
    (
        0x0069_71e0,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x0053_d1a0, 0, 0xc),
            (0x0053_d1a0, 2, 0xc),
        ],
    ),
    (
        0x006a_79c0,
        &[
            (0x0041_6870, 0, 0xc),
            (0x006a_6eb0, 1, 0xc),
            (0x0043_9ef0, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x0043_9ef0, 2, 0xc),
            (0x0059_5c80, 0, 0xc),
        ],
    ),
    (0x0068_f040, &[(0x0068_efd0, 1, 4)]),
    (0x0068_f460, &[(0x0068_f2e0, 1, 4)]),
    (0x0068_f670, &[(0x0068_f2e0, 1, 4)]),
    (0x006b_77e0, &[(0x0085_3130, 2, 4)]),
    (0x006b_7850, &[(0x0085_3130, 2, 4)]),
    (0x006d_6f40, &[(0x0085_3130, 2, 4)]),
    (0x006d_6f60, &[(0x0085_3130, 2, 4)]),
    (0x0069_3d70, &[(0x0085_3130, 2, 4)]),
    (
        0x006a_0660,
        &[
            (0x0069_8620, 1, 8),
            (0x006a_06f0, 0, 8),
            (0x006a_06f0, 1, 8),
        ],
    ),
    (0x0069_8620, &[(0x0069_85f0, 1, 8)]),
    (0x006a_0e90, &[(0x0069_85f0, 1, 8)]),
    (0x0069_8060, &[(0x006b_9e90, 0, 8), (0x006b_9e90, 1, 8)]),
    (0x006e_6320, &RC_LOCALS),
    (
        0x006b_9790,
        &[
            (0x0045_2dc0, 0, 8),
            (0x006b_9820, 0, 8),
            (0x006b_9820, 1, 8),
            (0x006b_9820, 2, 8),
            (0x006b_9820, 3, 8),
        ],
    ),
    (
        0x006b_9940,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x0043_9ef0, 2, 0xc),
            (0x004b_6190, 0, 0xc),
            (0x004b_6190, 1, 0xc),
            (0x004a_3760, 0, 0xc),
            (0x004a_3760, 2, 0xc),
            (0x0043_9e90, 1, 0xc),
            (0x0043_9e90, 2, 0xc),
        ],
    ),
    (
        0x006b_9a10,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x0043_9ef0, 2, 0xc),
            (0x004b_6190, 0, 0xc),
            (0x004b_6190, 1, 0xc),
            (0x004a_3760, 0, 0xc),
            (0x004a_3760, 2, 0xc),
            (0x0043_9e90, 1, 0xc),
            (0x0043_9e90, 2, 0xc),
        ],
    ),
    (
        0x006b_9c20,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x0043_9ef0, 2, 0xc),
            (0x004b_6190, 0, 0xc),
            (0x004b_6190, 1, 0xc),
            (0x004a_3760, 0, 0xc),
            (0x004a_3760, 2, 0xc),
            (0x0043_9e90, 2, 0xc),
        ],
    ),
    (
        0x006b_a100,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x004a_3760, 0, 0xc),
            (0x004a_3760, 2, 0xc),
            (0x0043_9e90, 1, 0xc),
            (0x0043_9e90, 2, 0xc),
        ],
    ),
    (
        0x006b_a3d0,
        &[
            (0x004e_8880, 1, 8),
            (0x0053_2fd0, 0, 8),
            (0x0053_2fd0, 2, 8),
            (0x004d_fe30, 1, 8),
            (0x004d_fe30, 2, 8),
            (0x0059_5c80, 0, 8),
        ],
    ),
    (
        0x006b_a550,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x004a_3760, 0, 0xc),
            (0x004a_3760, 2, 0xc),
            (0x0043_9e90, 1, 0xc),
            (0x0043_9e90, 2, 0xc),
            (0x004a_7290, 0, 0xc),
        ],
    ),
    (
        0x006b_a6e0,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x004a_3760, 0, 0xc),
            (0x004a_3760, 2, 0xc),
            (0x0043_9e90, 1, 0xc),
            (0x0043_9e90, 2, 0xc),
        ],
    ),
    (
        0x006b_a7e0,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x004a_3760, 0, 0xc),
            (0x004a_3760, 2, 0xc),
            (0x0043_9e90, 1, 0xc),
            (0x0043_9e90, 2, 0xc),
        ],
    ),
    (
        0x006b_a8c0,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x0059_5c80, 0, 0xc),
        ],
    ),
    (
        0x006b_a9e0,
        &[
            (0x0041_6870, 0, 0xc),
            (0x0043_9ef0, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x0043_9ef0, 2, 0xc),
            (0x004b_6190, 0, 0xc),
            (0x004b_6190, 1, 0xc),
            (0x004a_3760, 0, 0xc),
            (0x004a_3760, 2, 0xc),
            (0x0043_9e90, 1, 0xc),
            (0x0043_9e90, 2, 0xc),
            (0x0068_15c0, 0, 0xc),
            (0x004a_7290, 0, 0xc),
        ],
    ),
    // The straight-line point test and `IsGoalNode` reach the counted holder through the native
    // `hold`, whose 4-byte frame differs from the translation's 8-byte one.
    (0x006a_c8b0, &HOLDER),
    (0x006a_c3f0, &HOLDER),
    // The segment-circle test's stack locals.
    (
        0x006b_ac20,
        &[
            (0x006e_7d10, 0, 0x18),
            (0x004a_0bd0, 1, 0xc),
            (0x0041_6870, 0, 0xc),
            (0x006b_b510, 0, 0x18),
            (0x006b_b510, 1, 0xc),
            (0x0063_c8a0, 0, 0xc),
            (0x0063_c8a0, 1, 0xc),
            (0x0049_41c0, 0, 0xc),
            (0x006b_b540, 0, 0x18),
            (0x006b_b540, 1, 0xc),
            (0x0043_9ef0, 0, 0xc),
            (0x0043_9ef0, 1, 0xc),
            (0x0043_9ef0, 2, 0xc),
            (0x0069_85f0, 1, 8),
            (0x0068_15c0, 0, 0xc),
            (0x0059_5c80, 0, 0xc),
        ],
    ),
    // The random-point-in-a-triangle test's stack locals.
    (
        0x006b_bad0,
        &[
            (0x0043_9ef0, 1, 0xc),
            (0x0041_6870, 0, 0xc),
            (0x0045_bb20, 0, 0xc),
            (0x0045_bb20, 1, 0xc),
            (0x0043_9e90, 0, 0xc),
            (0x0043_9e90, 1, 0xc),
            (0x0043_9e90, 2, 0xc),
        ],
    ),
    // The circle test's stack locals, through `006a0660` (`arc_contains`) too.
    (
        0x006b_b8b0,
        &[
            (0x0043_9ef0, 1, 0xc),
            (0x0041_6870, 0, 0xc),
            (0x004a_7290, 0, 0xc),
            (0x0059_5c80, 0, 0xc),
            (0x0068_15c0, 0, 0xc),
            (0x006a_0660, 1, 8),
            (0x0069_8620, 1, 8),
            (0x006a_06f0, 0, 8),
            (0x006a_06f0, 1, 8),
        ],
    ),
];

/// The callees the translations a test reaches call plainly (a Rust call, not logged), by the
/// function under test: the typed side's calls to them are left out of its log.
const PLAIN: &[(u32, &[u32])] = &[
    (0x0040_19b0, &[0x0040_19d0]),
    (0x0040_8840, &[0x0040_8860]),
    (0x0045_7990, &[0x0040_19d0]),
    (0x0045_79e0, &[0x0040_19d0]),
    (0x0055_8220, &[0x0055_82d0, 0x0055_82f0]),
    (0x0058_9850, &[0x0040_19d0]),
    (0x0068_f040, &[0x0068_efd0, 0x0068_f0a0]),
    (0x0068_f0c0, &[0x0068_f0a0]),
    (0x0068_f230, &[0x0068_f1d0, 0x0068_f2c0]),
    (
        0x0068_f3b0,
        &[
            0x0068_efb0,
            0x0068_f1d0,
            0x0068_f200,
            0x0068_f230,
            0x0068_f2c0,
            0x0068_f460,
        ],
    ),
    (
        0x0068_f460,
        &[
            0x0068_efb0,
            0x0068_f1d0,
            0x0068_f200,
            0x0068_f230,
            0x0068_f2c0,
        ],
    ),
    (
        0x0068_f670,
        &[
            0x0068_efb0,
            0x0068_f1d0,
            0x0068_f200,
            0x0068_f230,
            0x0068_f2c0,
            0x0068_f460,
        ],
    ),
    (0x0069_0800, &[0x0069_0830]),
    (0x0069_69e0, &[0x0069_6a10]),
    (0x0069_6a50, &[0x0040_8860]),
    (0x0069_6cf0, &[0x0040_8860, 0x0055_82d0, 0x0055_82f0]),
    (0x0069_8620, &[0x0069_85f0]),
    (0x0069_d370, &[]),
    (0x006a_0660, &[0x0069_85f0, 0x006a_06f0]),
    (0x006a_79c0, &[0x006a_6eb0]),
    (0x006a_7b10, &[0x006a_8380]),
    (0x006b_40f0, &[0x006a_eb70]),
    (0x006b_77e0, &[0x006b_7850, 0x006b_78b0]),
    (0x006b_9b10, &[0x0040_19d0]),
    (0x006b_9e90, &[0x0040_8860]),
    (0x006b_b570, &[0x0040_19d0]),
    (0x006d_6f40, &[0x006b_7850, 0x006b_78b0]),
    (0x006d_b4f0, &[0x006d_bbb0]),
    (0x006d_cf20, &[0x0069_0830, 0x006d_cfe0]),
    (0x006e_78b0, &[0x006e_8f40]),
    // The update and the reset reach the solution's node getter `006e78b0`, whose translation
    // calls the element accessor `006e8f40` plainly.
    (0x006c_9170, &[0x006e_8f40]),
    (0x006c_93f0, &[0x006e_8f40]),
    // The ray-cast `BuildPath` reaches `NavMesh::GetCenter`, whose translation calls the
    // triangle getter and vertex reader plainly.
    (0x006e_6320, &[0x0055_82d0, 0x0055_82f0]),
    // The straight-line point test and `IsGoalNode` reach `006dcf20`: its translation calls
    // `0069_0830` and `006d_cfe0` plainly where the native `location::new_in` calls them.
    (0x006a_c8b0, &[0x0069_0830, 0x006d_cfe0]),
    (0x006a_c3f0, &[0x0069_0830, 0x006d_cfe0]),
    (0x006b_b8b0, &[0x0069_85f0, 0x006a_06f0]),
];

trait Common {
    fn common(self) -> Diff;
    fn plain(self, function: u32) -> Diff;
    /// One of [`BY_THREAD`]'s settings, kept in the comparison's own chain.
    fn by(self, run: fn(Diff) -> Diff) -> Diff;
}

/// Each comparison of a function with floats runs twice, split by thread as the dispatch and particles
/// families' tests (ADR-0014): under the other threads' control word bit for bit (NaN payloads aside:
/// the family copies floats plain where the exe moved them through the x87, and native operations pick
/// another NaN than the x87 where two meet), and under the main thread's within one ulp: plain `f32`
/// rounds each step to 24 bits as the exe's code does there, but the x87's wider exponent can part in
/// the last bit (a double rounding into a denormal). A function in [`MAIN_WORD_DIFFERS`] keeps its one
/// word ([`Common::plain`] sets it after this).
const BY_THREAD: [fn(Diff) -> Diff; 2] = [other_threads, main_thread];

/// [`BY_THREAD`]'s run under the other threads' control word.
fn other_threads(d: Diff) -> Diff {
    AS_PLAY.with(|p| p.set(false));
    d.control_words(&[OTHER_THREADS]).allow_nan_payloads()
}

/// [`BY_THREAD`]'s run under the main thread's control word, with the floats as play has them
/// ([`AS_PLAY`]).
fn main_thread(d: Diff) -> Diff {
    AS_PLAY.with(|p| p.set(true));
    d.control_words(&[MAIN_THREAD]).float_ulps(1)
}

/// The fixed rounding checks run under both control words bit for bit, without the float sweep:
/// each input is one where rounding every step to a float (the main thread's 24 bits) and rounding
/// once (the other threads' 53) part, so maths in the wrong precision for the thread fails there,
/// where [`BY_THREAD`]'s main thread run would let its last bit through.
const ROUNDING_BY_THREAD: [fn(Diff) -> Diff; 2] = [other_threads_fixed, main_thread_exact];

/// [`ROUNDING_BY_THREAD`]'s run under the other threads' control word.
fn other_threads_fixed(d: Diff) -> Diff {
    other_threads(d).float_sweep(0)
}

/// [`ROUNDING_BY_THREAD`]'s run under the main thread's control word, bit for bit.
fn main_thread_exact(d: Diff) -> Diff {
    AS_PLAY.with(|p| p.set(false));
    d.control_words(&[MAIN_THREAD]).float_sweep(0)
}

impl Common for Diff {
    fn by(self, run: fn(Diff) -> Diff) -> Diff {
        run(self)
    }

    fn common(self) -> Diff {
        AS_PLAY.with(|p| p.set(false));
        self.family(&pathing::PATHING)
            .family(&leaf::LEAVES)
            // The native square root takes `FSQRT` where the translation calls the C runtime's `sqrt`.
            .ignore_calls(&[0x00ec_6054])
            .max_calls(MAX_CALLS)
    }

    fn plain(self, function: u32) -> Diff {
        let mut callees = vec![0x0040_19d0, 0x0040_8860];
        if let Some((_, more)) = PLAIN.iter().find(|(f, _)| *f == function) {
            callees.extend_from_slice(more);
        }
        callees.retain(|c| *c != function);
        let mut d = self.translation_calls_plainly(&callees);
        if MAIN_WORD_DIFFERS.contains(&function) {
            d = d.control_words(&[0x027f]);
        }
        if NAN_PAYLOADS_DIFFER.contains(&function) {
            d = d.allow_nan_payloads();
        }
        if let Some((_, locals)) = LOCALS.iter().find(|(f, _)| *f == function) {
            for &(callee, word, size) in locals.iter() {
                d = d.local_at(callee, word, size);
            }
        }
        d
    }
}

/// A point of three case floats from argument `i`.
fn case_point(e: &mut Engine, case: &Case, i: usize) -> u32 {
    point(e, [bits(case, i), bits(case, i + 1), bits(case, i + 2)])
}

/// Three float inputs: one from the operand classes, two swept.
const P3: [Input; 3] = [Input::F32, Input::F32Swept(ONE), Input::F32Swept(MINUS_ONE)];

fn inputs(parts: &[&[Input]]) -> Vec<Input> {
    parts.iter().flat_map(|p| p.iter().copied()).collect()
}

// ---- Point helpers ----

#[test]
fn subtract() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0043_9ef0,
            point::subtract(Ptr<_>, Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x0043_9ef0)
        .inputs(&inputs(&[&P3, &P3]))
        .max_cases(128)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let (a, b, out) = (
                case_point(e, case, 0),
                case_point(e, case, 3),
                e.mem.alloc(0xc),
            );
            vec![a, out, b]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn add() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0043_9e90,
            point::add(Ptr<_>, Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x0043_9e90)
        .inputs(&inputs(&[&P3, &P3]))
        .max_cases(128)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let (a, b, out) = (
                case_point(e, case, 0),
                case_point(e, case, 3),
                e.mem.alloc(0xc),
            );
            vec![a, out, b]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn scaled() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x004a_3760,
            point::scaled(Ptr<_>, f32, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x004a_3760)
        .inputs(&inputs(&[&[Input::F32], &P3]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let (p, out) = (case_point(e, case, 1), e.mem.alloc(0xc));
            vec![out, bits(case, 0), p]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn scale_by() {
    for base in BY_THREAD {
        Diff::new(entry!(0x0043_9180, point::scale_by(Ptr<_>, f32) -> Ptr<_>))
            .common()
            .by(base)
            .plain(0x0043_9180)
            .inputs(&inputs(&[&[Input::F32], &P3]))
            .float_sweep(FLOAT_SWEEP)
            .setup(|e, case| {
                stand_ins(e);
                vec![case_point(e, case, 1), bits(case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn add_to() {
    for base in BY_THREAD {
        Diff::new(entry!(0x0063_c8a0, point::add_to(Ptr<_>, Ptr<_>) -> Ptr<_>))
            .common()
            .by(base)
            .plain(0x0063_c8a0)
            .inputs(&inputs(&[&P3, &P3, &[Input::Flag]]))
            .max_cases(128)
            .float_sweep(FLOAT_SWEEP)
            .setup(|e, case| {
                stand_ins(e);
                let a = case_point(e, case, 0);
                // Also onto itself.
                let b = if case.word(6) == 1 {
                    a
                } else {
                    case_point(e, case, 3)
                };
                vec![a, b]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn length_xy_squared() {
    for base in BY_THREAD {
        Diff::new(entry!(0x0059_5c80, point::length_xy_squared(Ptr<_>) -> f32))
            .common()
            .by(base)
            .plain(0x0059_5c80)
            .inputs(&P3)
            .float_sweep(FLOAT_SWEEP)
            .setup(|e, case| {
                stand_ins(e);
                vec![case_point(e, case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn length_squared() {
    for base in BY_THREAD {
        Diff::new(entry!(0x004a_7290, point::length_squared(Ptr<_>) -> f32))
            .common()
            .by(base)
            .plain(0x004a_7290)
            .inputs(&P3)
            .float_sweep(FLOAT_SWEEP)
            .setup(|e, case| {
                stand_ins(e);
                vec![case_point(e, case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn length() {
    for base in BY_THREAD {
        Diff::new(entry!(0x0045_7990, point::length(Ptr<_>) -> f32))
            .common()
            .by(base)
            .plain(0x0045_7990)
            .inputs(&P3)
            .float_sweep(FLOAT_SWEEP)
            .setup(|e, case| {
                stand_ins(e);
                vec![case_point(e, case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn length_2d() {
    for base in BY_THREAD {
        Diff::new(entry!(0x0058_9850, point::length_2d(Ptr<_>) -> f32))
            .common()
            .by(base)
            .plain(0x0058_9850)
            .inputs(&P3)
            .float_sweep(FLOAT_SWEEP)
            .setup(|e, case| {
                stand_ins(e);
                vec![case_point(e, case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn abs() {
    for base in BY_THREAD {
        Diff::new(entry!(0x0040_8840, point::abs(f32) -> f32))
            .common()
            .by(base)
            .plain(0x0040_8840)
            .inputs(&[Input::F32])
            .setup(|e, case| {
                stand_ins(e);
                vec![bits(case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn root() {
    for base in BY_THREAD {
        Diff::new(entry!(0x0040_19b0, point::root(f32) -> f32))
            .common()
            .by(base)
            .plain(0x0040_19b0)
            .inputs(&[Input::F32])
            .setup(|e, case| {
                stand_ins(e);
                vec![bits(case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn root_of() {
    for base in BY_THREAD {
        Diff::new(entry!(0x0045_79e0, point::root_of(f32) -> f32))
            .common()
            .by(base)
            .plain(0x0045_79e0)
            .inputs(&[Input::F32])
            .setup(|e, case| {
                stand_ins(e);
                vec![bits(case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn root_rounded() {
    for base in BY_THREAD {
        Diff::new(entry!(0x0040_19d0, point::root_rounded(f32) -> f32))
            .common()
            .by(base)
            .plain(0x0040_19d0)
            .inputs(&[Input::F32])
            .setup(|e, case| {
                stand_ins(e);
                vec![bits(case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn negated() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x004a_0bd0,
            point::negated(Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x004a_0bd0)
        .inputs(&P3)
        .setup(|e, case| {
            stand_ins(e);
            let out = e.mem.alloc(0xc);
            vec![case_point(e, case, 0), out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn on_circle() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_e0c0,
            point::on_circle(Ptr<_>, Ptr<_>, f32) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x0069_e0c0)
        .inputs(&inputs(&[&[Input::F32], &P3]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let (d, out) = (case_point(e, case, 1), e.mem.alloc(0xc));
            vec![d, out, bits(case, 0)]
        })
        .run()
        .assert_same();
    }
}

// ---- The navmesh ----

const TRIANGLES: &[u32] = &[0, 1, 2, 3];
const EDGES: &[u32] = &[0, 1, 2, 3, 0xffff_ffff];

#[test]
fn triangle() {
    Diff::new(entry!(
        0x0055_82f0,
        navmesh::triangle(Ptr<_>, u16) -> Ptr<_>
    ))
    .common()
    .plain(0x0055_82f0)
    .inputs(&[Input::Of(TRIANGLES)])
    .setup(|e, case| vec![world(e).mesh, case.word(0)])
    .run()
    .assert_same();
}

#[test]
fn triangle_at() {
    Diff::new(entry!(
        0x0055_8dd0,
        navmesh::triangle_at(Ptr<_>, u32) -> Ptr<_>
    ))
    .common()
    .plain(0x0055_8dd0)
    .inputs(&[Input::Word])
    .setup(|e, case| vec![world(e).mesh + 0x38, case.word(0)])
    .run()
    .assert_same();
}

#[test]
fn vertex() {
    Diff::new(entry!(0x0055_82d0, navmesh::vertex(Ptr<_>, u32) -> u16))
        .common()
        .plain(0x0055_82d0)
        .inputs(&[Input::Of(TRIANGLES), Input::Of(&[0, 1, 2, 4, 5])])
        .setup(|e, case| {
            let w = world(e);
            let t = e.mem.u32(w.mesh + 0x3c) + 0x10 * case.word(0);
            vec![t, case.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn triangle_count() {
    Diff::new(entry!(0x0055_8200, navmesh::triangle_count(Ptr<_>) -> u32))
        .common()
        .plain(0x0055_8200)
        .inputs(&[Input::Flag])
        .setup(|e, case| {
            let w = world(e);
            vec![if case.word(0) == 1 { w.mesh } else { w.other }]
        })
        .run()
        .assert_same();
}

/// Sets vertex `v` of `mesh` from the case's floats at `i`.
fn vertex_from(e: &mut Engine, mesh: u32, v: u32, case: &Case, i: usize) {
    let data = e.mem.u32(mesh + 0x2c);
    point_at(
        e,
        data + 0xc * v,
        [bits(case, i), bits(case, i + 1), bits(case, i + 2)],
    );
}

#[test]
fn center() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0055_8220,
            navmesh::center(Ptr<_>, Ptr<_>, u16) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x0055_8220)
        .inputs(&inputs(&[&P3, &[Input::Of(TRIANGLES)]]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            let w = world(e);
            vertex_from(e, w.mesh, 1, case, 0);
            let out = e.mem.alloc(0xc);
            vec![w.mesh, out, case.word(3)]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn vertex_point() {
    Diff::new(entry!(
        0x0068_f0a0,
        navmesh::vertex_point(Ptr<_>, u16) -> Ptr<_>
    ))
    .common()
    .plain(0x0068_f0a0)
    .inputs(&[Input::Word])
    .setup(|e, case| vec![world(e).mesh, case.word(0)])
    .run()
    .assert_same();
}

#[test]
fn entry_12() {
    Diff::new(entry!(0x006a_1440, navmesh::entry_12(Ptr<_>, u32) -> u32))
        .common()
        .plain(0x006a_1440)
        .inputs(&[Input::Word])
        .setup(|e, case| vec![world(e).mesh + 0x48, case.word(0)])
        .run()
        .assert_same();
}

#[test]
fn entry_12_of() {
    Diff::new(entry!(
        0x006a_7af0,
        navmesh::entry_12_of(Ptr<_>, u32) -> u32
    ))
    .common()
    .plain(0x006a_7af0)
    .inputs(&[Input::Word])
    .setup(|e, case| vec![world(e).mesh + 0x28, case.word(0)])
    .run()
    .assert_same();
}

/// A triangle whose flags are the case's word 0.
fn flagged(e: &mut Engine, case: &Case) -> u32 {
    let t = e.mem.alloc(0x10);
    e.mem.set_u32(t + 0xc, case.word(0));
    for i in 0..6 {
        e.mem.set_u16(t + 2 * i, (i as u16) * 3 + 1);
    }
    t
}

const FLAGS: &[u32] = &[
    0,
    1,
    2,
    4,
    0x10,
    0x20,
    0x40,
    0x200,
    0x1000,
    0x8000_0000,
    0xffff_ffff,
];

#[test]
fn has_flags() {
    Diff::new(entry!(0x0069_1140, navmesh::has_flags(Ptr<_>, u32) -> bool))
        .common()
        .plain(0x0069_1140)
        .inputs(&[Input::Of(FLAGS), Input::Of(FLAGS)])
        .setup(|e, case| vec![flagged(e, case), case.word(1)])
        .run()
        .assert_same();
}

#[test]
fn edge_flag() {
    Diff::new(entry!(0x0068_f1d0, navmesh::edge_flag(Ptr<_>, u32) -> bool))
        .common()
        .plain(0x0068_f1d0)
        .inputs(&[Input::Of(FLAGS), Input::Of(&[0, 1, 2, 31, 32, 33])])
        .setup(|e, case| vec![flagged(e, case), case.word(1)])
        .run()
        .assert_same();
}

#[test]
fn flag_40() {
    Diff::new(entry!(0x0069_3b70, navmesh::flag_40(Ptr<_>) -> bool))
        .common()
        .plain(0x0069_3b70)
        .inputs(&[Input::Of(FLAGS)])
        .setup(|e, case| vec![flagged(e, case)])
        .run()
        .assert_same();
}

#[test]
fn flag_10() {
    Diff::new(entry!(0x0069_3b90, navmesh::flag_10(Ptr<_>) -> bool))
        .common()
        .plain(0x0069_3b90)
        .inputs(&[Input::Of(FLAGS)])
        .setup(|e, case| vec![flagged(e, case)])
        .run()
        .assert_same();
}

#[test]
fn flag_200() {
    Diff::new(entry!(0x006a_5ec0, navmesh::flag_200(Ptr<_>) -> bool))
        .common()
        .plain(0x006a_5ec0)
        .inputs(&[Input::Of(FLAGS)])
        .setup(|e, case| vec![flagged(e, case)])
        .run()
        .assert_same();
}

#[test]
fn has_link() {
    Diff::new(entry!(0x0068_f200, navmesh::has_link(Ptr<_>, i32) -> bool))
        .common()
        .plain(0x0068_f200)
        .inputs(&[Input::Of(TRIANGLES), Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            let w = world(e);
            let t = e.mem.u32(w.mesh + 0x3c) + 0x10 * case.word(0);
            vec![t, case.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn link() {
    Diff::new(entry!(0x0068_f2c0, navmesh::link(Ptr<_>, i32) -> u16))
        .common()
        .plain(0x0068_f2c0)
        .inputs(&[Input::Of(TRIANGLES), Input::Of(&[0, 1, 2, 0xffff_fffd])])
        .setup(|e, case| {
            let w = world(e);
            let t = e.mem.u32(w.mesh + 0x3c) + 0x10 * case.word(0);
            vec![t, case.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn edge_info() {
    Diff::new(entry!(
        0x0068_f230,
        navmesh::edge_info(Ptr<_>, u16, i32) -> u32
    ))
    .common()
    .plain(0x0068_f230)
    .inputs(&[Input::Of(TRIANGLES), Input::Of(&[0, 1, 2])])
    .setup(|e, case| vec![world(e).mesh, case.word(0), case.word(1)])
    .run()
    .assert_same();
}

#[test]
fn edge_info_at() {
    Diff::new(entry!(
        0x0069_3d30,
        navmesh::edge_info_at(Ptr<_>, u16) -> u32
    ))
    .common()
    .plain(0x0069_3d30)
    .inputs(&[Input::Word])
    .setup(|e, case| vec![world(e).mesh, case.word(0)])
    .run()
    .assert_same();
}

#[test]
fn info() {
    Diff::new(entry!(0x0068_efb0, navmesh::info(Ptr<_>) -> u32))
        .common()
        .plain(0x0068_efb0)
        .inputs(&[Input::Flag])
        .setup(|e, case| {
            let w = world(e);
            vec![if case.word(0) == 1 { w.mesh } else { w.other }]
        })
        .run()
        .assert_same();
}

/// Out slots for a matching edge: mesh, triangle, edge, filled with a pattern.
fn outs(e: &mut Engine) -> u32 {
    let o = e.mem.alloc(0x10);
    for i in 0..4 {
        e.mem.set_u32(o + 4 * i, 0x5a5a_5a5a);
    }
    o
}

#[test]
fn matching_edge() {
    Diff::new(entry!(
        0x0068_f460,
        navmesh::matching_edge(Ptr<_>, u16, i32, Ptr, Ptr, Ptr) -> bool
    ))
    .common()
    .plain(0x0068_f460)
    .inputs(&[
        Input::Of(&[0, 1, 2, 3, 4]),
        Input::Of(&[0, 1, 2]),
        Input::Flag,
    ])
    .setup(|e, case| {
        let w = world(e);
        let mesh = if case.word(2) == 1 { w.mesh } else { w.other };
        let o = outs(e);
        vec![mesh, case.word(0), case.word(1), o, o + 4, o + 8]
    })
    .run()
    .assert_same();
}

#[test]
fn matching_edge_of() {
    Diff::new(entry!(
        0x0068_f670,
        navmesh::matching_edge_of(Ptr<_>, Ptr<_>, Ptr) -> bool
    ))
    .common()
    .plain(0x0068_f670)
    .inputs(&[Input::Of(TRIANGLES), Input::Of(&[0, 1, 2])])
    .setup(|e, case| {
        let w = world(e);
        let edge = e.mem.alloc(0xc);
        e.mem.set_u16(edge + 4, case.word(0) as u16);
        e.mem.set_u32(edge + 8, case.word(1));
        let o = outs(e);
        vec![w.mesh, edge, o]
    })
    .run()
    .assert_same();
}

#[test]
fn matching_edge_held() {
    Diff::new(entry!(
        0x0068_f3b0,
        navmesh::matching_edge_held(Ptr<_>, u16, i32, Ptr, Ptr, Ptr) -> bool
    ))
    .common()
    .plain(0x0068_f3b0)
    .inputs(&[Input::Of(TRIANGLES), Input::Of(&[0, 1, 2])])
    .setup(|e, case| {
        let w = world(e);
        let o = outs(e);
        e.mem.set_u32(o, 0);
        vec![w.mesh, case.word(0), case.word(1), o, o + 4, o + 8]
    })
    .run()
    .assert_same();
}

#[test]
fn edge_points() {
    Diff::new(entry!(
        0x0068_f0c0,
        navmesh::edge_points(Ptr<_>, u16, i32, Ptr<_>, Ptr<_>) -> bool
    ))
    .common()
    .plain(0x0068_f0c0)
    .inputs(&[Input::Of(TRIANGLES), Input::Of(&[0, 1, 2])])
    .setup(|e, case| {
        let w = world(e);
        let (a, b) = (e.mem.alloc(0xc), e.mem.alloc(0xc));
        vec![w.mesh, case.word(0), case.word(1), a, b]
    })
    .run()
    .assert_same();
}

#[test]
fn edge() {
    Diff::new(entry!(
        0x0068_efd0,
        navmesh::edge(Ptr<_>, Ptr, u16, i32) -> Ptr
    ))
    .common()
    .plain(0x0068_efd0)
    .inputs(&[Input::Of(TRIANGLES), Input::Of(EDGES)])
    .setup(|e, case| {
        let w = world(e);
        let out = e.mem.alloc(4);
        vec![w.mesh, out, case.word(0), case.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn edge_vertices() {
    Diff::new(entry!(
        0x0068_f040,
        navmesh::edge_vertices(Ptr<_>, Ptr, u16, i32) -> Ptr
    ))
    .common()
    .plain(0x0068_f040)
    .inputs(&[Input::Of(TRIANGLES), Input::Of(&[0, 1, 2])])
    .setup(|e, case| {
        let w = world(e);
        let out = e.mem.alloc(8);
        vec![w.mesh, out, case.word(0), case.word(1)]
    })
    .run()
    .assert_same();
}

/// Inputs of the height tests: the point (3), above, below, one vertex (3).
fn height_inputs() -> Vec<Input> {
    inputs(&[
        &P3,
        &[Input::F32Swept(TEN), Input::F32Swept(TEN)],
        &[
            Input::F32Swept(ONE),
            Input::F32Swept(TWO),
            Input::F32Swept(HALF),
        ],
    ])
}

#[test]
fn triangle_z() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_7980,
            navmesh::triangle_z(Ptr<_>, u16, Ptr<_>, f32, f32, Ptr) -> bool
        ))
        .common()
        .by(base)
        .plain(0x0069_7980)
        .inputs(&height_inputs())
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            let w = world(e);
            vertex_from(e, w.mesh, 1, case, 5);
            let p = case_point(e, case, 0);
            let out = e.mem.alloc(4);
            vec![w.mesh, 0, p, bits(case, 3), bits(case, 4), out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn crossed_edge() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_8320,
            navmesh::crossed_edge(Ptr<_>, u16, i32, Ptr<_>, Ptr<_>) -> i32
        ))
        .common()
        .by(base)
        .plain(0x0069_8320)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(0x40a0_0000), Input::F32Swept(0xc0a0_0000)],
            &[Input::Of(&[0, 1, 0xffff_ffff])],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            let w = world(e);
            let a = point(e, [bits(case, 0), bits(case, 1), 0]);
            let b = point(e, [bits(case, 3), bits(case, 4), 0]);
            vertex_from(e, w.mesh, 2, case, 1);
            vec![w.mesh, 0, case.word(5), a, b]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn triangle_edge() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_8060,
            navmesh::triangle_edge(Ptr<_>, u16, i32, Ptr<_>, Ptr<_>, Ptr<_>) -> i32
        ))
        .common()
        .by(base)
        .plain(0x0069_8060)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(0x40a0_0000), Input::F32Swept(0xc0a0_0000)],
            &[Input::Of(&[0, 1, 0xffff_ffff])],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            let w = world(e);
            let a = point(e, [bits(case, 0), bits(case, 1), 0]);
            let b = point(e, [bits(case, 3), bits(case, 4), 0]);
            vertex_from(e, w.mesh, 2, case, 1);
            let out = e.mem.alloc(8);
            vec![w.mesh, 0, case.word(5), a, b, out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn triangle_for() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_6a50,
            navmesh::triangle_for(Ptr<_>, Ptr<_>, u32) -> u16
        ))
        .common()
        .by(base)
        .plain(0x0069_6a50)
        .inputs(&inputs(&[&P3, &[Input::Flag]]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            let w = world(e);
            if case.word(3) == 0 {
                e.mem.set_u32(w.mesh + 0x24, 0);
            } else {
                e.mem.set_u32(w.mesh + 0x24, w.info);
            }
            let p = case_point(e, case, 0);
            vec![w.mesh, p, 0x1234]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn closest_triangle() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_6cf0,
            navmesh::closest_triangle(Ptr<_>, Ptr<_>, Ptr, Ptr) -> bool
        ))
        .common()
        .by(base)
        .plain(0x0069_6cf0)
        .inputs(&inputs(&[&P3, &[Input::Flag]]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            let w = world(e);
            let p = case_point(e, case, 0);
            if case.word(3) == 0 {
                // No grid cell: every triangle.
                e.mem.set_u32(w.mesh + 0xa8 + 0x18, 0);
            }
            let o = outs(e);
            vec![w.mesh, p, o, o + 4]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn grid_range() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_69e0,
            navmesh::grid_range(Ptr<_>, Ptr, Ptr) -> bool
        ))
        .common()
        .by(base)
        .plain(0x0069_69e0)
        .inputs(&P3)
        .setup(|e, case| {
            let w = world(e);
            let a = point(e, [0, 0, 0]);
            let b = case_point(e, case, 0);
            let out_list = e.mem.alloc(0x40);
            let _ = out_list;
            vec![w.mesh, a, b]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn grid_cell() {
    Diff::new(entry!(
        0x0069_67c0,
        navmesh::grid_cell(Ptr<_>, u32, u32) -> u32
    ))
    .common()
    .plain(0x0069_67c0)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 7])])
    .setup(|e, case| vec![world(e).mesh + 0xa8, case.word(0), case.word(1)])
    .run()
    .assert_same();
}

#[test]
fn grid_cell_at() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_d370,
            navmesh::grid_cell_at(Ptr<_>, Ptr<_>, Ptr)
        ))
        .common()
        .by(base)
        .plain(0x0069_d370)
        .inputs(&inputs(&[
            &[Input::F32, Input::F32Swept(0x40a0_0000)],
            &[Input::F32Swept(0)],
        ]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            let w = world(e);
            let p = case_point(e, case, 0);
            let out = outs(e);
            vec![w.mesh + 0xa8, p, out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn plane_normal() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_71e0,
            navmesh::plane_normal(Ptr<_>, Ptr<_>, u16) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x0069_71e0)
        .inputs(&inputs(&[&P3, &[Input::Of(TRIANGLES)]]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            let w = world(e);
            vertex_from(e, w.mesh, 3, case, 0);
            let out = e.mem.alloc(0xc);
            vec![w.mesh, out, case.word(3)]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn water_can_cross() {
    Diff::new(entry!(
        0x006c_d5c0,
        navmesh::water_can_cross(Ptr, u32, u32, u32, Ptr<_>, u16, u32) -> bool
    ))
    .common()
    .plain(0x006c_d5c0)
    .inputs(&[Input::Of(FLAGS), Input::Flag])
    .setup(|e, case| {
        let w = world(e);
        let t = e.mem.u32(w.mesh + 0x3c);
        e.mem.set_u32(t + 0xc, case.word(0));
        let filter = e.mem.alloc(8);
        e.mem.set_u8(filter + 4, case.word(1) as u8);
        vec![filter, 1, 2, 3, w.mesh, 0, 4]
    })
    .run()
    .assert_same();
}

#[test]
fn referenced_triangle() {
    Diff::new(entry!(
        0x006a_78d0,
        navmesh::referenced_triangle(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006a_78d0)
    .inputs(&[Input::Of(TRIANGLES)])
    .setup(|e, case| {
        let w = world(e);
        let r = e.mem.alloc(0xc);
        e.mem.set_u32(r, w.mesh);
        e.mem.set_u16(r + 4, case.word(0) as u16);
        vec![r]
    })
    .run()
    .assert_same();
}

/// A counted holder slot, empty.
fn holder(e: &mut Engine) -> u32 {
    e.mem.alloc(4)
}

#[test]
fn resolve() {
    Diff::new(entry!(0x0069_ad00, navmesh::resolve(Ptr<_>, Ptr) -> bool))
        .common()
        .plain(0x0069_ad00)
        .inputs(&[Input::Of(&[0, 0x10]), Input::Flag])
        .setup(|e, case| {
            let w = world(e);
            e.mem.set_u32(w.info + 8, case.word(0));
            if case.word(1) == 0 {
                e.mem.set_u32(w.info + 0x54, 0);
            }
            let h = holder(e);
            vec![w.info, h]
        })
        .run()
        .assert_same();
}

#[test]
fn hold() {
    Diff::new(entry!(0x0069_0890, navmesh::hold(Ptr, u32)))
        .common()
        .plain(0x0069_0890)
        .inputs(&[Input::Flag])
        .setup(|e, case| {
            let w = world(e);
            let h = holder(e);
            vec![h, if case.word(0) == 1 { w.mesh } else { 0 }]
        })
        .run()
        .assert_same();
}

#[test]
fn info_world_space() {
    Diff::new(entry!(
        0x0069_0830,
        navmesh::info_world_space(Ptr<_>) -> u32
    ))
    .common()
    .plain(0x0069_0830)
    .inputs(&[Input::Flag])
    .setup(|e, case| {
        let w = world(e);
        vec![if case.word(0) == 1 {
            w.info
        } else {
            w.other_info
        }]
    })
    .run()
    .assert_same();
}

#[test]
fn parent_world_space() {
    Diff::new(entry!(
        0x0069_0800,
        navmesh::parent_world_space(Ptr<_>) -> u32
    ))
    .common()
    .plain(0x0069_0800)
    .inputs(&[Input::Flag])
    .setup(|e, case| {
        let w = world(e);
        vec![if case.word(0) == 1 {
            w.info
        } else {
            w.other_info
        }]
    })
    .run()
    .assert_same();
}

#[test]
fn is_loaded() {
    Diff::new(entry!(0x0069_dfb0, navmesh::is_loaded(Ptr<_>) -> bool))
        .common()
        .plain(0x0069_dfb0)
        .inputs(&[Input::Word])
        .setup(|e, case| {
            let w = world(e);
            e.mem.set_u32(w.info + 0x54, case.word(0));
            vec![w.info]
        })
        .run()
        .assert_same();
}

#[test]
fn info_mesh() {
    Diff::new(entry!(0x006a_1b60, navmesh::info_mesh(Ptr<_>) -> u32))
        .common()
        .plain(0x006a_1b60)
        .inputs(&[Input::Word])
        .setup(|e, case| {
            let w = world(e);
            e.mem.set_u32(w.info + 0x54, case.word(0));
            vec![w.info]
        })
        .run()
        .assert_same();
}

#[test]
fn reference_by_id() {
    Diff::new(entry!(0x0069_3d70, navmesh::reference_by_id(Ptr, u32) -> u32))
        .common()
        .plain(0x0069_3d70)
        .inputs(&[Input::Word])
        .setup(|e, case| {
            stand_ins(e);
            let p = e.mem.alloc(0x40);
            e.mem.set_u32(p + 0x1c + 0x10, 0x0abc_0000);
            vec![p, case.word(0)]
        })
        .run()
        .assert_same();
}

/// A cell: interior when the flag is set; its world space at +0x20.
fn cell(e: &mut Engine, interior: bool) -> u32 {
    let c = e.mem.alloc(0x40);
    e.mem.set_u32(c + 0x24, u32::from(interior));
    let world_space = e.mem.alloc(0x20);
    e.mem.set_u32(world_space + 0xc, 0x0000_3c01);
    e.mem.set_u32(c + 0x20, world_space);
    c
}

#[test]
fn info_for_cell() {
    Diff::new(entry!(0x006b_77e0, navmesh::info_for_cell(Ptr, Ptr) -> u32))
        .common()
        .plain(0x006b_77e0)
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            let map = e.mem.alloc(0x40);
            let inner = e.mem.alloc(0x40);
            e.mem.set_u32(map + 0x2c + 0x10, inner);
            e.mem.set_u32(inner + 0x10, 0x0777_0000);
            let c = match case.word(0) {
                0 => 0,
                1 => cell(e, true),
                _ => cell(e, false),
            };
            vec![map, c]
        })
        .run()
        .assert_same();
}

#[test]
fn info_in_world() {
    Diff::new(entry!(0x006b_7850, navmesh::info_in_world(Ptr, Ptr, u32) -> u32))
        .common()
        .plain(0x006b_7850)
        .inputs(&[Input::Of(&[0x3c01, 0x3c02]), Input::Word])
        .setup(|e, case| {
            stand_ins(e);
            let map = e.mem.alloc(0x40);
            let inner = e.mem.alloc(0x40);
            e.mem.set_u32(map + 0x2c + 0x10, inner);
            e.mem.set_u32(inner + 0x10, 0x0777_0000);
            let world_space = e.mem.alloc(0x20);
            e.mem.set_u32(world_space + 0xc, case.word(0));
            vec![map, world_space, case.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn potential_info() {
    Diff::new(entry!(0x006d_6f40, navmesh::potential_info(u32) -> u32))
        .common()
        .plain(0x006d_6f40)
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            let pathing = e.mem.u32(0x011d_ea10);
            let map = e.mem.u32(pathing + 0x10);
            let inner = e.mem.alloc(0x40);
            e.mem.set_u32(map + 0x2c + 0x10, inner);
            let c = match case.word(0) {
                0 => 0,
                1 => cell(e, true),
                _ => cell(e, false),
            };
            vec![c]
        })
        .run()
        .assert_same();
}

#[test]
fn potential_info_in_world() {
    Diff::new(entry!(0x006d_6f60, navmesh::potential_info_in_world(u32, u32) -> u32))
        .common()
        .plain(0x006d_6f60)
        .inputs(&[Input::Of(&[0x3c01, 0x3c02]), Input::Word])
        .setup(|e, case| {
            stand_ins(e);
            let pathing = e.mem.u32(0x011d_ea10);
            let map = e.mem.u32(pathing + 0x10);
            let inner = e.mem.alloc(0x40);
            e.mem.set_u32(map + 0x2c + 0x10, inner);
            let world_space = e.mem.alloc(0x20);
            e.mem.set_u32(world_space + 0xc, case.word(0));
            vec![world_space, case.word(1)]
        })
        .run()
        .assert_same();
}

// ---- The search ----

/// Two floats from the case at `i`.
fn pair(e: &mut Engine, case: &Case, i: usize) -> u32 {
    let p = e.mem.alloc(8);
    e.mem.set_u32(p, bits(case, i));
    e.mem.set_u32(p + 4, bits(case, i + 1));
    p
}

const F2: [Input; 2] = [Input::F32, Input::F32Swept(HALF)];

#[test]
fn sort_key() {
    for base in BY_THREAD {
        Diff::new(entry!(0x006b_9710, search::sort_key(Ptr<_>) -> f32))
            .common()
            .by(base)
            .plain(0x006b_9710)
            .inputs(&[Input::F32, Input::F32])
            .float_sweep(FLOAT_SWEEP)
            .setup(|e, case| {
                stand_ins(e);
                vec![pair(e, case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn second_float() {
    for base in BY_THREAD {
        Diff::new(entry!(0x006b_9130, search::second_float(Ptr<_>) -> f64))
            .common()
            .by(base)
            .plain(0x006b_9130)
            .inputs(&[Input::F32Swept(ONE), Input::F32])
            .setup(|e, case| {
                stand_ins(e);
                vec![pair(e, case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn first_float() {
    for base in BY_THREAD {
        Diff::new(entry!(0x006a_7f50, search::first_float(Ptr<_>) -> f64))
            .common()
            .by(base)
            .plain(0x006a_7f50)
            .inputs(&F2)
            .setup(|e, case| {
                stand_ins(e);
                vec![pair(e, case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn request_radius() {
    for base in BY_THREAD {
        Diff::new(entry!(0x0069_ef80, search::request_radius(Ptr) -> f64))
            .common()
            .by(base)
            .plain(0x0069_ef80)
            .inputs(&[Input::F32])
            .setup(|e, case| {
                stand_ins(e);
                let r = e.mem.alloc(0x80);
                e.mem.set_u32(r + 0x68, bits(case, 0));
                vec![r]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn keys_equal() {
    Diff::new(entry!(0x006b_81d0, search::keys_equal(Ptr, u32, u32) -> u8))
        .common()
        .plain(0x006b_81d0)
        .inputs(&[Input::Word, Input::Word])
        .setup(|_, case| vec![0x1000, case.word(0), case.word(1)])
        .run()
        .assert_same();
}

#[test]
fn keys_equal_16() {
    Diff::new(entry!(0x0069_1e50, search::keys_equal_16(Ptr, u16, u16) -> bool))
        .common()
        .plain(0x0069_1e50)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 0x1_0001, 0xffff])])
        .setup(|_, case| vec![0x1000, case.word(0), case.word(1)])
        .run()
        .assert_same();
}

#[test]
fn hash() {
    Diff::new(entry!(0x006c_6a60, search::hash(Ptr<_>, u32) -> u32))
        .common()
        .plain(0x006c_6a60)
        .inputs(&[Input::Word, Input::Of(&[1, 7, 0x25, 0xffff_ffff])])
        .setup(|e, case| {
            stand_ins(e);
            let m = e.mem.alloc(8);
            e.mem.set_u32(m + 4, case.word(1));
            vec![m, case.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn hash_16() {
    Diff::new(entry!(0x0049_c4c0, search::hash_16(Ptr<_>, u16) -> u32))
        .common()
        .plain(0x0049_c4c0)
        .inputs(&[Input::Word, Input::Of(&[1, 7, 0x25, 0xffff_ffff])])
        .setup(|e, case| {
            stand_ins(e);
            let m = e.mem.alloc(8);
            e.mem.set_u32(m + 4, case.word(1));
            vec![m, case.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn node_key() {
    Diff::new(entry!(0x006a_94f0, search::node_key(Ptr, Ptr, u16) -> u32))
        .common()
        .plain(0x006a_94f0)
        .inputs(&[Input::Word, Input::Word])
        .setup(|e, case| {
            stand_ins(e);
            let m = e.mem.alloc(0x10);
            e.mem.set_u32(m + 0xc, case.word(0));
            vec![0x1000, m, case.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn first_word_at_94() {
    Diff::new(entry!(0x0069_e390, search::first_word_at_94(Ptr) -> u32))
        .common()
        .plain(0x0069_e390)
        .inputs(&[Input::Word])
        .setup(|e, case| {
            stand_ins(e);
            let o = e.mem.alloc(0x98);
            e.mem.set_u32(o + 0x94, case.word(0));
            vec![o]
        })
        .run()
        .assert_same();
}

#[test]
fn scaled_cost() {
    for base in BY_THREAD {
        Diff::new(entry!(0x006f_4790, search::scaled_cost(Ptr, Ptr<_>) -> u32))
            .common()
            .by(base)
            .plain(0x006f_4790)
            .inputs(&[Input::F32, Input::F32, Input::F32Swept(ONE)])
            .float_sweep(FLOAT_SWEEP)
            .setup(|e, case| {
                stand_ins(e);
                let s = e.mem.alloc(4);
                e.mem.set_u32(s, bits(case, 0));
                vec![s, pair(e, case, 1)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn scrap_new() {
    Diff::new(entry!(0x006a_1f90, search::scrap_new(u32, Ptr) -> u32))
        .common()
        .plain(0x006a_1f90)
        .inputs(&[Input::Of(&[0, 4, 0x24])])
        .setup(|e, case| {
            stand_ins(e);
            vec![case.word(0), 0x0300_2000]
        })
        .run()
        .assert_same();
}

#[test]
fn is_goal() {
    for base in BY_THREAD {
        Diff::new(entry!(0x006a_79c0, search::is_goal(Ptr<_>, Ptr) -> bool))
            .common()
            .by(base)
            .plain(0x006a_79c0)
            .inputs(&inputs(&[
                &P3,
                &[Input::F32Swept(0x4348_0000)],
                &[Input::Of(&[0, 1, 2])],
            ]))
            .max_cases(256)
            .float_sweep(FLOAT_SWEEP)
            .setup(|e, case| {
                let w = world(e);
                point_at(
                    e,
                    w.node + 0x10,
                    [bits(case, 0), bits(case, 1), bits(case, 2)],
                );
                let request = e.mem.u32(w.search + 0x2058);
                e.mem.set_u32(request + 0x68, bits(case, 3));
                match case.word(4) {
                    0 => e.mem.set_u32(w.search + 0x2058, 0),
                    1 => e.mem.set_u16(w.node + 0xc, 1),
                    _ => {}
                }
                vec![w.search, w.node]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn info_is_goal() {
    Diff::new(entry!(0x006b_8c20, search::info_is_goal(Ptr, Ptr) -> u32))
        .common()
        .plain(0x006b_8c20)
        .inputs(&[Input::Of(&[0, 5, 6])])
        .setup(|e, case| {
            stand_ins(e);
            let s = e.mem.alloc(0x2078);
            e.mem.set_u32(s + 0x2074, 5);
            let n = e.mem.alloc(0xc);
            e.mem.set_u32(n + 8, case.word(0));
            vec![s, n]
        })
        .run()
        .assert_same();
}

#[test]
fn location_center() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006a_6eb0,
            search::location_center(Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006a_6eb0)
        .inputs(&P3)
        .setup(|e, case| {
            stand_ins(e);
            let l = e.mem.alloc(0x14);
            point_at(e, l + 8, [bits(case, 0), bits(case, 1), bits(case, 2)]);
            let out = e.mem.alloc(0xc);
            vec![l, out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn element() {
    Diff::new(entry!(0x006a_7ad0, search::element(Ptr, u32) -> u32))
        .common()
        .plain(0x006a_7ad0)
        .inputs(&[Input::Word])
        .setup(|e, case| {
            let w = world(e);
            vec![w.list, case.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn list_element() {
    Diff::new(entry!(0x0069_dec0, search::list_element(Ptr, u32) -> u32))
        .common()
        .plain(0x0069_dec0)
        .inputs(&[Input::Word])
        .setup(|e, case| {
            let w = world(e);
            vec![w.list, case.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn entry_8() {
    Diff::new(entry!(0x0069_50d0, search::entry_8(Ptr<_>, u32) -> u32))
        .common()
        .plain(0x0069_50d0)
        .inputs(&[Input::Word])
        .setup(|e, case| vec![world(e).list, case.word(0)])
        .run()
        .assert_same();
}

#[test]
fn entry_14() {
    Diff::new(entry!(0x006b_3160, search::entry_14(Ptr<_>, u32) -> u32))
        .common()
        .plain(0x006b_3160)
        .inputs(&[Input::Word])
        .setup(|e, case| vec![world(e).list, case.word(0)])
        .run()
        .assert_same();
}

#[test]
fn entry_14_of() {
    Diff::new(entry!(0x006d_ad90, search::entry_14_of(Ptr<_>, u32) -> u32))
        .common()
        .plain(0x006d_ad90)
        .inputs(&[Input::Word])
        .setup(|e, case| vec![world(e).list, case.word(0)])
        .run()
        .assert_same();
}

#[test]
fn free_data() {
    Diff::new(entry!(0x006a_8500, search::free_data(Ptr<_>)))
        .common()
        .plain(0x006a_8500)
        .inputs(&[Input::Word])
        .setup(|e, case| {
            stand_ins(e);
            vec![array(e, case.word(0), 3, 4)]
        })
        .run()
        .assert_same();
}

const SIZES: &[u32] = &[0, 1, 3];

#[test]
fn smoother_path_edge_array() {
    Diff::new(entry!(
        0x006f_30e0,
        search::smoother_path_edge_array(Ptr<_>) -> Ptr<_>
    ))
    .family(&pathing::PATHING)
    .setup(|e, _| vec![array(e, 0xfeed, 3, 7)])
    .run()
    .assert_same();
}

#[test]
fn smoother_unique_vertex_array() {
    Diff::new(entry!(
        0x006f_3110,
        search::smoother_unique_vertex_array(Ptr<_>) -> Ptr<_>
    ))
    .family(&pathing::PATHING)
    .setup(|e, _| vec![array(e, 0xfeed, 3, 7)])
    .run()
    .assert_same();
}

#[test]
fn smoother_bounds_edge_array() {
    Diff::new(entry!(
        0x006f_3140,
        search::smoother_bounds_edge_array(Ptr<_>) -> Ptr<_>
    ))
    .family(&pathing::PATHING)
    .setup(|e, _| vec![array(e, 0xfeed, 3, 7)])
    .run()
    .assert_same();
}

#[test]
fn smoother_array_should_shrink() {
    Diff::new(entry!(
        0x006f_3170,
        search::smoother_array_should_shrink(Ptr<_>) -> bool
    ))
    .family(&pathing::PATHING)
    .inputs(&[
        Input::Of(&[0, 7, 0x400, 0x401, 0x7ff, 0x800, 0x801, u32::MAX]),
        Input::Of(&[0, 1, 2, 0x100, 0x101, 0xffff_fc01, 0xffff_fc02, u32::MAX]),
    ])
    .setup(|e, case| vec![array(e, 0, case.word(1), case.word(0))])
    .run()
    .assert_same();
}

#[test]
fn init_vertices() {
    Diff::new(entry!(0x006b_3eb0, search::init_vertices(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006b_3eb0)
        .inputs(&[Input::Of(SIZES), Input::Of(SIZES)])
        .setup(|e, case| {
            stand_ins(e);
            vec![array(e, 0x77, 0x77, 0x77), case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn init_nodes() {
    Diff::new(entry!(0x006b_3f40, search::init_nodes(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006b_3f40)
        .inputs(&[Input::Of(SIZES), Input::Of(SIZES)])
        .setup(|e, case| {
            stand_ins(e);
            vec![array(e, 0x77, 0x77, 0x77), case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn init_indices() {
    Diff::new(entry!(0x0069_2290, search::init_indices(Ptr<_>, u32, u32)))
        .common()
        .plain(0x0069_2290)
        .inputs(&[Input::Of(SIZES), Input::Of(SIZES)])
        .setup(|e, case| {
            stand_ins(e);
            vec![array(e, 0x77, 0x77, 0x77), case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

/// An array of `size` of `capacity` 32-byte elements (word 0 of the case says which shape).
fn growing(e: &mut Engine, case: &Case) -> u32 {
    let (size, capacity) =
        [(0, 0), (2, 4), (4, 4), (3, 0x400), (0x401, 0x401)][case.word(0) as usize];
    let data = e.mem.alloc(0x20 * capacity.max(1));
    array(e, data, size, capacity)
}

#[test]
fn next_index() {
    Diff::new(entry!(0x0069_2200, search::next_index(Ptr<_>) -> u32))
        .common()
        .plain(0x0069_2200)
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            vec![growing(e, case)]
        })
        .run()
        .assert_same();
}

#[test]
fn next_slot() {
    Diff::new(entry!(0x006b_4060, search::next_slot(Ptr<_>) -> u32))
        .common()
        .plain(0x006b_4060)
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            vec![growing(e, case)]
        })
        .run()
        .assert_same();
}

#[test]
fn push_index() {
    Diff::new(entry!(0x0069_1820, search::push_index(Ptr<_>, Ptr) -> u32))
        .common()
        .plain(0x0069_1820)
        .inputs(&[Input::Of(&[0, 1, 2]), Input::Word])
        .setup(|e, case| {
            stand_ins(e);
            let a = growing(e, case);
            let v = e.mem.alloc(4);
            e.mem.set_u32(v, case.word(1));
            vec![a, v]
        })
        .run()
        .assert_same();
}

#[test]
fn copy_indices() {
    Diff::new(entry!(
        0x0069_18a0,
        search::copy_indices(Ptr<_>, u32, u32) -> u32
    ))
    .common()
    .plain(0x0069_18a0)
    .inputs(&[Input::Of(&[0, 1, 3])])
    .setup(|e, case| {
        stand_ins(e);
        let block = e.call(0x0040_1000, &[0x10]).u32();
        vec![0x1000, block, case.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn allocate_indices() {
    Diff::new(entry!(
        0x0069_1870,
        search::allocate_indices(Ptr<_>, u32) -> u32
    ))
    .common()
    .plain(0x0069_1870)
    .inputs(&[Input::Of(&[0, 1, 3])])
    .setup(|e, case| {
        stand_ins(e);
        vec![0x1000, case.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn allocate_entries() {
    Diff::new(entry!(
        0x0069_af80,
        search::allocate_entries(Ptr<_>, u32) -> u32
    ))
    .common()
    .plain(0x0069_af80)
    .inputs(&[Input::Of(&[0, 1, 3])])
    .setup(|e, case| {
        stand_ins(e);
        vec![0x1000, case.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn free_block() {
    Diff::new(entry!(0x006d_b090, search::free_block(Ptr<_>, u32)))
        .common()
        .plain(0x006d_b090)
        .inputs(&[Input::Of(&[0x10, 0x40])])
        .setup(|e, case| {
            stand_ins(e);
            let block = e.call(0x0040_1000, &[case.word(0)]).u32();
            vec![0x1000, block]
        })
        .run()
        .assert_same();
}

#[test]
fn index_array_new() {
    Diff::new(entry!(
        0x0069_17d0,
        search::index_array_new(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x0069_17d0)
    .inputs(&[Input::Flag])
    .setup(|e, _| {
        stand_ins(e);
        vec![array(e, 0x77, 0x77, 0x77)]
    })
    .run()
    .assert_same();
}

#[test]
fn index_array_drop() {
    Diff::new(entry!(0x0069_1800, search::index_array_drop(Ptr<_>)))
        .common()
        .plain(0x0069_1800)
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            vec![growing(e, case)]
        })
        .run()
        .assert_same();
}

#[test]
fn edge_array_new() {
    Diff::new(entry!(
        0x0069_b2c0,
        search::edge_array_new(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x0069_b2c0)
    .inputs(&[Input::Flag])
    .setup(|e, _| {
        stand_ins(e);
        vec![array(e, 0x77, 0x77, 0x77)]
    })
    .run()
    .assert_same();
}

#[test]
fn edge_array_drop() {
    Diff::new(entry!(0x0069_b2f0, search::edge_array_drop(Ptr<_>)))
        .common()
        .plain(0x0069_b2f0)
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            vec![growing(e, case)]
        })
        .run()
        .assert_same();
}

#[test]
fn construct_20s() {
    Diff::new(entry!(0x006a_8a30, search::construct_20s(Ptr, u32, u32)))
        .common()
        .plain(0x006a_8a30)
        .inputs(&[Input::Of(SIZES)])
        .setup(|e, case| {
            stand_ins(e);
            let block = e.mem.alloc(0x80);
            vec![0x1000, block, case.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn construct_12s() {
    Diff::new(entry!(0x006d_03d0, search::construct_12s(Ptr, u32, u32)))
        .common()
        .plain(0x006d_03d0)
        .inputs(&[Input::Of(SIZES)])
        .setup(|e, case| {
            stand_ins(e);
            let block = e.mem.alloc(0x80);
            vec![0x1000, block, case.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn construct_32s() {
    Diff::new(entry!(0x006b_40f0, search::construct_32s(Ptr, u32, u32)))
        .common()
        .plain(0x006b_40f0)
        .inputs(&[Input::Of(SIZES)])
        .setup(|e, case| {
            stand_ins(e);
            let block = e.mem.alloc(0x80);
            vec![0x1000, block, case.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn slots_new() {
    Diff::new(entry!(0x006b_3de0, search::slots_new(Ptr) -> Ptr))
        .common()
        .plain(0x006b_3de0)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            stand_ins(e);
            let s = e.mem.alloc(0x1fe0);
            for i in 0..0x7f8 {
                e.mem.set_u32(s + 4 * i, 0x6b6b_6b6b);
            }
            vec![s]
        })
        .run()
        .assert_same();
}

#[test]
fn queue_new() {
    for base in BY_THREAD {
        Diff::new(entry!(0x006b_9470, search::queue_new(Ptr<_>) -> Ptr<_>))
            .common()
            .by(base)
            .plain(0x006b_9470)
            .inputs(&[Input::Flag])
            .setup(|e, _| {
                stand_ins(e);
                let q = e.mem.alloc(0x54);
                for i in 0..0x15 {
                    e.mem.set_u32(q + 4 * i, 0x6b6b_6b6b);
                }
                vec![q]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn search_new() {
    Diff::new(entry!(0x006a_7b10, search::search_new(Ptr<_>) -> Ptr<_>))
        .common()
        .plain(0x006a_7b10)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            stand_ins(e);
            let s = e.mem.alloc(0x2084);
            for i in 0..0x821 {
                e.mem.set_u32(s + 4 * i, 0x6b6b_6b6b);
            }
            vec![s]
        })
        .run()
        .assert_same();
}

#[test]
fn at_5c() {
    Diff::new(entry!(0x006c_9900, search::at_5c(u32) -> u32))
        .common()
        .plain(0x006c_9900)
        .inputs(&[Input::Word])
        .setup(|_, case| vec![case.word(0)])
        .run()
        .assert_same();
}

#[test]
fn at_34() {
    Diff::new(entry!(0x006a_9540, search::at_34(Ptr) -> u32))
        .common()
        .plain(0x006a_9540)
        .inputs(&[Input::Word])
        .setup(|_, case| vec![case.word(0)])
        .run()
        .assert_same();
}

/// The scalar deleting destructor runs the array's destructor body, then frees only with bit 0.
#[test]
fn bounds_triangle_array_delete() {
    Diff::new(entry!(
        0x0069_d0c0,
        search::bounds_triangle_array_delete(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x0069_d0c0)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3, 0xffff_ffff])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x0069_cd40, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x10), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The pathing-location array's scalar deleting destructor: `006abfc0`, then free with bit 0.
#[test]
fn location_array_delete() {
    Diff::new(entry!(
        0x006a_bfe0,
        search::location_array_delete(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006a_bfe0)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3, 0xffff_ffff])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006a_bfc0, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x10), case.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn tasklet_data_new() {
    Diff::new(entry!(0x006c_78d0, search::tasklet_data_new(Ptr) -> Ptr))
        .common()
        .plain(0x006c_78d0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            let this = e.mem.alloc(8);
            e.mem.set_u32(this + 4, 0xffff_ffff);
            vec![this]
        })
        .run()
        .assert_same();
}

#[test]
fn win32_tasklet_data_new() {
    Diff::new(entry!(0x006c_7850, search::win32_tasklet_data_new(Ptr) -> Ptr))
        .common()
        .plain(0x006c_7850)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x0044_dee0, |_, _| Ret::default());
            let this = e.mem.alloc(0x20);
            for i in 0..8 {
                e.mem.set_u32(this + i * 4, 0xffff_ffff);
            }
            vec![this]
        })
        .run()
        .assert_same();
}

/// The thread-heap allocate rounds the size up to 0x80 before `005e0ad0`.
#[test]
fn thread_heap_alloc() {
    Diff::new(entry!(0x006e_7620, search::thread_heap_alloc(u32, u32) -> u32))
        .common()
        .plain(0x006e_7620)
        .inputs(&[
            Input::Of(&[0, 1, 0x7f, 0x80, 0x81, 0xffff_ff80, 0xffff_ffff]),
            Input::Word,
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00c8_5750, |_, _| ret(0x4000));
            e.register(0x005e_0ad0, |_, a| ret(0x9000u32.wrapping_add(a[1])));
            vec![case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn cache_new() {
    Diff::new(entry!(0x006e_7650, search::cache_new(Ptr) -> Ptr))
        .common()
        .plain(0x006e_7650)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            for callee in [0x0049_68b0, 0x006e_9050, 0x006e_9230, 0x0043_8660] {
                e.register(callee, |_, _| Ret::default());
            }
            let this = e.mem.alloc(0x44);
            e.mem.set_u8(this + 0x40, 9);
            vec![this]
        })
        .run()
        .assert_same();
}

/// `006240d0` runs on both halves of the pair.
#[test]
fn queue_pair_new() {
    Diff::new(entry!(0x006b_c8b0, pov::queue_pair_new(Ptr) -> Ptr))
        .common()
        .plain(0x006b_c8b0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x0062_40d0, |_, _| Ret::default());
            vec![e.mem.alloc(0x20)]
        })
        .run()
        .assert_same();
}

#[test]
fn fwd_68d0() {
    Diff::new(entry!(0x006a_68b0, search::fwd_68d0(Ptr)))
        .common()
        .plain(0x006a_68b0)
        .inputs(&[Input::Word])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x0045_cec0, |_, _| Ret::default());
            vec![case.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn member_8_ctor() {
    Diff::new(entry!(0x006a_68d0, search::member_8_ctor(Ptr)))
        .common()
        .plain(0x006a_68d0)
        .inputs(&[Input::Word])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x0045_cec0, |_, _| Ret::default());
            vec![case.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn construct_zeroed_fours() {
    Diff::new(entry!(
        0x006a_68f0,
        search::construct_zeroed_fours(Ptr, u32, u32)
    ))
    .common()
    .plain(0x006a_68f0)
    .inputs(&[Input::Word, Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
        e.register(0x0041_4430, |_, _| Ret::default());
        vec![case.word(0), case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

#[test]
fn placement_new_ones() {
    Diff::new(entry!(
        0x006e_1280,
        search::placement_new_ones(Ptr, u32, u32)
    ))
    .common()
    .plain(0x006e_1280)
    .inputs(&[Input::Word, Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
        vec![case.word(0), case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

/// The grow takes each of its three branches: null buffer, `count == capacity`, and move + free.
#[test]
fn array_grow() {
    Diff::new(entry!(0x006e_12c0, search::array_grow(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006e_12c0)
        .inputs(&[
            Input::Of(&[0, 0x2000]),
            Input::Of(&[0, 4]),
            Input::Of(&[0, 2, 4]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x7007_0000 + i);
            }
            let a = array(e, case.word(0), 3, case.word(1));
            vec![a, case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

#[test]
fn los_map_new() {
    Diff::new(entry!(
        0x006e_1370,
        search::los_map_new(Ptr, u32, u32, u32, f32) -> Ptr
    ))
    .common()
    .plain(0x006e_1370)
    .inputs(&[
        Input::Word,
        Input::Word,
        Input::Word,
        Input::Word,
        Input::Of(&[0x3f80_0000, 0x7f80_0001, 0, 0xbf80_0000]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        for callee in [0x0049_68b0, 0x006e_2080, 0x0042_f800] {
            e.register(callee, |_, _| Ret::default());
        }
        let this = e.mem.alloc(0x50);
        for i in 0..0x14 {
            e.mem.set_u32(this + 4 * i, 0x6b6b_6b6b);
        }
        vec![this, case.word(1), case.word(2), case.word(3), case.word(4)]
    })
    .run()
    .assert_same();
}

#[test]
fn delete_fwd_3a50() {
    Diff::new(entry!(0x006e_3f10, search::delete_fwd_3a50(Ptr, u32) -> u32))
        .common()
        .plain(0x006e_3f10)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_3a50, |_, _| ret(0xdead_beef));
            vec![case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn delete_fwd_3880() {
    Diff::new(entry!(0x006e_3f20, search::delete_fwd_3880(Ptr, u32) -> u32))
        .common()
        .plain(0x006e_3f20)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_3880, |_, _| ret(0xdead_beef));
            vec![case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

/// A `memmove` that really copies, so the written memory compares.
fn memmove(e: &mut Engine, a: &[u32]) -> Ret {
    let (dst, src, n) = (a[0], a[1], a[2]);
    let bytes = e.mem.bytes(src, n);
    e.mem.write(dst, &bytes);
    Ret::default()
}

/// The 0x24-byte element move: forward, backward, equal and zero count.
#[test]
fn move_elements_24() {
    Diff::new(entry!(
        0x006e_3e70,
        search::move_elements_24(Ptr, u32, u32, u32)
    ))
    .common()
    .plain(0x006e_3e70)
    .inputs(&[
        Input::Word,
        Input::Of(&[0x3000, 0x4000]),
        Input::Of(&[0x3000, 0x4000, 0x5000]),
        Input::Of(&[0, 1, 2, 3]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x00ec_7230, memmove);
        for page in [0x3000u32, 0x4000, 0x5000] {
            e.map(page, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(page + 4 * i, 0x2424_0000 + page + i);
            }
        }
        vec![case.word(0), case.word(1), case.word(2), case.word(3)]
    })
    .run()
    .assert_same();
}

/// The push grows through slot 1 with capacity 4 when empty, else takes the next capacity and
/// resizes; the old count is returned either way.
#[test]
fn array_push() {
    Diff::new(entry!(0x006f_31f0, search::array_push(Ptr<_>) -> u32))
        .common()
        .plain(0x006f_31f0)
        .inputs(&[Input::Of(&[0, 1]), Input::Of(&[0, 4])])
        .setup(|e, case| {
            stand_ins(e);
            // `register` takes fn pointers, so the flag goes through memory.
            e.map(0x3000_0000, 0x1000);
            e.mem.set_u32(0x3000_0000, case.word(0));
            e.register(0x0043_8b90, |e, _| ret(e.mem.u32(0x3000_0000)));
            e.register(0x009a_3910, |_, _| ret(8));
            e.register(0x009f_6540, |_, _| Ret::default());
            let capacity = case.word(1);
            let a = array(e, u32::from(capacity > 0) * 0x2000, 2, capacity);
            vec![a]
        })
        .run()
        .assert_same();
}

#[test]
fn construct_elements_10() {
    Diff::new(entry!(
        0x006f_3280,
        search::construct_elements_10(Ptr, u32, u32)
    ))
    .common()
    .plain(0x006f_3280)
    .inputs(&[Input::Word, Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
        e.register(0x0062_40d0, |_, _| Ret::default());
        vec![case.word(0), case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

/// The sized init zeroes the header, reserves `max(reserve, size)` and constructs `size` elements.
#[test]
fn array_init_sized() {
    Diff::new(entry!(
        0x006f_3320,
        search::array_init_sized(Ptr<_>, u32, u32)
    ))
    .common()
    .plain(0x006f_3320)
    .inputs(&[Input::Of(&[0, 4, 8]), Input::Of(&[0, 1, 2])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
        e.register(0x0062_40d0, |_, _| Ret::default());
        let a = array(e, 0x6b6b_6b6b, 0x6b6b_6b6b, 0x6b6b_6b6b);
        vec![a, case.word(0), case.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn construct_elements_24() {
    Diff::new(entry!(
        0x006e_3c90,
        search::construct_elements_24(Ptr, u32, u32)
    ))
    .common()
    .plain(0x006e_3c90)
    .inputs(&[Input::Word, Input::Word, Input::Of(&[0, 1, 2])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
        vec![case.word(0), case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

/// Like `array_grow`, but moving with `006e3e70`.
#[test]
fn array_grow_3d30() {
    Diff::new(entry!(
        0x006e_3d30,
        search::array_grow_3d30(Ptr<_>, u32, u32)
    ))
    .common()
    .plain(0x006e_3d30)
    .inputs(&[
        Input::Of(&[0, 1]),
        Input::Of(&[0, 64]),
        Input::Of(&[0, 2, 4]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x00ec_7230, memmove);
        let data = u32::from(case.word(0) != 0) * e.mem.alloc(0x100);
        let a = array(e, data, 3, case.word(1));
        vec![a, case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

#[test]
fn small_element_new() {
    Diff::new(entry!(0x0069_2870, search::small_element_new(Ptr) -> Ptr))
        .common()
        .plain(0x0069_2870)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            let this = e.mem.alloc(8);
            e.mem.write(this, &[0xff; 8]);
            vec![this]
        })
        .run()
        .assert_same();
}

#[test]
fn construct_small_elements() {
    Diff::new(entry!(
        0x006927d0,
        search::construct_small_elements(Ptr, u32, u32)
    ))
    .common()
    .plain(0x006927d0)
    .inputs(&[Input::Word, Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
        vec![case.word(0), case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

/// The 0x28-byte element move: forward, backward, equal and zero count.
#[test]
fn move_elements_28() {
    Diff::new(entry!(
        0x006928a0,
        search::move_elements_28(Ptr, u32, u32, u32)
    ))
    .common()
    .plain(0x006928a0)
    .inputs(&[
        Input::Word,
        Input::Of(&[0x3000, 0x4000]),
        Input::Of(&[0x3000, 0x4000, 0x5000]),
        Input::Of(&[0, 1, 2]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x00ec_7230, memmove);
        for page in [0x3000u32, 0x4000, 0x5000] {
            e.map(page, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(page + 4 * i, 0x2828_0000 + page + i);
            }
        }
        vec![case.word(0), case.word(1), case.word(2), case.word(3)]
    })
    .run()
    .assert_same();
}

#[test]
fn navmesh_delete_fwd() {
    Diff::new(entry!(0x0069_2940, search::navmesh_delete_fwd(Ptr, u32) -> Ptr))
        .common()
        .plain(0x0069_2940)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x0068_ed30, |_, _| ret(0x1234_5000));
            vec![case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn element_28_delete() {
    Diff::new(entry!(0x006a_c0b0, search::element_28_delete(Ptr, u32) -> Ptr))
        .common()
        .plain(0x006a_c0b0)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x004f_f7e0, |_, _| Ret::default());
            e.register(0x0040_1030, |_, _| Ret::default());
            vec![e.mem.alloc(0x28), case.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn destruct_elements_28() {
    Diff::new(entry!(
        0x006a_c070,
        search::destruct_elements_28(Ptr, u32, u32)
    ))
    .common()
    .plain(0x006a_c070)
    .inputs(&[Input::Word, Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x004f_f7e0, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![case.word(0), case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

/// The clear destructs the elements, and frees the buffer only when asked.
#[test]
fn array_clear_sized() {
    Diff::new(entry!(0x006a_c010, search::array_clear_sized(Ptr<_>, u8)))
        .common()
        .plain(0x006a_c010)
        .inputs(&[Input::Of(&[0, 1]), Input::Of(&[0, 0x2000])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x004f_f7e0, |_, _| Ret::default());
            e.register(0x0040_1030, |_, _| Ret::default());
            let a = array(e, case.word(1), 2, 4);
            vec![a, case.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn sl_point_search_new() {
    Diff::new(entry!(0x006a_c0e0, search::sl_point_search_new(Ptr) -> Ptr))
        .common()
        .plain(0x006a_c0e0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            // `006dcbb0` is `location::new` already, so it is not stood in.
            e.register(0x006a_6a40, |_, _| Ret::default());
            let this = e.mem.alloc(0x20f0);
            for i in 0..0x83c {
                e.mem.set_u32(this + 4 * i, 0x6b6b_6b6b);
            }
            vec![this]
        })
        .run()
        .assert_same();
}

#[test]
fn byte_at_40() {
    Diff::new(entry!(0x006b_05d0, search::byte_at_40(Ptr) -> u8))
        .common()
        .plain(0x006b_05d0)
        .inputs(&[Input::Word])
        .setup(|e, case| {
            stand_ins(e);
            let n = e.mem.alloc(0x44);
            e.mem.set_u32(n + 0x40, case.word(0));
            vec![n]
        })
        .run()
        .assert_same();
}

#[test]
fn edges_equal() {
    Diff::new(entry!(
        0x006d_4ca0,
        search::edges_equal(Ptr<_>, Ptr<_>) -> bool
    ))
    .common()
    .plain(0x006d_4ca0)
    .inputs(&[Input::Of(&[0, 1]), Input::Of(&[0, 1, 0x1_0000])])
    .setup(|e, case| {
        stand_ins(e);
        let (a, b) = (e.mem.alloc(0xc), e.mem.alloc(0xc));
        e.mem.set_u32(a, 0x10);
        e.mem.set_u32(b, 0x10 + case.word(0));
        e.mem.set_u32(a + 4, 0x0005_0003);
        e.mem.set_u32(b + 4, 0x0007_0003 + case.word(1));
        vec![a, b]
    })
    .run()
    .assert_same();
}

#[test]
fn append_edge() {
    Diff::new(entry!(0x006d_b4f0, search::append_edge(Ptr<_>, u32) -> u32))
        .common()
        .plain(0x006d_b4f0)
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            let a = growing(e, case);
            let item = e.mem.alloc(0xc);
            e.mem.set_u32(item, 0x1234);
            e.mem.set_u32(item + 4, 0x0000_0002);
            e.mem.set_u32(item + 8, 0x0000_0001);
            vec![a, item]
        })
        .run()
        .assert_same();
}

#[test]
fn solution_node() {
    Diff::new(entry!(0x006e_78b0, search::solution_node(Ptr, u32) -> u32))
        .common()
        .plain(0x006e_78b0)
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            let s = e.mem.alloc(0x20);
            let data = e.mem.alloc(0x100);
            e.mem.set_u32(s + 8 + 4, data);
            e.mem.set_u32(s + 8 + 8, 3);
            e.mem.set_u32(s + 8 + 0xc, 4);
            vec![s, case.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn tagged_new() {
    Diff::new(entry!(0x006e_cba0, search::tagged_new(Ptr, u8, u32) -> Ptr))
        .common()
        .plain(0x006e_cba0)
        .inputs(&[Input::Of(&[0, 1, 0x101]), Input::Word])
        .setup(|e, case| {
            stand_ins(e);
            let t = e.mem.alloc(8);
            vec![t, case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

// ---- The point-of-view search ----

#[test]
fn copy_pair() {
    Diff::new(entry!(
        0x0069_85f0,
        pov::copy_pair(Ptr<_>, Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x0069_85f0)
    .inputs(&F2)
    .setup(|e, case| {
        stand_ins(e);
        let out = e.mem.alloc(8);
        vec![out, pair(e, case, 0)]
    })
    .run()
    .assert_same();
}

#[test]
fn relative() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_8620,
            pov::relative(Ptr<_>, Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x0069_8620)
        .inputs(&inputs(&[&F2, &F2]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let out = e.mem.alloc(8);
            vec![pair(e, case, 0), out, pair(e, case, 2)]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn rotated() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006a_0e90,
            pov::rotated(Ptr<_>, Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006a_0e90)
        .inputs(&inputs(&[&F2, &F2]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let out = e.mem.alloc(8);
            vec![pair(e, case, 0), out, pair(e, case, 2)]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn quadrant() {
    for base in BY_THREAD {
        Diff::new(entry!(0x0069_8680, pov::quadrant(Ptr<_>) -> u32))
            .common()
            .by(base)
            .plain(0x0069_8680)
            .inputs(&[Input::F32, Input::F32])
            .setup(|e, case| {
                stand_ins(e);
                vec![pair(e, case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn arc_contains() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006a_0660,
            pov::arc_contains(Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006a_0660)
        .inputs(&inputs(&[&F2, &[Input::Flag]]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let arc = e.mem.alloc(0x14);
            point_at(e, arc, [ONE, 0, 0]);
            e.mem.set_u32(arc + 8, 0x3f35_04f3);
            e.mem.set_u32(arc + 0xc, 0x3f35_04f3);
            e.mem.set_u32(arc + 0x10, case.word(2));
            vec![arc, pair(e, case, 0)]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn sphere_new() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006a_04b0,
            pov::sphere_new(Ptr<_>, Ptr<_>, f32) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006a_04b0)
        .inputs(&[Input::F32, Input::F32])
        .setup(|e, case| {
            stand_ins(e);
            let s = e.mem.alloc(0x10);
            let c = point(e, [bits(case, 1), ONE, TWO]);
            vec![s, c, bits(case, 0)]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn angle_new() {
    for base in BY_THREAD {
        Diff::new(entry!(0x006a_04e0, pov::angle_new(Ptr<_>, f32) -> Ptr<_>))
            .common()
            .by(base)
            .plain(0x006a_04e0)
            .inputs(&[Input::F32])
            .setup(|e, case| {
                stand_ins(e);
                let a = e.mem.alloc(8);
                vec![a, bits(case, 0)]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn arc_new() {
    Diff::new(entry!(
        0x006a_05e0,
        pov::arc_new(Ptr<_>, Ptr<_>, Ptr<_>, u32) -> Ptr<_>
    ))
    .common()
    .plain(0x006a_05e0)
    .inputs(&inputs(&[&F2, &[Input::Word]]))
    .setup(|e, case| {
        stand_ins(e);
        let arc = e.mem.alloc(0x14);
        let (a, b) = (pair(e, case, 0), point(e, [TWO, HALF, 0]));
        vec![arc, a, b, case.word(2)]
    })
    .run()
    .assert_same();
}

#[test]
fn arc_assign() {
    Diff::new(entry!(
        0x006a_0620,
        pov::arc_assign(Ptr<_>, Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006a_0620)
    .inputs(&inputs(&[&F2, &[Input::Word]]))
    .setup(|e, case| {
        stand_ins(e);
        let arc = e.mem.alloc(0x14);
        let other = e.mem.alloc(0x14);
        point_at(e, other, [bits(case, 0), bits(case, 1), TWO]);
        e.mem.set_u32(other + 0xc, HALF);
        e.mem.set_u32(other + 0x10, case.word(2));
        vec![arc, other]
    })
    .run()
    .assert_same();
}

#[test]
fn vertex_new() {
    Diff::new(entry!(0x006a_0480, pov::vertex_new(Ptr) -> Ptr))
        .common()
        .plain(0x006a_0480)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0x20)]
        })
        .run()
        .assert_same();
}

#[test]
fn tangents_new() {
    Diff::new(entry!(0x006a_0870, pov::tangents_new(Ptr) -> Ptr))
        .common()
        .plain(0x006a_0870)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0x30)]
        })
        .run()
        .assert_same();
}

/// A mesh edge of three words from the case.
fn mesh_edge(e: &mut Engine, case: &Case) -> u32 {
    let m = e.mem.alloc(0xc);
    for i in 0..3 {
        e.mem
            .set_u32(m + 4 * i, case.word(0).rotate_left(8 * i) ^ i);
    }
    m
}

#[test]
fn mesh_edge_new() {
    Diff::new(entry!(
        0x006c_4350,
        pov::mesh_edge_new(Ptr<_>, Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006c_4350)
    .inputs(&[Input::Word])
    .setup(|e, case| {
        stand_ins(e);
        let out = e.mem.alloc(0xc);
        vec![out, mesh_edge(e, case)]
    })
    .run()
    .assert_same();
}

#[test]
fn mesh_edge_copy() {
    Diff::new(entry!(
        0x006b_c870,
        pov::mesh_edge_copy(Ptr<_>, Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006b_c870)
    .inputs(&[Input::Word])
    .setup(|e, case| {
        stand_ins(e);
        let out = e.mem.alloc(0xc);
        vec![out, mesh_edge(e, case)]
    })
    .run()
    .assert_same();
}

#[test]
fn triangle_ref_copy() {
    Diff::new(entry!(
        0x0069_a690,
        pov::triangle_ref_copy(Ptr<_>, Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x0069_a690)
    .inputs(&[Input::Word])
    .setup(|e, case| {
        stand_ins(e);
        let out = e.mem.alloc(0xc);
        vec![out, mesh_edge(e, case)]
    })
    .run()
    .assert_same();
}

#[test]
fn triangle_ref_set() {
    Diff::new(entry!(
        0x0069_a660,
        pov::triangle_ref_set(Ptr<_>, u32, u16) -> Ptr<_>
    ))
    .common()
    .plain(0x0069_a660)
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, case| {
        stand_ins(e);
        let out = e.mem.alloc(0xc);
        vec![out, case.word(0), case.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn mesh_edge_set() {
    Diff::new(entry!(
        0x0069_a6c0,
        pov::mesh_edge_set(Ptr<_>, u32, u16, u32) -> Ptr<_>
    ))
    .common()
    .plain(0x0069_a6c0)
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, case| {
        stand_ins(e);
        let out = e.mem.alloc(0xc);
        vec![out, case.word(0), case.word(1), case.word(0) ^ 0x55]
    })
    .run()
    .assert_same();
}

#[test]
fn edge_pair_copy() {
    Diff::new(entry!(
        0x006b_39a0,
        pov::edge_pair_copy(Ptr<_>, Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006b_39a0)
    .inputs(&[Input::Word])
    .setup(|e, case| {
        stand_ins(e);
        let (out, from) = (e.mem.alloc(0x20), e.mem.alloc(0x20));
        for i in 0..8 {
            e.mem
                .set_u32(from + 4 * i, case.word(0).wrapping_mul(i + 1));
        }
        vec![out, from]
    })
    .run()
    .assert_same();
}

#[test]
fn edge_location_new() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006a_0c10,
            pov::edge_location_new(Ptr<_>, Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006a_0c10)
        .inputs(&inputs(&[&[Input::Word], &P3]))
        .setup(|e, case| {
            stand_ins(e);
            let out = e.mem.alloc(0x18);
            vec![out, mesh_edge(e, case), case_point(e, case, 1)]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn edge_location_copy() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006a_0e50,
            pov::edge_location_copy(Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006a_0e50)
        .inputs(&inputs(&[&[Input::Word], &P3]))
        .setup(|e, case| {
            stand_ins(e);
            let (out, from) = (e.mem.alloc(0x18), e.mem.alloc(0x18));
            let m = mesh_edge(e, case);
            for i in 0..3 {
                let w = e.mem.u32(m + 4 * i);
                e.mem.set_u32(from + 4 * i, w);
            }
            point_at(e, from + 0xc, [bits(case, 1), bits(case, 2), bits(case, 3)]);
            vec![out, from]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn distance_to_segment() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_9b10,
            pov::distance_to_segment(Ptr<_>, Ptr<_>, Ptr<_>, Ptr) -> f32
        ))
        .common()
        .by(base)
        .plain(0x006b_9b10)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(TEN), Input::F32Swept(ONE)],
            &[Input::Flag],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let p = case_point(e, case, 0);
            let s = point(e, [0, 0, 0]);
            let end = point(e, [bits(case, 3), bits(case, 4), ONE]);
            let inside = if case.word(5) == 1 { e.mem.alloc(4) } else { 0 };
            vec![p, s, end, inside]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn intersection() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_a240,
            pov::intersection(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_a240)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(TEN), Input::F32Swept(0xc120_0000)],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let a = point(e, [0, 0, 0]);
            let b = case_point(e, case, 0);
            let c = point(e, [bits(case, 3), bits(case, 4), ONE]);
            let d = point(e, [0xc120_0000, TEN, ONE]);
            let out = e.mem.alloc(0xc);
            vec![a, b, c, d, out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn crossing() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_9e90,
            pov::crossing(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_9e90)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(TEN), Input::F32Swept(0xc120_0000)],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let p1 = point(e, [0, 0, 0]);
            let p2 = case_point(e, case, 0);
            let p3 = point(e, [bits(case, 3), bits(case, 4), 0]);
            let p4 = point(e, [0xc120_0000, TEN, 0]);
            let out = e.mem.alloc(8);
            vec![p1, p2, p3, p4, out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn height_in() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_9cf0,
            pov::height_in(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr, f32, f32) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_9cf0)
        .inputs(&height_inputs())
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let p1 = point(e, [0, 0, 0]);
            let p2 = case_point(e, case, 5);
            let p3 = point(e, [0, TEN, TWO]);
            let p = case_point(e, case, 0);
            let out = e.mem.alloc(4);
            vec![p1, p2, p3, p, out, bits(case, 3), bits(case, 4)]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn segment_within() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_ab00,
            pov::segment_within(Ptr<_>, f32, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_ab00)
        .inputs(&inputs(&[&P3, &[Input::F32Swept(TWO)]]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let c = case_point(e, case, 0);
            let a = point(e, [0, 0, 0]);
            let b = point(e, [TEN, ONE, 0]);
            vec![c, bits(case, 3), a, b]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn sphere_tangents() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_b570,
            pov::sphere_tangents(Ptr<_>, Ptr<_>, u32, Ptr) -> u32
        ))
        .common()
        .by(base)
        .plain(0x006b_b570)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(ONE), Input::F32Swept(HALF)],
            &[Input::Flag],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let a = e.mem.alloc(0x10);
            point_at(e, a, [0, 0, 0]);
            e.mem.set_u32(a + 0xc, bits(case, 3));
            let b = e.mem.alloc(0x10);
            point_at(e, b, [bits(case, 0), bits(case, 1), bits(case, 2)]);
            e.mem.set_u32(b + 0xc, bits(case, 4));
            let out = e.mem.alloc(0x40);
            vec![a, b, case.word(5), out]
        })
        .run()
        .assert_same();
    }
}

// ---- Pathing locations ----

#[test]
fn world_space() {
    Diff::new(entry!(0x0044_1110, location::world_space(Ptr<_>) -> u32))
        .common()
        .plain(0x0044_1110)
        .inputs(&[Input::Flag])
        .setup(|e, _| vec![world(e).location])
        .run()
        .assert_same();
}

#[test]
fn is_valid() {
    Diff::new(entry!(0x006a_9520, location::is_valid(Ptr<_>) -> bool))
        .common()
        .plain(0x006a_9520)
        .inputs(&[Input::Of(&[0, 1, 2, 3, 0x82])])
        .setup(|e, case| {
            let w = world(e);
            e.mem.set_u8(w.location + 0x26, case.word(0) as u8);
            vec![w.location]
        })
        .run()
        .assert_same();
}

/// The world's location with no info (0), no triangle (1), an unloaded mesh (2), or as made (3).
fn located(e: &mut Engine, case: &Case) -> World {
    let w = world(e);
    match case.word(0) {
        0 => e.mem.set_u32(w.location + 0x10, 0),
        1 => e.mem.set_u16(w.location + 0x24, 0xffff),
        2 => e.mem.set_u32(w.info + 0x54, 0),
        _ => {}
    }
    w
}

#[test]
fn mesh_and_triangle() {
    Diff::new(entry!(
        0x006d_d640,
        location::mesh_and_triangle(Ptr<_>, Ptr, Ptr) -> bool
    ))
    .common()
    .plain(0x006d_d640)
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        let w = located(e, case);
        let (h, t) = (holder(e), outs(e));
        vec![w.location, h, t]
    })
    .run()
    .assert_same();
}

#[test]
fn location_mesh() {
    Diff::new(entry!(0x006d_d610, location::mesh(Ptr<_>, Ptr) -> bool))
        .common()
        .plain(0x006d_d610)
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            let w = located(e, case);
            let h = holder(e);
            vec![w.location, h]
        })
        .run()
        .assert_same();
}

#[test]
fn has_triangle() {
    Diff::new(entry!(0x006d_d6a0, location::has_triangle(Ptr<_>) -> bool))
        .common()
        .plain(0x006d_d6a0)
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| vec![located(e, case).location])
        .run()
        .assert_same();
}

#[test]
fn location_cell() {
    Diff::new(entry!(0x006d_d4f0, location::cell(Ptr<_>) -> u32))
        .common()
        .plain(0x006d_d4f0)
        .inputs(&[
            Input::Of(&[0, 0x40]),
            Input::Of(&[0, 0x0400_0000]),
            Input::Of(&[0, 0x123]),
        ])
        .setup(|e, case| {
            let w = world(e);
            e.mem.set_u32(w.location + 0x18, case.word(0));
            e.mem.set_u32(w.location + 0x1c, case.word(1));
            e.mem.set_u32(w.location + 0x20, case.word(2));
            vec![w.location]
        })
        .run()
        .assert_same();
}

/// A location's bytes before construction.
fn raw_location(e: &mut Engine) -> u32 {
    let l = e.mem.alloc(0x28);
    for i in 0..10 {
        e.mem.set_u32(l + 4 * i, 0x6b6b_6b6b);
    }
    l
}

#[test]
fn location_new() {
    Diff::new(entry!(0x006d_cbb0, location::new(Ptr<_>) -> Ptr<_>))
        .common()
        .plain(0x006d_cbb0)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            stand_ins(e);
            vec![raw_location(e)]
        })
        .run()
        .assert_same();
}

#[test]
fn location_new_at() {
    Diff::new(entry!(
        0x006d_cee0,
        location::new_at(Ptr<_>, u32, u32, u32) -> Ptr<_>
    ))
    .common()
    .plain(0x006d_cee0)
    .inputs(&[Input::Word])
    .setup(|e, case| {
        world(e);
        let p = point(e, [case.word(0), ONE, TWO]);
        let c = cell(e, case.word(0) & 1 == 1);
        let ws = e.mem.u32(c + 0x20);
        vec![raw_location(e), p, c, ws]
    })
    .run()
    .assert_same();
}

#[test]
fn location_new_in() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006d_cf20,
            location::new_in(Ptr<_>, Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006d_cf20)
        .inputs(&inputs(&[&P3, &[Input::Flag]]))
        .setup(|e, case| {
            let w = world(e);
            let p = case_point(e, case, 0);
            let info = if case.word(3) == 1 {
                w.info
            } else {
                w.other_info
            };
            vec![raw_location(e), p, info]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn location_copy() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006d_cc40,
            location::copy(Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006d_cc40)
        .inputs(&P3)
        .setup(|e, case| {
            let w = world(e);
            point_at(
                e,
                w.location + 4,
                [bits(case, 0), bits(case, 1), bits(case, 2)],
            );
            vec![raw_location(e), w.location]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn location_assign() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006d_cce0,
            location::assign(Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006d_cce0)
        .inputs(&P3)
        .setup(|e, case| {
            let w = world(e);
            point_at(
                e,
                w.location + 4,
                [bits(case, 0), bits(case, 1), bits(case, 2)],
            );
            vec![raw_location(e), w.location]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn world_location_new() {
    Diff::new(entry!(0x006d_5320, location::world_location_new(Ptr) -> Ptr))
        .common()
        .plain(0x006d_5320)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            stand_ins(e);
            vec![raw_location(e)]
        })
        .run()
        .assert_same();
}

// ---- Fixed rounding checks ----
//
// Each runs one input under both control words bit for bit ([`ROUNDING_BY_THREAD`]): an input where
// rounding every step to a float (the main thread) and rounding once (the other threads) part, found
// beforehand with a float emulation, so a function computed in the wrong precision for its thread
// fails. Each precision choice of the family has one.

/// The fixed checks' one case: the setups place their own floats.
const FIXED: [Input; 1] = [Input::F32Swept(ONE)];

#[test]
fn rounding_length_xy_squared() {
    // 1.533 squared plus 1.888 squared: 0x40bd398a rounded each step, 0x40bd3989 once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(0x0059_5c80, point::length_xy_squared(Ptr<_>) -> f32))
            .common()
            .by(base)
            .plain(0x0059_5c80)
            .inputs(&FIXED)
            .setup(|e, _| {
                stand_ins(e);
                vec![point(e, [0x3fc4_318a, 0x3ff1_a486, 0])]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn rounding_length_squared() {
    // The x and y part agrees at either precision; adding z squared parts: 0x40d5df04 against
    // 0x40d5df05.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(0x004a_7290, point::length_squared(Ptr<_>) -> f32))
            .common()
            .by(base)
            .plain(0x004a_7290)
            .inputs(&FIXED)
            .setup(|e, _| {
                stand_ins(e);
                vec![point(e, [0x3fd5_a0d5, 0x3f8e_fe57, 0x3fd0_5e9a])]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn rounding_rotated() {
    // Both components part: (0x3da186e0, 0x40b0060e) rounded each step, (0x3da186d9, 0x40b0060d)
    // once. The same pair parts in both of the relative direction's components too (the shared body).
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x006a_0e90,
            pov::rotated(Ptr<_>, Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006a_0e90)
        .inputs(&FIXED)
        .setup(|e, _| {
            stand_ins(e);
            let a = e.mem.alloc(8);
            e.mem.set_u32(a, 0x3fd2_2d47);
            e.mem.set_u32(a + 4, 0x3ff3_0ccc);
            let b = e.mem.alloc(8);
            e.mem.set_u32(b, 0x3fd6_c980);
            e.mem.set_u32(b + 4, 0x3fb4_6b82);
            let out = e.mem.alloc(8);
            vec![a, out, b]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn rounding_segment_within() {
    // A segment of one point at the origin, the centre at (r, 0, 0) and the radius r = 0x3fb500ff:
    // the squared distance is r * r stored, 0x3ffff4d1, and the radius squared unstored is that float
    // on the main thread (not above it: outside) and the exact product on the others (above: within).
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x006b_ab00,
            pov::segment_within(Ptr<_>, f32, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_ab00)
        .inputs(&FIXED)
        .setup(|e, _| {
            stand_ins(e);
            let c = point(e, [0x3fb5_00ff, 0, 0]);
            let a = point(e, [0, 0, 0]);
            let b = point(e, [0, 0, 0]);
            vec![c, 0x3fb5_00ff, a, b]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn rounding_scaled_cost() {
    // The key 0x3fd53d52 times 19 over the scale 0x3fee5398: 17 when the product rounds to a float
    // first, 16 (16.9999...) when the quotient rounds once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(0x006f_4790, search::scaled_cost(Ptr, Ptr<_>) -> u32))
            .common()
            .by(base)
            .plain(0x006f_4790)
            .inputs(&FIXED)
            .setup(|e, _| {
                stand_ins(e);
                let s = e.mem.alloc(4);
                e.mem.set_u32(s, 0x3fee_5398);
                let node = e.mem.alloc(8);
                e.mem.set_u32(node, 0x3fd5_3d52);
                e.mem.set_u32(node + 4, 0);
                vec![s, node]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn rounding_intersection() {
    // Four points whose side tests and crossing fraction each part between the precisions: either
    // swapped alone moves the crossing point on both words.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x006b_a240,
            pov::intersection(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_a240)
        .inputs(&FIXED)
        .setup(|e, _| {
            stand_ins(e);
            let a = point(e, [0x40c9_66e0, 0xc058_d9c0, ONE]);
            let b = point(e, [0x408f_f60a, 0x4179_a51e, ONE]);
            let c = point(e, [0xbfdd_d014, 0x40a4_fc26, ONE]);
            let d = point(e, [0x4159_daf2, 0x4093_e441, ONE]);
            let out = e.mem.alloc(0xc);
            vec![a, b, c, d, out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn rounding_height_in() {
    // A triangle with full-mantissa corners and a point inside it: the barycentric height is
    // 0x40b80a01 rounded each step and 0x40b80a02 once (the limits wide, so it passes either way).
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x006b_9cf0,
            pov::height_in(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr, f32, f32) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_9cf0)
        .inputs(&FIXED)
        .setup(|e, _| {
            stand_ins(e);
            let p1 = point(e, [0, 0, 0x40d8_a203]);
            let p2 = point(e, [0x413d_b3e7, 0, 0x40b3_0129]);
            let p3 = point(e, [0, 0x4135_1928, 0x4083_a809]);
            let p = point(e, [0x405b_e8b6, 0x4038_e393, 0]);
            let out = e.mem.alloc(4);
            vec![p1, p2, p3, p, out, 0x42c8_0000, 0x42c8_0000]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn rounding_sphere_tangents() {
    // Two spheres of radius 0 (no division) whose centres differ by (0x3f83778e, 0x3fb97894): the
    // outer tangent's first direction is 0x3f50da81 rounded each step and 0x3f50da82 once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x006b_b570,
            pov::sphere_tangents(Ptr<_>, Ptr<_>, u32, Ptr) -> u32
        ))
        .common()
        .by(base)
        .plain(0x006b_b570)
        .inputs(&FIXED)
        .setup(|e, _| {
            stand_ins(e);
            let a = e.mem.alloc(0x10);
            point_at(e, a, [0, 0, 0]);
            let b = e.mem.alloc(0x10);
            point_at(e, b, [0x3f83_778e, 0x3fb9_7894, 0]);
            let out = e.mem.alloc(0x40);
            vec![a, b, 0, out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn rounding_is_goal() {
    // The request's radius t = 0x4317a791 (above 100) and a node t / 2 from the goal in x on another
    // triangle: its squared distance is (t / 2)^2 stored, and the limit t * (t * 0.25) is that float
    // on the main thread (not below it: no goal) and the exact product on the others (below: the
    // goal).
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(0x006a_79c0, search::is_goal(Ptr<_>, Ptr) -> bool))
            .common()
            .by(base)
            .plain(0x006a_79c0)
            .inputs(&FIXED)
            .setup(|e, _| {
                let w = world(e);
                let half = f32::from_bits(0x4317_a791) / 2.0;
                point_at(e, w.node + 0x10, [(1.0 - half).to_bits(), ONE, ONE]);
                e.mem.set_u16(w.node + 0xc, 1);
                let request = e.mem.u32(w.search + 0x2058);
                e.mem.set_u32(request + 0x68, 0x4317_a791);
                e.mem.set_u32(request + 0x74, 0x4317_a791);
                vec![w.search, w.node]
            })
            .run()
            .assert_same();
    }
}

/// Four directions' points for the crossing test: `(x, y)` pairs.
fn crossing_points(e: &mut Engine, p: [[u32; 2]; 4]) -> [u32; 4] {
    p.map(|[x, y]| {
        let a = e.mem.alloc(8);
        e.mem.set_u32(a, x);
        e.mem.set_u32(a + 4, y);
        a
    })
}

#[test]
fn rounding_crossing() {
    // The other threads' word ([`MAIN_WORD_DIFFERS`] keeps the crossing test there): four points
    // where the sum `s1 + s3 - s4` rounded each step moves the crossing's y by one ulp (0x40899c66
    // against 0x40899c67).
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x006b_9e90,
            pov::crossing(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_9e90)
        .inputs(&FIXED)
        .setup(|e, _| {
            stand_ins(e);
            let [p1, p2, p3, p4] = crossing_points(
                e,
                [
                    [0x40f7_a5b3, 0xbe11_a480],
                    [0x40db_6219, 0x417c_368d],
                    [0xbf38_e610, 0x408f_b46d],
                    [0x4151_d1aa, 0x4085_70d6],
                ],
            );
            let out = e.mem.alloc(8);
            vec![p1, p2, p3, p4, out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn rounding_crossing_main_thread() {
    // The crossing test's translation computes in doubles under the main thread's word too (a
    // translation bug, [`MAIN_WORD_DIFFERS`]), so there is no comparison there: the typed version is
    // checked against the exe's arithmetic worked out by hand instead (each step rounded to a float,
    // found with a float emulation). With the sum `s1 + s3 - s4` in doubles the crossing's y would be
    // 0x4090236c.
    let mut e = Engine::new_untyped_for_test();
    stand_ins(&mut e);
    let [p1, p2, p3, p4] = crossing_points(
        &mut e,
        [
            [0x40ea_5d07, 0xbd22_a280],
            [0x40e5_99f6, 0x4177_44ee],
            [0xbf52_63a0, 0x40ab_6c23],
            [0x4140_2d0e, 0x4080_350d],
        ],
    );
    let out = e.mem.alloc(8);
    // The engine's copy of the word too: `fabs` (the absolute value) saves and restores it.
    engine_core::units::crt::set_x87_control_word(&mut e, MAIN_THREAD);
    let hit = pov::crossing(
        &mut e,
        Ptr::new(p1),
        Ptr::new(p2),
        Ptr::new(p3),
        Ptr::new(p4),
        Ptr::new(out),
    );
    engine_core::units::crt::set_x87_control_word(&mut e, OTHER_THREADS);
    assert!(hit);
    assert_eq!(
        [e.mem.u32(out), e.mem.u32(out + 4)],
        [0x40e8_f781, 0x4090_236d]
    );
}

#[test]
fn rounding_is_goal_main_thread() {
    // The goal test's translation computes in doubles under the main thread's word too (a translation
    // bug, [`MAIN_WORD_DIFFERS`]), so there is no comparison there: [`rounding_is_goal`]'s node checked
    // against the exe's arithmetic worked out by hand instead. Rounded to a float, the limit
    // t * (t * 0.25) is the node's squared distance itself, which is not below it: no goal (the node is
    // on another triangle). With the limit in doubles it would be the goal.
    let mut e = Engine::new_untyped_for_test();
    let w = world(&mut e);
    let half = f32::from_bits(0x4317_a791) / 2.0;
    point_at(&mut e, w.node + 0x10, [(1.0 - half).to_bits(), ONE, ONE]);
    e.mem.set_u16(w.node + 0xc, 1);
    let request = e.mem.u32(w.search + 0x2058);
    e.mem.set_u32(request + 0x68, 0x4317_a791);
    e.mem.set_u32(request + 0x74, 0x4317_a791);
    engine_core::units::crt::set_x87_control_word(&mut e, MAIN_THREAD);
    let goal = search::is_goal(&mut e, Ptr::new(w.search), Ptr::new(w.node));
    engine_core::units::crt::set_x87_control_word(&mut e, OTHER_THREADS);
    assert!(!goal);
}

// ---- Branches the swept cases do not reach ----
//
// Each a fixed input, bit for bit under both control words ([`ROUNDING_BY_THREAD`]: the values are
// exact or rounded alike at either precision), reaching one branch of the family's logic.

#[test]
fn closest_triangle_by_centre() {
    // No triangle's height is found, so the search falls back to the nearest centre: the point (14.5,
    // 6.5) lies in grid cell (1, 0), whose list holds triangles 0 to 2 (1 skipped, flagged), and
    // triangle 2's centre (13.3, 3.3) is nearer than triangle 0's.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x0069_6cf0,
            navmesh::closest_triangle(Ptr<_>, Ptr<_>, Ptr, Ptr) -> bool
        ))
        .common()
        .by(base)
        .plain(0x0069_6cf0)
        .inputs(&FIXED)
        .setup(|e, _| {
            let w = world(e);
            e.register(0x0069_7730, |_, _| ret(0));
            let p = point(e, [0x4168_0000, 0x40d0_0000, 0]);
            let o = outs(e);
            vec![w.mesh, p, o, o + 4]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn triangle_for_under_water() {
    // A mesh with water (its height 10, so the limit is 60) and the point at height 0, under it: the
    // only found height, triangle 0's -190 (below -180), counts there; above the water it would not.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x0069_6a50,
            navmesh::triangle_for(Ptr<_>, Ptr<_>, u32) -> u16
        ))
        .common()
        .by(base)
        .plain(0x0069_6a50)
        .inputs(&FIXED)
        .setup(|e, _| {
            let w = world(e);
            e.mem.set_u32(w.mesh + 0x24, w.info);
            e.register(0x0069_7810, |e, a| {
                if a[1] & 0xffff == 0 {
                    e.mem.set_u32(a[3], 0xc33e_0000);
                    ret(1)
                } else {
                    ret(0)
                }
            });
            let p = point(e, [TWO, TWO, 0]);
            vec![w.mesh, p, 0x1234]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn intersection_far_end_on_line() {
    // b = (0, 5) lies exactly on the line through c = (10, 0) and d = (-10, 10) (its side test is an
    // exact zero) while a = (0, 0) does not: no intersection.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x006b_a240,
            pov::intersection(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_a240)
        .inputs(&FIXED)
        .setup(|e, _| {
            stand_ins(e);
            let a = point(e, [0, 0, 0]);
            let b = point(e, [0, 0x40a0_0000, 0]);
            let c = point(e, [TEN, 0, ONE]);
            let d = point(e, [0xc120_0000, TEN, ONE]);
            let out = e.mem.alloc(0xc);
            vec![a, b, c, d, out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn crossing_measured_again() {
    // p2 = (5, -5) lies exactly on the line through p3 = (-10, 10) and p4 = (10, -10): the sum of the
    // other side tests comes out a little off zero, below 0.001, so the side is measured again, an
    // exact zero, and there is no crossing (with the sum kept it would cross at p2). Under the other
    // threads' word ([`MAIN_WORD_DIFFERS`]).
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x006b_9e90,
            pov::crossing(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_9e90)
        .inputs(&FIXED)
        .setup(|e, _| {
            stand_ins(e);
            let [p1, p2, p3, p4] = crossing_points(
                e,
                [
                    [0x4168_c03f, 0xc0f1_0369],
                    [0x40a0_0000, 0xc0a0_0000],
                    [0xc120_0000, TEN],
                    [TEN, 0xc120_0000],
                ],
            );
            let out = e.mem.alloc(8);
            vec![p1, p2, p3, p4, out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn triangle_z_one_sided() {
    // Triangle 0 (heights 0, 1 and 2 at its corners) under the point (2, 2, 5.6): the point is about 5
    // above it, inside 10 above and 1 below; the other way round it would be 5 below, outside.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x0069_7980,
            navmesh::triangle_z(Ptr<_>, u16, Ptr<_>, f32, f32, Ptr) -> bool
        ))
        .common()
        .by(base)
        .plain(0x0069_7980)
        .inputs(&FIXED)
        .setup(|e, _| {
            let w = world(e);
            let p = point(e, [TWO, TWO, 0x40b3_3333]);
            let out = e.mem.alloc(4);
            vec![w.mesh, 0, p, TEN, ONE, out]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn crossed_edge_end_on_corner() {
    // The segment from (10, -5) to (10, 5) passes through triangle 0's corner (10, 0): on the first
    // edge that corner lies exactly on the segment's line, so it is not the crossed edge; the second
    // edge is.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x0069_8320,
            navmesh::crossed_edge(Ptr<_>, u16, i32, Ptr<_>, Ptr<_>) -> i32
        ))
        .common()
        .by(base)
        .plain(0x0069_8320)
        .inputs(&FIXED)
        .setup(|e, _| {
            let w = world(e);
            let a = point(e, [TEN, 0xc0a0_0000, 0]);
            let b = point(e, [TEN, 0x40a0_0000, 0]);
            vec![w.mesh, 0, 0xffff_ffff, a, b]
        })
        .run()
        .assert_same();
    }
}

// ---- The review's cases (#521): more main-thread checks, and game sizes ----

/// The crossing test run directly under the main thread's control word (both copies of it): whether
/// it crosses, and the point it writes. Its translation computes in doubles there ([`MAIN_WORD_DIFFERS`]),
/// so these cases check the typed version against the exe's arithmetic worked out by hand (each step
/// rounded to a float, found with a float emulation).
fn crossing_on_main(points: [[u32; 2]; 4]) -> (bool, [u32; 2]) {
    let mut e = Engine::new_untyped_for_test();
    stand_ins(&mut e);
    let [p1, p2, p3, p4] = crossing_points(&mut e, points);
    let out = e.mem.alloc(8);
    engine_core::units::crt::set_x87_control_word(&mut e, MAIN_THREAD);
    let hit = pov::crossing(
        &mut e,
        Ptr::new(p1),
        Ptr::new(p2),
        Ptr::new(p3),
        Ptr::new(p4),
        Ptr::new(out),
    );
    engine_core::units::crt::set_x87_control_word(&mut e, OTHER_THREADS);
    (hit, [e.mem.u32(out), e.mem.u32(out + 4)])
}

#[test]
fn rounding_crossing_fraction_main_thread() {
    // Four points whose crossing fraction alone, taken as a double and rounded once, would move the
    // crossing's y by one ulp (0x4088b83e): rounded each step it is 0x4088b83f.
    let (hit, at) = crossing_on_main([
        [0x40ce_5cd2, 0xc03e_724c],
        [0x4084_a8fd, 0x417b_eadb],
        [0xc014_78c0, 0x4084_32fa],
        [0x4178_1583, 0x408e_6dd0],
    ]);
    assert!(hit);
    assert_eq!(at, [0x40b1_d396, 0x4088_b83f]);
}

#[test]
fn crossing_measured_again_main_thread() {
    // p2 = (3, -3) exactly on the line through p3 = (-10, 10) and p4 = (10, -10): on the main thread
    // the sum of the other side tests comes out a little off zero, below 0.001, so the side is measured
    // again, an exact zero: no crossing (kept, the sum would cross at p2).
    let (hit, _) = crossing_on_main([
        [0x402e_c163, 0xc18f_f364],
        [0x4040_0000, 0xc040_0000],
        [0xc120_0000, TEN],
        [TEN, 0xc120_0000],
    ]);
    assert!(!hit);
}

#[test]
fn crossed_edge_rounding() {
    // A segment past triangle 0's corner (10, 0) where a side test rounds differently step by step
    // than once: on the other threads' word no edge is crossed (-1), against the translation; on the
    // main thread's the second edge, checked by hand in [`crossed_edge_rounding_main_thread`] (the
    // translation is plain `f64` there: [`MAIN_WORD_DIFFERS`]).
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x0069_8320,
            navmesh::crossed_edge(Ptr<_>, u16, i32, Ptr<_>, Ptr<_>) -> i32
        ))
        .common()
        .by(base)
        .plain(0x0069_8320)
        .inputs(&FIXED)
        .setup(|e, _| {
            let w = world(e);
            let a = point(e, [0x4115_90a8, 0xc09c_14de, 0]);
            let b = point(e, [0x412b_cd2c, 0x40b0_8574, 0]);
            vec![w.mesh, 0, 0xffff_ffff, a, b]
        })
        .run()
        .assert_same();
    }
}

/// Coordinates of the size the game's navmeshes have (about 1e5, with fractional parts).
const FAR_X: f32 = 100_001.37;
const FAR_Y: f32 = 50_003.81;

#[test]
fn triangle_for_game_size() {
    // The grid moved out to (99990.5, 49990.25) and the point at (100001.37, 50003.81): its offsets and
    // cell indices at that size, under both words bit for bit.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x0069_6a50,
            navmesh::triangle_for(Ptr<_>, Ptr<_>, u32) -> u16
        ))
        .common()
        .by(base)
        .plain(0x0069_6a50)
        .inputs(&FIXED)
        .setup(|e, _| {
            let w = world(e);
            let g = w.mesh + 0xa8;
            let (min_x, min_y) = (99_990.5f32, 49_990.25f32);
            point_at(e, g + 0x10, [min_x.to_bits(), min_y.to_bits(), 0]);
            point_at(
                e,
                g + 0x18,
                [(min_x + 20.0).to_bits(), (min_y + 20.0).to_bits(), TEN],
            );
            e.mem.set_u32(w.mesh + 0x24, w.info);
            let p = point(e, [FAR_X.to_bits(), FAR_Y.to_bits(), 0x3e99_999a]);
            vec![w.mesh, p, 0x1234]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn closest_triangle_game_size() {
    // The point at (100001.37, 50003.81, 5.5), outside the grid, so every triangle; no height found, so
    // the nearest centre by squared distances of about 1e10, under both words bit for bit.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x0069_6cf0,
            navmesh::closest_triangle(Ptr<_>, Ptr<_>, Ptr, Ptr) -> bool
        ))
        .common()
        .by(base)
        .plain(0x0069_6cf0)
        .inputs(&FIXED)
        .setup(|e, _| {
            let w = world(e);
            e.register(0x0069_7730, |_, _| ret(0));
            let p = point(e, [FAR_X.to_bits(), FAR_Y.to_bits(), 0x40b0_0000]);
            let o = outs(e);
            vec![w.mesh, p, o, o + 4]
        })
        .run()
        .assert_same();
    }
}

/// The crossing case at game size: two segments crossing near (100005, 50003).
const FAR_CROSSING: [[u32; 2]; 4] = [
    [0x47c3_4d90, 0x4743_4b60],
    [0x47c3_52d0, 0x4743_54e0],
    [0x47c3_4b40, 0x4743_5a40],
    [0x47c3_5560, 0x4743_4680],
];

#[test]
fn crossing_game_size() {
    // Under the other threads' word against the translation ([`MAIN_WORD_DIFFERS`]); under the main
    // thread's against the exe's arithmetic by hand: (0x47c35052, 0x4743505d) on both.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x006b_9e90,
            pov::crossing(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_9e90)
        .inputs(&FIXED)
        .setup(|e, _| {
            stand_ins(e);
            let [p1, p2, p3, p4] = crossing_points(e, FAR_CROSSING);
            let out = e.mem.alloc(8);
            vec![p1, p2, p3, p4, out]
        })
        .run()
        .assert_same();
    }
    assert_eq!(
        crossing_on_main(FAR_CROSSING),
        (true, [0x47c3_5052, 0x4743_505d])
    );
}

/// The goal test with the node about 1e5 from the goal in x (on another triangle) and the request's
/// radius `t`: whether it is the goal under `word`, run directly.
fn far_goal_on(word: u16, t: u32) -> bool {
    let mut e = Engine::new_untyped_for_test();
    let w = world(&mut e);
    far_goal_setup(&mut e, &w, t);
    engine_core::units::crt::set_x87_control_word(&mut e, word);
    let goal = search::is_goal(&mut e, Ptr::new(w.search), Ptr::new(w.node));
    engine_core::units::crt::set_x87_control_word(&mut e, OTHER_THREADS);
    goal
}

/// [`far_goal_on`]'s node and request: the node at x = 1 - 100000.37 (the goal at 1), y 1.5.
fn far_goal_setup(e: &mut Engine, w: &World, t: u32) {
    point_at(e, w.node + 0x10, [0xc7c3_4faf, 0x3fc0_0000, ONE]);
    e.mem.set_u16(w.node + 0xc, 1);
    let request = e.mem.u32(w.search + 0x2058);
    e.mem.set_u32(request + 0x68, t);
    e.mem.set_u32(request + 0x74, t);
}

#[test]
fn is_goal_game_size() {
    // The squared distance is about 1e10 (0x50150341). With t = 200000.75 the limit t * (t * 0.25) is
    // above it on both words (the goal); with t = 2 * 100000.37 rounded down, the limit rounds onto it
    // on the main thread (not below: no goal), and is not above it on the others either. Under the
    // other threads' word against the translation, under the main thread's by hand.
    for t in [0x4843_5030u32, 0x4843_502f] {
        for base in ROUNDING_BY_THREAD {
            Diff::new(entry!(0x006a_79c0, search::is_goal(Ptr<_>, Ptr) -> bool))
                .common()
                .by(base)
                .plain(0x006a_79c0)
                .inputs(&FIXED)
                .setup(move |e, _| {
                    let w = world(e);
                    far_goal_setup(e, &w, t);
                    vec![w.search, w.node]
                })
                .run()
                .assert_same();
        }
    }
    assert!(far_goal_on(MAIN_THREAD, 0x4843_5030));
    assert!(!far_goal_on(MAIN_THREAD, 0x4843_502f));
}

#[test]
fn crossed_edge_rounding_main_thread() {
    // [`crossed_edge_rounding`]'s segment under the main thread's word, run directly: the crossed edge's
    // translation computes its side tests in doubles there too ([`MAIN_WORD_DIFFERS`]: one rounding
    // where the exe's FSUB/FMULP/FSUBP at 00698409..00698440 round each step to 24 bits), so the
    // typed version is checked against the exe's arithmetic worked out by hand: the second edge (1),
    // where the translation's doubles say none.
    let mut e = Engine::new_untyped_for_test();
    let w = world(&mut e);
    let a = point(&mut e, [0x4115_90a8, 0xc09c_14de, 0]);
    let b = point(&mut e, [0x412b_cd2c, 0x40b0_8574, 0]);
    engine_core::units::crt::set_x87_control_word(&mut e, MAIN_THREAD);
    let edge = navmesh::crossed_edge(&mut e, Ptr::new(w.mesh), 0, -1, Ptr::new(a), Ptr::new(b));
    engine_core::units::crt::set_x87_control_word(&mut e, OTHER_THREADS);
    assert_eq!(edge, 1);
}

/// Placement `new` that refuses the slot at 0x4000, so the construct loops' skip branch runs too.
fn placement_new_refusing_4000(e: &mut Engine, a: &[u32]) -> Ret {
    ret(if a[1] == 0x4000 {
        0
    } else {
        e.mem.alloc(a[0].max(1))
    })
}

/// The 0x10-byte element move: forward, backward, equal and zero count.
#[test]
fn move_8bd0() {
    Diff::new(entry!(0x006c_8bd0, arrays::move_8bd0(Ptr, u32, u32, u32)))
        .common()
        .plain(0x006c_8bd0)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x3000, 0x4000]),
            Input::Of(&[0x3000, 0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            for page in [0x3000u32, 0x4000, 0x5000] {
                e.map(page, 0x1000);
                for i in 0..0x400 {
                    e.mem.set_u32(page + 4 * i, 0x1010_0000 + page + i);
                }
            }
            vec![case.word(0), case.word(1), case.word(2), case.word(3)]
        })
        .run()
        .assert_same();
}

/// The 0x10-byte element constructor: `00633c90(this, 0)`, then `0042fb00(this + 0xc)`.
#[test]
fn element_ctor_8b30() {
    Diff::new(entry!(0x006c_8b30, arrays::element_ctor_8b30(Ptr) -> Ptr))
        .common()
        .family(&EXTRA_DATA)
        // The native `0042fb00` writes the null directly where its translation calls `0042fd70`.
        .ignore_calls(&[0x0042_fd70])
        .plain(0x006c_8b30)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x0063_3c90, |_, _| Ret::default());
            vec![e.mem.alloc(0x10)]
        })
        .run()
        .assert_same();
}

/// The 0x10-byte construct loop skips a refused placement new.
#[test]
fn construct_8a90() {
    Diff::new(entry!(0x006c_8a90, arrays::construct_8a90(Ptr, u32, u32)))
        .common()
        .family(&EXTRA_DATA)
        // The native `0042fb00` writes the null directly where its translation calls `0042fd70`.
        .ignore_calls(&[0x0042_fd70])
        .plain(0x006c_8a90)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, placement_new_refusing_4000);
            e.register(0x0063_3c90, |_, _| Ret::default());
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0x10-byte destroy loop runs `006c8d00` with flags 0 on each; `006c8d00` is a family
/// member now, so it runs for real and its destructor body `006c7e00` is stood in.
#[test]
fn destruct_8b90() {
    Diff::new(entry!(0x006c_8b90, arrays::destruct_8b90(Ptr, u32, u32)))
        .common()
        .plain(0x006c_8b90)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006c_7e00, |_, _| Ret::default());
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The `0106c9b8` array constructor: vtable, then `006b3f40(this, 0, 0)`.
#[test]
fn array_a_new() {
    Diff::new(entry!(0x006d_03a0, arrays::array_a_new(Ptr<_>) -> Ptr<_>))
        .common()
        .plain(0x006d_03a0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0x10)]
        })
        .run()
        .assert_same();
}

/// The `0106b1cc` array constructor: vtable, then `0069b940(this, 0, 0)`.
#[test]
fn array_b_new() {
    Diff::new(entry!(0x006d_0420, arrays::array_b_new(Ptr<_>) -> Ptr<_>))
        .common()
        .plain(0x006d_0420)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x0069_b940, |_, _| Ret::default());
            vec![e.mem.alloc(0x10)]
        })
        .run()
        .assert_same();
}

/// The next slot grows through slot 1 with capacity 4 when empty, else takes the next capacity and
/// grows through `006e12c0`; the old count is returned either way.
#[test]
fn next_slot_0450() {
    Diff::new(entry!(0x006d_0450, arrays::next_slot_0450(Ptr<_>) -> u32))
        .common()
        .plain(0x006d_0450)
        .inputs(&[Input::Of(&[0, 1]), Input::Of(&[0, 4])])
        .setup(|e, case| {
            stand_ins(e);
            e.map(0x3000_0000, 0x1000);
            e.mem.set_u32(0x3000_0000, case.word(0));
            e.register(0x0043_8b90, |e, _| ret(e.mem.u32(0x3000_0000)));
            e.register(0x009a_3910, |_, _| ret(8));
            e.register(0x00ec_7230, memmove);
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x5005_0000 + i);
            }
            let capacity = case.word(1);
            let a = array(e, u32::from(capacity > 0) * 0x2000, 2, capacity);
            vec![a]
        })
        .run()
        .assert_same();
}

/// The element's deleting destructor frees only on bit 0 of the flags.
#[test]
fn element_delete_0510() {
    Diff::new(entry!(0x006d_0510, arrays::element_delete_0510(Ptr, u32) -> Ptr))
        .common()
        .plain(0x006d_0510)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x004f_f7e0, |_, _| Ret::default());
            e.register(0x0040_1030, |_, _| Ret::default());
            vec![e.mem.alloc(0x18), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The fast-tri-handle array's destructor body: the `0106c9e0` vtable, then `006dc440(this, 0, 0)`.
#[test]
fn array_dtor_04e0() {
    Diff::new(entry!(
        0x006d_04e0,
        arrays::array_dtor_04e0(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006d_04e0)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x10)]
    })
    .run()
    .assert_same();
}

/// The 0x30-byte element move: forward, backward, equal and zero count.
#[test]
fn move_0540() {
    Diff::new(entry!(0x006d_0540, arrays::move_0540(Ptr, u32, u32, u32)))
        .common()
        .plain(0x006d_0540)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x3000, 0x4000]),
            Input::Of(&[0x3000, 0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            for page in [0x3000u32, 0x4000, 0x5000] {
                e.map(page, 0x1000);
                for i in 0..0x400 {
                    e.mem.set_u32(page + 4 * i, 0x3030_0000 + page + i);
                }
            }
            vec![case.word(0), case.word(1), case.word(2), case.word(3)]
        })
        .run()
        .assert_same();
}

/// The 0x18-byte construct loop skips a refused placement new.
#[test]
fn construct_05e0() {
    Diff::new(entry!(0x006d_05e0, arrays::construct_05e0(Ptr, u32, u32)))
        .common()
        .plain(0x006d_05e0)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, placement_new_refusing_4000);
            e.register(0x0062_40d0, |_, _| Ret::default());
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0x18-byte array's grow: allocate, reallocate through slot 0xc, or allocate and move.
#[test]
fn grow_0680() {
    Diff::new(entry!(0x006d_0680, arrays::grow_0680(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006d_0680)
        .inputs(&[
            Input::Of(&[0, 0x2000]),
            Input::Of(&[0, 4, 6]),
            Input::Of(&[0, 2, 4]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x1818_0000 + i);
            }
            let a = array(e, case.word(0), 3, case.word(1));
            vec![a, case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0x18-byte element move: forward, backward, equal and zero count.
#[test]
fn move_0730() {
    Diff::new(entry!(0x006d_0730, arrays::move_0730(Ptr, u32, u32, u32)))
        .common()
        .plain(0x006d_0730)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x3000, 0x4000]),
            Input::Of(&[0x3000, 0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            for page in [0x3000u32, 0x4000, 0x5000] {
                e.map(page, 0x1000);
                for i in 0..0x400 {
                    e.mem.set_u32(page + 4 * i, 0x1818_0000 + page + i);
                }
            }
            vec![case.word(0), case.word(1), case.word(2), case.word(3)]
        })
        .run()
        .assert_same();
}

/// The 1-byte element move: forward, backward, equal and zero count.
#[test]
fn move_07d0() {
    Diff::new(entry!(0x006d_07d0, arrays::move_07d0(Ptr, u32, u32, u32)))
        .common()
        .plain(0x006d_07d0)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x3000, 0x4000]),
            Input::Of(&[0x3000, 0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            for page in [0x3000u32, 0x4000, 0x5000] {
                e.map(page, 0x1000);
                for i in 0..0x400 {
                    e.mem.set_u32(page + 4 * i, 0x0101_0000 + page + i);
                }
            }
            vec![case.word(0), case.word(1), case.word(2), case.word(3)]
        })
        .run()
        .assert_same();
}

/// The 0xc-byte construct loop skips a refused placement new.
#[test]
fn construct_2320() {
    Diff::new(entry!(0x0069_2320, arrays::construct_2320(Ptr, u32, u32)))
        .common()
        .plain(0x0069_2320)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, placement_new_refusing_4000);
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0xc-byte element constructor: `00692870` on its +4, then -1 at +0.
#[test]
fn element_ctor_23c0() {
    Diff::new(entry!(0x0069_23c0, arrays::element_ctor_23c0(Ptr) -> Ptr))
        .common()
        .plain(0x0069_23c0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0xc)]
        })
        .run()
        .assert_same();
}

/// The sized init zeroes the header, reserves `max(capacity, count)` and constructs `count`
/// 0xc-byte elements.
#[test]
fn init_23f0() {
    Diff::new(entry!(0x0069_23f0, arrays::init_23f0(Ptr<_>, u32, u32)))
        .common()
        .plain(0x0069_23f0)
        .inputs(&[Input::Of(&[0, 4, 8]), Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
            let a = array(e, 0x6b6b_6b6b, 0x6b6b_6b6b, 0x6b6b_6b6b);
            vec![a, case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The 8-byte element move: forward, backward, equal and zero count.
#[test]
fn move_2480() {
    Diff::new(entry!(0x0069_2480, arrays::move_2480(Ptr, u32, u32, u32)))
        .common()
        .plain(0x0069_2480)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x3000, 0x4000]),
            Input::Of(&[0x3000, 0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            for page in [0x3000u32, 0x4000, 0x5000] {
                e.map(page, 0x1000);
                for i in 0..0x400 {
                    e.mem.set_u32(page + 4 * i, 0x0808_0000 + page + i);
                }
            }
            vec![case.word(0), case.word(1), case.word(2), case.word(3)]
        })
        .run()
        .assert_same();
}

/// The sized init zeroes the header, reserves `max(capacity, count)` and constructs `count` 8-byte
/// elements with `006927d0`.
#[test]
fn init_2520() {
    Diff::new(entry!(0x0069_2520, arrays::init_2520(Ptr<_>, u32, u32)))
        .common()
        .plain(0x0069_2520)
        .inputs(&[Input::Of(&[0, 4, 8]), Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
            let a = array(e, 0x6b6b_6b6b, 0x6b6b_6b6b, 0x6b6b_6b6b);
            vec![a, case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The push grows through slot 1 with capacity 4 when empty, else takes the next capacity and
/// grows through `005efa80`; the old count is returned either way.
#[test]
fn push_25b0() {
    Diff::new(entry!(0x0069_25b0, arrays::push_25b0(Ptr<_>) -> u32))
        .common()
        .plain(0x0069_25b0)
        .inputs(&[Input::Of(&[0, 1]), Input::Of(&[0, 4])])
        .setup(|e, case| {
            stand_ins(e);
            e.map(0x3000_0000, 0x1000);
            e.mem.set_u32(0x3000_0000, case.word(0));
            e.register(0x0043_8b90, |e, _| ret(e.mem.u32(0x3000_0000)));
            e.register(0x009a_3910, |_, _| ret(8));
            e.register(0x005e_fa80, |_, _| Ret::default());
            let capacity = case.word(1);
            let a = array(e, u32::from(capacity > 0) * 0x2000, 2, capacity);
            vec![a]
        })
        .run()
        .assert_same();
}

/// The 0x24-byte element constructor runs `006815c0` on both halves.
#[test]
fn element_ctor_2710() {
    Diff::new(entry!(0x0069_2710, arrays::element_ctor_2710(Ptr) -> Ptr))
        .common()
        .plain(0x0069_2710)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0x10)]
        })
        .run()
        .assert_same();
}

/// The 0x28-byte construct loop skips a refused placement new.
#[test]
fn construct_2640() {
    Diff::new(entry!(0x0069_2640, arrays::construct_2640(Ptr, u32, u32)))
        .common()
        .plain(0x0069_2640)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, placement_new_refusing_4000);
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0x28-byte element constructor: `00692710` on it, then 0xFFFF at +0x24.
#[test]
fn element_ctor_26e0() {
    Diff::new(entry!(0x0069_26e0, arrays::element_ctor_26e0(Ptr) -> Ptr))
        .common()
        .plain(0x0069_26e0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0x28)]
        })
        .run()
        .assert_same();
}

/// A load-buffer stand-in: fills the destination with a pattern from the buffer.
fn load_bytes(e: &mut Engine, a: &[u32]) -> Ret {
    for i in 0..a[2] {
        let b = e.mem.u8(a[0] + i);
        e.mem.set_u8(a[1] + i, b ^ 0x5a);
    }
    Ret::default()
}

/// The 0x54-byte array's clear: destructs the elements, optionally frees the buffer, empties.
#[test]
fn clear_54() {
    Diff::new(entry!(0x006d_bde0, arrays::clear_54(Ptr<_>, u8)))
        .common()
        .plain(0x006d_bde0)
        .inputs(&[Input::Of(&[0, 0x2000]), Input::Of(&[0, 1])])
        .setup(|e, case| {
            stand_ins(e);
            // The native `006dc4d0` runs the element destructor `006d32c0`.
            e.register(0x006d_32c0, |_, _| Ret::default());
            let a = array(e, case.word(0), 3, 8);
            vec![a, case.word(1)]
        })
        .run()
        .assert_same();
}

/// The 0x54-byte construct loop skips a refused placement new.
#[test]
fn construct_bde0() {
    Diff::new(entry!(0x006d_be40, arrays::construct_bde0(Ptr, u32, u32)))
        .common()
        .plain(0x006d_be40)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, placement_new_refusing_4000);
            e.register(0x006d_3200, |_, _| Ret::default());
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0x54-byte destroy loop runs `006dc4d0` with flags 0 on each.
#[test]
fn destruct_bde0() {
    Diff::new(entry!(0x006d_bee0, arrays::destruct_bde0(Ptr, u32, u32)))
        .common()
        .plain(0x006d_bee0)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            // The native `006dc4d0` runs the element destructor `006d32c0`.
            e.register(0x006d_32c0, |_, _| Ret::default());
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0x54-byte element move: forward, backward, equal and zero count.
#[test]
fn move_bf20() {
    Diff::new(entry!(0x006d_bf20, arrays::move_bf20(Ptr, u32, u32, u32)))
        .common()
        .plain(0x006d_bf20)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x3000, 0x4000]),
            Input::Of(&[0x3000, 0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            for page in [0x3000u32, 0x4000, 0x5000] {
                e.map(page, 0x1000);
                for i in 0..0x400 {
                    e.mem.set_u32(page + 4 * i, 0x5454_0000 + page + i);
                }
            }
            vec![case.word(0), case.word(1), case.word(2), case.word(3)]
        })
        .run()
        .assert_same();
}

/// The 0x54-byte array's grow: allocate, reallocate through slot 0xc, or allocate and move.
#[test]
fn grow_bfc0() {
    Diff::new(entry!(0x006d_bfc0, arrays::grow_bfc0(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006d_bfc0)
        .inputs(&[
            Input::Of(&[0, 0x2000]),
            Input::Of(&[0, 4, 6]),
            Input::Of(&[0, 2, 4]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x5454_0000 + i);
            }
            let a = array(e, case.word(0), 3, case.word(1));
            vec![a, case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// Whether the reference at `this` is set: the word and the 16-bit index.
#[test]
fn ref_is_set() {
    Diff::new(entry!(0x0069_e090, pov::ref_is_set(Ptr) -> bool))
        .common()
        .plain(0x0069_e090)
        .inputs(&[
            Input::Of(&[0, 0x4000]),
            Input::Of(&[0x1234_ffff, 0xffff_0003, 0x0001_0000]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            let this = e.mem.alloc(8);
            e.mem.set_u32(this, case.word(0));
            e.mem.set_u32(this + 4, case.word(1));
            vec![this]
        })
        .run()
        .assert_same();
}

/// The `NavMeshPOVSearch` constructor: base, vtable, the members in order.
#[test]
fn pov_search_new() {
    Diff::new(entry!(0x0069_e110, pov::pov_search_new(Ptr) -> Ptr))
        .common()
        .plain(0x0069_e110)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            for a in [
                0x006a_1500u32,
                0x006a_14b0,
                0x006a_16d0,
                0x006a_1860,
                0x006a_18b0,
            ] {
                e.register(a, |_, _| Ret::default());
            }
            vec![e.mem.alloc(0x2100)]
        })
        .run()
        .assert_same();
}

/// The unnamed object's member destructor wrapper: `004ff7e0` on `this + 4`.
#[test]
fn destruct_22d0() {
    Diff::new(entry!(0x006e_22d0, requests::destruct_22d0(Ptr)))
        .common()
        .plain(0x006e_22d0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x004f_f7e0, |_, _| Ret::default());
            vec![e.mem.alloc(0x3c)]
        })
        .run()
        .assert_same();
}

/// The unnamed object's constructor: flags, location, point copy, reference cleared.
#[test]
fn construct_2280() {
    Diff::new(entry!(0x006e_2280, requests::construct_2280(Ptr, u32, Ptr) -> Ptr))
        .common()
        .plain(0x006e_2280)
        .inputs(&[Input::Word, Input::Word, Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            let this = e.mem.alloc(0x3c);
            e.mem.write(this, &[0xff; 0x3c]);
            let location = e.mem.alloc(0x40);
            e.mem.write(location, &[0x11; 0x40]);
            let point = e.mem.alloc(12);
            e.mem.set_u32(point, 1);
            e.mem.set_u32(point + 4, 2);
            e.mem.set_u32(point + 8, 3);
            vec![this, location, point]
        })
        .run()
        .assert_same();
}

/// The unnamed object activates its reference only when both flag bits are set.
#[test]
fn activate_22f0() {
    Diff::new(entry!(0x006e_22f0, requests::activate_22f0(Ptr, u32) -> bool))
        .common()
        .plain(0x006e_22f0)
        .inputs(&[Input::Of(&[0x14]), Input::Of(&[2, 3, 7])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x0057_3170, |_, _| ret(1));
            let this = e.mem.alloc(0x3c);
            e.mem.set_u32(this, case.word(1));
            e.mem.set_u32(this + 0x38, 0x6600);
            vec![this, case.word(0)]
        })
        .run()
        .assert_same();
}

/// The low two bits of the flags word both set.
#[test]
fn flags_2330() {
    Diff::new(entry!(0x006e_2330, requests::flags_2330(Ptr) -> bool))
        .common()
        .plain(0x006e_2330)
        .inputs(&[Input::Of(&[0, 1, 2, 3, 7])])
        .setup(|e, case| {
            stand_ins(e);
            let this = e.mem.alloc(4);
            e.mem.set_u32(this, case.word(0));
            vec![this]
        })
        .run()
        .assert_same();
}

/// The unnamed object's save: flags, point, reference form id, location vtable slot 0.
#[test]
fn save_2350() {
    Diff::new(entry!(0x006e_2350, requests::save_2350(Ptr, u32)))
        .common()
        .plain(0x006e_2350)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x0086_5e50, |_, _| Ret::default());
            e.register(0x0086_5df0, |_, _| Ret::default());
            e.register(VT_FN, |_, _| Ret::default());
            let this = e.mem.alloc(0x3c);
            e.mem.set_u32(this, 3);
            let vt = e.mem.alloc(8);
            e.mem.set_u32(vt, VT_FN);
            e.mem.set_u32(this + 4, vt);
            e.mem.set_u32(this + 0x38, 0x6600);
            vec![this, e.mem.alloc(0x40)]
        })
        .run()
        .assert_same();
}

/// The unnamed object's default constructor: location, point, flags and reference cleared.
#[test]
fn default_new_2210() {
    Diff::new(entry!(0x006e_2210, requests::default_new_2210(Ptr) -> Ptr))
        .common()
        .plain(0x006e_2210)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0x40)]
        })
        .run()
        .assert_same();
}

/// The unnamed object's load: flags, point, form id looked up and cast, location vtable slot 4.
#[test]
fn load_23b0() {
    Diff::new(entry!(0x006e_23b0, requests::load_23b0(Ptr, u32)))
        .common()
        .plain(0x006e_23b0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x0086_4980, load_bytes);
            e.register(0x0086_48a0, |_, _| ret(0x777));
            e.register(VT_FN + 0x10, |_, _| Ret::default());
            let this = e.mem.alloc(0x40);
            let vt = e.mem.alloc(8);
            e.mem.set_u32(vt + 4, VT_FN + 0x10);
            e.mem.set_u32(this + 4, vt);
            let buffer = e.mem.alloc(0x40);
            e.mem.write(buffer, &[0xa5; 0x40]);
            vec![this, buffer]
        })
        .run()
        .assert_same();
}

/// The close-point request's constructor: base, vtable, the default distances (a plain float and a
/// signalling NaN, both quieted as the exe moves them through the x87).
#[test]
fn close_point_new() {
    for bits in [0x4300_0000u32, 0x7f80_0001] {
        Diff::new(entry!(
            0x006e_3f30,
            requests::close_point_new(Ptr<_>) -> Ptr<_>
        ))
        .common()
        .plain(0x006e_3f30)
        .inputs(&[Input::Word])
        .setup(move |e, _| {
            stand_ins(e);
            e.register(0x006e_2420, |_, _| Ret::default());
            e.map(0x0101_8000, 0x1000);
            e.mem.set_u32(0x0101_e704, bits);
            e.mem.set_u32(0x0101_8bfc, 0x4500_0000);
            vec![e.mem.alloc(0xb8)]
        })
        .run()
        .assert_same();
    }
}

/// The close-point request's deleting destructor frees only on bit 0 of the flags.
#[test]
fn close_point_delete() {
    Diff::new(entry!(
        0x006e_3f70,
        requests::close_point_delete(Ptr<_>, u32) -> Ptr<_>
    ))
    .common()
    .plain(0x006e_3f70)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006d_ad70, |_, _| Ret::default());
        e.register(0x00aa_1460, |_, _| Ret::default());
        vec![e.mem.alloc(0xb8), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The close-point request's copy constructor takes the distances through the getters.
#[test]
fn close_point_copy_new() {
    Diff::new(entry!(
        0x006e_3fb0,
        requests::close_point_copy_new(Ptr<_>, Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006e_3fb0)
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        e.register(0x006e_26a0, |_, _| Ret::default());
        e.register(0x006d_2c20, |_, _| ret_f(1.5));
        e.register(0x006d_2c40, |_, _| ret_f(2048.0));
        vec![e.mem.alloc(0xb8), e.mem.alloc(0xb8)]
    })
    .run()
    .assert_same();
}

/// The close-point request's `CopyTo` passes the distances through the setters, quieted.
#[test]
fn close_point_copy_to() {
    for bits in [0x4300_0000u32, 0x7f80_0001] {
        Diff::new(entry!(
            0x006e_4030,
            requests::close_point_copy_to(Ptr<_>, Ptr<_>)
        ))
        .common()
        .plain(0x006e_4030)
        .inputs(&[Input::Word, Input::Word])
        .setup(move |e, _| {
            stand_ins(e);
            e.register(0x006e_2750, |_, _| Ret::default());
            e.register(0x0050_7610, |_, _| Ret::default());
            let this = e.mem.alloc(0xb8);
            e.mem.set_u32(this + 0xb0, bits);
            e.mem.set_u32(this + 0xb4, 0x4500_0000);
            vec![this, e.mem.alloc(0xb8)]
        })
        .run()
        .assert_same();
    }
}

/// The flee request's deleting destructor frees only on bit 0 of the flags.
#[test]
fn flee_delete() {
    Diff::new(entry!(0x006e_53c0, requests::flee_delete(Ptr, u32) -> Ptr))
        .common()
        .plain(0x006e_53c0)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006d_ad70, |_, _| Ret::default());
            e.register(0x00aa_1460, |_, _| Ret::default());
            vec![e.mem.alloc(0xb4), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The flee request's constructor: base, vtable, the default flee distance (quieted).
#[test]
fn flee_new() {
    for bits in [0x4300_0000u32, 0x7f80_0001] {
        Diff::new(entry!(0x006e_5390, requests::flee_new(Ptr<_>) -> Ptr<_>))
            .common()
            .plain(0x006e_5390)
            .inputs(&[Input::Word])
            .setup(move |e, _| {
                stand_ins(e);
                e.register(0x006e_2420, |_, _| Ret::default());
                e.mem.set_u32(0x0101_e704, bits);
                vec![e.mem.alloc(0xb4)]
            })
            .run()
            .assert_same();
    }
}

/// The flee request's copy constructor takes the distance through the getter, stored as a float.
#[test]
fn flee_copy_new() {
    Diff::new(entry!(
        0x006e_5400,
        requests::flee_copy_new(Ptr<_>, Ptr) -> Ptr<_>
    ))
    .common()
    .plain(0x006e_5400)
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        e.register(0x006e_26a0, |_, _| Ret::default());
        e.register(0x006d_2c20, |_, _| ret_f(3.5));
        vec![e.mem.alloc(0xb4), e.mem.alloc(0xb4)]
    })
    .run()
    .assert_same();
}

/// The flee request's `CopyTo` copies the distance, quieted.
#[test]
fn flee_copy_to() {
    for bits in [0x4300_0000u32, 0x7f80_0001] {
        Diff::new(entry!(0x006e_5470, requests::flee_copy_to(Ptr<_>, Ptr)))
            .common()
            .plain(0x006e_5470)
            .inputs(&[Input::Word, Input::Word])
            .setup(move |e, _| {
                stand_ins(e);
                e.register(0x006e_2750, |_, _| Ret::default());
                let this = e.mem.alloc(0xb4);
                e.mem.set_u32(this + 0xb0, bits);
                vec![this, e.mem.alloc(0xb4)]
            })
            .run()
            .assert_same();
    }
}

/// The flee request's save: the base part, then the distance's 4 bytes.
#[test]
fn flee_save() {
    Diff::new(entry!(0x006e_54b0, requests::flee_save(Ptr<_>, u32)))
        .common()
        .plain(0x006e_54b0)
        .inputs(&[Input::Word, Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x006e_3230, |_, _| Ret::default());
            e.register(0x0086_5e50, |_, _| Ret::default());
            let this = e.mem.alloc(0xb4);
            e.mem.set_u32(this + 0xb0, 0x4300_0000);
            vec![this, e.mem.alloc(0x40)]
        })
        .run()
        .assert_same();
}

/// The flee request's load: the base part, then the distance's 4 bytes.
#[test]
fn flee_load() {
    Diff::new(entry!(0x006e_54e0, requests::flee_load(Ptr<_>, u32)))
        .common()
        .plain(0x006e_54e0)
        .inputs(&[Input::Word, Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x006e_34f0, |_, _| Ret::default());
            e.register(0x0086_4980, load_bytes);
            let this = e.mem.alloc(0xb4);
            let buffer = e.mem.alloc(0x40);
            e.mem.write(buffer, &[0xa5; 0x40]);
            vec![this, buffer]
        })
        .run()
        .assert_same();
}

/// A stand-in that hands out a fresh 0x28-byte location.
fn alloc_28(e: &mut Engine, _: &[u32]) -> Ret {
    ret(e.mem.alloc(0x28))
}

/// The hide request's deleting destructor frees only on bit 0 of the flags.
#[test]
fn hide_delete() {
    Diff::new(entry!(0x006e_55a0, requests::hide_delete(Ptr, u32) -> Ptr))
        .common()
        .plain(0x006e_55a0)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x004f_f7e0, |_, _| Ret::default());
            e.register(0x006e_2620, |_, _| Ret::default());
            e.register(0x00aa_1460, |_, _| Ret::default());
            vec![e.mem.alloc(0xdc), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The hide request's constructor: base, vtable, threat location, default distance (quieted), flag.
#[test]
fn hide_new() {
    for bits in [0x4300_0000u32, 0x7f80_0001] {
        Diff::new(entry!(0x006e_5510, requests::hide_new(Ptr<_>) -> Ptr<_>))
            .common()
            .plain(0x006e_5510)
            .inputs(&[Input::Word])
            .setup(move |e, _| {
                stand_ins(e);
                e.register(0x006e_2420, |_, _| Ret::default());
                e.register(0x006d_2c00, |_, _| Ret::default());
                e.mem.set_u32(0x0101_e704, bits);
                vec![e.mem.alloc(0xdc)]
            })
            .run()
            .assert_same();
    }
}

/// The hide request's destructor body: the threat location, then the request body.
#[test]
fn hide_dtor() {
    Diff::new(entry!(0x006e_55e0, requests::hide_dtor(Ptr<_>)))
        .common()
        .plain(0x006e_55e0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x004f_f7e0, |_, _| Ret::default());
            e.register(0x006e_2620, |_, _| Ret::default());
            vec![e.mem.alloc(0xdc)]
        })
        .run()
        .assert_same();
}

/// The hide request's copy constructor: base copy, vtable, threat location assigned from the
/// other's, hide distance through the getter.
#[test]
fn hide_copy_new() {
    Diff::new(entry!(
        0x006e_5640,
        requests::hide_copy_new(Ptr<_>, Ptr) -> Ptr<_>
    ))
    .common()
    .plain(0x006e_5640)
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        e.register(0x006e_26a0, |_, _| Ret::default());
        e.register(0x006d_2c00, |_, _| Ret::default());
        e.register(0x0098_4230, alloc_28);
        e.register(0x0088_5bd0, |_, _| ret_f(2.5));
        vec![e.mem.alloc(0xdc), e.mem.alloc(0xdc)]
    })
    .run()
    .assert_same();
}

/// The hide request's `CopyTo`: base, threat location assigned, distance quieted.
#[test]
fn hide_copy_to() {
    for bits in [0x4300_0000u32, 0x7f80_0001] {
        Diff::new(entry!(0x006e_56f0, requests::hide_copy_to(Ptr<_>, Ptr)))
            .common()
            .plain(0x006e_56f0)
            .inputs(&[Input::Word, Input::Word])
            .setup(move |e, _| {
                stand_ins(e);
                e.register(0x006e_2750, |_, _| Ret::default());
                let this = e.mem.alloc(0xdc);
                e.mem.set_u32(this + 0xd8, bits);
                vec![this, e.mem.alloc(0xdc)]
            })
            .run()
            .assert_same();
    }
}

/// The hide request's save: base, threat location vtable slot 0, the distance.
#[test]
fn hide_save() {
    Diff::new(entry!(0x006e_5740, requests::hide_save(Ptr<_>, u32)))
        .common()
        .plain(0x006e_5740)
        .inputs(&[Input::Word, Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x006e_3230, |_, _| Ret::default());
            e.register(0x0086_5e50, |_, _| Ret::default());
            e.register(VT_FN, |_, _| Ret::default());
            let this = e.mem.alloc(0xdc);
            let vt = e.mem.alloc(8);
            e.mem.set_u32(vt, VT_FN);
            e.mem.set_u32(this + 0xb0, vt);
            e.mem.set_u32(this + 0xd8, 0x4300_0000);
            vec![this, e.mem.alloc(0x40)]
        })
        .run()
        .assert_same();
}

/// The hide request's load: base, threat location vtable slot 4, the distance.
#[test]
fn hide_load() {
    Diff::new(entry!(0x006e_5790, requests::hide_load(Ptr<_>, u32)))
        .common()
        .plain(0x006e_5790)
        .inputs(&[Input::Word, Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x006e_34f0, |_, _| Ret::default());
            e.register(0x0086_4980, load_bytes);
            e.register(VT_FN + 0x10, |_, _| Ret::default());
            let this = e.mem.alloc(0xdc);
            let vt = e.mem.alloc(8);
            e.mem.set_u32(vt + 4, VT_FN + 0x10);
            e.mem.set_u32(this + 0xb0, vt);
            let buffer = e.mem.alloc(0x40);
            e.mem.write(buffer, &[0xa5; 0x40]);
            vec![this, buffer]
        })
        .run()
        .assert_same();
}

/// The optimal-location request's deleting destructor frees only on bit 0 of the flags.
#[test]
fn opt_delete() {
    Diff::new(entry!(0x006e_5d70, requests::opt_delete(Ptr, u32) -> Ptr))
        .common()
        .plain(0x006e_5d70)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006d_ad70, |_, _| Ret::default());
            e.register(0x00aa_1460, |_, _| Ret::default());
            vec![e.mem.alloc(0xc0), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The float setter at +0xB4 stores a signalling NaN quiet.
#[test]
fn opt_set_max() {
    Diff::new(entry!(0x006e_5ee0, requests::opt_set_max(Ptr, f32)))
        .common()
        .plain(0x006e_5ee0)
        .inputs(&[Input::Word, Input::Of(&[0x3f80_0000, 0x7f80_0001, 0])])
        .setup(|e, case| {
            stand_ins(e);
            vec![e.mem.alloc(0xc0), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The optimal-location request's constructor: base, vtable, the four default distances (quieted).
#[test]
fn opt_new() {
    for bits in [0x4300_0000u32, 0x7f80_0001] {
        Diff::new(entry!(0x006e_5d10, requests::opt_new(Ptr<_>) -> Ptr<_>))
            .common()
            .plain(0x006e_5d10)
            .inputs(&[Input::Word])
            .setup(move |e, _| {
                stand_ins(e);
                e.register(0x006e_2420, |_, _| Ret::default());
                e.map(0x0101_8000, 0x1000);
                e.mem.set_u32(0x0101_e704, bits);
                e.mem.set_u32(0x0101_8bfc, 0x4500_0000);
                vec![e.mem.alloc(0xc0)]
            })
            .run()
            .assert_same();
    }
}

/// The optimal-location request's copy constructor takes the four distances through the getters.
#[test]
fn opt_copy_new() {
    Diff::new(entry!(
        0x006e_5db0,
        requests::opt_copy_new(Ptr<_>, Ptr) -> Ptr<_>
    ))
    .common()
    .plain(0x006e_5db0)
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        e.register(0x006e_26a0, |_, _| Ret::default());
        e.register(0x006d_2c20, |_, _| ret_f(1.5));
        e.register(0x006d_2c40, |_, _| ret_f(2.5));
        e.register(0x0048_ee50, |_, _| ret_f(3.5));
        e.register(0x0099_e040, |_, _| ret_f(4.5));
        vec![e.mem.alloc(0xc0), e.mem.alloc(0xc0)]
    })
    .run()
    .assert_same();
}

/// The optimal-location request's `CopyTo` passes the four distances through the setters, quieted.
#[test]
fn opt_copy_to() {
    for bits in [0x4300_0000u32, 0x7f80_0001] {
        Diff::new(entry!(0x006e_5e60, requests::opt_copy_to(Ptr<_>, Ptr)))
            .common()
            .plain(0x006e_5e60)
            .inputs(&[Input::Word, Input::Word])
            .setup(move |e, _| {
                stand_ins(e);
                e.register(0x006e_2750, |_, _| Ret::default());
                e.register(0x0050_7610, |_, _| Ret::default());
                e.register(0x006e_4320, |_, _| Ret::default());
                let this = e.mem.alloc(0xc0);
                e.mem.set_u32(this + 0xb0, 0x4300_0000);
                e.mem.set_u32(this + 0xb4, bits);
                e.mem.set_u32(this + 0xb8, 0x4400_0000);
                e.mem.set_u32(this + 0xbc, 0x4500_0000);
                vec![this, e.mem.alloc(0xc0)]
            })
            .run()
            .assert_same();
    }
}

/// The optimal-location request's save: the base part, then the two distances.
#[test]
fn opt_save() {
    Diff::new(entry!(0x006e_5f00, requests::opt_save(Ptr<_>, u32)))
        .common()
        .plain(0x006e_5f00)
        .inputs(&[Input::Word, Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x006e_3230, |_, _| Ret::default());
            e.register(0x0086_5e50, |_, _| Ret::default());
            vec![e.mem.alloc(0xc0), e.mem.alloc(0x40)]
        })
        .run()
        .assert_same();
}

/// The optimal-location request's load: the base part, then the two distances.
#[test]
fn opt_load() {
    Diff::new(entry!(0x006e_5f50, requests::opt_load(Ptr<_>, u32)))
        .common()
        .plain(0x006e_5f50)
        .inputs(&[Input::Word, Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x006e_34f0, |_, _| Ret::default());
            e.register(0x0086_4980, load_bytes);
            let buffer = e.mem.alloc(0x40);
            e.mem.write(buffer, &[0xa5; 0x40]);
            vec![e.mem.alloc(0xc0), buffer]
        })
        .run()
        .assert_same();
}

/// The sized init zeroes the header, reserves `max(reserve, size)` and fills `size` 0x1c-byte
/// elements.
#[test]
fn init_1c() {
    Diff::new(entry!(0x006b_fe70, arrays::init_1c(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006b_fe70)
        .inputs(&[Input::Of(&[0, 4, 8]), Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
            e.register(0x0062_40d0, |_, _| Ret::default());
            let a = array(e, 0x6b6b_6b6b, 0x6b6b_6b6b, 0x6b6b_6b6b);
            vec![a, case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The obstacle vertex array's destructor body: the `0106c324` vtable, then `006b3eb0(this, 0, 0)`.
#[test]
fn obstacle_vertex_array_dtor() {
    Diff::new(entry!(
        0x006b_ff00,
        arrays::obstacle_vertex_array_dtor(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006b_ff00)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x10)]
    })
    .run()
    .assert_same();
}

/// The obstacle edge array's destructor body: the `0106c34c` vtable, then `006b3eb0(this, 0, 0)`.
#[test]
fn obstacle_edge_array_dtor() {
    Diff::new(entry!(
        0x006b_ff30,
        arrays::obstacle_edge_array_dtor(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006b_ff30)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x10)]
    })
    .run()
    .assert_same();
}

/// The 0x1c-byte array's push grows through slot 1 with capacity 4 when empty, else takes the next
/// capacity and grows through `006bff60`; the old size is returned either way.
#[test]
fn push_bfd40() {
    Diff::new(entry!(0x006b_fd40, arrays::push_bfd40(Ptr<_>) -> u32))
        .common()
        .plain(0x006b_fd40)
        .inputs(&[Input::Of(&[0, 1]), Input::Of(&[0, 4])])
        .setup(|e, case| {
            stand_ins(e);
            e.map(0x3000_0000, 0x1000);
            e.mem.set_u32(0x3000_0000, case.word(0));
            e.register(0x0043_8b90, |e, _| ret(e.mem.u32(0x3000_0000)));
            e.register(0x009a_3910, |_, _| ret(8));
            e.register(0x00ec_7230, memmove);
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x1c1c_0000 + i);
            }
            let capacity = case.word(1);
            let a = array(e, u32::from(capacity > 0) * 0x2000, 2, capacity);
            vec![a]
        })
        .run()
        .assert_same();
}

/// The 0x1c-byte construct loop skips a refused placement new.
#[test]
fn construct_1c() {
    Diff::new(entry!(0x006b_fdd0, arrays::construct_1c(Ptr, u32, u32)))
        .common()
        .plain(0x006b_fdd0)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, placement_new_refusing_4000);
            e.register(0x0062_40d0, |_, _| Ret::default());
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0x1c-byte array's grow: allocate, reallocate through slot 0xc, or allocate and move.
#[test]
fn grow_bff60() {
    Diff::new(entry!(0x006b_ff60, arrays::grow_bff60(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006b_ff60)
        .inputs(&[
            Input::Of(&[0, 0x2000]),
            Input::Of(&[0, 4, 6]),
            Input::Of(&[0, 2, 4]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x1c1c_0000 + i);
            }
            let a = array(e, case.word(0), 3, case.word(1));
            vec![a, case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0x1c-byte element move: forward, backward, equal and zero count.
#[test]
fn move_c0010() {
    Diff::new(entry!(0x006c_0010, arrays::move_c0010(Ptr, u32, u32, u32)))
        .common()
        .plain(0x006c_0010)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x3000, 0x4000]),
            Input::Of(&[0x3000, 0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            for page in [0x3000u32, 0x4000, 0x5000] {
                e.map(page, 0x1000);
                for i in 0..0x400 {
                    e.mem.set_u32(page + 4 * i, 0x1c1c_0000 + page + i);
                }
            }
            vec![case.word(0), case.word(1), case.word(2), case.word(3)]
        })
        .run()
        .assert_same();
}

/// The 0x30-byte destroy loop runs `006d0510(element, 0)` on each.
#[test]
fn destruct_fe30() {
    Diff::new(entry!(0x006c_fe30, arrays::destruct_fe30(Ptr, u32, u32)))
        .common()
        .plain(0x006c_fe30)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x004f_f7e0, |_, _| Ret::default());
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0x30-byte array's grow: allocate, reallocate through slot 0xc, or allocate and move.
#[test]
fn grow_fe70() {
    Diff::new(entry!(0x006c_fe70, arrays::grow_fe70(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006c_fe70)
        .inputs(&[
            Input::Of(&[0, 0x2000]),
            Input::Of(&[0, 4, 6]),
            Input::Of(&[0, 2, 4]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x3030_0000 + i);
            }
            let a = array(e, case.word(0), 3, case.word(1));
            vec![a, case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0x3c-byte destroy loop runs `006d0510(element, 0)` on each.
#[test]
fn destruct_ff20() {
    Diff::new(entry!(0x006c_ff20, arrays::destruct_ff20(Ptr, u32, u32)))
        .common()
        .plain(0x006c_ff20)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x004f_f7e0, |_, _| Ret::default());
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The `PathingLocation` construct loop skips a refused placement new.
#[test]
fn construct_d00a0() {
    Diff::new(entry!(0x006d_00a0, arrays::construct_d00a0(Ptr, u32, u32)))
        .common()
        .plain(0x006d_00a0)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, placement_new_refusing_4000);
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The `PathingLocation` array's sized init reserves `max(size, used)` and constructs `used`.
#[test]
fn init_d0140() {
    Diff::new(entry!(0x006d_0140, arrays::init_d0140(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006d_0140)
        .inputs(&[Input::Of(&[0, 4, 8]), Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
            let a = array(e, 0x6b6b_6b6b, 0x6b6b_6b6b, 0x6b6b_6b6b);
            vec![a, case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The `PathingLocation` array's `set_size`: empty, grow with construct, shrink with destroy and
/// optional reallocation.
#[test]
fn set_size_cff60() {
    Diff::new(entry!(0x006c_ff60, arrays::set_size_cff60(Ptr<_>, u32, u8)))
        .common()
        .plain(0x006c_ff60)
        .inputs(&[
            Input::Of(&[0, 2, 6, 9]),
            Input::Of(&[0, 1]),
            Input::Of(&[0, 4, 8]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
            e.register(0x005e_fa80, |_, _| Ret::default());
            e.register(0x004f_f7e0, |_, _| Ret::default());
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x2828_0000 + i);
            }
            let capacity = case.word(2);
            let (data, size) = if capacity == 0 { (0, 0) } else { (0x2000, 3) };
            let a = array(e, data, size, capacity);
            vec![a, case.word(0), case.word(1) & 1]
        })
        .run()
        .assert_same();
}

/// The 0x18-byte array's `set_size`: empty through `008454f0`, grow through `006d0680`.
#[test]
fn set_size_d01d0() {
    Diff::new(entry!(0x006d_01d0, arrays::set_size_d01d0(Ptr<_>, u32, u8)))
        .common()
        // The empty path's `typed_call!` at `008454f0` (dispatch family) goes by address.
        .goes_by_address(&[0x0084_54f0])
        .plain(0x006d_01d0)
        .inputs(&[
            Input::Of(&[0, 2, 6, 9]),
            Input::Of(&[0, 1]),
            Input::Of(&[0, 4, 8]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
            e.register(0x0072_ba80, |_, _| Ret::default());
            e.register(0x00ec_7230, memmove);
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x1818_0000 + i);
            }
            let capacity = case.word(2);
            let (data, size) = if capacity == 0 { (0, 0) } else { (0x2000, 3) };
            let a = array(e, data, size, capacity);
            vec![a, case.word(0), case.word(1) & 1]
        })
        .run()
        .assert_same();
}

/// The `BSSimpleArray<PathingNode*,1024>` constructor: vtable `0106cc14`, then `006b3eb0(this, 0, 0)`.
#[test]
fn node_array_new() {
    Diff::new(entry!(
        0x006d_c100,
        arrays::node_array_new(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006d_c100)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x10)]
    })
    .run()
    .assert_same();
}

/// The 0x20-byte construct loop skips a refused placement new.
#[test]
fn construct_dc130() {
    Diff::new(entry!(0x006d_c130, arrays::construct_dc130(Ptr, Ptr, u32)))
        .common()
        .plain(0x006d_c130)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, placement_new_refusing_4000);
            e.register(0x006d_4550, |_, _| Ret::default());
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The sized init reserves `max(capacity, count)` 0x20-byte elements and constructs `count`.
#[test]
fn init_dc1d0() {
    Diff::new(entry!(0x006d_c1d0, arrays::init_dc1d0(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006d_c1d0)
        .inputs(&[Input::Of(&[0, 4, 8]), Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
            e.register(0x006d_4550, |_, _| Ret::default());
            let a = array(e, 0x6b6b_6b6b, 0x6b6b_6b6b, 0x6b6b_6b6b);
            vec![a, case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The add-slot grows through slot 1 with capacity 4 when empty, else takes the next capacity and
/// resizes through `006d0680`; the old size is returned either way.
#[test]
fn add_slot_dc260() {
    Diff::new(entry!(0x006d_c260, arrays::add_slot_dc260(Ptr<_>) -> u32))
        .common()
        .plain(0x006d_c260)
        .inputs(&[Input::Of(&[0, 1]), Input::Of(&[0, 4])])
        .setup(|e, case| {
            stand_ins(e);
            e.map(0x3000_0000, 0x1000);
            e.mem.set_u32(0x3000_0000, case.word(0));
            e.register(0x0043_8b90, |e, _| ret(e.mem.u32(0x3000_0000)));
            e.register(0x009a_3910, |_, _| ret(8));
            e.register(0x00ec_7230, memmove);
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x2020_0000 + i);
            }
            let capacity = case.word(1);
            let a = array(e, u32::from(capacity > 0) * 0x2000, 2, capacity);
            vec![a]
        })
        .run()
        .assert_same();
}

/// The `BSSimpleArray<float,1024>` constructor: vtable `0106cc64`, then `006b3eb0(this, 0, 0)`.
#[test]
fn float_array_new() {
    Diff::new(entry!(
        0x006d_c2f0,
        arrays::float_array_new(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006d_c2f0)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x10)]
    })
    .run()
    .assert_same();
}

/// The float push: the slot from `00761540`, initialized by `00726bf0`, then the value copied
/// quieted.
#[test]
fn push_float() {
    Diff::new(entry!(0x006d_c320, arrays::push_float(Ptr<_>, Ptr) -> u32))
        .common()
        .plain(0x006d_c320)
        .inputs(&[Input::Of(&[0x3f80_0000, 0x7f80_0001])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x0076_1540, |_, _| ret(3));
            e.register(0x0072_6bf0, |_, _| Ret::default());
            e.map(0x2000, 0x1000);
            let a = array(e, 0x2000, 2, 8);
            let value = e.mem.alloc(4);
            e.mem.set_u32(value, case.word(0));
            vec![a, value]
        })
        .run()
        .assert_same();
}

/// The `BSSimpleArray<CrossedTriangle,1024>` constructor: vtable `0106cc8c`, then `006dc440(this, 0, 0)`.
#[test]
fn crossed_triangle_array_new() {
    Diff::new(entry!(
        0x006d_c370,
        arrays::crossed_triangle_array_new(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006d_c370)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x10)]
    })
    .run()
    .assert_same();
}

/// The 8-byte construct loop skips a refused placement new.
#[test]
fn construct_dc3a0() {
    Diff::new(entry!(0x006d_c3a0, arrays::construct_dc3a0(Ptr, Ptr, u32)))
        .common()
        .plain(0x006d_c3a0)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, placement_new_refusing_4000);
            vec![case.word(0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The sized init reserves `max(capacity, count)` 8-byte elements and constructs `count`.
#[test]
fn init_dc440() {
    Diff::new(entry!(0x006d_c440, arrays::init_dc440(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006d_c440)
        .inputs(&[Input::Of(&[0, 4, 8]), Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
            let a = array(e, 0x6b6b_6b6b, 0x6b6b_6b6b, 0x6b6b_6b6b);
            vec![a, case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The scalar deleting destructor frees only on bit 0 of the flags.
#[test]
fn element_dc4d0_delete() {
    Diff::new(entry!(0x006d_c4d0, arrays::element_dc4d0_delete(Ptr, u32) -> Ptr))
        .common()
        .plain(0x006d_c4d0)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006d_32c0, |_, _| Ret::default());
            e.register(0x0040_1030, |_, _| Ret::default());
            vec![e.mem.alloc(0x20), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The add-slot grows through slot 1 with capacity 4 when empty, else takes the next capacity and
/// resizes through `006dbfc0`; the old size is returned either way.
#[test]
fn add_slot_dc500() {
    Diff::new(entry!(0x006d_c500, arrays::add_slot_dc500(Ptr<_>) -> u32))
        .common()
        .plain(0x006d_c500)
        .inputs(&[Input::Of(&[0, 1]), Input::Of(&[0, 4])])
        .setup(|e, case| {
            stand_ins(e);
            e.map(0x3000_0000, 0x1000);
            e.mem.set_u32(0x3000_0000, case.word(0));
            e.register(0x0043_8b90, |e, _| ret(e.mem.u32(0x3000_0000)));
            e.register(0x009a_3910, |_, _| ret(8));
            e.register(0x00ec_7230, memmove);
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x5454_0000 + i);
            }
            let capacity = case.word(1);
            let a = array(e, u32::from(capacity > 0) * 0x2000, 2, capacity);
            vec![a]
        })
        .run()
        .assert_same();
}

/// The 12-byte-element array's grow: allocate, reallocate through slot 0xc, or allocate and move.
#[test]
fn grow_dc590() {
    Diff::new(entry!(0x006d_c590, arrays::grow_dc590(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006d_c590)
        .inputs(&[
            Input::Of(&[0, 0x2000]),
            Input::Of(&[0, 4, 6]),
            Input::Of(&[0, 2, 4]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            e.map(0x2000, 0x1000);
            for i in 0..0x400 {
                e.mem.set_u32(0x2000 + 4 * i, 0x0c0c_0000 + i);
            }
            let a = array(e, case.word(0), 3, case.word(1));
            vec![a, case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The 0x20-byte element move: forward, backward, equal and zero count.
#[test]
fn move_dc640() {
    Diff::new(entry!(0x006d_c640, arrays::move_dc640(Ptr, u32, u32, u32)))
        .common()
        .plain(0x006d_c640)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x3000, 0x4000]),
            Input::Of(&[0x3000, 0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            for page in [0x3000u32, 0x4000, 0x5000] {
                e.map(page, 0x1000);
                for i in 0..0x400 {
                    e.mem.set_u32(page + 4 * i, 0x2020_0000 + page + i);
                }
            }
            vec![case.word(0), case.word(1), case.word(2), case.word(3)]
        })
        .run()
        .assert_same();
}

/// The 0xc-byte element move: forward, backward, equal and zero count.
#[test]
fn move_dc6e0() {
    Diff::new(entry!(0x006d_c6e0, arrays::move_dc6e0(Ptr, u32, u32, u32)))
        .common()
        .plain(0x006d_c6e0)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x3000, 0x4000]),
            Input::Of(&[0x3000, 0x4000, 0x5000]),
            Input::Of(&[0, 1, 2, 3]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x00ec_7230, memmove);
            for page in [0x3000u32, 0x4000, 0x5000] {
                e.map(page, 0x1000);
                for i in 0..0x400 {
                    e.mem.set_u32(page + 4 * i, 0x0c0c_0000 + page + i);
                }
            }
            vec![case.word(0), case.word(1), case.word(2), case.word(3)]
        })
        .run()
        .assert_same();
}

/// The covered-move request's constructor: base, vtable, the two points, the two arrays, the
/// attacker fields, the default points, the flags and the null pointers.
#[test]
fn cm_new() {
    Diff::new(entry!(
        0x006e_4a50,
        covered_move::covered_move_new(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006e_4a50)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        e.register(0x006e_2420, |_, _| Ret::default());
        e.register(0x0043_8660, |_, _| Ret::default());
        e.register(0x0049_f1c0, |_, _| Ret::default());
        e.map(0x011f_4000, 0x1000);
        for word in 0..3 {
            e.mem.set_u32(0x011f_426c + 4 * word, 0x4141_0000 + word);
        }
        vec![e.mem.alloc(0x10c)]
    })
    .run()
    .assert_same();
}

/// The `GetType` vtable slot: 8.
#[test]
fn cm_get_type() {
    Diff::new(entry!(
        0x006e_4ba0,
        covered_move::get_type_4ba0(Ptr<_>) -> u32
    ))
    .common()
    .plain(0x006e_4ba0)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x10c)]
    })
    .run()
    .assert_same();
}

/// The covered-move request's scalar deleting destructor: the destructor, then the sized delete
/// when bit 0 of the flags is set; the two pointers vary.
#[test]
fn cm_delete() {
    Diff::new(entry!(
        0x006e_4bb0,
        covered_move::covered_move_delete(Ptr<_>, u32) -> Ptr<_>
    ))
    .common()
    .plain(0x006e_4bb0)
    .inputs(&[
        Input::Word,
        Input::Of(&[0, 1, 2, 3]),
        Input::Of(&[0, 0x5000]),
        Input::Of(&[0, 0x6000]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006d_3370, |_, _| Ret::default());
        e.register(0x0049_f1f0, |_, _| Ret::default());
        e.register(0x0043_8690, |_, _| Ret::default());
        e.register(0x006e_2620, |_, _| Ret::default());
        e.register(0x006d_ae90, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        e.register(0x00aa_1460, |_, _| Ret::default());
        let this = e.mem.alloc(0x10c);
        e.mem.set_u32(this + 0x104, case.word(2));
        e.mem.set_u32(this + 0x108, case.word(3));
        vec![this, case.word(1)]
    })
    .run()
    .assert_same();
}

/// The covered-move request's destructor: the vtable, the two pointers deleted when set, both
/// arrays destroyed, the base teardown.
#[test]
fn cm_dtor() {
    Diff::new(entry!(0x006e_4bf0, covered_move::covered_move_dtor(Ptr<_>)))
        .common()
        .plain(0x006e_4bf0)
        .inputs(&[
            Input::Word,
            Input::Of(&[0, 0x5000]),
            Input::Of(&[0, 0x6000]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006d_3370, |_, _| Ret::default());
            e.register(0x0049_f1f0, |_, _| Ret::default());
            e.register(0x0043_8690, |_, _| Ret::default());
            e.register(0x006e_2620, |_, _| Ret::default());
            e.register(0x006d_ae90, |_, _| Ret::default());
            e.register(0x0040_1030, |_, _| Ret::default());
            let this = e.mem.alloc(0x10c);
            e.mem.set_u32(this + 0x104, case.word(1));
            e.mem.set_u32(this + 0x108, case.word(2));
            vec![this]
        })
        .run()
        .assert_same();
}

/// The cover-search-info scalar deleting destructor: `006e4d00`, then `operator delete` on bit 0.
#[test]
fn cm_search_info_delete() {
    Diff::new(entry!(
        0x006e_4cd0,
        covered_move::search_info_delete(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006e_4cd0)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006d_ae90, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x30), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The cover-search-info member teardown: `006dae90` on `this + 0x20`.
#[test]
fn cm_search_info_dtor() {
    Diff::new(entry!(0x006e_4d00, covered_move::search_info_dtor(Ptr)))
        .common()
        .plain(0x006e_4d00)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x006d_ae90, |_, _| Ret::default());
            vec![e.mem.alloc(0x30)]
        })
        .run()
        .assert_same();
}

/// The covered-move request's copy constructor: base copy, members, then the source's `CopyTo`.
#[test]
fn cm_copy_new() {
    Diff::new(entry!(
        0x006e_4d20,
        covered_move::covered_move_copy_new(Ptr<_>, Ptr<_>) -> Ptr<_>
    ))
    .common()
    // The location-index setter `00705b10` (interface family) goes by address.
    .goes_by_address(&[0x0070_5b10])
    .plain(0x006e_4d20)
    .inputs(&[Input::Word, Input::Word, Input::Of(&[0, 1])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006e_26a0, |_, _| Ret::default());
        e.register(0x0043_8660, |_, _| Ret::default());
        e.register(0x0049_f1c0, |_, _| Ret::default());
        e.register(0x006e_2750, |_, _| Ret::default());
        e.register(0x0050_7610, |_, _| Ret::default());
        e.register(0x006e_4320, |_, _| Ret::default());
        e.register(0x0050_76c0, |_, _| Ret::default());
        e.register(0x006d_30b0, |_, _| Ret::default());
        e.register(0x0061_3fb0, |_, _| Ret::default());
        e.register(0x0069_cfe0, |_, _| Ret::default());
        e.register(0x006f_2290, |_, _| Ret::default());
        e.map(0x011f_4000, 0x1000);
        for word in 0..3 {
            e.mem.set_u32(0x011f_426c + 4 * word, 0x4242_0000 + word);
        }
        let source = e.mem.alloc(0x10c);
        e.mem.set_u8(source + 0xe0, case.word(2) as u8);
        vec![e.mem.alloc(0x10c), source]
    })
    .run()
    .assert_same();
}

/// The covered-move request's `CopyTo`: the base, the five attacker floats quieted, the location
/// index, the cover location, the target location or its reset, `bFinished`, both arrays.
#[test]
fn cm_copy_to() {
    Diff::new(entry!(
        0x006e_4dd0,
        covered_move::covered_move_copy_to(Ptr<_>, Ptr<_>)
    ))
    .common()
    // The location-index setter `00705b10` (interface family) goes by address.
    .goes_by_address(&[0x0070_5b10])
    .plain(0x006e_4dd0)
    .inputs(&[Input::Word, Input::Word, Input::Of(&[0, 1])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006e_2750, |_, _| Ret::default());
        e.register(0x0050_7610, |_, _| Ret::default());
        e.register(0x006e_4320, |_, _| Ret::default());
        e.register(0x0050_76c0, |_, _| Ret::default());
        e.register(0x006d_30b0, |_, _| Ret::default());
        e.register(0x0061_3fb0, |_, _| Ret::default());
        e.register(0x0069_cfe0, |_, _| Ret::default());
        e.register(0x006f_2290, |_, _| Ret::default());
        e.map(0x011f_4000, 0x1000);
        for word in 0..3 {
            e.mem.set_u32(0x011f_426c + 4 * word, 0x4343_0000 + word);
        }
        e.map(0x2000, 0x1000);
        e.map(0x3000, 0x1000);
        let this = e.mem.alloc(0x10c);
        for offset in [0xb0u32, 0xb4, 0xb8, 0xbc, 0xc0] {
            e.mem.set_u32(this + offset, 0x7f80_0001);
        }
        e.mem.set_u32(this + 0xc4, 7);
        e.mem.set_u8(this + 0xe0, case.word(2) as u8);
        e.mem.set_u8(this + 0xe1, 1);
        let unreachable = array(e, 0x2000, 2, 8);
        e.mem.set_u32(this + 0xe4, unreachable);
        let targets = array(e, 0x3000, 1, 4);
        e.mem.set_u32(this + 0xf4, targets);
        vec![this, e.mem.alloc(0x10c)]
    })
    .run()
    .assert_same();
}

/// The attacker-height setter: stored through the x87 stack, so a signalling NaN is quieted.
#[test]
fn cm_set_height() {
    Diff::new(entry!(
        0x006e_4ef0,
        covered_move::set_height_4ef0(Ptr<_>, f32)
    ))
    .common()
    .plain(0x006e_4ef0)
    .inputs(&[Input::Word, Input::Of(&[0x3f80_0000, 0x7f80_0001, 0])])
    .setup(|e, case| {
        stand_ins(e);
        vec![e.mem.alloc(0x10c), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The target-location setter: three words copied, `bHasTargetLocation` set.
#[test]
fn cm_set_target() {
    Diff::new(entry!(
        0x006e_4f10,
        covered_move::set_target_4f10(Ptr<_>, Ptr)
    ))
    .common()
    .plain(0x006e_4f10)
    .inputs(&[Input::Word, Input::Of(&[0x4000, 0x5000])])
    .setup(|e, case| {
        stand_ins(e);
        e.map(case.word(1), 0x1000);
        for word in 0..3 {
            e.mem.set_u32(case.word(1) + 4 * word, 0x5151_0000 + word);
        }
        vec![e.mem.alloc(0x10c), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The target-location reset: the default point copied, `bHasTargetLocation` cleared.
#[test]
fn cm_reset_target() {
    Diff::new(entry!(0x006e_4f50, covered_move::reset_target_4f50(Ptr<_>)))
        .common()
        .plain(0x006e_4f50)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.map(0x011f_4000, 0x1000);
            for word in 0..3 {
                e.mem.set_u32(0x011f_426c + 4 * word, 0x4444_0000 + word);
            }
            vec![e.mem.alloc(0x10c)]
        })
        .run()
        .assert_same();
}

/// The address of `UnreachableCoverLocations`.
#[test]
fn cm_unreachable_array() {
    Diff::new(entry!(
        0x006e_4f90,
        covered_move::unreachable_array_4f90(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006e_4f90)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x10c)]
    })
    .run()
    .assert_same();
}

/// The address of `TargetLocations`.
#[test]
fn cm_target_array() {
    Diff::new(entry!(
        0x006e_4fb0,
        covered_move::target_array_4fb0(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006e_4fb0)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x10c)]
    })
    .run()
    .assert_same();
}

/// The covered-move request's save: the base, the fields, both locations and the flag, then each
/// array's size and elements.
#[test]
fn cm_save() {
    Diff::new(entry!(
        0x006e_4fd0,
        covered_move::save_game_4fd0(Ptr<_>, Ptr)
    ))
    .common()
    .plain(0x006e_4fd0)
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        e.register(0x006e_3230, |_, _| Ret::default());
        e.register(0x0086_5e50, |_, _| Ret::default());
        e.register(0x0086_5f60, |_, _| Ret::default());
        e.map(0x2000, 0x1000);
        e.map(0x3000, 0x1000);
        let this = e.mem.alloc(0x10c);
        let unreachable = array(e, 0x2000, 2, 8);
        e.mem.set_u32(this + 0xe4, unreachable);
        let targets = array(e, 0x3000, 1, 4);
        e.mem.set_u32(this + 0xf4, targets);
        vec![this, e.mem.alloc(0x40)]
    })
    .run()
    .assert_same();
}

/// The covered-move request's load: the base, the fields, then each array's size and elements.
#[test]
fn cm_load() {
    Diff::new(entry!(
        0x006e_51a0,
        covered_move::load_game_51a0(Ptr<_>, Ptr)
    ))
    .common()
    .plain(0x006e_51a0)
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        e.register(0x006e_34f0, |_, _| Ret::default());
        e.register(0x0086_4980, |_, _| Ret::default());
        e.register(0x0086_4a60, |_, _| ret(2));
        e.register(0x006f_2290, |_, _| Ret::default());
        e.register(0x0069_cea0, |_, _| Ret::default());
        e.map(0x2000, 0x1000);
        e.map(0x3000, 0x1000);
        let this = e.mem.alloc(0x10c);
        let unreachable = array(e, 0x2000, 0, 8);
        e.mem.set_u32(this + 0xe4, unreachable);
        let targets = array(e, 0x3000, 0, 4);
        e.mem.set_u32(this + 0xf4, targets);
        vec![this, e.mem.alloc(0x40)]
    })
    .run()
    .assert_same();
}

/// `BSSimpleArray<unsigned int,1024>::CopyTo`: `dest` sized, each word copied into its element.
#[test]
fn cm_uint_array_copy_to() {
    Diff::new(entry!(
        0x006e_5330,
        covered_move::uint_array_copy_to(Ptr<_>, Ptr<_>)
    ))
    .common()
    .plain(0x006e_5330)
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        e.register(0x006f_2290, |_, _| Ret::default());
        e.map(0x2000, 0x1000);
        e.map(0x3000, 0x1000);
        for i in 0..0x400 {
            e.mem.set_u32(0x2000 + 4 * i, 0x7777_0000 + i);
        }
        vec![array(e, 0x2000, 3, 8), array(e, 0x3000, 0, 8)]
    })
    .run()
    .assert_same();
}

/// The `BSSimpleArray<AvoidNode>` destructor body: the vtable, then `008454f0(this, 1)`.
#[test]
fn sm_avoid_dtor_2e00() {
    Diff::new(entry!(0x006f_2e00, smoother::avoid_array_dtor_2e00(Ptr)))
        .common()
        // The release `008454f0` (dispatch family) goes by address.
        .goes_by_address(&[0x0084_54f0])
        .plain(0x006f_2e00)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0x14)]
        })
        .run()
        .assert_same();
}

/// The `AvoidNode` array's buffer reallocation: `0042f5d0(buffer, count * 16)`.
#[test]
fn sm_realloc_2e20() {
    Diff::new(entry!(
        0x006f_2e20,
        smoother::avoid_buffer_realloc_2e20(Ptr, u32, u32) -> u32
    ))
    .common()
    // The reallocate `0042f5d0` (extra-data family) goes by address.
    .goes_by_address(&[0x0042_f5d0])
    .plain(0x006f_2e20)
    .inputs(&[Input::Word, Input::Word, Input::Of(&[0, 1, 5])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x0040_1020, |_, _| ret(0x4000));
        e.register(0x00aa_4150, |_, _| ret(0x2000));
        vec![e.mem.alloc(0x14), case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

/// `PathSmoother::~PathSmoother`: the arrays' elements destroyed and given back to the scrap
/// heap, the arrays released, the members destroyed in reverse.
#[test]
fn sm_dtor_d220() {
    Diff::new(entry!(0x006e_d220, smoother::smoother_dtor_d220(Ptr)))
        .common()
        // The releases `008454f0` (dispatch family) go by address.
        .goes_by_address(&[0x0084_54f0])
        .plain(0x006e_d220)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x0076_b610, |_, _| ret(0));
            e.register(0x009a_4320, |_, _| Ret::default());
            e.register(0x00aa_5610, |_, _| Ret::default());
            e.register(0x006e_d510, |_, _| Ret::default());
            e.register(0x0040_1030, |_, _| Ret::default());
            for body in [
                0x006f_25b0u32,
                0x006f_25d0,
                0x006f_2810,
                0x006f_26f0,
                0x00982610,
            ] {
                e.register(body, |_, _| Ret::default());
            }
            e.register(0x006f_2bb0, |_, _| Ret::default());
            e.map(0x2000, 0x1000);
            for i in 0..8 {
                e.mem.set_u32(0x2000 + 4 * i, 0x6000 + 4 * i);
            }
            let this = e.mem.alloc(0xb0);
            for offset in [0x40u32, 0x54, 0x68, 0x7c, 0x90] {
                let a = array(e, 0x2000, 2, 8);
                e.mem.set_u32(this + offset, a);
            }
            vec![this]
        })
        .run()
        .assert_same();
}

/// The scalar deleting destructor: the body `006ed510`, then the free on bit 0 of the flags.
#[test]
fn sm_element_delete_ed4e0() {
    Diff::new(entry!(
        0x006e_d4e0,
        smoother::element_delete_ed4e0(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006e_d4e0)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006e_d510, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x20), case.word(1)]
    })
    .run()
    .assert_same();
}

/// `BSScrapArray<PathingLocation,1024>::_Allocate`: `count * 0x28` bytes from the scrap heap at
/// `+0x10` with the alignment word.
#[test]
fn sm_loc_alloc_2c10() {
    Diff::new(entry!(
        0x006f_2c10,
        smoother::location_scrap_allocate_2c10(Ptr, u32) -> u32
    ))
    .common()
    .plain(0x006f_2c10)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 5])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x00aa_54a0, |e, a| ret(e.mem.alloc(a[1])));
        e.mem.set_u32(0x010a_2720, 4);
        let this = e.mem.alloc(0x14);
        e.mem.set_u32(this + 0x10, 0x5000);
        vec![this, case.word(1)]
    })
    .run()
    .assert_same();
}

/// `BSScrapArray<PathingLocation,1024>::_Reallocate`: a new block, the used elements copied, the
/// old block given back.
#[test]
fn sm_loc_realloc_2c40() {
    Diff::new(entry!(
        0x006f_2c40,
        smoother::location_scrap_realloc_2c40(Ptr, u32, u32) -> u32
    ))
    .common()
    // The copy `00401460` and the runtime `memcpy` `00ec44d0` (crt family) go by address.
    .goes_by_address(&[0x0040_1460, 0x00ec_44d0])
    .plain(0x006f_2c40)
    .inputs(&[
        Input::Word,
        Input::Of(&[0x2000, 0x3000]),
        Input::Of(&[0, 2, 5]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x00aa_54a0, |e, a| ret(e.mem.alloc(a[1].max(1))));
        e.register(0x00aa_5610, |_, _| Ret::default());
        e.mem.set_u32(0x010a_2720, 4);
        e.map(0x2000, 0x1000);
        e.map(0x3000, 0x1000);
        for i in 0..0x100 {
            e.mem.set_u32(0x2000 + 4 * i, 0x2828_0000 + i);
            e.mem.set_u32(0x3000 + 4 * i, 0x2929_0000 + i);
        }
        let this = e.mem.alloc(0x14);
        e.mem.set_u32(this + 0x10, 0x5000);
        e.mem.set_u32(this + 8, 2);
        vec![this, case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

/// The `BSScrapArray<bool,1024>` constructor: the `BSSimpleArray` part, the vtable, the thread's
/// scrap heap at `+0x10`, then `0069b940(this, size, size)`.
#[test]
fn sm_bool_new_2ca0() {
    Diff::new(entry!(
        0x006f_2ca0,
        smoother::bool_scrap_array_new_2ca0(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006f_2ca0)
    .inputs(&[Input::Word, Input::Of(&[0, 4])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x0040_1020, |_, _| ret(0x4000));
        e.register(0x00aa_42e0, |_, _| ret(0x5000));
        e.register(0x0069_b940, |_, _| Ret::default());
        vec![e.mem.alloc(0x14), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The 16-byte push: a slot from `006f31f0`, the element constructed, the 16 bytes copied.
#[test]
fn sm_avoid_push_2d20() {
    Diff::new(entry!(0x006f_2d20, smoother::avoid_push_2d20(Ptr, Ptr) -> u32))
        .common()
        .plain(0x006f_2d20)
        .inputs(&[Input::Word, Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x0043_8b90, |e, a| {
                ret(u32::from(e.mem.u32(a[0] + 8) == e.mem.u32(a[0] + 0xc)))
            });
            e.register(0x006e_6da0, |e, a| ret(e.mem.alloc(a[0].max(1))));
            e.register(0x0062_40d0, |_, _| Ret::default());
            e.map(0x2000, 0x1000);
            for i in 0..0x100 {
                e.mem.set_u32(0x2000 + 4 * i, 0x1010_0000 + i);
            }
            let item = e.mem.alloc(0x10);
            for offset in [0u32, 4, 8, 0xc] {
                e.mem.set_u32(item + offset, 0xabcd_0000 + offset);
            }
            vec![array(e, 0x2000, 2, 8), item]
        })
        .run()
        .assert_same();
}

/// `BSScrapArray<AvoidNode,1024>`'s constructor: the `BSSimpleArray` part, the vtable, the
/// thread's scrap heap, then `006f3320(this, 0, 0)`.
#[test]
fn sm_avoid_scrap_new_2d80() {
    Diff::new(entry!(0x006f_2d80, smoother::avoid_scrap_array_new_2d80(Ptr) -> Ptr))
        .common()
        .plain(0x006f_2d80)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x0040_1020, |_, _| ret(0x4000));
            e.register(0x00aa_42e0, |_, _| ret(0x5000));
            vec![e.mem.alloc(0x14)]
        })
        .run()
        .assert_same();
}

/// `BSScrapArray<AvoidNode,1024>`'s destructor body: the vtable, the release, then the
/// `BSSimpleArray` part's destructor body.
#[test]
fn sm_avoid_scrap_dtor_2e40() {
    Diff::new(entry!(
        0x006f_2e40,
        smoother::avoid_scrap_array_dtor_2e40(Ptr)
    ))
    .common()
    // The release `008454f0` (dispatch family) goes by address.
    .goes_by_address(&[0x0084_54f0])
    .plain(0x006f_2e40)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x14)]
    })
    .run()
    .assert_same();
}

/// `BSScrapArray<AvoidNode,1024>::_Allocate`: `count * 16` bytes from the scrap heap.
#[test]
fn sm_avoid_alloc_2ea0() {
    Diff::new(entry!(
        0x006f_2ea0,
        smoother::avoid_scrap_allocate_2ea0(Ptr, u32) -> u32
    ))
    .common()
    .plain(0x006f_2ea0)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 5])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x00aa_54a0, |e, a| ret(e.mem.alloc(a[1])));
        e.mem.set_u32(0x010a_2720, 4);
        let this = e.mem.alloc(0x14);
        e.mem.set_u32(this + 0x10, 0x5000);
        vec![this, case.word(1)]
    })
    .run()
    .assert_same();
}

/// `BSScrapArray<AvoidNode,1024>::_Reallocate`: a new block for `count` 16-byte elements, the
/// used ones copied, the old block given back.
#[test]
fn sm_avoid_realloc_2ed0() {
    Diff::new(entry!(
        0x006f_2ed0,
        smoother::avoid_scrap_realloc_2ed0(Ptr, u32, u32) -> u32
    ))
    .common()
    // The copy `00401460` and the runtime `memcpy` `00ec44d0` (crt family) go by address.
    .goes_by_address(&[0x0040_1460, 0x00ec_44d0])
    .plain(0x006f_2ed0)
    .inputs(&[
        Input::Word,
        Input::Of(&[0x2000, 0x3000]),
        Input::Of(&[0, 2, 5]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x00aa_54a0, |e, a| ret(e.mem.alloc(a[1].max(1))));
        e.register(0x00aa_5610, |_, _| Ret::default());
        e.mem.set_u32(0x010a_2720, 4);
        e.map(0x2000, 0x1000);
        e.map(0x3000, 0x1000);
        for i in 0..0x100 {
            e.mem.set_u32(0x2000 + 4 * i, 0x1616_0000 + i);
            e.mem.set_u32(0x3000 + 4 * i, 0x1717_0000 + i);
        }
        let this = e.mem.alloc(0x14);
        e.mem.set_u32(this + 0x10, 0x5000);
        e.mem.set_u32(this + 8, 2);
        vec![this, case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

/// The `BSSimpleArray<AvoidNode,1024>` scalar deleting destructor: `006f2e00`, then the free on
/// bit 0.
#[test]
fn sm_avoid_simple_delete_3080() {
    Diff::new(entry!(
        0x006f_3080,
        smoother::avoid_simple_delete_3080(Ptr, u32) -> Ptr
    ))
    .common()
    // The release `008454f0` (dispatch family) goes by address.
    .goes_by_address(&[0x0084_54f0])
    .plain(0x006f_3080)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x14), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `BSScrapArray<AvoidNode,1024>` scalar deleting destructor: `006f2e40`, then the free on
/// bit 0.
#[test]
fn sm_avoid_scrap_delete_30b0() {
    Diff::new(entry!(
        0x006f_30b0,
        smoother::avoid_scrap_delete_30b0(Ptr, u32) -> Ptr
    ))
    .common()
    // The release `008454f0` (dispatch family) goes by address.
    .goes_by_address(&[0x0084_54f0])
    .plain(0x006f_30b0)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x14), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `BSSimpleArray<AvoidNode,1024>` constructor: the vtable, then `006f3320(this, 0, 0)`.
#[test]
fn sm_avoid_simple_new_31c0() {
    Diff::new(entry!(
        0x006f_31c0,
        smoother::avoid_simple_array_new_31c0(Ptr) -> Ptr
    ))
    .common()
    .plain(0x006f_31c0)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x14)]
    })
    .run()
    .assert_same();
}

/// `TeleportPath::TeleportPath`: both arrays constructed, the start and end points constructed.
#[test]
fn tp_new() {
    Diff::new(entry!(
        0x006f_48b0,
        teleport::teleport_path_new(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006f_48b0)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x38)]
    })
    .run()
    .assert_same();
}

/// `TeleportPath::~TeleportPath`: `Doors` destroyed, then `Spaces`.
#[test]
fn tp_dtor() {
    Diff::new(entry!(0x006f_4930, teleport::teleport_path_dtor(Ptr<_>)))
        .common()
        // The release `008454f0` (dispatch family) goes by address.
        .goes_by_address(&[0x0084_54f0])
        .plain(0x006f_4930)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0x38)]
        })
        .run()
        .assert_same();
}

/// `TeleportPath::Clear`: `008454f0(array, 1)` on `Spaces`, then on `Doors`.
#[test]
fn tp_clear() {
    Diff::new(entry!(0x006f_4990, teleport::teleport_path_clear(Ptr<_>)))
        .common()
        // The release `008454f0` (dispatch family) goes by address.
        .goes_by_address(&[0x0084_54f0])
        .plain(0x006f_4990)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0x38)]
        })
        .run()
        .assert_same();
}

/// `TeleportPath::ComputeLength`: -1.0 without spaces, the start-end distance without doors,
/// otherwise the sum over the doors.
#[test]
fn tp_length() {
    Diff::new(entry!(
        0x006f_49c0,
        teleport::teleport_path_compute_length(Ptr<_>) -> f64
    ))
    .common()
    .plain(0x006f_49c0)
    .inputs(&[Input::Word, Input::Of(&[0, 1]), Input::Of(&[0, 2])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x0076_b610, |e, a| ret(u32::from(e.mem.u32(a[0] + 8) == 0)));
        e.register(0x006a_1420, |e, a| ret(e.mem.u32(a[0] + 4)));
        e.register(0x006c_edb0, |e, a| {
            ret(e
                .mem
                .u32(a[0] + 4)
                .wrapping_add(e.mem.u32(a[0] + 8).wrapping_sub(1).wrapping_mul(0x10)))
        });
        e.register(0x00ff_2100, |_, _| ret(0x7000));
        e.mem.set_u32(0x0101_2054, (-1.0f32).to_bits());
        e.map(0x2000, 0x1000);
        e.map(0x7000, 0x1000);
        // Two door references, each with a vtable whose slot +0x1f4 is `00ff2100`.
        let door_vt = e.mem.alloc(0x200);
        e.mem.set_u32(door_vt + 0x1f4, 0x00ff_2100);
        let door0 = e.mem.alloc(0x10);
        e.mem.set_u32(door0, door_vt);
        let door1 = e.mem.alloc(0x10);
        e.mem.set_u32(door1, door_vt);
        e.mem.set_u32(0x2000, door0);
        e.mem.set_u32(0x2000 + 0x10, door1);
        let this = e.mem.alloc(0x38);
        e.mem.set_u32(this + 8, case.word(1));
        e.mem.set_u32(this + 0x14, 0x2000);
        e.mem.set_u32(this + 0x18, case.word(2));
        e.mem.set_u32(this + 0x1c, 8);
        vec![this]
    })
    .run()
    .assert_same();
}

/// The `BSSimpleArray<ParentSpaceNode,1024>` constructor: the vtable, then `006b3f40(this, 0, 0)`.
#[test]
fn tp_spaces_new() {
    Diff::new(entry!(
        0x006f_4b10,
        teleport::spaces_array_new(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006f_4b10)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x10)]
    })
    .run()
    .assert_same();
}

/// The `BSSimpleArray<ParentSpaceNode,1024>` destructor: the vtable, then `008454f0(this, 1)`.
#[test]
fn tp_spaces_dtor() {
    Diff::new(entry!(0x006f_4b40, teleport::spaces_array_dtor(Ptr<_>)))
        .common()
        // The release `008454f0` (dispatch family) goes by address.
        .goes_by_address(&[0x0084_54f0])
        .plain(0x006f_4b40)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0x10)]
        })
        .run()
        .assert_same();
}

/// The `BSSimpleArray<TeleportLink,1024>` constructor: the vtable, then `006f4c40(this, 0, 0)`.
#[test]
fn tp_doors_new() {
    Diff::new(entry!(
        0x006f_4b60,
        teleport::doors_array_new(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x006f_4b60)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![e.mem.alloc(0x10)]
    })
    .run()
    .assert_same();
}

/// The `BSSimpleArray<TeleportLink,1024>` destructor: the vtable, then `008454f0(this, 1)`.
#[test]
fn tp_doors_dtor() {
    Diff::new(entry!(0x006f_4b90, teleport::doors_array_dtor(Ptr<_>)))
        .common()
        // The release `008454f0` (dispatch family) goes by address.
        .goes_by_address(&[0x0084_54f0])
        .plain(0x006f_4b90)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(0x10)]
        })
        .run()
        .assert_same();
}

/// The `TeleportLink` array's allocation (vtable slot +4): `operator new(count * 0x10)`.
#[test]
fn tp_doors_alloc() {
    Diff::new(entry!(0x006f_4bb0, teleport::doors_allocate_4bb0(Ptr, u32) -> Ptr))
        .common()
        .plain(0x006f_4bb0)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 5])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x0040_1000, |e, a| ret(e.mem.alloc(a[0])));
            vec![e.mem.alloc(0x10), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The `BSSimpleArray<ParentSpaceNode,1024>` scalar deleting destructor: `006f4b40`, then the
/// free on bit 0.
#[test]
fn tp_spaces_delete() {
    Diff::new(entry!(
        0x006f_4be0,
        teleport::spaces_delete_4be0(Ptr<_>, u32) -> Ptr<_>
    ))
    .common()
    // The release `008454f0` (dispatch family) goes by address.
    .goes_by_address(&[0x0084_54f0])
    .plain(0x006f_4be0)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x10), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `BSSimpleArray<TeleportLink,1024>` scalar deleting destructor: `006f4b90`, then the free
/// on bit 0.
#[test]
fn tp_doors_delete() {
    Diff::new(entry!(
        0x006f_4c10,
        teleport::doors_delete_4c10(Ptr<_>, u32) -> Ptr<_>
    ))
    .common()
    // The release `008454f0` (dispatch family) goes by address.
    .goes_by_address(&[0x0084_54f0])
    .plain(0x006f_4c10)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x10), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `TeleportLink` array's initialization: clear, reserve `max(capacity, count)` through
/// slot +4, construct `count` (`006dbcf0`), set the size.
#[test]
fn tp_doors_init() {
    Diff::new(entry!(0x006f_4c40, teleport::doors_init(Ptr<_>, u32, u32)))
        .common()
        .plain(0x006f_4c40)
        .inputs(&[Input::Word, Input::Of(&[0, 4, 8]), Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x006d_bcf0, |_, _| Ret::default());
            vec![array(e, 0, 0, 0), case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// The folded `CopyTo` body: `0069cfe0(target, this + 0xB4)`.
#[test]
fn tp_copy_to() {
    Diff::new(entry!(0x009d_9ee0, teleport::copy_to_9d9ee0(Ptr, Ptr)))
        .common()
        .plain(0x009d_9ee0)
        .inputs(&[Input::Word, Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x0069_cfe0, |_, _| Ret::default());
            vec![e.mem.alloc(0xc0), e.mem.alloc(0x10)]
        })
        .run()
        .assert_same();
}
/// The `BSSimpleArray<PathEdge*,1024>` scalar deleting destructor: `006f25b0`, then the free on
/// bit 0 of the flags.
#[test]
fn sm_path_edge_simple_delete_2f30() {
    Diff::new(entry!(
        0x006f_2f30,
        smoother::path_edge_simple_delete_2f30(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006f_2f30)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006f_25b0, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x14), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `BSScrapArray<PathEdge*,1024>` scalar deleting destructor: `006f25d0`, then the free on
/// bit 0.
#[test]
fn sm_path_edge_scrap_delete_2f60() {
    Diff::new(entry!(
        0x006f_2f60,
        smoother::path_edge_scrap_delete_2f60(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006f_2f60)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006f_25d0, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x14), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `BSSimpleArray<UniqueVert*,1024>` scalar deleting destructor: `006f26d0`, then the free
/// on bit 0.
#[test]
fn sm_unique_vert_simple_delete_2f90() {
    Diff::new(entry!(
        0x006f_2f90,
        smoother::unique_vert_simple_delete_2f90(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006f_2f90)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006f_26d0, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x14), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `BSScrapArray<UniqueVert*,1024>` scalar deleting destructor: `006f26f0`, then the free
/// on bit 0.
#[test]
fn sm_unique_vert_scrap_delete_2fc0() {
    Diff::new(entry!(
        0x006f_2fc0,
        smoother::unique_vert_scrap_delete_2fc0(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006f_2fc0)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006f_26f0, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x14), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `BSSimpleArray<BoundsEdge*,1024>` scalar deleting destructor: `006f27f0`, then the free
/// on bit 0.
#[test]
fn sm_bounds_edge_simple_delete_2ff0() {
    Diff::new(entry!(
        0x006f_2ff0,
        smoother::bounds_edge_simple_delete_2ff0(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006f_2ff0)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006f_27f0, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x14), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `BSScrapArray<BoundsEdge*,1024>` scalar deleting destructor: `006f2810`, then the free
/// on bit 0.
#[test]
fn sm_bounds_edge_scrap_delete_3020() {
    Diff::new(entry!(
        0x006f_3020,
        smoother::bounds_edge_scrap_delete_3020(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006f_3020)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006f_2810, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x14), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `BSScrapArray<PathingLocation,1024>` scalar deleting destructor: `006f2bb0`, then the
/// free on bit 0.
#[test]
fn sm_location_scrap_delete_3050() {
    Diff::new(entry!(
        0x006f_3050,
        smoother::location_scrap_delete_3050(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006f_3050)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006f_2bb0, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x14), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `BSScrapArray<NavMeshSearchNode,1024>` constructor: base, vtable, the heap at `+0x10`
/// (`heap`, or the thread's when null), then `009a3d00(base, reserve, size)`.
#[test]
fn ns_node_scrap_new() {
    Diff::new(entry!(
        0x006a_d1b0,
        navsearch::node_scrap_array_new(Ptr, u32, u32, u32) -> Ptr
    ))
    .common()
    .plain(0x006a_d1b0)
    .inputs(&[
        Input::Word,
        Input::Of(&[0, 4, 8]),
        Input::Of(&[0, 2]),
        Input::Of(&[0, 0x7700]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006a_bf60, |_, _| Ret::default());
        e.register(0x009a_3d00, |_, _| Ret::default());
        e.register(0x0040_1020, |_, _| ret(0x4400));
        e.register(0x00aa_42e0, |_, _| ret(0x4401));
        vec![e.mem.alloc(0x14), case.word(1), case.word(2), case.word(3)]
    })
    .run()
    .assert_same();
}

/// The `BSScrapArray<NavMeshSearchLink,1024>` constructor: as the node one with base `006abf90`,
/// vtable `0106b8b4` and set-up `006b3f40`.
#[test]
fn ns_link_scrap_new() {
    Diff::new(entry!(
        0x006a_d250,
        navsearch::link_scrap_array_new(Ptr, u32, u32, u32) -> Ptr
    ))
    .common()
    .plain(0x006a_d250)
    .inputs(&[
        Input::Word,
        Input::Of(&[0, 4, 8]),
        Input::Of(&[0]),
        Input::Of(&[0, 0x7700]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006a_bf90, |_, _| Ret::default());
        e.register(0x0040_1020, |_, _| ret(0x4400));
        e.register(0x00aa_42e0, |_, _| ret(0x4401));
        // The constructor overwrites the vtable with `0106b8b4`; the set-up's slot +4 vcall
        // then reads there.
        e.mem.set_u32(0x0106_b8b4 + 4, VT_FN + 4);
        vec![array(e, 0, 0, 0), case.word(1), case.word(2), case.word(3)]
    })
    .run()
    .assert_same();
}

/// The side-field packer: clears the side's 6 bits at `+0xc`, stores the count (at most 15) and,
/// above 1, the two flag nibbles.
#[test]
fn ns_side_field() {
    Diff::new(entry!(
        0x006a_d2f0,
        navsearch::side_field_pack(Ptr, u16, u16, u8, u8)
    ))
    .common()
    .plain(0x006a_d2f0)
    .inputs(&[
        Input::Word,
        Input::Of(&[0, 1, 2, 3]),
        Input::Of(&[0, 1, 3, 20]),
        Input::Of(&[0, 1]),
        Input::Of(&[0, 1]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        let this = e.mem.alloc(0x10);
        e.mem.set_u32(this + 0xc, 0xffff_ffff);
        vec![this, case.word(1), case.word(2), case.word(3), case.word(4)]
    })
    .run()
    .assert_same();
}

/// The quantizer: `value` times the scale, rounded down/up or to nearest (fraction 0.25),
/// capped at 15.
#[test]
fn ns_quantize() {
    Diff::new(entry!(
        0x006a_d3b0,
        navsearch::quantize_scaled(f32, bool, bool) -> u32
    ))
    .common()
    .plain(0x006a_d3b0)
    .inputs(&[
        Input::Of(&[0x3f86_6666, 0x3f99_999a, 0x4220_0000, 0xc040_0000]),
        Input::Of(&[0, 1]),
        Input::Of(&[0, 1]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        e.map(0x011d_7000, 0x1000);
        e.mem.set_f32(0x011d_7054, 2.0);
        e.mem.set_f64(0x0102_90b0, 0.25);
        e.register(0x0040_6cc0, |_, a| Ret {
            st0: f64::from(f32::from_bits(a[0])).floor(),
            ..Ret::default()
        });
        e.register(0x004e_4430, |_, a| Ret {
            st0: f64::from(f32::from_bits(a[0])).ceil(),
            ..Ret::default()
        });
        vec![case.word(0), case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

/// The `PathSmootherPOVSearch` constructor: base, vtable, the members, the fields cleared.
#[test]
fn ns_pov_search_new() {
    Diff::new(entry!(0x006a_d4c0, navsearch::pov_search_new(Ptr) -> Ptr))
        .common()
        .plain(0x006a_d4c0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            for body in [
                0x006b_31c0u32,
                0x006b_3570,
                0x006b_35c0,
                0x006b_3610,
                0x006b_36e0,
            ] {
                e.register(body, |_, _| Ret::default());
            }
            e.map(0x011f_4000, 0x1000);
            for word in 0..3 {
                e.mem.set_u32(0x011f_426c + 4 * word, 0x5a5a_0000 + word);
            }
            vec![e.mem.alloc(0x2110)]
        })
        .run()
        .assert_same();
}

/// The 2D point scaler: each coordinate `FLD`, `FMUL`, `FSTP` (a signalling NaN stored quiet).
#[test]
fn ns_scale_point() {
    Diff::new(entry!(0x006a_d180, navsearch::scale_point_2d(Ptr, f32) -> Ptr))
        .common()
        .plain(0x006a_d180)
        .inputs(&[Input::Word, Input::Of(&[0x4000_0000, 0x3f80_0000])])
        .setup(|e, case| {
            stand_ins(e);
            let this = e.mem.alloc(0xc);
            e.mem.set_u32(this, 0x3fc0_0000);
            e.mem.set_u32(this + 4, 0x7f80_0001);
            vec![this, case.word(1)]
        })
        .run()
        .assert_same();
}

// ---- Marked-index byte map (run_006df200) ----

/// The `run_006df200` object environment: the object at `this` (byte at `+0`, byte array at
/// `+4` with storage at `+8` and count at `+0xc`, words at `+0x14` and `+0x18`), an index array
/// (16-bit indices, storage at `+4`, count at `+8`), a byte map and the `other` object (the
/// index 5 at `+0x24`). `flag` answers `0076b610`, `fills` sets the navmesh `0069ad00` resolves,
/// `with_indices` makes `006911f0` answer the index array, `zero_map` makes `006e1610` answer 0.
fn ms_case(
    e: &mut Engine,
    bytes: &[u8],
    indices: &[u16],
    flag: bool,
    fills: bool,
    with_indices: bool,
    zero_map: bool,
) -> (u32, u32, u32) {
    let this = e.mem.alloc(0x1c);
    let storage = e.mem.alloc(0x40);
    for (i, b) in bytes.iter().enumerate() {
        e.mem.set_u8(storage + i as u32, *b);
    }
    e.mem.set_u32(this + 8, storage);
    e.mem.set_u32(this + 0xc, bytes.len() as u32);
    let source = e.mem.alloc(0x58);
    e.mem.set_u32(source, 0x5151);
    // The info's navmesh at `+0x54`: `0069ad00` (`navmesh::resolve`) fills the local with it.
    e.mem.set_u32(source + 0x54, if fills { 0x4242 } else { 0 });
    e.mem.set_u32(this + 0x14, source);
    e.mem.set_u32(this + 0x18, 0x1818);
    let index_array = e.mem.alloc(0xc);
    let index_storage = e.mem.alloc(0x40);
    for (i, at) in indices.iter().enumerate() {
        e.mem.set_u16(index_storage + 2 * i as u32, *at);
    }
    e.mem.set_u32(index_array + 4, index_storage);
    e.mem.set_u32(index_array + 8, indices.len() as u32);
    let map = e.mem.alloc(0x100);
    let other = e.mem.alloc(0x28);
    e.mem.set_u32(other, 0x0707);
    e.mem.set_u16(other + 0x24, 5);
    e.register_double(0x006e_1610, move |_, _| {
        (if zero_map { 0 } else { map }).into_ret()
    });
    // The local's construction and destruction (`0042fb00` / `0042fa40`, extra-data family),
    // and the fill (`0069ad00`, `navmesh::resolve`: `0068f320` refuses, `00690890` holds the
    // info's navmesh into the local through `00464ff0` and `0042f4c0`).
    e.register_double(0x0042_fb00, |e, a| {
        e.mem.set_u32(a[0], 0);
        ret(a[0])
    });
    e.register(0x0042_fa40, |_, _| Ret::default());
    e.register(0x0068_f320, |_, _| ret(0));
    e.register_double(0x0046_4ff0, |e, a| {
        e.mem.set_u32(a[0], a[1]);
        ret(a[0])
    });
    e.register_double(0x0042_f4c0, |e, a| {
        let word = e.mem.u32(a[1]);
        e.mem.set_u32(a[0], word);
        ret(a[0])
    });
    e.register_double(0x0069_11f0, move |_, _| {
        (if with_indices { index_array } else { 0 }).into_ret()
    });
    e.register_double(0x0076_b610, move |_, _| u32::from(flag).into_ret());
    e.register(0x0042_f5a0, |_, a| a[0].min(a[1]).into_ret());
    e.register(0x006a_62f0, |e, a| (e.mem.u32(a[0] + 4) + a[1]).into_ret());
    // `0069dec0` (`search::list_element`) runs native and calls `005eeda0` for the slot.
    e.register(0x005e_eda0, |e, a| {
        (e.mem.u32(a[0] + 4) + 2 * a[1]).into_ret()
    });
    e.register_double(0x006e_10c0, |e, a| {
        e.mem.set_u32(a[0] + 8, a[1]);
        Ret::default()
    });
    (this, other, map)
}

/// The initializer: the byte at `+0` cleared, the two words to `+0x14` and `+0x18`.
#[test]
fn ms_init() {
    Diff::new(entry!(0x006d_f200, mark_set::mark_set_init(Ptr, u32, u32)))
        .common()
        .plain(0x006d_f200)
        .inputs(&[
            Input::Word,
            Input::Of(&[0x1111, 0x2222]),
            Input::Of(&[0x3333, 0x4444]),
        ])
        .setup(|e, case| {
            stand_ins(e);
            let this = e.mem.alloc(0x1c);
            e.mem.set_u32(this, 0xffff_ffff);
            vec![this, case.word(1), case.word(2)]
        })
        .run()
        .assert_same();
}

/// Writing the object's bytes into the other's byte map: unflagged copies the bytes for the
/// smaller count, flagged with the byte at `+0` set writes 3 at every index, flagged with it
/// clear clears the 0x7F bytes; false without the map, the fill or the index array.
#[test]
fn ms_write() {
    Diff::new(entry!(0x006d_f230, mark_set::mark_set_write(Ptr, Ptr) -> bool))
        .common()
        // The local's and the smaller's `typed_call!`s (extra-data family) go by address.
        .goes_by_address(&[0x0042_fb00, 0x0042_fa40, 0x0042_f5a0])
        .plain(0x006d_f230)
        .inputs(&[
            Input::Of(&[0, 1]), // the 0076b610 flag
            Input::Of(&[0, 1]), // the byte at +0
            Input::Of(&[0, 1]), // 0069ad00 fills
            Input::Of(&[0, 1]), // 006911f0 has an index array
            Input::Of(&[0, 1]), // 006e1610 has no byte map
        ])
        .setup(|e, case| {
            stand_ins(e);
            let (this, other, map) = ms_case(
                e,
                &[7, 8, 0x55],
                &[10, 20, 30],
                case.word(0) != 0,
                case.word(2) != 0,
                case.word(3) != 0,
                case.word(4) != 0,
            );
            e.mem.set_u8(this, case.word(1) as u8);
            e.mem.set_u8(map + 10, 0x7f);
            e.mem.set_u8(map + 20, 0x7e);
            e.mem.set_u8(map + 30, 0x42);
            vec![this, other]
        })
        .run()
        .assert_same();
}

/// Reading the object's bytes from the other's byte map: the array at `+4` is reset and sized
/// to the index count, the byte at `+0` set, each array byte gets the map byte at its index,
/// cleared when any is 0 or below (signed) or 0x7F; when it stays set the array is reset with 1.
#[test]
fn ms_read() {
    Diff::new(entry!(0x006d_f440, mark_set::mark_set_read(Ptr, Ptr) -> bool))
        .common()
        // The resets' `typed_call!` at `008454f0` (dispatch family) and the local's and the
        // smaller's (extra-data family) go by address.
        .goes_by_address(&[0x0042_fb00, 0x0042_fa40, 0x0042_f5a0, 0x0084_54f0])
        .plain(0x006d_f440)
        .inputs(&[
            Input::Of(&[0, 1]),                      // 0069ad00 fills
            Input::Of(&[0, 1]),                      // 006911f0 has an index array
            Input::Of(&[0, 1]),                      // 006e1610 has no byte map
            Input::Of(&[1, 0x7e, 0x7f, 0x80, 0xff]), // the map byte at the second index
        ])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x0084_54f0, |_, _| Ret::default());
            let (this, other, map) = ms_case(
                e,
                &[0, 0],
                &[10, 20],
                false,
                case.word(0) != 0,
                case.word(1) != 0,
                case.word(2) != 0,
            );
            e.mem.set_u8(map + 10, 4);
            e.mem.set_u8(map + 20, case.word(3) as u8);
            vec![this, other]
        })
        .run()
        .assert_same();
}

/// The marked check: true at once when the byte at `+0` is set; else false when the counts
/// differ, else whether the array byte at the first position holding the other's index (5) is
/// above 0 (signed).
#[test]
fn ms_is_marked() {
    Diff::new(entry!(0x006d_f5f0, mark_set::mark_set_is_marked(Ptr, Ptr) -> bool))
        .common()
        // The local's `typed_call!`s (extra-data family) go by address.
        .goes_by_address(&[0x0042_fb00, 0x0042_fa40])
        .plain(0x006d_f5f0)
        .inputs(&[
            Input::Of(&[0, 1]),          // the byte at +0
            Input::Of(&[0, 1]),          // 0069ad00 fills
            Input::Of(&[0, 1, 2, 0x80]), // the array byte at position 1
        ])
        .setup(|e, case| {
            stand_ins(e);
            let (this, other, _) =
                ms_case(e, &[0, 0], &[3, 5], false, case.word(1) != 0, true, false);
            e.mem.set_u8(this, case.word(0) as u8);
            let storage = e.mem.u32(this + 8);
            e.mem.set_u8(storage + 1, case.word(2) as u8);
            vec![this, other]
        })
        .run()
        .assert_same();
}

/// The 16-bit index getter: the low half of the word at `+0x24`.
#[test]
fn ms_index() {
    Diff::new(entry!(0x006d_f760, mark_set::index_getter_f760(Ptr) -> u16))
        .common()
        .plain(0x006d_f760)
        .inputs(&[Input::Of(&[0, 1, 0x1234, 0x8000, 0xffff, 0xaaaa_0000])])
        .setup(|e, case| {
            stand_ins(e);
            let this = e.mem.alloc(0x28);
            e.mem.set_u32(this + 0x24, 0xaaaa_0000 | case.word(0));
            vec![this]
        })
        .run()
        .assert_same();
}

/// The mark setter: with the byte at `+0` set, true at once when `on`, else the byte is
/// cleared and every array byte becomes 0xFF at the other's index, 1 elsewhere; with it clear,
/// false when the counts differ, else the first matching byte becomes 1 (`on`) or 0xFF.
#[test]
fn ms_mark() {
    Diff::new(entry!(0x006d_f780, mark_set::mark_set_mark(Ptr, Ptr, u8) -> bool))
        .common()
        // The local's `typed_call!`s (extra-data family) go by address.
        .goes_by_address(&[0x0042_fb00, 0x0042_fa40])
        .plain(0x006d_f780)
        .inputs(&[
            Input::Of(&[0, 1]),        // the byte at +0
            Input::Of(&[0, 1, 0x100]), // on
            Input::Of(&[0, 1]),        // 0069ad00 fills
        ])
        .setup(|e, case| {
            stand_ins(e);
            let (this, other, _) = ms_case(
                e,
                &[9, 9, 9],
                &[5, 3, 5],
                false,
                case.word(2) != 0,
                true,
                false,
            );
            e.mem.set_u8(this, case.word(0) as u8);
            vec![this, other, case.word(1)]
        })
        .run()
        .assert_same();
}

// ---- PathBuilder (run_006c8d00) ----

/// A builder (0x34 bytes) with its request (the origin location at request+0xc, the destination
/// at request+0x34) and its solution (0x44 bytes); the request's origin getter is stood in.
fn pb_builder(e: &mut Engine) -> (u32, u32, u32) {
    stand_ins(e);
    let this = e.mem.alloc(0x34);
    let request = e.mem.alloc(0x6c);
    let solution = e.mem.alloc(0x44);
    e.mem.set_u32(this, request);
    e.mem.set_u32(this + 4, solution);
    e.register(0x0048_d150, |_, a| ret(a[0] + 0xc));
    (this, request, solution)
}

/// The builder's path environment: the stand-ins for the callees the prepare/build path reaches
/// by address, answering from the arguments: `count` the virtual-node count (`005a4320`),
/// `resolve` `006dd6f0`, `best` the navmesh info `006dd540`, `info_path` `006c94c0`, `teleport`
/// `006c9b20`, `step` `006ca0e0`. The origin and destination locations get the worldspaces
/// `from_space` and `to_space` and the cells 5 and `5 + cell_delta`.
#[allow(clippy::too_many_arguments)]
fn pb_path_case(
    e: &mut Engine,
    count: u32,
    resolve: u32,
    best: u32,
    info_path: u32,
    teleport: u32,
    step: u32,
    from_space: u32,
    to_space: u32,
    cell_delta: u32,
) -> (u32, u32, u32) {
    let (this, request, solution) = pb_builder(e);
    e.register_double(0x005a_4320, move |_, _| ret(count));
    e.register_double(0x006d_d6f0, move |_, _| ret(resolve));
    e.register_double(0x006d_d540, move |_, _| ret(best));
    e.register_double(0x006c_94c0, move |_, _| ret(info_path));
    e.register_double(0x006c_9b20, move |_, _| ret(teleport));
    e.register_double(0x006c_a0e0, move |_, _| ret(step));
    e.register(0x006d_dbe0, |_, _| Ret::default());
    e.register(0x0040_8d60, |_, _| Ret::default());
    e.register(0x006c_efa0, |_, _| Ret::default());
    e.register(0x006c_ef10, |_, _| ret(3));
    e.register(0x006e_8f40, |_, a| ret(0x9000 + a[1] * 0x30));
    e.register(0x006e_6da0, |_, a| ret(a[1]));
    e.register(0x006f_4d00, |_, _| Ret::default());
    // The origin at request+0xc, the destination at request+0x34: their worldspaces (+0x1c)
    // and cells (+0x18).
    let from = request + 0xc;
    let to = request + 0x34;
    e.mem.set_u32(from + 0x1c, from_space);
    e.mem.set_u32(to + 0x1c, to_space);
    e.mem.set_u32(from + 0x18, 5);
    e.mem.set_u32(to + 0x18, 5 + cell_delta);
    (this, request, solution)
}

/// The scalar deleting destructor: `006c7e00` on `this`, then `operator delete` when bit 0 of
/// `flags` is set.
#[test]
fn pb_delete() {
    Diff::new(entry!(
        0x006c_8d00,
        pathbuilder::builder_delete(Ptr<_>, u32) -> Ptr<_>
    ))
    .common()
    .plain(0x006c_8d00)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006c_7e00, |_, _| Ret::default());
        e.register(0x0040_1030, |_, _| Ret::default());
        vec![e.mem.alloc(0x34), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The constructor: the water filter, the two detailed-path arrays, the thread's scrap heap, the
/// request and solution stored, `bPathUpdate` cleared.
#[test]
fn pb_new() {
    Diff::new(entry!(
        0x006c_8d30,
        pathbuilder::builder_new(Ptr<_>, Ptr, Ptr<_>) -> Ptr<_>
    ))
    .common()
    // The detailed-meshes array constructor `0042f800` (extra-data family) goes by address.
    .goes_by_address(&[0x0042_f800])
    .plain(0x006c_8d30)
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x005e_0510, |_, _| Ret::default());
        e.register_double(0x0042_f800, |_, a| ret(a[0]));
        e.register(0x0040_1020, |_, _| ret(0x4400));
        e.register(0x00aa_42e0, |_, _| ret(0x4401));
        vec![e.mem.alloc(0x34), case.word(0), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The water filter constructor: the base filter, then its own vtable.
#[test]
fn pb_water_filter_new() {
    Diff::new(entry!(0x006c_8dd0, pathbuilder::water_filter_new(Ptr) -> Ptr))
        .common()
        .plain(0x006c_8dd0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(4)]
        })
        .run()
        .assert_same();
}

/// The base filter constructor: its vtable.
#[test]
fn pb_filter_new() {
    Diff::new(entry!(0x006c_8df0, pathbuilder::filter_new(Ptr) -> Ptr))
        .common()
        .plain(0x006c_8df0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            vec![e.mem.alloc(4)]
        })
        .run()
        .assert_same();
}

/// `Prepare`: clears both locations' triangle data; with no virtual nodes resolves both and
/// builds between the best infos (failing when that fails and the solution is still empty); with
/// virtual nodes only resolves; then `006ca0e0(this, 0, 0)` decides.
#[test]
fn pb_prepare() {
    Diff::new(entry!(0x006c_8e10, pathbuilder::prepare(Ptr<_>) -> bool))
        .common()
        .plain(0x006c_8e10)
        .inputs(&[
            Input::Of(&[0, 3]),    // the virtual-node count
            Input::Of(&[0, 0x77]), // the best navmesh info
            Input::Of(&[1, 0]),    // 006c94c0 builds the info path
            Input::Of(&[1, 0]),    // 006c9b20 builds the teleport door path
            Input::Of(&[1, 0]),    // 006ca0e0's answer
            Input::Of(&[0, 9]),    // the origin's worldspace
            Input::Of(&[0, 9]),    // the destination's worldspace
            Input::Of(&[0, 1]),    // the destination's cell differs
        ])
        .setup(|e, case| {
            let (this, _, _) = pb_path_case(
                e,
                case.word(0),
                1,
                case.word(1),
                case.word(2),
                case.word(3),
                case.word(4),
                case.word(5),
                case.word(6),
                case.word(7),
            );
            vec![this]
        })
        .run()
        .assert_same();
}

/// The path build between two navmesh infos: null or equal infos, the info path, else the
/// same-worldspace/cell check, then the teleport door path.
#[test]
fn pb_build() {
    Diff::new(entry!(
        0x006c_8f50,
        pathbuilder::build_between_infos(Ptr<_>, u32, u32) -> bool
    ))
    .common()
    .plain(0x006c_8f50)
    .inputs(&[
        Input::Of(&[0, 7]),    // from info
        Input::Of(&[0, 7]),    // to info
        Input::Of(&[1, 0]),    // 006c94c0 builds the info path
        Input::Of(&[1, 0]),    // 006c9b20 builds the teleport door path
        Input::Of(&[0, 9]),    // the origin's worldspace
        Input::Of(&[0, 9]),    // the destination's worldspace
        Input::Of(&[0, 0x88]), // the best navmesh info both ends have
        Input::Of(&[0, 1]),    // the destination's cell differs
    ])
    .setup(|e, case| {
        let (this, _, _) = pb_path_case(
            e,
            0,
            1,
            case.word(6),
            case.word(2),
            case.word(3),
            1,
            case.word(4),
            case.word(5),
            case.word(7),
        );
        vec![this, case.word(0), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The virtual-node add: reserve a slot, take its address, place the 0x30-byte node there and
/// construct it unless placement failed.
#[test]
fn pb_add_node() {
    Diff::new(entry!(
        0x006c_90d0,
        pathbuilder::add_virtual_node(Ptr<_>, Ptr) -> u32
    ))
    .common()
    .plain(0x006c_90d0)
    .inputs(&[Input::Word, Input::Of(&[3, 0]), Input::Of(&[0, 1])])
    .setup(|e, case| {
        stand_ins(e);
        let place = case.word(2) != 0;
        let slot = case.word(1);
        e.register_double(0x006c_ef10, move |_, _| ret(slot));
        e.register(0x006e_8f40, |_, a| ret(0x9000 + a[1] * 0x30));
        e.register_double(
            0x006e_6da0,
            move |_, a| {
                if place {
                    ret(a[1])
                } else {
                    ret(0)
                }
            },
        );
        e.register(0x006f_4d00, |_, _| Ret::default());
        vec![e.mem.alloc(0x44), case.word(0)]
    })
    .run()
    .assert_same();
}

/// The solution update from a virtual node: the range `006c9fc0` finds, the empty-solution and
/// already-loaded cases, and the load with its location, the range, `bPathUpdate` and the checks.
#[test]
fn pb_update() {
    Diff::new(entry!(
        0x006c_9170,
        pathbuilder::update_from_node(Ptr<_>, u32, Ptr) -> i32
    ))
    .common()
    .plain(0x006c_9170)
    .inputs(&[
        Input::Of(&[1, 2]),              // the node index
        Input::Word,                     // the point
        Input::Of(&[1, 0]),              // 006c9fc0 finds the range
        Input::Of(&[0, 5]),              // the solution's node count
        Input::Of(&[0xffff_ffff, 3, 4]), // the last loaded virtual node index
        Input::Of(&[1, 0]),              // 006ca0e0's answer
        Input::Of(&[1, 0]),              // 006ca850's answer
        Input::Of(&[0, 1]),              // the solution's incomplete-path byte at +0x40
    ])
    .setup(|e, case| {
        let (this, _, solution) = pb_builder(e);
        let found = case.word(2);
        let count = case.word(3);
        let step = case.word(5);
        let check = case.word(6);
        e.register_double(0x006c_9fc0, move |e, a| {
            e.mem.set_u32(a[2], 2);
            e.mem.set_u32(a[3], 4);
            ret(found)
        });
        e.register_double(0x008b_6800, move |_, _| ret(count));
        e.register_double(0x006c_a0e0, move |_, _| ret(step));
        e.register_double(0x006c_a850, move |_, _| ret(check));
        e.register(0x0071_7e50, |_, a| ret(a[0] + 4));
        for addr in [
            0x006d_d0d0,
            0x006f_5060,
            0x004f_f7e0,
            0x006c_f000,
            0x006c_f120,
        ] {
            e.register(addr, |_, _| Ret::default());
        }
        // The virtual nodes' buffer: the element accessor `006e8f40` runs for real (the
        // translation reaches it plainly), so it needs the array's buffer at +4.
        e.mem.set_u32(solution + 0x8 + 4, 0x9000);
        e.mem.set_u32(solution + 0x1c, case.word(4));
        e.mem.set_u8(solution + 0x40, case.word(7) as u8);
        vec![this, case.word(0), case.word(1)]
    })
    .run()
    .assert_same();
}

/// `006cf000(CurrentPathingNodes, size - 1, 1)` with the size the array's word at +8.
#[test]
fn pb_remove_last() {
    Diff::new(entry!(
        0x006c_9350,
        pathbuilder::remove_last_current_node(Ptr<_>)
    ))
    .common()
    .plain(0x006c_9350)
    .inputs(&[Input::Of(&[0, 6])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006c_f000, |_, _| Ret::default());
        let solution = e.mem.alloc(0x44);
        e.mem.set_u32(solution + 0x20 + 8, case.word(0));
        vec![solution]
    })
    .run()
    .assert_same();
}

/// `006cf000(CurrentPathingNodes, index, 1)`.
#[test]
fn pb_remove_at() {
    Diff::new(entry!(
        0x006c_9380,
        pathbuilder::remove_current_node_at(Ptr<_>, u32)
    ))
    .common()
    .plain(0x006c_9380)
    .inputs(&[Input::Word])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x006c_f000, |_, _| Ret::default());
        vec![e.mem.alloc(0x44), case.word(0)]
    })
    .run()
    .assert_same();
}

/// `006cf120(CurrentPathingNodes, 1)`, then both loaded indices become -1.
#[test]
fn pb_clear_range() {
    Diff::new(entry!(0x006c_93a0, pathbuilder::clear_loaded_range(Ptr<_>)))
        .common()
        .plain(0x006c_93a0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x006c_f120, |_, _| Ret::default());
            let solution = e.mem.alloc(0x44);
            e.mem.set_u32(solution + 0x18, 7);
            e.mem.set_u32(solution + 0x1c, 9);
            vec![solution]
        })
        .run()
        .assert_same();
}

/// The builder's reset: clears the solution's loaded range and returns 1.
#[test]
fn pb_reset_loaded() {
    Diff::new(entry!(
        0x006c_93d0,
        pathbuilder::reset_loaded_range(Ptr<_>) -> u32
    ))
    .common()
    .plain(0x006c_93d0)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        let (this, _, _) = pb_builder(e);
        e.register(0x006c_f120, |_, _| Ret::default());
        vec![this]
    })
    .run()
    .assert_same();
}

/// The node reset: the range `006c9fc0` finds, the triangle data cleared on every virtual node,
/// `006f5020` on the nodes of the range, then `006ca0e0(this, 0, index)`.
#[test]
fn pb_reset_nodes() {
    Diff::new(entry!(
        0x006c_93f0,
        pathbuilder::reset_nodes(Ptr<_>, u32) -> i32
    ))
    .common()
    .plain(0x006c_93f0)
    .inputs(&[
        Input::Of(&[1]),    // the node index
        Input::Of(&[1, 0]), // 006c9fc0 finds the range
        Input::Of(&[0, 3]), // the solution's virtual-node count
        Input::Of(&[2, 0]), // the first of the range
        Input::Of(&[4, 1]), // the last of the range
        Input::Of(&[1, 0]), // 006ca0e0's answer
    ])
    .setup(|e, case| {
        let (this, _, solution) = pb_builder(e);
        let found = case.word(1);
        let count = case.word(2);
        let first = case.word(3);
        let last = case.word(4);
        let step = case.word(5);
        e.register_double(0x006c_9fc0, move |e, a| {
            e.mem.set_u32(a[2], first);
            e.mem.set_u32(a[3], last);
            ret(found)
        });
        e.register_double(0x005a_4320, move |_, _| ret(count));
        e.register_double(0x006c_a0e0, move |_, _| ret(step));
        e.register(0x0071_7e50, |_, a| ret(a[0] + 4));
        e.register(0x006d_dbe0, |_, _| Ret::default());
        e.register(0x006f_5020, |_, _| Ret::default());
        // The virtual nodes' buffer for the real element accessor `006e8f40`.
        e.mem.set_u32(solution + 0x8 + 4, 0x9000);
        vec![this, case.word(0)]
    })
    .run()
    .assert_same();
}

/// The ray-cast `BuildPath`'s locals beside the holders': the triangle-center ones.
const RC_LOCALS: [LocalAt; 8] = [
    (0x0042_fdc0, 1, 4),
    (0x0042_fd70, 0, 4),
    (0x0046_4ff0, 0, 4),
    (0x0042_f4c0, 1, 4),
    (0x0042_fa40, 0, 4),
    (0x0042_fda0, 0, 4),
    (0x0063_c8a0, 0, 0xc),
    (0x0043_9180, 0, 0xc),
];

// ---- The ray-cast search (PathingSearchRayCast, pathingsearchraycast) ----

/// Stand-ins for the ray-cast unit's callees outside the named families, mirroring their bodies,
/// the `typed_call!`ed helpers of other families, and the exe constants the unit reads.
fn rc_ins(e: &mut Engine) {
    stand_ins(e);
    for addr in [
        0x004f_f7e0, // the location destructor
        0x0040_1030, // operator delete
        0x006d_d6f0, // the location's navmesh-info resolve
        0x004a_39f0, // the filter's mark with 0x26
        0x0059_ce80, // the filter's mark with 3
        0x0055_3380, // the aligned free
        0x004a_3f70, // the pick data's filter
        0x0050_0a20, // the pick data's cache
        0x0059_ceb0, // the pick data's collector
        0x0062_a2b0, // the pick result's reset
        0x0062_a290, // the collector's reset
        0x004a_3da0, // the cast's from
        0x004a_3eb0, // the cast's to
        0x0043_7c10, // the AABB constructor
        0x0055_33c0, // the world's lock
        0x005e_0b60, // the cache's free
        0x0072_ba80, // the edges' destroy
    ] {
        e.register(addr, |_, _| Ret::default());
    }
    // The exe's constants the unit reads.
    e.mem.set_u32(0x0101_e340, 0x4200_0000); // 32.0
    e.mem.set_u32(0x0101_6248, HALF); // 0.5
    e.mem.set_u64(0x0101_1588, 0.5f64.to_bits());
    e.mem.set_u32(0x0101_e2bc, 0x3dcc_cccd); // 0.1
    e.map(0x4000, 0x1000);
    // The thread heap behind the cache's allocation.
    e.register(0x00c8_5750, |_, _| ret(0x4000));
    e.register(0x005e_0ad0, |_, a| ret(0x9000u32.wrapping_add(a[1])));
    e.register(0x00ec_7230, memmove);
    // The Havok world's vtable slots: +0x60 the cache size, +0x68 the cache build, +0xC8 the cast.
    e.register(VT_FN + 0x60, |_, _| ret(0x40));
    e.register(VT_FN + 0x68, |_, _| Ret::default());
    e.register(VT_FN + 0xc8, |e, a| ret(u32::from(e.mem.u8(a[0] + 8))));
    // The unit's callees by address.
    e.register(0x0040_3e20, |_, a| ret(a[0] + 4));
    e.register_double(0x005c_3420, |e, a| {
        for k in 0..3u32 {
            let w = e.mem.u32(a[0] + 4 + 4 * k);
            e.mem.set_u32(a[1] + 4 * k, w);
        }
        ret(a[1])
    });
    e.register_double(0x0045_7910, |e, a| {
        let p = [e.mem.f32(a[0]), e.mem.f32(a[0] + 4), e.mem.f32(a[0] + 8)];
        let length = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        for (k, v) in p.iter().enumerate() {
            e.mem.set_f32(a[0] + 4 * k as u32, v / length);
        }
        ret_f(f64::from(length))
    });
    e.register(0x0048_d150, |_, a| ret(a[0] + 0xc));
    e.register_double(0x0054_71e0, |e, a| ret_f(f64::from(e.mem.f32(a[0] + 4))));
    e.register(0x0045_43c0, |e, a| ret(e.mem.u32(a[0])));
    e.register_double(0x006c_f1b0, |e, a| {
        let buffer = e.mem.u32(a[0] + 4);
        let size = e.mem.u32(a[0] + 8);
        let bytes = e.mem.bytes(a[1], 0x28);
        e.mem.write(buffer + 0x28 * size, &bytes);
        e.mem.set_u32(a[0] + 8, size + 1);
        ret(a[0])
    });
    e.register_double(0x006c_edd0, |e, a| {
        let buffer = e.mem.u32(a[0] + 4);
        let size = e.mem.u32(a[0] + 8);
        ret(buffer + 0x28 * (size - 1))
    });
    e.register(0x0076_b610, |e, a| ret(u32::from(e.mem.u32(a[0] + 8) == 0)));
    e.register(0x006c_edf0, |e, a| ret(e.mem.u32(a[0] + 4)));
    e.register(0x006c_ee10, |e, a| ret(e.mem.u32(a[0] + 4) + a[1] * 0x18));
    e.register_double(0x006c_b900, |e, a| {
        let bytes = e.mem.bytes(a[1], 0x18);
        e.mem.write(a[0], &bytes);
        ret(a[0])
    });
    e.register_double(0x006d_d010, |e, a| {
        for k in 0..3u32 {
            let w = e.mem.u32(a[1] + 4 * k);
            e.mem.set_u32(a[0] + 4 + 4 * k, w);
        }
        e.mem.set_u32(a[0] + 0x10, a[2]);
        e.mem.set_u16(a[0] + 0x24, a[3] as u16);
        ret(a[0])
    });
    e.register_double(0x0055_3320, |e, a| ret(e.mem.alloc(a[1])));
    e.register(0x006e_6da0, |_, a| ret(a[1]));
    e.register(0x004a_3c20, |_, a| ret(a[0]));
    let collector_vt = e.mem.alloc(0x10);
    e.mem.set_u32(collector_vt + 4, VT_FN + 8);
    e.register_double(0x0062_a220, move |e, a| {
        e.mem.set_u32(a[0], collector_vt);
        ret(a[0])
    });
    e.register(0x0054_1c80, |_, a| ret(a[0]));
    e.register(0x0062_86d0, |e, a| ret(e.mem.u32(a[0] + 0x58)));
    e.register(0x0086_9600, |e, a| ret(e.mem.u32(a[0] + 0xc) >> 1));
    // The `typed_call!`ed helpers of the families the tests do not name, by address.
    e.register_double(0x0040_4010, |_, a| {
        let (x, y) = (f32::from_bits(a[0]), f32::from_bits(a[1]));
        ret((if y < x { x } else { y }).to_bits())
    });
    e.register_double(0x0040_ebd0, |_, a| {
        let (x, y) = (f32::from_bits(a[0]), f32::from_bits(a[1]));
        ret((if y > x { x } else { y }).to_bits())
    });
    e.register_double(0x0045_bb20, |e, a| {
        let s = f32::from_bits(a[2]);
        for k in 0..3u32 {
            let v = e.mem.f32(a[0] + 4 * k) * s;
            e.mem.set_f32(a[1] + 4 * k, v);
        }
        ret(a[1])
    });
    e.register_double(0x004a_3e00, |e, a| {
        for k in 0..3u32 {
            let w = e.mem.u32(a[1] + 4 * k);
            e.mem.set_u32(a[0] + 4 * k, w);
        }
        e.mem.set_u32(a[0] + 0xc, 0);
        ret(a[0])
    });
    e.register_double(0x008c_71b0, |e, a| {
        e.mem.set_u32(a[0], a[1]);
        ret(a[0])
    });
    e.register_double(0x0084_54f0, |e, a| {
        let buffer = e.mem.u32(a[0] + 4);
        if buffer != 0 {
            let count = e.mem.u32(a[0] + 8);
            e.call(0x0072_ba80, &[a[0], buffer, count]);
            if a[1] != 0 {
                e.vcall(a[0], 8, &[buffer]);
                e.mem.set_u32(a[0] + 4, 0);
                e.mem.set_u32(a[0] + 0xc, 0);
            }
            e.mem.set_u32(a[0] + 8, 0);
        }
        Ret::default()
    });
    e.register_double(0x0042_fb00, |e, a| {
        e.mem.set_u32(a[0], 0);
        ret(a[0])
    });
    e.register_double(0x0042_fa40, |_, _| Ret::default());
    e.register_double(0x00ec_62c0, |_, a| {
        let v = f64::from_bits(u64::from(a[0]) | u64::from(a[1]) << 32);
        Ret {
            eax: engine_core::x87::fistp_chop(v) as u32,
            ..Ret::default()
        }
    });
}

/// A cell whose Havok world reports `hit` on a cast (the virtual +0xC8) and whose water is `water`.
fn rc_cell(e: &mut Engine, water: f32, hit: bool) -> u32 {
    let wvt = e.mem.alloc(0xd0);
    for slot in (0..0xd0u32).step_by(4) {
        e.mem.set_u32(wvt + slot, VT_FN + slot);
    }
    let world = e.mem.alloc(0x60);
    e.mem.set_u32(world, wvt);
    e.mem.set_u32(world + 0x58, world);
    e.mem.set_u8(world + 8, hit as u8);
    let cell = e.mem.alloc(8);
    e.mem.set_u32(cell, world);
    e.mem.set_f32(cell + 4, water);
    cell
}

/// The constructor: the vtable, the two locations and bounds constructed, the Havok pointers and
/// the count cleared (the cache left), `max_drop` from the `Setting` and `max_step` 32.0.
#[test]
fn rc_construct() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006e_61a0,
            raycast::construct(
                Ptr<raycast::PathingSearchRayCast>,
            ) -> Ptr<raycast::PathingSearchRayCast>
        ))
        .common()
        .by(base)
        .plain(0x006e_61a0)
        .inputs(&[Input::Word])
        .setup(|e, case| {
            rc_ins(e);
            e.map(0x011c_f000, 0x1000);
            e.mem.set_u32(0x011c_ff98, case.word(0));
            let this = e.mem.alloc(0x94);
            for off in [0x78u32, 0x7c, 0x80, 0x84, 0x88, 0x8c, 0x90] {
                e.mem.set_u32(this + off, 0x99);
            }
            vec![this]
        })
        .run()
        .assert_same();
    }
}

/// The scalar deleting destructor: the destructor, then `operator delete` with bit 0 of `flags`.
#[test]
fn rc_scalar_delete() {
    Diff::new(entry!(
        0x006e_6280,
        raycast::scalar_delete(
            Ptr<raycast::PathingSearchRayCast>,
            u32,
        ) -> Ptr<raycast::PathingSearchRayCast>
    ))
    .common()
    .plain(0x006e_6280)
    .inputs(&[Input::Word, Input::Flag])
    .setup(|e, case| {
        rc_ins(e);
        let this = e.mem.alloc(0x94);
        e.mem.set_u32(this + 4, 0x77);
        e.mem.set_u32(this + 0x2c, 0x88);
        vec![this, case.word(1)]
    })
    .run()
    .assert_same();
}

/// The destructor: the vtable, the goal then the start location destroyed.
#[test]
fn rc_destruct() {
    Diff::new(entry!(
        0x006e_62b0,
        raycast::destruct(Ptr<raycast::PathingSearchRayCast>)
    ))
    .common()
    .plain(0x006e_62b0)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        rc_ins(e);
        let this = e.mem.alloc(0x94);
        e.mem.set_u32(this + 4, 0x77);
        e.mem.set_u32(this + 0x2c, 0x88);
        vec![this]
    })
    .run()
    .assert_same();
}

/// `BuildPath`: the type and the actor radius taken, the goal copied and the bounds set from the
/// edges for `RCRT_START`/`RCRT_GOAL`; the casts between the goal and the first edge, the hit
/// adding the goal and a point near the edge as the nodes, the miss removing the edge; the no-mesh
/// case with its bounds square and the under-water single cast or the stepped casts.
#[test]
fn rc_build_path() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006e_6320,
            raycast::build_path(
                Ptr<raycast::PathingSearchRayCast>,
                Ptr<raycast::RayCastPathRequest>,
                Ptr<raycast::RayCastPath>,
            ) -> u32
        ))
        .common()
        .by(base)
        // The min/max, scale, Havok vector, filter store, array clear, holder, ftol: by address.
        .goes_by_address(&[
            0x0040_4010,
            0x0040_ebd0,
            0x0045_bb20,
            0x004a_3e00,
            0x008c_71b0,
            0x0084_54f0,
            0x0042_fb00,
            0x0042_fa40,
            0x00ec_62c0,
        ])
        .plain(0x006e_6320)
        .inputs(&[
            Input::Of(&[0, 1, 2, 3]),                               // the request's type
            Input::Of(&[0, 1]),                                     // a cast hits
            Input::Of(&[0, 0xc248_0000, 0x4248_0000]),              // the water height
            Input::Of(&[0, 0x4200_0000, 0x4280_0000, 0x7fc0_0000]), // the hit point's z offset
            Input::Of(&[0, 1, 2]),                                  // the edge count
            Input::Of(&[0x4120_0000, 0x4248_0000]),                 // the request's radius
            Input::Of(&[0, 1]),                                     // the origin has a cell
            Input::Of(&[0, 1]), // the edge's info resolves a mesh
        ])
        .max_cases(128)
        .setup(|e, case| {
            let w = world(e);
            rc_ins(e);
            let cell = if case.word(6) == 1 {
                rc_cell(e, f32::from_bits(case.word(2)), case.word(1) == 1)
            } else {
                0
            };
            let initial = e.mem.alloc(0xb0);
            e.mem.set_f32(initial + 0x68, f32::from_bits(case.word(5)));
            e.mem.set_u32(initial + 0xc + 0x18, cell);
            let request = e.mem.alloc(0x68);
            e.mem.set_u32(request, case.word(0));
            e.mem.set_u32(request + 4, initial);
            point_at(e, request + 0x08 + 4, [0, 0, 0x4120_0000]);
            e.mem.set_u32(request + 0x08 + 0x18, cell);
            point_at(
                e,
                request + 0x30 + 4,
                [0x41f0_0000, 0x4220_0000, 0x4140_0000],
            );
            e.mem.set_u32(request + 0x30 + 0x18, cell);
            let n = case.word(4);
            // The edge's info always resolves, or not when its navmesh is null.
            e.mem
                .set_u32(w.info + 0x54, if case.word(7) == 1 { w.mesh } else { 0 });
            let ebuf = e.mem.alloc(0x30);
            for i in 0..n {
                let edge = ebuf + 0x18 * i;
                e.mem.set_u32(edge, w.info);
                e.mem.set_u16(edge + 4, 1);
                point_at(e, edge + 0xc, [0x42c8_0000 + 0x4248_0000 * i, 0, 0]);
            }
            let vt = vtable(e);
            e.mem.set_u32(request + 0x58, vt);
            e.mem.set_u32(request + 0x58 + 4, ebuf);
            e.mem.set_u32(request + 0x58 + 8, n);
            e.mem.set_u32(request + 0x58 + 0xc, 2);
            let hit = case.word(1) == 1;
            let dz = f32::from_bits(case.word(3));
            e.register_double(0x006e_6f90, move |e, a| {
                let bytes = e.mem.bytes(a[2], 0xc);
                e.mem.write(a[3], &bytes);
                e.mem.set_f32(a[3] + 8, e.mem.f32(a[3] + 8) + dz);
                ret(u32::from(hit))
            });
            let this = e.mem.alloc(0x94);
            let path = e.mem.alloc(0x18);
            e.mem.set_u32(path + 4, 0x55);
            let nodes = e.mem.alloc(0xa0);
            e.mem.set_u32(path + 8 + 4, nodes);
            e.mem.set_u32(path + 8 + 8, 0);
            vec![this, request, path]
        })
        .run()
        .assert_same();
    }
}

/// The cache built over the bounds' AABB on the request's origin cell's Havok world.
#[test]
fn rc_build_cache() {
    Diff::new(entry!(
        0x006e_6ae0,
        raycast::build_cache(Ptr<raycast::PathingSearchRayCast>)
    ))
    .common()
    .goes_by_address(&[0x004a_3e00])
    .plain(0x006e_6ae0)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        rc_ins(e);
        let this = e.mem.alloc(0x94);
        let initial = e.mem.alloc(0xb0);
        let cell = rc_cell(e, 0.0, false);
        e.mem.set_u32(initial + 0xc + 0x18, cell);
        e.mem.set_u32(this + 0x54, initial);
        point_at(e, this + 0x5c, [ONE, TWO, HALF]);
        point_at(e, this + 0x68, [TEN, TEN, TEN]);
        vec![this]
    })
    .run()
    .assert_same();
}

/// The cache freed and cleared.
#[test]
fn rc_free_cache() {
    Diff::new(entry!(
        0x006e_6bd0,
        raycast::free_cache(Ptr<raycast::PathingSearchRayCast>)
    ))
    .common()
    .plain(0x006e_6bd0)
    .inputs(&[Input::Word, Input::Of(&[0, 0xcac0])])
    .setup(|e, case| {
        rc_ins(e);
        let this = e.mem.alloc(0x94);
        e.mem.set_u32(this + 0x78, case.word(1));
        vec![this]
    })
    .run()
    .assert_same();
}

/// `InitRayCasts`: false without a cell or without its Havok world; else the filter, the cache,
/// the pick data and the collector built, true.
#[test]
fn rc_init_ray_casts() {
    Diff::new(entry!(
        0x006e_6c00,
        raycast::init_ray_casts(Ptr<raycast::PathingSearchRayCast>) -> bool
    ))
    .common()
    .goes_by_address(&[0x008c_71b0, 0x004a_3e00])
    .plain(0x006e_6c00)
    .inputs(&[
        Input::Word,
        Input::Of(&[0, 1, 2]), // the origin's cell: none, without a world, with one
        Input::Of(&[0, 1]),    // the placement returns 0
    ])
    .setup(|e, case| {
        rc_ins(e);
        let cell = match case.word(1) {
            0 => 0,
            1 => e.mem.alloc(8),
            _ => rc_cell(e, 0.0, false),
        };
        if case.word(2) == 1 {
            e.register_double(0x006e_6da0, |_, _| ret(0));
        }
        let this = e.mem.alloc(0x94);
        let initial = e.mem.alloc(0xb0);
        e.mem.set_u32(initial + 0xc + 0x18, cell);
        e.mem.set_u32(this + 0x54, initial);
        vec![this]
    })
    .run()
    .assert_same();
}

/// The ray cast data released: the cache, the collector (virtual +4 then the aligned free) and
/// the pick data.
#[test]
fn rc_release() {
    Diff::new(entry!(
        0x006e_6db0,
        raycast::release_ray_casts(Ptr<raycast::PathingSearchRayCast>)
    ))
    .common()
    .plain(0x006e_6db0)
    .inputs(&[Input::Word, Input::Flag])
    .setup(|e, case| {
        rc_ins(e);
        let this = e.mem.alloc(0x94);
        e.mem.set_u32(this + 0x78, 0xcac0);
        if case.word(1) == 1 {
            let cvt = e.mem.alloc(0x10);
            e.mem.set_u32(cvt + 4, VT_FN + 8);
            let collector = e.mem.alloc(0x70);
            e.mem.set_u32(collector, cvt);
            e.mem.set_u32(this + 0x84, collector);
            e.mem.set_u32(this + 0x80, 0x5150);
        }
        vec![this]
    })
    .run()
    .assert_same();
}

/// The stepped cast: the direction unitized, the step count its length over the actor radius
/// truncated at the thread's precision, each step cast, the last to the end, succeeding when the
/// hit point is less than 64.0 above or below the end.
#[test]
fn rc_stepped_cast() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006e_6e40,
            raycast::stepped_cast(Ptr<raycast::PathingSearchRayCast>, Ptr, Ptr) -> bool
        ))
        .common()
        .by(base)
        .goes_by_address(&[0x0045_bb20, 0x00ec_62c0])
        .plain(0x006e_6e40)
        .inputs(&[
            Input::Word,
            Input::Of(&[0, 1]), // a fixed quotient near the rounding boundary
            // The hit point's z offset: 65 puts the height difference exactly at the limit 64.
            Input::Of(&[0, 0x4200_0000, 0x4280_0000, 0x4281_0000, 0x7fc0_0000]),
            Input::Of(&[0, 1]), // a cast hits (a nonzero offset or the fixed quotient does too)
            Input::Of(&[0x4200_0000, 0x4248_0000, 0x42c8_0000]), // the actor radius
        ])
        .setup(|e, case| {
            rc_ins(e);
            let this = e.mem.alloc(0x94);
            if case.word(1) == 1 {
                // The quotient 3 - 1/16777215: 3.0 in 24 bits, below 3 in 53.
                e.mem
                    .set_u32(this + 0x74, (16777215.0f32 / 262144.0).to_bits());
                e.register_double(0x0045_7910, |_, _| {
                    ret_f(f64::from(50331644.0f32 / 262144.0))
                });
            } else {
                e.mem.set_u32(this + 0x74, case.word(4));
            }
            let dz = f32::from_bits(case.word(2));
            let hit = case.word(1) == 1 || case.word(2) != 0 || case.word(3) == 1;
            e.register_double(0x006e_6f90, move |e, a| {
                let bytes = e.mem.bytes(a[2], 0xc);
                e.mem.write(a[3], &bytes);
                e.mem.set_f32(a[3] + 8, e.mem.f32(a[3] + 8) + dz);
                ret(u32::from(hit))
            });
            let start = point(e, [0, 0, 0]);
            let end = point(e, [0x4348_0000, 0, 0x3f80_0000]);
            vec![this, start, end]
        })
        .run()
        .assert_same();
    }
}

/// The single cast: the pick result and collector reset, the cast counted, both points set, the
/// cast through the world's virtual +0xC8, succeeding on no hit.
#[test]
fn rc_single_cast() {
    Diff::new(entry!(
        0x006e_7190,
        raycast::single_cast(Ptr<raycast::PathingSearchRayCast>, Ptr, Ptr) -> bool
    ))
    .common()
    .plain(0x006e_7190)
    .inputs(&[Input::Word, Input::Flag])
    .setup(|e, case| {
        rc_ins(e);
        let this = e.mem.alloc(0x94);
        let cell = rc_cell(e, 0.0, case.word(1) == 1);
        e.mem.set_u32(this + 0x7c, e.mem.u32(cell));
        e.mem.set_u32(this + 0x80, 0x5100);
        e.mem.set_u32(this + 0x84, 0x5200);
        e.mem.set_u32(this + 0x88, 4);
        vec![this, 0x10, 0x20]
    })
    .run()
    .assert_same();
}

/// The bounds set around the edges' points and the goal: from FLT_MAX/-FLT_MAX through the
/// min/max of each component.
#[test]
fn rc_edge_bounds() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006e_7230,
            raycast::edge_bounds(Ptr<raycast::PathingSearchRayCast>, Ptr<SimpleArray>)
        ))
        .common()
        .by(base)
        .goes_by_address(&[0x0040_4010, 0x0040_ebd0])
        .plain(0x006e_7230)
        .inputs(&[
            Input::Word,
            Input::F32,
            Input::F32Swept(ONE),
            Input::F32Swept(MINUS_ONE),
            Input::Of(&[0, 1, 2]),
            Input::F32,
            Input::F32Swept(TEN),
            Input::F32Swept(TWO),
        ])
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            rc_ins(e);
            let this = e.mem.alloc(0x94);
            point_at(
                e,
                this + 0x2c + 4,
                [bits(case, 1), bits(case, 2), bits(case, 3)],
            );
            let buffer = e.mem.alloc(0x30);
            point_at(
                e,
                buffer + 0xc,
                [bits(case, 5), bits(case, 6), bits(case, 7)],
            );
            point_at(e, buffer + 0x18 + 0xc, [TEN, 0x4348_0000, 0x4348_0000]);
            let edges = array(e, buffer, case.word(4), 2);
            vec![this, edges]
        })
        .run()
        .assert_same();
    }
}

/// The edge removal: in place, or into a new buffer of the shrunk capacity when the array should
/// shrink.
#[test]
fn rc_remove_edge() {
    Diff::new(entry!(
        0x006e_7500,
        raycast::remove_edge(Ptr<SimpleArray>, u32, bool)
    ))
    .common()
    .plain(0x006e_7500)
    .inputs(&[
        Input::Word,
        Input::Of(&[0, 1, 2, 4]),
        Input::Flag,
        Input::Of(&[0x20, 0x10]),
    ])
    .setup(|e, case| {
        rc_ins(e);
        // The vtable's allocate slot makes room for 0x18-byte elements.
        e.register(VT_FN + 4, |e, a| ret(e.mem.alloc(a[1].max(1) * 0x18)));
        let buffer = e.mem.alloc(0x18 * 5);
        for i in 0..5u32 {
            e.mem.set_u32(buffer + 0x18 * i, 0x1000 + i);
        }
        let array = array(e, buffer, 5, case.word(3));
        vec![array, case.word(1), case.word(2)]
    })
    .run()
    .assert_same();
}

// ---- Unnamed cdecl geometry helpers (run_006b9790) ----

/// Two float inputs: one from the operand classes, one swept.
const P2: [Input; 2] = [Input::F32, Input::F32Swept(ONE)];

/// A 2D point of two case floats from argument `i`.
fn case_point2(e: &mut Engine, case: &Case, i: usize) -> u32 {
    let a = e.mem.alloc(8);
    e.mem.set_u32(a, bits(case, i));
    e.mem.set_u32(a + 4, bits(case, i + 1));
    a
}

/// The barycentric weights through local 2D copies of the four points: `00452dc0` builds each
/// local (the dispatch family's `point2_new`), then `006b9820` runs on them.
#[test]
fn geo_barycentric_copied() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_9790,
            geometry::barycentric_copied(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr) -> bool
        ))
        .common()
        .by(base)
        // The 2D point constructor `00452dc0` (dispatch family) goes by address.
        .goes_by_address(&[0x0045_2dc0])
        .plain(0x006b_9790)
        .inputs(&inputs(&[&P3, &P3, &P3, &P3]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x0045_2dc0, |e, a| {
                e.mem.set_u32(a[0], a[1]);
                e.mem.set_u32(a[0] + 4, a[2]);
                ret(a[0])
            });
            let out = e.mem.alloc(0xc);
            vec![
                case_point(e, case, 0),
                case_point(e, case, 3),
                case_point(e, case, 6),
                case_point(e, case, 9),
                out,
            ]
        })
        .run()
        .assert_same();
    }
}

/// The barycentric coordinates of a 2D point in a 2D triangle: three weights times `1 / d`, or
/// false on an ordered zero area.
#[test]
fn geo_barycentric_2d() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_9820,
            geometry::barycentric_2d(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_9820)
        .inputs(&inputs(&[&P2, &P2, &P2, &P2]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let out = e.mem.alloc(0xc);
            vec![
                case_point2(e, case, 0),
                case_point2(e, case, 2),
                case_point2(e, case, 4),
                case_point2(e, case, 6),
                out,
            ]
        })
        .run()
        .assert_same();
    }
}

/// The distance from a point to a line: the foot of the perpendicular, then the root of the
/// squared distance.
#[test]
fn geo_distance_to_line() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_9940,
            geometry::distance_to_line(Ptr<_>, Ptr<_>, Ptr<_>) -> f32
        ))
        .common()
        .by(base)
        .plain(0x006b_9940)
        .inputs(&inputs(&[&P3, &P3, &P3]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            vec![
                case_point(e, case, 0),
                case_point(e, case, 3),
                case_point(e, case, 6),
            ]
        })
        .run()
        .assert_same();
    }
}

/// The 2D dot product, stored to a float.
#[test]
fn geo_dot_2d() {
    for base in BY_THREAD {
        Diff::new(entry!(0x006b_99e0, geometry::dot_2d(Ptr<_>, Ptr<_>) -> f32))
            .common()
            .by(base)
            .plain(0x006b_99e0)
            .inputs(&inputs(&[&P2, &P2]))
            .max_cases(256)
            .float_sweep(FLOAT_SWEEP)
            .setup(|e, case| {
                stand_ins(e);
                vec![case_point2(e, case, 0), case_point2(e, case, 2)]
            })
            .run()
            .assert_same();
    }
}

/// Where a segment crosses a plane: -1 parallel in the plane, 0 parallel off it or outside the
/// segment, else 1 with the crossing point written.
#[test]
fn geo_segment_plane() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_9a10,
            geometry::segment_plane(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> i32
        ))
        .common()
        .by(base)
        .plain(0x006b_9a10)
        .inputs(&inputs(&[&P3, &P3, &P3, &P3]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            // The float `1e-7` at `0106c288` and the double `1.0` at `01012070`.
            e.map(0x0106_c000, 0x1000);
            e.mem.set_u32(0x0106_c288, 1e-7f32.to_bits());
            e.mem.set_u64(0x0101_2070, 1.0f64.to_bits());
            let out = e.mem.alloc(0xc);
            vec![
                case_point(e, case, 0),
                case_point(e, case, 3),
                case_point(e, case, 6),
                case_point(e, case, 9),
                out,
            ]
        })
        .run()
        .assert_same();
    }
}

/// The closest point on a segment: an endpoint or `start + ratio * (end - start)`.
#[test]
fn geo_closest_on_segment() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_9c20,
            geometry::closest_on_segment(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006b_9c20)
        .inputs(&inputs(&[&P3, &P3, &P3]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let out = e.mem.alloc(0xc);
            vec![
                out,
                case_point(e, case, 0),
                case_point(e, case, 3),
                case_point(e, case, 6),
            ]
        })
        .run()
        .assert_same();
    }
}

/// Whether two 2D segments cross: `a * b <= 0` and `c * (c + b - a) < 0`.
#[test]
fn geo_segments_cross() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_a010,
            geometry::segments_cross(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_a010)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(TEN), Input::F32Swept(0xc120_0000)],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let p1 = point(e, [0, 0, 0]);
            let p2 = case_point(e, case, 0);
            let p3 = point(e, [bits(case, 3), bits(case, 4), 0]);
            let p4 = point(e, [0xc120_0000, TEN, 0]);
            vec![p1, p2, p3, p4]
        })
        .run()
        .assert_same();
    }
}

/// The crossing test with the crossing point `p1 + t * (p2 - p1)` written to `out`.
#[test]
fn geo_crossing_at() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_a100,
            geometry::crossing_at(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_a100)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(TEN), Input::F32Swept(0xc120_0000)],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let p1 = point(e, [0, 0, 0]);
            let p2 = case_point(e, case, 0);
            let p3 = point(e, [bits(case, 3), bits(case, 4), 0]);
            let p4 = point(e, [0xc120_0000, TEN, 0]);
            let out = e.mem.alloc(0xc);
            vec![p1, p2, p3, p4, out]
        })
        .run()
        .assert_same();
    }
}

// ---- Navmesh maths (navmeshmath) ----

/// The 2D point where segment `a`-`b` meets line `c`-`d`, or the nearer end of `a`-`b`
/// (`cdecl(result, a, b, c, d)`).
#[test]
fn nm_segment_line_2d() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_a3d0,
            navmeshmath::segment_line_2d(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006b_a3d0)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(TEN), Input::F32Swept(0xc120_0000)],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let result = e.mem.alloc(8);
            let a = point(e, [0, 0, 0]);
            let b = case_point(e, case, 0);
            let c = point(e, [bits(case, 3), bits(case, 4), ONE]);
            let d = point(e, [0xc120_0000, TEN, ONE]);
            vec![result, a, b, c, d]
        })
        .run()
        .assert_same();
    }
}

/// The point where segment `a`-`b` meets line `c`-`d` in the XY plane, or the nearer end
/// (`cdecl(result, a, b, c, d)`); with `a` equal to `b`, `a`.
#[test]
fn nm_segment_line() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_a550,
            navmeshmath::segment_line(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> Ptr<_>
        ))
        .common()
        .by(base)
        .plain(0x006b_a550)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(TEN), Input::F32Swept(0xc120_0000)],
            &[Input::Flag],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let result = e.mem.alloc(0xc);
            let a = point(e, [0, 0, 0]);
            let b = if case.word(5) == 1 {
                a
            } else {
                case_point(e, case, 0)
            };
            let c = point(e, [bits(case, 3), bits(case, 4), ONE]);
            let d = point(e, [0xc120_0000, TEN, ONE]);
            vec![result, a, b, c, d]
        })
        .run()
        .assert_same();
    }
}

/// Where segment `c`-`d` meets the line through `a` and `b` (`cdecl(a, b, c, d, out)`); a null
/// `out` still answers, writing nothing.
#[test]
fn nm_line_hit_by_segment() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_a6e0,
            navmeshmath::line_hit_by_segment(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_a6e0)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(TEN), Input::F32Swept(0xc120_0000)],
            &[Input::Flag],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            // The exe's `1.0` double the translation's range test compares with.
            e.mem.set_u64(0x0101_2070, 1.0f64.to_bits());
            let a = point(e, [0, 0, 0]);
            let b = case_point(e, case, 0);
            let c = point(e, [bits(case, 3), bits(case, 4), ONE]);
            let d = point(e, [0xc120_0000, TEN, ONE]);
            let out = if case.word(5) == 1 {
                0
            } else {
                e.mem.alloc(0xc)
            };
            vec![a, b, c, d, out]
        })
        .run()
        .assert_same();
    }
}

/// Where segment `a`-`b` meets the line through `c` and `d` (`cdecl(a, b, c, d, out)`); a null
/// `out` still answers, writing nothing.
#[test]
fn nm_segment_hit_by_line() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_a7e0,
            navmeshmath::segment_hit_by_line(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_a7e0)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32Swept(TEN), Input::F32Swept(0xc120_0000)],
            &[Input::Flag],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            // The exe's `1.0` double the translation's range test compares with.
            e.mem.set_u64(0x0101_2070, 1.0f64.to_bits());
            let a = point(e, [0, 0, 0]);
            let b = case_point(e, case, 0);
            let c = point(e, [bits(case, 3), bits(case, 4), ONE]);
            let d = point(e, [0xc120_0000, TEN, ONE]);
            let out = if case.word(5) == 1 {
                0
            } else {
                e.mem.alloc(0xc)
            };
            vec![a, b, c, d, out]
        })
        .run()
        .assert_same();
    }
}

/// The two tangent points from `point` to the circle of `radius` around `center`
/// (`cdecl(center, radius, point, first, second)`); a point inside the circle leaves the outputs
/// untouched.
#[test]
fn nm_circle_tangents() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_a8c0,
            navmeshmath::circle_tangents(Ptr<_>, f32, Ptr<_>, Ptr<_>, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_a8c0)
        .inputs(&inputs(&[&P3, &[Input::F32Swept(TWO)], &P3]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let center = case_point(e, case, 0);
            let from = case_point(e, case, 4);
            let first = e.mem.alloc(0xc);
            let second = e.mem.alloc(0xc);
            vec![center, bits(case, 3), from, first, second]
        })
        .run()
        .assert_same();
    }
}

/// Whether segment `a`-`b` comes closer than `radius` to `center`
/// (`cdecl(a, b, center, radius)`).
#[test]
fn nm_segment_circle_intersection() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_a9e0,
            navmeshmath::segment_circle_intersection(Ptr<_>, Ptr<_>, Ptr<_>, f32) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_a9e0)
        .inputs(&inputs(&[&P3, &[Input::F32Swept(TWO)]]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let a = point(e, [0, 0, 0]);
            let b = point(e, [TEN, ONE, 0]);
            let center = case_point(e, case, 0);
            vec![a, b, center, bits(case, 3)]
        })
        .run()
        .assert_same();
    }
}

// ---- The 6-byte element array, the EdgeExtraInfo loaders and the grid (run_0069d0f0) ----

/// The element loop: the placement `operator new` (`006e6da0(6, element)`) on each of the `count`
/// 6-byte elements from `data`.
#[test]
fn ea_construct() {
    Diff::new(entry!(
        0x0069_d0f0,
        element_array::construct_elements(Ptr, u32, u32)
    ))
    .common()
    .plain(0x0069_d0f0)
    .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3, 7])])
    .setup(|e, case| {
        stand_ins(e);
        let this = e.mem.alloc(8);
        let data = e.mem.alloc(0x40);
        vec![this, data, case.word(1)]
    })
    .run()
    .assert_same();
}

/// The array initializer: clears buffer, size and capacity; reserves `max(reserve, size)` through
/// the vtable's allocate slot when that is not 0, setting the capacity; constructs `size`
/// elements (`0069d0f0`) when `size` is not 0, setting the size.
#[test]
fn ea_init() {
    Diff::new(entry!(
        0x0069_d140,
        element_array::init_element_array(Ptr<_>, u32, u32)
    ))
    .common()
    .plain(0x0069_d140)
    .inputs(&[Input::Of(&[0, 1, 2, 3, 5]), Input::Of(&[0, 1, 3, 4, 6])])
    .setup(|e, case| {
        stand_ins(e);
        let a = array(e, 0, 0, 0);
        vec![a, case.word(0), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The `EdgeExtraInfo` loader: `eType` from the first word of the chunk (byte-reversed in place
/// when the file has the other byte order), then the portal load at `+4` with the `TES`
/// singleton's navmesh info map.
#[test]
fn ea_load() {
    Diff::new(entry!(
        0x0069_d1d0,
        element_array::edge_extra_info_load(Ptr, Ptr, u32)
    ))
    .common()
    .plain(0x0069_d1d0)
    .inputs(&[Input::Of(&[0, 1]), Input::Of(&[2, 0x11223344, 0x0a0b0c0d])])
    .setup(|e, case| {
        stand_ins(e);
        let swaps = case.word(0) != 0;
        e.register_double(0x0040_1680, move |_, _| ret(u32::from(swaps)));
        e.register(0x0040_1080, |e, a| {
            let v = e.mem.u32(a[0]);
            e.mem.set_u32(a[0], v.swap_bytes());
            ret(0)
        });
        e.register(0x0069_dfd0, |_, _| Ret::default());
        let info = e.mem.alloc(0xc);
        e.mem.set_u32(info, 9);
        let file = e.mem.alloc(8);
        e.mem.set_u32(file, 0x5a5a_5a5a);
        let data = e.mem.alloc(0x10);
        e.mem.set_u32(data, case.word(1));
        vec![info, file, data]
    })
    .run()
    .assert_same();
}

/// The other `EdgeExtraInfo` loader: `eType` set to 0, the portal loaded from `data` itself.
#[test]
fn ea_load_old() {
    Diff::new(entry!(
        0x0069_d240,
        element_array::edge_extra_info_load_old(Ptr, Ptr, u32)
    ))
    .common()
    .plain(0x0069_d240)
    .inputs(&[Input::Of(&[0, 0x11223344, 0x7f800001])])
    .setup(|e, case| {
        stand_ins(e);
        e.register(0x0069_dfd0, |_, _| Ret::default());
        let info = e.mem.alloc(0xc);
        e.mem.set_u32(info, 9);
        let file = e.mem.alloc(8);
        let data = e.mem.alloc(0x10);
        e.mem.set_u32(data, case.word(0));
        vec![info, file, data]
    })
    .run()
    .assert_same();
}

/// The grid constructor: `side` 0, the point constructor on both bounds, the cells null, the
/// minimum x bound the `float` at `01016970` copied through the x87 (a signalling NaN quieted).
#[test]
fn ea_grid_new() {
    Diff::new(entry!(
        0x0069_d280,
        element_array::grid_new(Ptr<_>) -> Ptr<_>
    ))
    .common()
    .plain(0x0069_d280)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        e.mem.set_u32(0x0101_6970, 0x7f80_0001);
        let g = e.mem.alloc(0x28);
        e.mem.set_u32(g, 4);
        e.mem.set_u32(g + 0xc, 0x1234_5678);
        e.mem.set_u32(g + 0x24, 0x1234);
        vec![g]
    })
    .run()
    .assert_same();
}

/// The grid reset: no cells, cells with no count word (operator delete on it), cells counted
/// (their vtable's slot 0 with flags 3); then `side` 0 and the minimum x bound `FLT_MAX`.
#[test]
fn ea_grid_reset() {
    Diff::new(entry!(0x0069_d2d0, element_array::grid_reset(Ptr<_>)))
        .common()
        .plain(0x0069_d2d0)
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x0040_1030, |_, _| Ret::default());
            e.register(VT_FN, |_, _| Ret::default());
            let g = e.mem.alloc(0x28);
            e.mem.set_u32(g, 4);
            e.mem.set_u32(g + 0xc, 0);
            let block = e.mem.alloc(0x40);
            match case.word(0) {
                0 => e.mem.set_u32(g + 0x24, 0),
                1 => {
                    e.mem.set_u32(block, 0);
                    e.mem.set_u32(g + 0x24, block + 4);
                }
                _ => {
                    e.mem.set_u32(block, 2);
                    let vt = vtable(e);
                    e.mem.set_u32(block + 4, vt);
                    e.mem.set_u32(g + 0x24, block + 4);
                }
            }
            vec![g]
        })
        .run()
        .assert_same();
}

/// The cell collection: the triangles of the cell of `point` appended to the list (`00691820`),
/// the list sorted (`0069aeb0`), the indexes equal to the one before gathered in a local word
/// array and removed from the last to the first (`0069add0`).
#[test]
fn ea_collect() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_d4b0,
            element_array::grid_collect_triangles(Ptr<_>, Ptr<_>, u32, Ptr<_>)
        ))
        .common()
        // The `_ftol2` `typed_call!` (crt family) goes by address.
        .goes_by_address(&[0x00ec_62c0])
        .by(base)
        .plain(0x0069_d4b0)
        .inputs(&inputs(&[
            &[Input::F32, Input::F32Swept(0x40a0_0000)],
            &[Input::Of(&[0, 1])],
        ]))
        // Each case runs the collect loop's calls, so the sweep is narrower than most.
        .float_sweep(8)
        .setup(|e, case| {
            let w = world(e);
            // The cell list's element slot, and the sort, duplicate-index and remove doubles.
            e.register(0x005e_eda0, |e, a| {
                (e.mem.u32(a[0] + 4) + 2 * a[1]).into_ret()
            });
            e.register(0x0069_aeb0, |e, a| {
                let size = e.mem.u32(a[0] + 8);
                let buffer = e.mem.u32(a[0] + 4);
                let mut items: Vec<u16> = (0..size).map(|i| e.mem.u16(buffer + 2 * i)).collect();
                items.sort_unstable();
                for (i, v) in items.iter().enumerate() {
                    e.mem.set_u16(buffer + 2 * i as u32, *v);
                }
                Ret::default()
            });
            e.register(0x0043_8660, |e, a| {
                let buffer = e.mem.alloc(0x20);
                e.mem.set_u32(a[0] + 4, buffer);
                e.mem.set_u32(a[0] + 8, 0);
                ret(a[0])
            });
            e.register(0x007c_b2e0, |e, a| {
                let size = e.mem.u32(a[0] + 8);
                let value = e.mem.u32(a[1]);
                let buffer = e.mem.u32(a[0] + 4);
                e.mem.set_u32(buffer + 4 * size, value);
                e.mem.set_u32(a[0] + 8, size + 1);
                ret(0)
            });
            e.register(0x0043_8690, |_, _| Ret::default());
            e.register(0x0069_add0, |e, a| {
                let size = e.mem.u32(a[0] + 8);
                let buffer = e.mem.u32(a[0] + 4);
                for i in a[1]..size.saturating_sub(1) {
                    let v = e.mem.u16(buffer + 2 * (i + 1));
                    e.mem.set_u16(buffer + 2 * i, v);
                }
                e.mem.set_u32(a[0] + 8, size.saturating_sub(1));
                Ret::default()
            });
            let grid = w.mesh + 0xa8;
            let p = point(e, [bits(case, 0), bits(case, 1), ONE]);
            let data = e.mem.alloc(0x80);
            let list = array(e, data, 0, 0x40);
            vec![grid, p, case.word(2), list]
        })
        .run()
        .assert_same();
    }
}

/// The cell corner: `column * cell_x + min.x`, `row * cell_y + min.y` and the minimum z bound
/// written to `out` by `00416870`.
#[test]
fn ea_corner() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_d790,
            element_array::grid_cell_corner(Ptr<_>, Ptr<_>, u32, u32) -> Ptr
        ))
        .common()
        .by(base)
        .plain(0x0069_d790)
        .inputs(&inputs(&[
            &[Input::Of(&[0, 1, 2, 3, 12])],
            &[Input::Of(&[0, 1, 3])],
            &[Input::F32, Input::F32Swept(TEN)],
        ]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            let w = world(e);
            let g = w.mesh + 0xa8;
            e.mem.set_u32(g + 4, bits(case, 2)); // cell_x
            e.mem.set_u32(g + 0xc, bits(case, 3)); // min_x
            e.mem.set_u32(g + 8, bits(case, 2)); // cell_y, as cell_x
            e.mem.set_u32(g + 0x10, bits(case, 3)); // min_y, as min_x
            e.mem.set_u32(g + 0x14, TEN); // min_z
            let out = e.mem.alloc(0xc);
            e.mem.set_u32(out, 0xdead_beef);
            e.mem.set_u32(out + 4, 0x7f80_0001);
            vec![g, out, case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
    }
}

/// The grid set-up: both bounds copied, the side sized from the triangle count (1 up to 16, else
/// `count / 50 + 2` clamped to 2..12 by `00647bd0`), the box's size divided by the side
/// (`004941c0`) with the absolute x and y stored as the cell lengths, then the `side * side`
/// cells allocated behind a count word (`operator new`, `00ec782f`) — or no cells when the
/// allocation fails.
#[test]
fn ea_setup() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x0069_d800,
            element_array::grid_setup(Ptr<_>, Ptr, Ptr, u32)
        ))
        .common()
        .by(base)
        .plain(0x0069_d800)
        .inputs(&inputs(&[
            &[Input::Of(&[0, 1, 16, 17, 100, 150, 2000, 0xffff_ffff])],
            &[Input::Of(&[0, 1])],
            &[Input::F32, Input::F32Swept(0x41a0_0000), Input::F32Swept(0)],
        ]))
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let fail = case.word(1) != 0;
            e.register_double(0x0040_1000, move |e, a| {
                if fail {
                    ret(0)
                } else {
                    e.mem.alloc(a[0].max(1)).into_ret()
                }
            });
            e.register(0x00ec_782f, |_, _| Ret::default());
            let g = e.mem.alloc(0x28);
            e.mem.set_u32(g, 9);
            let min = point(e, [ONE, TWO, HALF]);
            let max = case_point(e, case, 2);
            vec![g, min, max, case.word(0)]
        })
        .run()
        .assert_same();
    }
}

/// The doubles the load/save helpers of run_006b4850 call: a real `00401460` copy, the file's
/// byte `00401680` and the save flag `00401500`, the word fix-up `00401080` (byte-swapping when
/// `fix_swaps`), the allocation `00401000` (failing when `alloc_fails`), the extra object's
/// constructor `0069bcf0`, load `0069c8f0`, size `0069c460` and save `0069c4c0`, the element's
/// fill `00690860`, the local's constructor `0042fb00` and destructor `0042fa40`, and the compile
/// index `00485d50`.
fn ls_doubles(
    e: &mut Engine,
    file_flag: bool,
    save_flag: bool,
    extra_size: u32,
    alloc_fails: bool,
    fill: bool,
    fix_swaps: bool,
) {
    e.register(0x0040_1460, |e, a| {
        let bytes = e.mem.bytes(a[1], a[2]);
        e.mem.write(a[0], &bytes);
        Ret::default()
    });
    e.register_double(0x0040_1680, move |_, _| {
        if file_flag {
            1u32.into_ret()
        } else {
            Ret::default()
        }
    });
    e.register_double(0x0040_1500, move |_, _| {
        if save_flag {
            0x101u32.into_ret()
        } else {
            0x100u32.into_ret()
        }
    });
    e.register_double(0x0040_1080, move |e, a| {
        if fix_swaps {
            let word = e.mem.u32(a[0]);
            e.mem.set_u32(a[0], word.swap_bytes());
        }
        Ret::default()
    });
    e.register_double(0x0040_1000, move |e, a| {
        if alloc_fails {
            Ret::default()
        } else {
            e.mem.alloc(a[0]).into_ret()
        }
    });
    e.register(0x0069_bcf0, |_, a| a[0].into_ret());
    e.register(0x0069_c8f0, |_, _| Ret::default());
    e.register_double(0x0069_c460, move |_, _| extra_size.into_ret());
    e.register(0x0069_c4c0, |_, _| Ret::default());
    e.register_double(0x0069_0860, move |e, a| {
        e.mem.set_u32(a[1], a[0]);
        ret(u32::from(fill))
    });
    e.register_double(0x0042_fb00, |e, a| {
        e.mem.set_u32(a[0], 0);
        ret(a[0])
    });
    e.register(0x0042_fa40, |_, _| Ret::default());
    e.register(0x0048_5d50, |_, _| Ret::default());
}

/// The scalar deleting destructor: the body `0069bda0` runs on `this`, `this` is freed with
/// `00401030` when bit 0 of `flags` is set, and `this` comes back.
#[test]
fn ls_delete() {
    Diff::new(entry!(0x006b_4850, loadsave::scalar_delete(Ptr, u32) -> Ptr))
        .common()
        .plain(0x006b_4850)
        .inputs(&[Input::Of(&[0, 1, 2, 3, 0xffff_ffff])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x0069_bda0, |_, _| Ret::default());
            e.register(0x0040_1030, |_, _| Ret::default());
            let this = e.mem.alloc(0x60);
            vec![this, case.word(0)]
        })
        .run()
        .assert_same();
}

/// The fixed-part load: each field copied from the record and, when the file's byte is set,
/// fixed up word by word; the compile index `00485d50` given for +0 and +4; the 0x38-byte object
/// at +0x58 made (null when the allocation fails) and read when bit 0x20 of +8 is set, the data
/// moving on by its size; the version word read with `version` 10 or more.
#[test]
fn ls_load() {
    Diff::new(entry!(
        0x006b_4b50,
        loadsave::load_fixed_part(Ptr, u32, Ptr, i32)
    ))
    .common()
    // The compile index `00485d50` (forms family) goes by address.
    .goes_by_address(&[0x0048_5d50])
    .plain(0x006b_4b50)
    .inputs(&[
        Input::Of(&[0, 1]),                 // the file's byte
        Input::Of(&[0x1, 0x20, 0x21, 0x0]), // the flags word read to +8
        Input::Of(&[0, 1]),                 // the allocation fails
        Input::Of(&[9, 10, 11]),            // version
    ])
    .setup(|e, case| {
        stand_ins(e);
        ls_doubles(
            e,
            case.word(0) != 0,
            false,
            0x10,
            case.word(2) != 0,
            true,
            false,
        );
        let this = e.mem.alloc(0x60);
        let data = e.mem.alloc(0x40);
        e.mem.set_u32(data, case.word(1));
        for i in 1..16u32 {
            e.mem.set_u32(data + 4 * i, 0x100 + i);
        }
        let file = e.mem.alloc(0x300);
        vec![this, data, file, case.word(3)]
    })
    .run()
    .assert_same();
}

/// The fixed part's byte count: 0x1c plus 4, plus the extra object's size when there is one.
#[test]
fn ls_fixed_size() {
    Diff::new(entry!(0x006b_4880, loadsave::fixed_part_size(Ptr) -> u32))
        .common()
        .plain(0x006b_4880)
        .inputs(&[
            Input::Of(&[0, 1]),                 // an object at +0x58
            Input::Of(&[0, 0x10, 0xffff_ffff]), // its size
        ])
        .setup(|e, case| {
            stand_ins(e);
            let extra_size = case.word(1);
            e.register_double(0x0069_c460, move |_, _| extra_size.into_ret());
            let this = e.mem.alloc(0x60);
            if case.word(0) != 0 {
                e.mem.set_u32(this + 0x58, 0x5000);
            }
            vec![this]
        })
        .run()
        .assert_same();
}

/// The fixed-part save: each field put in a local, fixed up there when the save flag is set and
/// copied out; the word at +0 replaced by `0084e3a0` of the object at +0x54 when there is one
/// and its answer differs (asked twice); the word at +4 set to `0084e3a0` of the object at
/// +0x1c; the extra object at +0x58 writing itself and moving the data on by its size; last the
/// float at +0x20, quieted through the x87.
#[test]
fn ls_save() {
    Diff::new(entry!(0x006b_48f0, loadsave::save_fixed_part(Ptr, u32)))
        .common()
        .plain(0x006b_48f0)
        .inputs(&[
            Input::Of(&[0, 1]), // the save flag
            Input::Of(&[0, 1]), // an owner at +0x54
            Input::Of(&[0, 1]), // the owner's id differs from +0
            Input::Of(&[0, 1]), // the extra object at +0x58
            Input::Of(&[0, 0x7f80_0001, 0x7fc0_0001, 0x3f80_0000, 0xffc0_0001]), // the float at +0x20
        ])
        .setup(|e, case| {
            stand_ins(e);
            ls_doubles(e, false, case.word(0) != 0, 0x10, false, true, true);
            let this = e.mem.alloc(0x60);
            for i in 0..8u32 {
                e.mem.set_u32(this + 4 * i, 0x100 + i);
            }
            e.mem.set_u32(this + 0x20, case.word(4));
            if case.word(1) != 0 {
                let owner_id = if case.word(2) != 0 { 0x555 } else { 0x100 };
                let owner = e.mem.alloc(0x10);
                e.mem.set_u32(owner + 0xc, owner_id);
                e.mem.set_u32(this + 0x54, owner);
            }
            let object = e.mem.alloc(0x10);
            e.mem.set_u32(object + 0xc, 0x777);
            e.mem.set_u32(this + 0x1c, object);
            if case.word(3) != 0 {
                e.mem.set_u32(this + 0x58, 0x6000);
            }
            let data = e.mem.alloc(0x40);
            vec![this, data]
        })
        .run()
        .assert_same();
}

/// The connection arrays' byte count: a count word and 4 bytes per element for each of the
/// arrays at +0x24, +0x34 and +0x44.
#[test]
fn ls_connections_size() {
    Diff::new(entry!(0x006b_4e10, loadsave::connections_size(Ptr) -> u32))
        .common()
        .plain(0x006b_4e10)
        .inputs(&[
            Input::Of(&[0, 1, 4]),           // the first array's count
            Input::Of(&[0, 2]),              // the second array's count
            Input::Of(&[0, 3, 0x3fff_ffff]), // the third array's count
        ])
        .setup(|e, case| {
            stand_ins(e);
            let this = e.mem.alloc(0x50);
            e.mem.set_u32(this + 0x24 + 8, case.word(0));
            e.mem.set_u32(this + 0x34 + 8, case.word(1));
            e.mem.set_u32(this + 0x44 + 8, case.word(2));
            vec![this]
        })
        .run()
        .assert_same();
}

/// The connection arrays' save: each array's count first, then for the first two one word per
/// element through the constructed local, filled by the element's `00690860` (the slot left as
/// it is when that answers false), the word `0084e3a0` of the local's object; for the third, 0
/// for a null element and the element's `0084e3a0` otherwise; every word fixed up in the local
/// when the save flag is set.
#[test]
fn ls_save_connections() {
    Diff::new(entry!(0x006b_4e80, loadsave::save_connections(Ptr, u32)))
        .common()
        // The local's constructor and destructor (`0042fb00` / `0042fa40`, extra-data family) go
        // by address.
        .goes_by_address(&[0x0042_fb00, 0x0042_fa40])
        .plain(0x006b_4e80)
        .inputs(&[
            Input::Of(&[0, 1]),    // the save flag
            Input::Of(&[0, 1, 2]), // the first array's count
            Input::Of(&[0, 1]),    // the second array's count
            Input::Of(&[0, 1, 2]), // the third array's count
            Input::Of(&[0, 1]),    // the element's fill answers true
            Input::Of(&[0, 1]),    // the third array's first element is null
        ])
        .setup(|e, case| {
            stand_ins(e);
            ls_doubles(
                e,
                false,
                case.word(0) != 0,
                0x10,
                false,
                case.word(4) != 0,
                true,
            );
            let this = e.mem.alloc(0x50);
            // The elements: objects with an id at +0xc.
            let a = e.mem.alloc(0x10);
            e.mem.set_u32(a + 0xc, 0xa1);
            let b = e.mem.alloc(0x10);
            e.mem.set_u32(b + 0xc, 0xa2);
            let c = e.mem.alloc(0x10);
            e.mem.set_u32(c + 0xc, 0xb1);
            let d = e.mem.alloc(0x10);
            e.mem.set_u32(d + 0xc, 0xc1);
            let slots = e.mem.alloc(0x20);
            e.mem.set_u32(slots, a);
            e.mem.set_u32(slots + 4, b);
            e.mem.set_u32(slots + 8, c);
            e.mem
                .set_u32(slots + 0xc, if case.word(5) != 0 { 0 } else { d });
            e.mem.set_u32(slots + 0x10, d);
            // The arrays at +0x24, +0x34 and +0x44: data at +4, count at +8.
            e.mem.set_u32(this + 0x24 + 4, slots);
            e.mem.set_u32(this + 0x24 + 8, case.word(1));
            e.mem.set_u32(this + 0x34 + 4, slots + 8);
            e.mem.set_u32(this + 0x34 + 8, case.word(2));
            e.mem.set_u32(this + 0x44 + 4, slots + 0xc);
            e.mem.set_u32(this + 0x44 + 8, case.word(3));
            let out = e.mem.alloc(0x40);
            for i in 0..16u32 {
                e.mem.set_u32(out + 4 * i, 0xeeee);
            }
            vec![this, out]
        })
        .run()
        .assert_same();
}

// ---- The navmesh search's straight-line point (navmeshsearchslpoint) ----

/// The destructor body `006ac1b0`: the vtable `0106b96c`, the target location's destructor
/// (`004ff7e0` at +0x20A4), then the `NavMeshSearch` base's (`006a6b00`).
#[test]
fn slp_dtor_c1b0() {
    Diff::new(entry!(0x006a_c1b0, slpoint::sl_point_dtor(Ptr)))
        .common()
        .plain(0x006a_c1b0)
        .inputs(&[Input::Word])
        .setup(|e, _| {
            stand_ins(e);
            e.register(0x004f_f7e0, |_, _| Ret::default());
            e.register(0x006a_6b00, |_, _| Ret::default());
            vec![e.mem.alloc(0x2110)]
        })
        .run()
        .assert_same();
}

/// The scalar deleting destructor `006ac180`: `006ac1b0`, then `operator delete` (`00401030`)
/// when bit 0 of `flags` is set.
#[test]
fn slp_delete_c180() {
    Diff::new(entry!(0x006a_c180, slpoint::sl_point_delete(Ptr, u32) -> Ptr))
        .common()
        .plain(0x006a_c180)
        .inputs(&[Input::Word, Input::Of(&[0, 1, 2, 3])])
        .setup(|e, case| {
            stand_ins(e);
            e.register(0x004f_f7e0, |_, _| Ret::default());
            e.register(0x006a_6b00, |_, _| Ret::default());
            e.register(0x0040_1030, |_, _| Ret::default());
            vec![e.mem.alloc(0x2110), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The two request-taking search runs' environment: the search at `this`, a request whose goal
/// (+0x34), radius (+0x68) and base float (+0x74) are set, the scrap arrays' bases and set-ups,
/// the search run `006a6b70` answering the case, the scrap dtors, and the request's outer and
/// inner floats (`006d2c40`, `006d2c20`).
fn slp_request_case(e: &mut Engine, case: &Case) -> (u32, u32) {
    stand_ins(e);
    e.register(0x006a_bf60, |_, _| Ret::default());
    e.register(0x009a_3d00, |_, _| Ret::default());
    e.register(0x006a_bf90, |_, _| Ret::default());
    e.register(0x0040_1020, |_, _| ret(0x4400));
    e.register(0x00aa_42e0, |_, _| ret(0x4401));
    // The link scrap constructor's set-up allocates through its vtable's slot 1.
    e.mem.set_u32(0x0106_b8b4 + 4, VT_FN + 4);
    e.register(0x006a_bde0, |_, _| Ret::default());
    e.register(0x006a_bc50, |_, _| Ret::default());
    let outer = f64::from(f32::from_bits(case.word(5)));
    let inner = f64::from(f32::from_bits(case.word(6)));
    e.register_double(0x006d_2c40, move |_, _| ret_f(outer));
    e.register_double(0x006d_2c20, move |_, _| ret_f(inner));
    let run = case.word(7);
    e.register_double(0x006a_6b70, move |_, _| ret(run));
    let this = e.mem.alloc(0x2110);
    let request = e.mem.alloc(0x80);
    let goal = e.mem.alloc(0x28);
    for i in 0..10u32 {
        e.mem.set_u32(goal + 4 * i, 0x5a5a_0000 + i);
    }
    e.mem.set_u32(request + 0x34, goal);
    e.mem.set_u32(request + 0x68, TEN);
    e.mem.set_u32(request + 0x74, case.word(4));
    (this, request)
}

/// The run `006ac220` (`RET 0xC`): takes the request, builds the local node and link scrap arrays
/// (reserve 0x20), runs `006a6b70(request, first, second, nodes, links, 0)`, destroys them and
/// returns the run's byte.
#[test]
fn slp_run_c220() {
    Diff::new(entry!(0x006a_c220, slpoint::sl_point_run(Ptr, u32, u32, u32) -> bool))
        .common()
        .plain(0x006a_c220)
        .inputs(&[
            Input::Word,                             // 0: first
            Input::Word,                             // 1: second
            Input::Word,                             // 2: (unused here)
            Input::Word,                             // 3: (unused here)
            Input::Of(&[ONE, TWO, TEN, 0]),          // 4: the request's base float (+0x74)
            Input::Of(&[0x4000_0000, 0x3f80_0000]),  // 5: outer (006d2c40)
            Input::Of(&[0x4120_0000, 0xc000_0000]),  // 6: inner (006d2c20)
            Input::Of(&[0, 1, 0x1234, 0xffff_ffff]), // 7: the run's result
        ])
        .setup(|e, case| {
            let (this, request) = slp_request_case(e, case);
            vec![this, request, case.word(0), case.word(1)]
        })
        .run()
        .assert_same();
}

/// The run `006ac340` (`RET 0x14`): takes the request and returns `006a6b70`'s EAX.
#[test]
fn slp_run_word_c340() {
    Diff::new(entry!(
        0x006a_c340,
        slpoint::sl_point_run_word(Ptr, u32, u32, u32, u32, u32) -> u32
    ))
    .common()
    .plain(0x006a_c340)
    .inputs(&[
        Input::Word,                             // 0: a
        Input::Word,                             // 1: b
        Input::Word,                             // 2: c
        Input::Word,                             // 3: d
        Input::Of(&[ONE, TWO, TEN, 0]),          // 4: the request's base float (+0x74)
        Input::Of(&[0x4000_0000, 0x3f80_0000]),  // 5: outer (006d2c40)
        Input::Of(&[0x4120_0000, 0xc000_0000]),  // 6: inner (006d2c20)
        Input::Of(&[0, 1, 0x1234, 0xffff_ffff]), // 7: the run's result
    ])
    .setup(|e, case| {
        let (this, request) = slp_request_case(e, case);
        vec![
            this,
            request,
            case.word(0),
            case.word(1),
            case.word(2),
            case.word(3),
        ]
    })
    .run()
    .assert_same();
}

/// The straight-line point test's and `IsGoalNode`'s environment: the world, the exe's doubles
/// (the min length `01032980`, the nudge `01020758`, the half step `01011588`) and the up vector
/// (`011a9484`), the by-address callees' stand-ins (the straight line `006d7350` answers `clear`,
/// the height `00697730` stores `height`), the holder chain, the dispatch and crt callees, and the
/// search `this` with its request floats (far 20, near 0.5, base 2, width 2) and target location.
fn slp_case(e: &mut Engine, clear: bool, height: u32) -> (World, u32) {
    let w = world(e);
    e.map(0x0102_0000, 0x1000);
    e.map(0x0103_2000, 0x1000);
    e.map(0x011a_9000, 0x1000);
    e.mem.set_f64(0x0103_2980, 0.01);
    e.mem.set_f64(0x0102_0758, 1.0);
    e.mem.set_f64(0x0101_1588, 0.5);
    point_at(e, 0x011a_9484, [0, 0, ONE]);
    // `004578c0`: this -= other.
    e.register(0x0045_78c0, |e, a| {
        for i in 0..3u32 {
            let v = e.mem.f32(a[0] + 4 * i) - e.mem.f32(a[1] + 4 * i);
            e.mem.set_f32(a[0] + 4 * i, v);
        }
        Ret::default()
    });
    // `0053d1a0`: the unit cross with the up vector (0, 0, 1): (y, -x, 0) unitized.
    e.register(0x0053_d1a0, |e, a| {
        let (x, y) = (e.mem.f32(a[0]), e.mem.f32(a[0] + 4));
        let (cx, cy) = (y, -x);
        let len = (cx * cx + cy * cy).sqrt();
        let (cx, cy) = if len > 0.0 {
            (cx / len, cy / len)
        } else {
            (0.0, 0.0)
        };
        e.mem.set_f32(a[1], cx);
        e.mem.set_f32(a[1] + 4, cy);
        e.mem.set_f32(a[1] + 8, 0.0);
        ret(a[1])
    });
    // `006dd0d0`: the location at out, the other location's fields, the point and the triangle 1.
    e.register(0x006d_d0d0, |e, a| {
        for i in 0..10u32 {
            let word = e.mem.u32(a[2] + 4 * i);
            e.mem.set_u32(a[0] + 4 * i, word);
        }
        for i in 0..3u32 {
            let word = e.mem.u32(a[1] + 4 * i);
            e.mem.set_u32(a[0] + 4 + 4 * i, word);
        }
        e.mem.set_u16(a[0] + 0x24, 1);
        ret(a[0])
    });
    e.register_double(0x006d_7350, move |_, _| ret(u32::from(clear)));
    // `005c3420`: the location's position into out.
    e.register(0x005c_3420, |e, a| {
        for i in 0..3u32 {
            let word = e.mem.u32(a[0] + 4 + 4 * i);
            e.mem.set_u32(a[1] + 4 * i, word);
        }
        ret(a[1])
    });
    // `00697440`: the triangle's center into out.
    e.register(0x0069_7440, |e, a| {
        let tdata = e.mem.u32(a[0] + 0x38 + 4) + 0x10 * (a[1] & 0xffff);
        let vdata = e.mem.u32(a[0] + 0x28 + 4);
        for axis in 0..3u32 {
            let mut sum = 0.0f32;
            for j in 0..3u32 {
                let v = e.mem.u16(tdata + 2 * j);
                sum += e.mem.f32(vdata + 0xc * u32::from(v) + 4 * axis);
            }
            e.mem.set_f32(a[2] + 4 * axis, sum / 3.0);
        }
        ret(a[2])
    });
    // `0068f160`: the addresses of the triangle's three vertex positions.
    e.register(0x0068_f160, |e, a| {
        let tdata = e.mem.u32(a[0] + 0x38 + 4) + 0x10 * (a[1] & 0xffff);
        let vdata = e.mem.u32(a[0] + 0x28 + 4);
        for j in 0..3u32 {
            let v = e.mem.u16(tdata + 2 * j);
            e.mem.set_u32(a[2] + 4 * j, vdata + 0xc * u32::from(v));
        }
        Ret::default()
    });
    // `00457910`: unitize, the length as a double.
    e.register(0x0045_7910, |e, a| {
        let v = [e.mem.f32(a[0]), e.mem.f32(a[0] + 4), e.mem.f32(a[0] + 8)];
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if l > 0.0 {
            for i in 0..3u32 {
                e.mem.set_f32(a[0] + 4 * i, v[i as usize] / l);
            }
        }
        ret_f(f64::from(l))
    });
    e.register(0x004e_4450, |_, a| {
        ret_f(f64::from(f32::from_bits(a[0])).ceil())
    });
    e.register(0x004e_7560, |e, a| {
        let (x, y) = (e.mem.f32(a[0]), e.mem.f32(a[0] + 4));
        ret_f(f64::from((x * x + y * y).sqrt()))
    });
    e.register_double(0x0069_7730, move |e, a| {
        e.mem.set_u32(a[3], height);
        ret(1)
    });
    // The holder chain the navmesh lookup runs.
    e.register(0x0042_fb00, |e, a| {
        e.mem.set_u32(a[0], 0);
        ret(a[0])
    });
    e.register(0x0042_fa40, |_, _| Ret::default());
    e.register(0x0068_f320, |_, _| ret(0));
    e.register(0x0046_4ff0, |e, a| {
        e.mem.set_u32(a[0], a[1]);
        ret(a[0])
    });
    e.register(0x0042_f4c0, |e, a| {
        let word = e.mem.u32(a[1]);
        e.mem.set_u32(a[0], word);
        ret(a[0])
    });
    // The dispatch and crt callees the typed code reaches by address.
    e.register(0x0045_bb20, |e, a| {
        let s = f32::from_bits(a[2]);
        for i in 0..3u32 {
            let v = e.mem.f32(a[0] + 4 * i) * s;
            e.mem.set_f32(a[1] + 4 * i, v);
        }
        ret(a[1])
    });
    e.register(0x0045_2dc0, |e, a| {
        e.mem.set_u32(a[0], a[1]);
        e.mem.set_u32(a[0] + 4, a[2]);
        ret(a[0])
    });
    e.register(0x00ec_62c0, |_, a| {
        let v = f64::from_bits(u64::from(a[0]) | u64::from(a[1]) << 32);
        let i = v as i64;
        Ret {
            eax: i as u32,
            edx: (i >> 32) as u32,
            ..Ret::default()
        }
    });
    let this = e.mem.alloc(0x2110);
    e.mem.set_u32(this + 0x20f4, 0x41a0_0000); // far 20.0
    e.mem.set_u32(this + 0x20f0, HALF); // near 0.5
    e.mem.set_u32(this + 0x20f8, TWO); // base 2.0
    e.mem.set_u32(this + 0x20fc, TWO); // width 2.0
    let target = this + 0x20a4;
    e.mem.set_u32(target, 0x0102_583c);
    e.mem.set_u32(target + 0x10, w.info);
    e.mem.set_u16(target + 0x24, 1);
    (w, this)
}

/// The straight-line point test `006ac8b0`: the segment's ranges, the side direction, the three
/// straight lines, the navmesh-and-triangle at the test point, and the height's raise (or the
/// circle move when the height is negative and `to` is above the test start).
#[test]
fn slp_test_c8b0() {
    Diff::new(entry!(
        0x006a_c8b0,
        slpoint::sl_point_test(Ptr, Ptr, Ptr, u32, Ptr) -> bool
    ))
    .common()
    // The holder and the dispatch/crt `typed_call!`s go by address.
    .goes_by_address(&[
        0x0042_fb00,
        0x0042_fa40,
        0x0045_bb20,
        0x0045_2dc0,
        0x00ec_62c0,
    ])
    .plain(0x006a_c8b0)
    .inputs(&[
        // 0..2: from (kept moderate: denormals take the x87 helpers' exact paths); 1e-5 takes the
        // segment's nudge path.
        Input::Of(&[ONE, TWO, 0xc000_0000, 0x3727_c5ac]),
        Input::Of(&[ONE, TWO, 0xc000_0000, 0x3727_c5ac]),
        Input::Of(&[ONE, TWO, 0xc000_0000, 0x3727_c5ac]),
        // 3..5: to
        Input::Of(&[ONE, TWO, 0xc000_0000, 0x3727_c5ac]),
        Input::Of(&[ONE, TWO, 0xc000_0000, 0x3727_c5ac]),
        Input::Of(&[ONE, TWO, 0xc000_0000, 0x3727_c5ac]),
        Input::Of(&[0, 1]),            // 6: the straight lines clear
        Input::Of(&[HALF, MINUS_ONE]), // 7: the height
    ])
    .setup(|e, case| {
        let (w, this) = slp_case(e, case.word(6) != 0, case.word(7));
        let from = point(e, [case.word(0), case.word(1), case.word(2)]);
        let to = point(e, [case.word(3), case.word(4), case.word(5)]);
        let out = e.mem.alloc(0xc);
        vec![this, from, to, w.mesh, out]
    })
    .run()
    .assert_same();
}

/// `IsGoalNode` `006ac3f0`: the range tests against the triangle's point, the node's center try
/// (`006ac8b0`), then the sweep across the triangle's extent at half-step offsets.
#[test]
fn slp_is_goal_c3f0() {
    Diff::new(entry!(0x006a_c3f0, slpoint::sl_point_is_goal(Ptr, Ptr) -> bool))
        .common()
        // The holder and the dispatch/crt `typed_call!`s go by address.
        .goes_by_address(&[
            0x0042_fb00,
            0x0042_fa40,
            0x0045_bb20,
            0x0045_2dc0,
            0x00ec_62c0,
        ])
        .plain(0x006a_c3f0)
        .inputs(&inputs(&[
            &[Input::F32Swept(ONE)],               // 0: the target's x
            &[Input::F32Swept(TWO)],               // 1: the target's y
            &[Input::F32Swept(HALF)],              // 2: the target's z
            &[Input::Of(&[0, 1])],                 // 3: the straight lines clear
            &[Input::Of(&[HALF, MINUS_ONE, TEN])], // 4: the height
        ]))
        // The sweep's counts stay small: the span is the triangle's extent, not the target's.
        .float_sweep(16)
        .setup(|e, case| {
            let (w, this) = slp_case(e, case.word(3) != 0, case.word(4));
            point_at(
                e,
                this + 0x20a4 + 4,
                [bits(case, 0), bits(case, 1), bits(case, 2)],
            );
            vec![this, w.node]
        })
        .run()
        .assert_same();
}

// ---- The hkpEntityActivationListener interface (run_006c00d0) ----

/// The interface object: `this` allocated with a garbage first word, so the vtable store is
/// seen. `operator delete` stands in as a no-op: the call's words compare in the call log.
fn al_case(e: &mut Engine, word: u32) -> u32 {
    e.register(0x0040_1030, |_, _| Ret::default());
    let this = e.mem.alloc(8);
    e.mem.set_u32(this, word);
    this
}

/// The constructor: the vtable `0106c3c4` stored at `+0`, `this` answered.
#[test]
fn al_new() {
    Diff::new(entry!(
        0x006c_0100,
        activation_listener::activation_listener_new(Ptr) -> Ptr
    ))
    .common()
    .plain(0x006c_0100)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![al_case(e, 0xdead_beef)]
    })
    .run()
    .assert_same();
}

/// The destructor body: the vtable `0106c3c4` re-stored at `+0`.
#[test]
fn al_destructor() {
    Diff::new(entry!(
        0x006c_0150,
        activation_listener::activation_listener_destructor(Ptr)
    ))
    .common()
    .plain(0x006c_0150)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![al_case(e, 0x1234_5678)]
    })
    .run()
    .assert_same();
}

/// The forwarder: hands `this` to the destructor body `006c0150`, which stores the vtable.
#[test]
fn al_forwarder() {
    Diff::new(entry!(
        0x006c_0170,
        activation_listener::activation_listener_forwarder(Ptr)
    ))
    .common()
    .plain(0x006c_0170)
    .inputs(&[Input::Word])
    .setup(|e, _| {
        stand_ins(e);
        vec![al_case(e, 0x1234_5678)]
    })
    .run()
    .assert_same();
}

/// The scalar deleting destructor (plain `RET`): the forwarder `006c0170` (the vtable through
/// `006c0150`), the object freed (`00401030`) when bit 0 of `flags` is set, `this` answered.
#[test]
fn al_delete_00d0() {
    Diff::new(entry!(
        0x006c_00d0,
        activation_listener::deleting_destructor_00d0(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006c_00d0)
    .inputs(&[
        Input::Word,
        Input::Of(&[0, 1, 2, 3, 0xffff_fffe, 0xffff_ffff]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        vec![al_case(e, 0x1234_5678), case.word(1)]
    })
    .run()
    .assert_same();
}

/// The scalar deleting destructor (`thiscall`, `RET 4`): the destructor body `006c0150`
/// directly (the vtable), the object freed (`00401030`) when bit 0 of `flags` is set, `this`
/// answered.
#[test]
fn al_delete_0120() {
    Diff::new(entry!(
        0x006c_0120,
        activation_listener::deleting_destructor_0120(Ptr, u32) -> Ptr
    ))
    .common()
    .plain(0x006c_0120)
    .inputs(&[
        Input::Word,
        Input::Of(&[0, 1, 2, 3, 0xffff_fffe, 0xffff_ffff]),
    ])
    .setup(|e, case| {
        stand_ins(e);
        vec![al_case(e, 0x1234_5678), case.word(1)]
    })
    .run()
    .assert_same();
}

// ---- Circle geometry (run_006bab00) ----

/// The exe's constants the `run_006bab00` translations read: `1.0` at `01012070`, `0.001` at
/// `01017d00` and `0.5` at `01011588` (`0.0` at `01012060` is `stand_ins`'s).
fn circle_globals(e: &mut Engine) {
    e.set_global(0x0101_2070, 1.0f64);
    e.mem.set_f32(0x0101_7d00, 0.001);
    e.set_global(0x0101_1588, 0.5f64);
}

/// A circle (centre at the case's `i`, radius at `i + 3`).
fn circle_at(e: &mut Engine, case: &Case, i: usize) -> u32 {
    let c = e.mem.alloc(0x10);
    point_at(e, c, [bits(case, i), bits(case, i + 1), bits(case, i + 2)]);
    e.mem.set_u32(c + 0xc, bits(case, i + 3));
    c
}

/// A segment from the case at `i`.
fn segment_at(e: &mut Engine, case: &Case, i: usize) -> u32 {
    let s = e.mem.alloc(0x18);
    point_at(e, s, [bits(case, i), bits(case, i + 1), bits(case, i + 2)]);
    point_at(
        e,
        s + 0xc,
        [bits(case, i + 3), bits(case, i + 4), bits(case, i + 5)],
    );
    s
}

/// Adds the offset to both of the segment's points.
#[test]
fn circle_add_offset() {
    for base in BY_THREAD {
        Diff::new(entry!(0x006b_b510, circle::add_offset(Ptr<_>, Ptr<_>)))
            .common()
            .by(base)
            .plain(0x006b_b510)
            .inputs(&inputs(&[&P3, &P3, &P3]))
            .max_cases(256)
            .float_sweep(FLOAT_SWEEP)
            .setup(|e, case| {
                stand_ins(e);
                let segment = segment_at(e, case, 0);
                let offset = point(e, [bits(case, 6), bits(case, 7), bits(case, 8)]);
                vec![segment, offset]
            })
            .run()
            .assert_same();
    }
}

/// The segment's direction (end minus start) into `out`.
#[test]
fn circle_direction() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_b540,
            circle::direction(Ptr<_>, Ptr<_>) -> Ptr
        ))
        .common()
        .by(base)
        .plain(0x006b_b540)
        .inputs(&inputs(&[&P3, &P3]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            let segment = segment_at(e, case, 0);
            let out = e.mem.alloc(0xc);
            vec![segment, out]
        })
        .run()
        .assert_same();
    }
}

/// Where the segment crosses the circle's unit circle: the kind and per crossing its end flag,
/// point and parameter.
#[test]
fn segment_circle() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_ac20,
            circle::segment_circle(Ptr<_>, Ptr<_>, Ptr) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_ac20)
        .inputs(&inputs(&[&P3, &[Input::F32], &P3, &P3]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            circle_globals(e);
            let circle = circle_at(e, case, 0);
            let segment = segment_at(e, case, 4);
            let out = e.mem.alloc(0x24);
            vec![circle, segment, out]
        })
        .run()
        .assert_same();
    }
}

/// A random point in a triangle: the draws come from a stand-in at `005c5420`, one of four
/// sequences by the case (some redraw while the sum is above 1).
#[test]
fn circle_random_in_triangle() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_bad0,
            circle::random_in_triangle(Ptr<_>, Ptr<_>, Ptr<_>, Ptr<_>) -> Ptr
        ))
        .common()
        .by(base)
        // The `0045bb20` scaler's `typed_call!` (dispatch family) goes by address.
        .goes_by_address(&[0x0045_bb20])
        .plain(0x006b_bad0)
        .inputs(&inputs(&[&P3, &P3, &P3, &[Input::Of(&[0, 1, 2, 3])]]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            circle_globals(e);
            let sequences: [[f64; 6]; 4] = [
                [0.8, 0.7, 0.25, 0.5, 0.1, 0.2],
                [0.25, 0.5, 0.3, 0.4, 0.1, 0.2],
                [0.9, 0.9, 0.9, 0.9, 0.2, 0.3],
                [0.5, 0.5, 0.1, 0.1, 0.6, 0.6],
            ];
            let seq = sequences[case.word(9) as usize & 3];
            let draws = Cell::new(0usize);
            e.register_double(0x005c_5420, move |_, _| {
                let v = seq[draws.get().min(seq.len() - 1)];
                draws.set(draws.get() + 1);
                ret_f(v)
            });
            let a = point(e, [bits(case, 0), bits(case, 1), bits(case, 2)]);
            let b = point(e, [bits(case, 3), bits(case, 4), bits(case, 5)]);
            let c = point(e, [bits(case, 6), bits(case, 7), bits(case, 8)]);
            let out = e.mem.alloc(0xc);
            vec![out, a, b, c]
        })
        .run()
        .assert_same();
    }
}

/// The test between two circles and the object `other` (an arc), which `006a0660` answers for the
/// two intersection points.
#[test]
fn circle_test() {
    for base in BY_THREAD {
        Diff::new(entry!(
            0x006b_b8b0,
            circle::circle_test(Ptr<_>, Ptr, Ptr<_>) -> bool
        ))
        .common()
        .by(base)
        .plain(0x006b_b8b0)
        .inputs(&inputs(&[
            &P3,
            &[Input::F32],
            &P3,
            &[Input::F32],
            &F2,
            &[Input::Flag],
        ]))
        .max_cases(256)
        .float_sweep(FLOAT_SWEEP)
        .setup(|e, case| {
            stand_ins(e);
            circle_globals(e);
            let first = circle_at(e, case, 0);
            let second = circle_at(e, case, 4);
            let other = e.mem.alloc(0x14);
            point_at(e, other, [bits(case, 8), bits(case, 9), 0]);
            e.mem.set_u32(other + 8, bits(case, 8));
            e.mem.set_u32(other + 0xc, bits(case, 9));
            e.mem.set_u32(other + 0x10, case.word(10));
            vec![first, other, second]
        })
        .run()
        .assert_same();
    }
}
