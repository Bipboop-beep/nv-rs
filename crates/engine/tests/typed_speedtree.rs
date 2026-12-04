//! The differential test of every typed function of the SpeedTree family's branch builder and indexed
//! geometry (`engine_typed::speedtree::{branch, indexedgeometry}`) against its translation.
//!
//! The world: the exe's constants these functions read (the doubles -1, 0, 0.5, 1, 90, the degrees
//! per radian, the near-zero length, the colour scale and the `rand` divisor; the floats of the bud,
//! leaf and child ranges), the `CIdvBranch` statics (a leaf info with leaf textures, the blossom and
//! other index vectors, the branch info list, the local leaves, the bud axis, the up vector, the
//! period and the ring offset, the marker level and the flags), and stand-ins for what lies outside
//! the family and has no state worth keeping: the C runtime's `cos`, `sin`, `acos`, `pow` and `fabs`
//! (plain `f64` maths), the splines' `Evaluate` and `ScaledVariance` (a line through two floats of
//! the spline object), the frond engine's guide (logging) and `_invalid_parameter_noinfo` (a
//! counter). The shared random generator is the game's own (seeded in the world), so a test that
//! cares about its draws scripts its state and table. Everything else is the game's own
//! translation: the vectors' proxies, storage and inserts, the vector helpers of the other units,
//! the billboard leaves and the geometry's constructor.
//!
//! The crt family's `sqrt`, `_ftol2`, `rand` and `memcpy` are reached two ways. Most comparisons
//! call them by address (`sqrt` a stand-in, since its translation stops on a NaN at an import, and
//! `rand` a stand-in, since its translation needs the thread's C runtime data); the comparisons with
//! [`Tree::tree_crt`] name the crt family, so the native versions call its functions directly as
//! the game does (with `__getptd` standing in for the thread data `rand` reads).
//!
//! The family runs on main and on the loading threads ([`speedtree::SPEEDTREE`] is
//! `Threads::Both`), so every comparison runs under both control words, bit for bit: the x87 steps
//! are the exe's at each thread's precision on both sides. The float sweeps give every float
//! argument full mantissas at once, and the fixed rounding checks ([`ROUNDING_BY_THREAD`]) take
//! inputs where rounding every step to 24 bits (main) and rounding once at the store (the other
//! threads) give different floats, so a step done in the wrong precision fails under one of them.

use engine as _;
use engine_core::prelude::*;
use engine_core::typed::diff::{Case, Diff, Input, MAIN_THREAD, OTHER_THREADS};
use engine_core::typed::leaf;
use engine_typed::speedtree::{
    self, billboardleaf, branch, frond_a, frond_b, frond_c, frond_d, frond_e, frond_f, frond_g,
    frond_h, idvrandom, idvspline, idvspline_map, idvspline_vector, indexedgeometry, layout,
    leafinfo, leaflod, random, run_b32410, speedtreert_a, speedtreert_b, speedtreert_c,
    speedtreert_d, speedtreert_e, speedtreert_f, speedtreert_g, speedtreert_h, speedtreert_i,
    speedtreert_j, speedtreert_k, treeengine, treeengine_parse, wind_engine,
};
use engine_typed::{crt, forms, scene};

// ---- The world ----

/// The stand-ins' log and counters.
const LOG: u32 = 0x0300_0000;
const LOG_SIZE: u32 = 0x1000;
/// The invalid-parameter count.
const INVALID_COUNT: u32 = LOG + 0xff4;
const RAND_STATE: u32 = LOG + 0xff8;
/// The thread data `_getptd` answers (the crt family's `rand` keeps its state at `+0x14`).
const THREAD_DATA: u32 = LOG + 0xe00;
/// Whether ParseString builds its string on the heap.
const HEAP_STRING: u32 = LOG + 0xfe0;

const OPERATOR_NEW: u32 = 0x0040_1000;
const INVALID_PARAMETER: u32 = 0x00ec_7c56;
const COS: u32 = 0x00ec_9f30;
const SIN: u32 = 0x00ec_a060;
const ACOS: u32 = 0x00ec_a190;
const SQRT: u32 = 0x00ec_6054;
const RAND: u32 = 0x00ec_adb8;
/// `_getptd` and the C runtime's SSE2 switch (its page).
const GETPTD: u32 = 0x00ed_11de;
const SSE2_AVAILABLE: u32 = 0x0127_0a6c;
const SSE2_PAGE: u32 = 0x0127_0000;
const POW: u32 = 0x00ec_9ac0;
const ABSOLUTE_VALUE: u32 = 0x00ec_6cde;
const SPLINE_CONSTRUCT: u32 = 0x00b3_7660;
const PARSE_STRING: u32 = 0x00b3_ee40;
/// The container proxy allocation (`cdecl`: a count, a hint), the children vector's constructor
/// and the 0x18-byte element vector's constructor (the flare vector's), the geometry's constructor
/// (`this`, the wind engine, the retain flag) and the levels setter.
const PROXY_ALLOCATE: u32 = 0x0044_d670;
const CHILDREN_CONSTRUCT: u32 = 0x00b1_e3e0;
const FLARES_CONSTRUCT: u32 = 0x00b3_1270;
const GEOMETRY_CONSTRUCT: u32 = 0x00b2_e810;
const SET_NUM_LOD_LEVELS: u32 = 0x00b2_fb30;

/// The statics.
const LEAF_INFO: u32 = 0x011f_8bf4;
const BRANCH_COUNTER: u32 = 0x011f_8bfc;
const FROND_ENGINE: u32 = 0x011f_8c00;
const WIND_BLEND_FLAG: u32 = 0x011f_8c04;
const UP_VECTOR: u32 = 0x011f_8c08;
const ANGLE_PERIOD: u32 = 0x011f_8c14;
const NON_BLOSSOM_INDICES: u32 = 0x011f_8c18;
const RING_ANGLE_OFFSET: u32 = 0x011f_8c30;
const BUD_AXIS: u32 = 0x011f_8c40;
const BRANCH_INFO_LIST: u32 = 0x011f_8c50;
const BLOSSOM_INDICES: u32 = 0x011f_8c68;
const LOCAL_LEAVES: u32 = 0x011f_8c80;
const WIND_MATRICES: u32 = 0x011f_8d88;
const EXPAND_LAST_FLAG: u32 = 0x011a_d148;
const LEVEL_MARKER: u32 = 0x011a_d14c;

/// Float bits.
const ONE: u32 = 0x3f80_0000;
const HALF: u32 = 0x3f00_0000;
const TWO: u32 = 0x4000_0000;
const MINUS_ONE: u32 = 0xbf80_0000;
const NAN: u32 = 0x7fc0_0000;
const TWO_PI: u32 = 0x40c9_0fdb;

/// The pages the world maps: the exe's constants and statics, and the log.
const PAGES: &[u32] = &[
    0x0101_1000,
    0x0101_2000,
    0x0101_3000,
    0x0101_6000,
    0x0101_7000,
    0x0101_9000,
    0x0101_a000,
    0x0101_e000,
    0x0101_f000,
    0x0102_2000,
    0x0102_9000,
    0x0103_0000,
    0x0103_4000,
    0x0104_e000,
    0x0106_6000,
    0x0106_b000,
    0x0108_c000,
    0x010a_4000,
    0x010a_5000,
    0x011a_d000,
    0x011f_8000,
    0x011f_9000,
    0x0102_e000,
];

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

fn f(bits: u32) -> f32 {
    f32::from_bits(bits)
}

fn dbl(a: &[u32], at: usize) -> f64 {
    f64::from_bits(u64::from(a[at]) | (u64::from(a[at + 1]) << 32))
}

fn log(e: &mut Engine, tag: u32, word: u32) {
    let n = e.mem.u32(LOG);
    if n >= 0x1f0 {
        return;
    }
    e.mem.set_u32(LOG + 4 + 8 * n, tag);
    e.mem.set_u32(LOG + 8 + 8 * n, word);
    e.mem.set_u32(LOG, n + 1);
}

fn words(e: &mut Engine, at: u32, w: &[u32]) {
    for (i, v) in (0u32..).zip(w) {
        e.mem.set_u32(at + 4 * i, *v);
    }
}

/// A fresh block (test memory) holding `w`.
fn block(e: &mut Engine, size: u32, w: &[u32]) -> u32 {
    let a = e.mem.alloc(size.max(4 * w.len() as u32).max(4));
    words(e, a, w);
    a
}

/// A block from `operator new` (so the code may free it) holding `w`.
fn heap(e: &mut Engine, size: u32, w: &[u32]) -> u32 {
    let a = e.call(OPERATOR_NEW, &args![size.max(4)]).u32();
    for offset in (0..size).step_by(4) {
        e.mem.set_u32(a + offset, 0);
    }
    words(e, a, w);
    a
}

/// A `std::vector` at `at` with a real proxy, `count` elements of `size` bytes from `elements` (each
/// element's words), room for `capacity`, its storage from `operator new` (none when the capacity is
/// zero).
fn vector(e: &mut Engine, at: u32, size: u32, elements: &[&[u32]], capacity: u32) -> u32 {
    let proxy = e.call(PROXY_ALLOCATE, &args![1u32, 0u32]).u32();
    e.mem.set_u32(proxy, at);
    e.mem.set_u32(at, proxy);
    let count = elements.len() as u32;
    let capacity = capacity.max(count);
    let data = if capacity == 0 {
        0
    } else {
        heap(e, size * capacity, &[])
    };
    for (i, element) in (0u32..).zip(elements) {
        words(e, data + size * i, element);
    }
    e.mem.set_u32(at + 0x0c, data);
    e.mem.set_u32(at + 0x10, data + size * count);
    e.mem.set_u32(at + 0x14, data + size * capacity);
    data
}

/// An int vector of `values` at `at`, with room for `spare` more.
fn int_vector(e: &mut Engine, at: u32, values: &[u32], spare: u32) -> u32 {
    let elements: Vec<[u32; 1]> = values.iter().map(|v| [*v]).collect();
    let refs: Vec<&[u32]> = elements.iter().map(|v| v.as_slice()).collect();
    vector(e, at, 4, &refs, values.len() as u32 + spare)
}

/// `cos`, `sin`, `acos`, `pow` and `fabs`: plain `f64` maths of the double argument(s).
fn cos_double(_: &mut Engine, a: &[u32]) -> Ret {
    ret_f(dbl(a, 0).cos())
}

fn sin_double(_: &mut Engine, a: &[u32]) -> Ret {
    ret_f(dbl(a, 0).sin())
}

fn acos_double(_: &mut Engine, a: &[u32]) -> Ret {
    ret_f(dbl(a, 0).acos())
}

fn sqrt_double(_: &mut Engine, a: &[u32]) -> Ret {
    ret_f(dbl(a, 0).sqrt())
}

/// `rand`: the C runtime's linear congruence on a state in the log page.
fn rand_double(e: &mut Engine, _: &[u32]) -> Ret {
    let state = e
        .mem
        .u32(RAND_STATE)
        .wrapping_mul(0x343fd)
        .wrapping_add(0x26_9ec3);
    e.mem.set_u32(RAND_STATE, state);
    ret((state >> 16) & 0x7fff)
}

fn pow_double(_: &mut Engine, a: &[u32]) -> Ret {
    ret_f(dbl(a, 0).powf(dbl(a, 2)))
}

fn fabs_double(_: &mut Engine, a: &[u32]) -> Ret {
    ret_f(dbl(a, 0).abs())
}

fn invalid_parameter(e: &mut Engine, _: &[u32]) -> Ret {
    let n = e.mem.u32(INVALID_COUNT);
    e.mem.set_u32(INVALID_COUNT, n + 1);
    ret(0)
}

/// A stand-in that logs its words under its tag and answers zero.
fn logged(e: &mut Engine, a: &[u32], tag: u32) -> Ret {
    log(e, tag, a.len() as u32);
    for w in a {
        log(e, tag, *w);
    }
    ret(0)
}

/// `ParseString` builds a `std::string` in its argument (`"oak"` inline, or 20 characters on the
/// heap when [`HEAP_STRING`] is set) and answers it; the spline's constructor answers `this`.
fn parse_string(e: &mut Engine, a: &[u32]) -> Ret {
    logged(e, a, 0xee40);
    let text = a[1];
    if e.mem.u32(HEAP_STRING) != 0 {
        let chars = e.call(OPERATOR_NEW, &args![0x20u32]).u32();
        for i in 0..20 {
            e.mem.set_u8(chars + i, b'a' + i as u8);
        }
        for i in 20..0x20 {
            e.mem.set_u8(chars + i, 0);
        }
        words(e, text + 4, &[chars]);
        words(e, text + 0x14, &[20, 0x1f]);
    } else {
        words(e, text + 4, &[0x006b_616f, 0, 0, 0]);
        words(e, text + 0x14, &[3, 0xf]);
    }
    ret(text)
}

fn spline_construct(e: &mut Engine, a: &[u32]) -> Ret {
    logged(e, a, 0x7660);
    ret(a[0])
}

/// The exe's constants and the statics, and the stand-ins.
fn world(e: &mut Engine) {
    world_with(e, false);
}

/// The world for the comparisons that name the crt family: no `sqrt` or `rand` stand-in (the crt
/// family's functions run), `__getptd` answering a thread data block and SSE2 present.
fn world_crt(e: &mut Engine) {
    world_with(e, true);
}

fn world_with(e: &mut Engine, crt_direct: bool) {
    e.map(LOG, LOG_SIZE);
    for page in PAGES {
        e.map(*page, 0x1000);
    }
    for (at, value) in [
        (0x0101_a6b0, -1.0f64),
        (0x0101_2070, 1.0),
        (0x0101_2060, 0.0),
        (0x0101_1588, 0.5),
        (0x0106_6808, 90.0),
        (0x010a_4d90, f64::from_bits(0x404c_a5dc_2000_0000)),
        (0x0103_0f28, f64::from_bits(0x3f1a_36e2_eb1c_432d)),
        (0x0101_e568, 255.0),
        (0x0102_9790, 32767.0),
    ] {
        e.mem.set_u64(at, value.to_bits());
    }
    for (at, bits) in [
        (0x0101_2054, MINUS_ONE),
        (0x010a_5494, 0x4049_0fdb),
        (0x010a_5498, 0x3c36_0b61),
        (0x010a_549c, 0x3f59_999a),
        (0x010a_54a0, 0xc334_0000),
        (0x0106_b158, 0x4334_0000),
        (0x0101_3ea4, 0x3c23_d70a),
        (0x0103_4294, 0x4270_0000),
        (0x0101_7130, 0x47c3_5000),
        (0x0108_cb00, 0x4974_2400),
        (0x0102_2958, 0x461c_4000),
        (0x0101_ffc0, 0x3f73_3333),
        (0x0101_9de0, 0x3f59_999a),
        (0x0101_6410, 0x42c8_0000),
    ] {
        e.mem.set_u32(at, bits);
    }
    e.mem.set_u32(ANGLE_PERIOD, TWO_PI);
    e.mem.set_u32(RING_ANGLE_OFFSET, 0x3fc9_0fdb);
    words(e, UP_VECTOR, &[0, 0, ONE]);
    words(e, BUD_AXIS, &[0, 0, ONE]);
    e.mem.set_u32(LEVEL_MARKER, 1);
    e.mem.set_u8(EXPAND_LAST_FLAG, 1);
    e.mem.set_u32(BRANCH_COUNTER, 5);
    for (addr, double) in [
        (COS, cos_double as fn(&mut Engine, &[u32]) -> Ret),
        (SIN, sin_double),
        (ACOS, acos_double),
        (POW, pow_double),
        (ABSOLUTE_VALUE, fabs_double),
        (INVALID_PARAMETER, invalid_parameter),
        (PARSE_STRING, parse_string),
    ] {
        e.register(addr, double);
    }
    // The static random generators are already built, so `Evaluate` and `ScaledVariance` do not
    // construct them (and register their destructors) in every test.
    e.mem.set_u32(0x011f_8e14, 1);
    e.mem.set_u32(0x011f_8e1c, 1);
    // The shared Newran generator, already seeded so the tests that draw from it run: its flag,
    // state, raw scale and table size (the random tests script the state and slots again).
    e.mem.set_u8(I_SEEDED, 1);
    e.set_global(R_STATE, 1.0f64);
    e.set_global(R_RAW_SCALE, 1.0f64 / 2147483648.0);
    e.set_global(R_TABLE_SIZE, 128.0f64);
    e.mem.set_f32(R_TABLE, 0.5);
    e.map(0x0107_d000, 0x1000);
    e.set_global(I_SEED_RANGE_END, 2147483648.0f32);
    e.register(I_TIME64, |_, _| ret(2_000_000_000));
    // `_ftol2_sse` takes its SSE2 path, so the draws' float-to-integer step needs no stand-in.
    e.map(SSE2_PAGE, 0x1000);
    e.mem.set_u32(SSE2_AVAILABLE, 1);
    if crt_direct {
        e.map(SSE2_PAGE, 0x1000);
        e.mem.set_u32(SSE2_AVAILABLE, 1);
        e.register(GETPTD, getptd);
    } else {
        e.register(SQRT, sqrt_double);
        e.register(RAND, rand_double);
    }
}

/// `_getptd`: the thread data block, in the log page (`rand`'s state at `+0x14`).
fn getptd(_: &mut Engine, _: &[u32]) -> Ret {
    ret(THREAD_DATA)
}

/// The crt family's functions these call (`sqrt`, `_ftol2`, `rand`, `memcpy`): by address in every
/// run of [`Tree::tree`] (`sqrt` and `rand` stand-ins, the others the translations).
const CRT_CALLS: [u32; 4] = [0x00ec_6054, 0x00ec_62c0, 0x00ec_adb8, 0x00ec_44d0];

/// What every comparison adds: the family, the core's leaf family (the translations these reach call
/// its leaves), the crt calls by address and the call budget.
trait Tree {
    fn tree(self) -> Diff;
    /// The family and the crt family by name (their calls direct, as the game runs them), with
    /// what the crt family's `sqrt` does in place left out of the translation's calls; for
    /// [`world_crt`].
    fn tree_crt(self) -> Diff;
    fn by(self, run: fn(Diff) -> Diff) -> Diff;
}

/// What the crt family's `sqrt` does in place: `__fload_withFB` and the shared body.
const CRT_IN_PLACE: [u32; 2] = [0x00ed_27c5, 0x00ec_605d];

impl Tree for Diff {
    fn tree(self) -> Diff {
        self.family(&speedtree::SPEEDTREE)
            .family(&leaf::LEAVES)
            .goes_by_address(&CRT_CALLS)
            .max_calls(20_000)
    }

    fn tree_crt(self) -> Diff {
        self.family(&speedtree::SPEEDTREE)
            .family(&leaf::LEAVES)
            .family(&crt::CRT)
            .ignore_calls(&CRT_IN_PLACE)
            .max_calls(20_000)
    }

    fn by(self, run: fn(Diff) -> Diff) -> Diff {
        run(self)
    }
}

/// The fixed rounding checks run each input under one control word at a time, bit for bit, without
/// the sweep: inputs where rounding each step to 24 bits (main) and rounding once (the others) give
/// different floats.
const ROUNDING_BY_THREAD: [fn(Diff) -> Diff; 2] = [other_threads, main_thread];

fn other_threads(d: Diff) -> Diff {
    d.control_words(&[OTHER_THREADS]).float_sweep(0)
}

fn main_thread(d: Diff) -> Diff {
    d.control_words(&[MAIN_THREAD]).float_sweep(0)
}

/// The case's float `i` as bits.
fn bits(case: &Case, i: usize) -> u32 {
    case.f32(i).to_bits()
}

/// The case's floats `from..from + n` as bits.
fn floats(case: &Case, from: usize, n: usize) -> Vec<u32> {
    (from..from + n).map(|i| bits(case, i)).collect()
}

/// Floats a test sweeps: ordinary values with full mantissas in the plain cases.
const SWEPT: [Input; 9] = [
    Input::F32Swept(0x3f9d_70a4),
    Input::F32Swept(0xbf40_0000),
    Input::F32Swept(0x3eaa_aaab),
    Input::F32Swept(0x4049_0fdb),
    Input::F32Swept(0xbe4c_cccd),
    Input::F32Swept(0x3f35_04f3),
    Input::F32Swept(0xc120_0000),
    Input::F32Swept(0x3dcc_cccd),
    Input::F32Swept(0x3f80_0001),
];

fn inputs(parts: &[&[Input]]) -> Vec<Input> {
    parts.iter().flat_map(|p| p.iter().copied()).collect()
}

/// Where a result goes: a fresh block, or over the first or the second operand.
const OUT_FRESH: u32 = 0;
const OUT_FIRST: u32 = 1;
const OUT_SECOND: u32 = 2;
const OUTS: &[u32] = &[OUT_FRESH, OUT_FIRST, OUT_SECOND];

fn out_for(e: &mut Engine, which: u32, first: u32, second: u32, size: u32) -> u32 {
    match which {
        OUT_FIRST => first,
        OUT_SECOND => second,
        _ => block(e, size, &[0x5555_5555; 9]),
    }
}

// ---- CVec3 and CRotTransform ----

#[test]
fn speedtree_angle_between() {
    // The dot product of the vector and (1, 1, 1): below -1, above 1, in between, NaN.
    Diff::new(entry!(0x00b1_2720, branch::angle_between(Ptr, Ptr) -> f32))
        .tree()
        .inputs(&inputs(&[&[Input::F32], &SWEPT[..2]]))
        .float_sweep(24)
        .setup(|e, c| {
            world(e);
            let a = block(e, 12, &floats(c, 0, 3));
            let b = block(e, 12, &[ONE, ONE, ONE]);
            vec![a, b]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_normalize() {
    Diff::new(entry!(0x00b1_2790, branch::normalize(Ptr)))
        .tree()
        .inputs(&inputs(&[&[Input::F32], &SWEPT[..2]]))
        .float_sweep(32)
        .setup(|e, c| {
            world(e);
            vec![block(e, 12, &floats(c, 0, 3))]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_cross() {
    Diff::new(entry!(0x00b1_2810, branch::cross(Ptr, Ptr, Ptr) -> Ptr))
        .tree()
        .inputs(&inputs(&[&[Input::Of(OUTS), Input::F32], &SWEPT[..5]]))
        .float_sweep(32)
        .setup(|e, c| {
            world(e);
            let this = block(e, 12, &floats(c, 1, 3));
            let other = block(e, 12, &floats(c, 4, 3));
            let out = out_for(e, c.word(0), this, other, 12);
            vec![this, out, other]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_vector_times_matrix() {
    Diff::new(entry!(
        0x00b1_2890,
        branch::vector_times_matrix(Ptr, Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&inputs(&[
        &[Input::Of(OUTS), Input::F32],
        &SWEPT,
        &SWEPT[..2],
    ]))
    .float_sweep(32)
    .setup(|e, c| {
        world(e);
        let this = block(e, 12, &floats(c, 1, 3));
        let matrix = block(e, 0x24, &floats(c, 3, 9));
        let out = out_for(e, c.word(0), this, matrix, 12);
        vec![this, out, matrix]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_matrix_times_vector() {
    Diff::new(entry!(
        0x00b1_2b50,
        branch::matrix_times_vector(Ptr, Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&inputs(&[
        &[Input::Of(OUTS), Input::F32],
        &SWEPT,
        &SWEPT[..2],
    ]))
    .float_sweep(32)
    .setup(|e, c| {
        world(e);
        let this = block(e, 0x24, &floats(c, 1, 9));
        let other = block(e, 12, &floats(c, 10, 3));
        let out = out_for(e, c.word(0), this, other, 12);
        vec![this, out, other]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_matrix_product() {
    Diff::new(entry!(
        0x00b1_2940,
        branch::matrix_product(Ptr, Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&inputs(&[&[Input::Of(OUTS), Input::F32], &SWEPT, &SWEPT]))
    .float_sweep(32)
    .setup(|e, c| {
        world(e);
        let this = block(e, 0x24, &floats(c, 1, 9));
        let other = block(e, 0x24, &floats(c, 10, 9));
        let out = out_for(e, c.word(0), this, other, 0x24);
        vec![this, out, other]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_identity_and_vertex() {
    Diff::new(entry!(0x00b1_2af0, branch::identity(Ptr) -> Ptr))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            world(e);
            vec![block(e, 0x24, &[0x7777_7777; 9])]
        })
        .run()
        .assert_same();
    Diff::new(entry!(0x00b1_30a0, branch::vertex_construct(Ptr) -> Ptr))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            world(e);
            vec![block(e, 0x48, &[0x7777_7777; 18])]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_rotate_yz() {
    Diff::new(entry!(0x00b1_2c00, branch::rotate_yz(Ptr, f32, f32)))
        .tree()
        .inputs(&inputs(&[
            &[Input::F32, Input::F32Swept(0x4234_0000)],
            &SWEPT,
        ]))
        .float_sweep(32)
        .setup(|e, c| {
            world(e);
            let this = block(e, 0x24, &floats(c, 2, 9));
            vec![this, bits(c, 0), bits(c, 1)]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_rotate_y() {
    Diff::new(entry!(0x00b1_34d0, branch::rotate_y(Ptr, f32)))
        .tree()
        .inputs(&inputs(&[&[Input::F32], &SWEPT]))
        .float_sweep(32)
        .setup(|e, c| {
            world(e);
            let this = block(e, 0x24, &floats(c, 1, 9));
            vec![this, bits(c, 0)]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_rotate_axis() {
    Diff::new(entry!(
        0x00b1_2d50,
        branch::rotate_axis(Ptr, f32, f32, f32, f32)
    ))
    .tree()
    .inputs(&inputs(&[&[Input::F32], &SWEPT[..3], &SWEPT]))
    .float_sweep(32)
    .setup(|e, c| {
        world(e);
        let this = block(e, 0x24, &floats(c, 4, 9));
        vec![this, bits(c, 0), bits(c, 1), bits(c, 2), bits(c, 3)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_rotate_axis_from_identity() {
    Diff::new(entry!(
        0x00b1_2ec0,
        branch::rotate_axis_from_identity(Ptr, f32, f32, f32, f32)
    ))
    .tree()
    .inputs(&inputs(&[
        &[Input::F32Swept(0x4234_0000), Input::F32],
        &SWEPT[..2],
    ]))
    .float_sweep(32)
    .setup(|e, c| {
        world(e);
        let this = block(e, 0x24, &[0x7777_7777; 9]);
        vec![this, bits(c, 0), bits(c, 1), bits(c, 2), bits(c, 3)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_interpolate_and_difference() {
    Diff::new(entry!(
        0x00b1_3000,
        branch::interpolate(Ptr, Ptr, Ptr, f32) -> Ptr
    ))
    .tree()
    .inputs(&inputs(&[&[Input::Of(OUTS), Input::F32], &SWEPT[..6]]))
    .float_sweep(32)
    .setup(|e, c| {
        world(e);
        let a = block(e, 12, &floats(c, 2, 3));
        let b = block(e, 12, &floats(c, 5, 3));
        let out = out_for(e, c.word(0), a, b, 12);
        vec![out, a, b, bits(c, 1)]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b1_3040,
        branch::difference_of(Ptr, Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&inputs(&[&[Input::Of(OUTS), Input::F32], &SWEPT[..5]]))
    .float_sweep(32)
    .setup(|e, c| {
        world(e);
        let this = block(e, 12, &floats(c, 1, 3));
        let other = block(e, 12, &floats(c, 4, 3));
        let out = out_for(e, c.word(0), this, other, 12);
        vec![this, out, other]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_fast_length() {
    Diff::new(entry!(0x00b1_4230, branch::fast_length(Ptr) -> f32))
        .tree()
        .inputs(&inputs(&[&[Input::F32], &SWEPT[..2]]))
        .float_sweep(32)
        .setup(|e, c| {
            world(e);
            vec![block(e, 12, &floats(c, 0, 3))]
        })
        .run()
        .assert_same();
}

// Fixed rounding checks of the vector and matrix maths (inputs found with a float emulation).

#[test]
fn rounding_normalize() {
    // The sum of squares, and with it the root and the scaled components, part between rounding
    // each step and rounding once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(0x00b1_2790, branch::normalize(Ptr)))
            .tree()
            .by(base)
            .inputs(&[Input::Flag])
            .setup(|e, _| {
                world(e);
                vec![block(e, 12, &[0xc06c_2ffa, 0x406c_e497, 0xc005_ef7e])]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn rounding_matrix_product() {
    // The first element: 0xc0f3fb4c rounded each step, 0xc0f3fb4b once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x00b1_2940,
            branch::matrix_product(Ptr, Ptr, Ptr) -> Ptr
        ))
        .tree()
        .by(base)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            world(e);
            let this = block(
                e,
                0x24,
                &[0xc021_4564, 0xc07a_ae5f, 0xc060_4c04, 0, ONE, 0, 0, 0, ONE],
            );
            let other = block(
                e,
                0x24,
                &[0xbf80_a054, 0, 0, 0x3fca_332a, ONE, 0, 0x3f90_f726, 0, ONE],
            );
            let out = block(e, 0x24, &[0; 9]);
            vec![this, out, other]
        })
        .run()
        .assert_same();
    }
}

/// `sin` and `cos` standing in with fixed answers, for the axis rotation's rounding check.
fn sin_fixed(_: &mut Engine, _: &[u32]) -> Ret {
    ret_f(f64::from(f(0xbf6b_d656)))
}

fn cos_fixed(_: &mut Engine, _: &[u32]) -> Ret {
    ret_f(f64::from(f(0x3f1b_05bf)))
}

#[test]
fn rounding_rotate_axis_from_identity() {
    // `m * ax * ay + s * az` with c = 0x3f1b05bf (m = 1 - c) and s = 0xbf6bd656: the second entry
    // 0xbea56946 rounded each step, 0xbea56945 once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x00b1_2ec0,
            branch::rotate_axis_from_identity(Ptr, f32, f32, f32, f32)
        ))
        .tree()
        .by(base)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            world(e);
            e.register(SIN, sin_fixed);
            e.register(COS, cos_fixed);
            let this = block(e, 0x24, &[0; 9]);
            vec![this, ONE, 0x3f26_b9f7, 0x3f0f_9a1d, 0x3f01_d20a]
        })
        .run()
        .assert_same();
    }
}

// ---- CIdvBranch's construction, destruction and the vector code ----

/// A `CIdvBranch` (0x50 bytes from `operator new`) under `parent`, built as its constructor builds
/// one (the children vector by its constructor, the flare vector by its own), with `percent`.
fn branch(e: &mut Engine, parent: u32, percent: u32) -> u32 {
    let b = heap(e, 0x50, &[parent, percent]);
    e.call(CHILDREN_CONSTRUCT, &args![b + 8]);
    words(e, b + 0x20, &[0, u32::MAX, 0, u32::MAX, 0, 0]);
    e.call(FLARES_CONSTRUCT, &args![b + 0x38]);
    b
}

/// A child entry (`SIdvBranch`: the vertex index, the percent, the branch) appended to `parent`'s
/// children by the vector's own `push_back`.
fn add_child(e: &mut Engine, parent: u32, child: u32) {
    let entry = block(e, 12, &[1, HALF, child]);
    e.call(0x00b1_e4c0, &args![parent + 8, entry]);
}

/// Branch trees: none below; two children (the second with a child of its own); a null child
/// between two; the vertices of each given from `operator new`.
fn tree(e: &mut Engine, shape: u32) -> u32 {
    let root = branch(e, 0, 0x3e80_0000);
    let vertices = heap(e, 0x90, &[]);
    e.mem.set_u32(root + 0x20, vertices);
    match shape {
        1 => {
            let a = branch(e, root, 0x3f40_0000);
            let b = branch(e, root, 0x3dcc_cccd);
            let c = branch(e, b, 0x3f00_0000);
            let v = heap(e, 0x48, &[]);
            e.mem.set_u32(c + 0x20, v);
            add_child(e, root, a);
            add_child(e, root, b);
            add_child(e, b, c);
        }
        2 => {
            let a = branch(e, root, 0x3f40_0000);
            let b = branch(e, root, 0x3dcc_cccd);
            add_child(e, root, a);
            add_child(e, root, 0);
            add_child(e, root, b);
        }
        _ => {}
    }
    root
}

#[test]
fn speedtree_construct() {
    Diff::new(entry!(0x00b1_0dc0, branch::construct(Ptr, Ptr) -> Ptr))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            world(e);
            let this = heap(e, 0x50, &[0x6666_6666; 20]);
            let parent = if c.word(0) == 1 { tree(e, 0) } else { 0 };
            vec![this, parent]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_destruct() {
    Diff::new(entry!(0x00b1_0e90, branch::destruct(Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            vec![tree(e, c.word(0))]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_collect_branches() {
    // The tree shapes (a null child stops the walk on its children's read, so shapes 0 and 1), and
    // the list with no room and with room.
    Diff::new(entry!(0x00b1_3820, branch::collect_branches(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1]), Input::Of(&[0, 8])])
        .setup(|e, c| {
            world(e);
            let root = tree(e, c.word(0));
            let list = block(e, 0x18, &[]);
            int_vector(e, list, &[7], c.word(1));
            vec![root, list]
        })
        .run()
        .assert_same();
}

/// An int vector of branch pointers whose keys (`+0x34`) are `keys`.
fn keyed_list(e: &mut Engine, keys: &[u32]) -> u32 {
    let list = block(e, 0x18, &[]);
    let branches: Vec<u32> = keys
        .iter()
        .map(|k| {
            let b = block(e, 0x50, &[]);
            e.mem.set_u32(b + 0x34, *k);
            b
        })
        .collect();
    int_vector(e, list, &branches, 0);
    list
}

#[test]
fn speedtree_int_ranges() {
    // Empty, one, three and forty keyed elements (the sort's insertion and partition paths).
    Diff::new(entry!(0x00b1_38c0, branch::whole_int_range(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 3, 40])])
        .setup(|e, c| {
            world(e);
            let keys: Vec<u32> = (0..c.word(0))
                .map(|i| (i.wrapping_mul(2_654_435_761) % 1000) as f32)
                .map(f32::to_bits)
                .collect();
            vec![keyed_list(e, &keys)]
        })
        .run()
        .assert_same();
    // The two proxies alike, one of them zero, or different; the flag.
    Diff::new(entry!(
        0x00b1_6950,
        branch::int_range(u32, u32, u32, u32, u8) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2]), Input::Flag])
    .setup(|e, c| {
        world(e);
        let list = keyed_list(e, &[0x4040_0000, ONE, TWO]);
        let proxy = e.mem.u32(list);
        let (first, last) = (e.mem.u32(list + 0x0c), e.mem.u32(list + 0x10));
        let other = match c.word(0) {
            0 => proxy,
            1 => 0,
            _ => proxy + 8,
        };
        vec![proxy, first, other, last, c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_byte_vector_at() {
    Diff::new(entry!(0x00b1_5170, branch::byte_vector_at(Ptr, u32) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 3, 4, 7, u32::MAX])])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            vector(e, v, 1, &[&[0x11], &[0x22], &[0x33], &[0x44]], 8);
            vec![v, c.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_vector_destructors() {
    // The children vector's destructor (with elements, empty).
    Diff::new(entry!(0x00b1_51a0, branch::destroy_vector(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            if c.word(0) == 1 {
                vector(e, v, 12, &[&[1, ONE, 0], &[2, HALF, 0]], 4);
            } else {
                vector(e, v, 12, &[], 0);
            }
            vec![v]
        })
        .run()
        .assert_same();
    // The flare vector's destructor and emptying (with storage, without).
    Diff::new(entry!(0x00b1_5210, branch::destroy_flare_vector(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(flare_vector)
        .run()
        .assert_same();
    Diff::new(entry!(0x00b1_5600, branch::clear_flares(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(flare_vector)
        .run()
        .assert_same();
}

/// A flare vector with two flares and room for a third, or empty with no storage.
fn flare_vector(e: &mut Engine, c: &Case) -> Vec<u32> {
    world(e);
    let v = block(e, 0x18, &[]);
    if c.word(0) == 1 {
        vector(e, v, 0x18, &[&[ONE; 6], &[HALF; 6]], 3);
    } else {
        vector(e, v, 0x18, &[], 0);
    }
    vec![v]
}

#[test]
fn speedtree_flare_vector_growth() {
    // `push_back` with room and without (an empty vector and a full one).
    Diff::new(entry!(0x00b1_5280, branch::push_flare(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            match c.word(0) {
                0 => vector(e, v, 0x18, &[], 0),
                1 => vector(e, v, 0x18, &[&[ONE; 6]], 3),
                _ => vector(e, v, 0x18, &[&[ONE; 6], &[TWO; 6]], 2),
            };
            let value = block(e, 0x18, &[HALF, ONE, TWO, 0, NAN, MINUS_ONE]);
            vec![v, value]
        })
        .run()
        .assert_same();
    // The checked insert: into an empty vector, at the start, in the middle, at the end; and with a
    // proxy that is not the vector's.
    Diff::new(entry!(
        0x00b1_54d0,
        branch::insert_flare(Ptr, Ptr, u32, u32, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        world(e);
        let v = block(e, 0x18, &[]);
        let which = c.word(0);
        let data = if which == 0 {
            vector(e, v, 0x18, &[], 0)
        } else {
            vector(e, v, 0x18, &[&[ONE; 6], &[TWO; 6], &[HALF; 6]], 3)
        };
        let proxy = e.mem.u32(v);
        let (position, proxy) = match which {
            0 => (data, proxy),
            1 => (data, proxy),
            2 => (data + 0x18, proxy),
            3 => (data + 0x48, proxy),
            _ => (data + 0x18, proxy + 4),
        };
        let out = block(e, 8, &[0x5555_5555, 0x5555_5555]);
        let value = block(e, 0x18, &[HALF, ONE, TWO, 0, NAN, MINUS_ONE]);
        vec![v, out, proxy, position, value]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_int_vector_code() {
    // `push_back` with room and without.
    Diff::new(entry!(0x00b1_5390, branch::push_int(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            match c.word(0) {
                0 => int_vector(e, v, &[], 0),
                1 => int_vector(e, v, &[3, 4], 2),
                _ => int_vector(e, v, &[3, 4], 0),
            };
            let value = block(e, 4, &[0x1234_5678]);
            vec![v, value]
        })
        .run()
        .assert_same();
    // `clear`, of an empty vector and of a full one.
    Diff::new(entry!(0x00b3_2350, branch::clear_ints(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            let values: &[u32] = if c.word(0) == 1 { &[1, 2, 3] } else { &[] };
            int_vector(e, v, values, 1);
            vec![v]
        })
        .run()
        .assert_same();
}

/// The string's members the forms family's tidy does in place (`_Eos`, `char_traits::assign`,
/// `_Myptr`, `max_size`, `_Inside`), as its own tests list them.
const STRING_IN_PLACE: [u32; 5] = [
    0x0044_a880,
    0x0044_a8c0,
    0x0044_a970,
    0x0044_a9d0,
    0x0044_ab90,
];

#[test]
fn speedtree_parse_branch_parameter() {
    // An allocation that fails (`operator new` answering null), and one that works with the parsed
    // string inline or on the heap (the forms family's tidy frees it).
    Diff::new(entry!(0x00b1_3970, branch::parse_branch_parameter(Ptr) -> Ptr))
        .family(&leaf::LEAVES)
        .goes_by_address(&CRT_CALLS)
        .max_calls(20_000)
        .family(&forms::FORMS)
        .ignore_calls(&STRING_IN_PLACE)
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            e.register(SPLINE_CONSTRUCT, spline_construct);
            match c.word(0) {
                0 => e.register(OPERATOR_NEW, |_, _| ret(0)),
                2 => e.mem.set_u32(HEAP_STRING, 1),
                _ => {}
            }
            vec![block(e, 0x20, &[0x4444_4444])]
        })
        .run()
        .assert_same();
}

// ---- The leaves ----

/// A leaf texture (0x54 bytes): the blossom flag, the colour (`+4`..`+0xc`), the radius (`+0x10`),
/// the two sizes (`+0x48`, `+0x4c`).
fn texture(blossom: u32, size: [u32; 2], radius: u32) -> Vec<u32> {
    let mut t = vec![0u32; 0x15];
    t[0] = blossom;
    t[1] = 0x3f19_999a;
    t[2] = 0x3e99_999a;
    t[3] = 0x3dcc_cccd;
    t[4] = radius;
    t[0x12] = size[0];
    t[0x13] = size[1];
    t
}

/// The leaf info at `[m_pLeafInfo]` (0x44 bytes): the dim flag (`+0`), the dim strength (`+4`),
/// the shade strength (`+8`), the collision rule (`+0xc`), the textures (`+0x10`), the spacing
/// (`+0x28`), the blossom distance (`+0x2c`), weighting (`+0x30`) and level (`+0x34`), the texture
/// count (`+0x40`).
struct LeafInfo<'a> {
    dim: u32,
    rule: u32,
    textures: &'a [Vec<u32>],
    spacing: u32,
    blossom: [u32; 3],
    count: u32,
}

const PLAIN_LEAVES: LeafInfo<'static> = LeafInfo {
    dim: 1,
    rule: 0,
    textures: &[],
    spacing: 0x3fc0_0000,
    blossom: [0x3e80_0000, 0x3f40_0000, 0],
    count: 4,
};

fn leaf_info(e: &mut Engine, info: &LeafInfo) -> u32 {
    let at = heap(e, 0x44, &[info.dim, 0x3e4c_cccd, 0x3f19_999a, info.rule]);
    let refs: Vec<&[u32]> = info.textures.iter().map(|t| t.as_slice()).collect();
    vector(e, at + 0x10, 0x54, &refs, 0);
    words(
        e,
        at + 0x28,
        &[
            info.spacing,
            info.blossom[0],
            info.blossom[1],
            info.blossom[2],
        ],
    );
    e.mem.set_u32(at + 0x40, info.count);
    e.mem.set_u32(LEAF_INFO, at);
    at
}

/// Textures: a blossom, two plain ones, a blossom, with assorted sizes.
fn textures() -> Vec<Vec<u32>> {
    vec![
        texture(1, [ONE, 0x3fc0_0000], 0x3e4c_cccd),
        texture(0, [0x4000_0000, ONE], 0x3dcc_cccd),
        texture(0, [ONE, ONE], 0),
        texture(1, [NAN, HALF], 0x3e80_0000),
    ]
}

#[test]
fn speedtree_build_blossom_vectors() {
    // No textures, or the four; the index vectors empty or holding words already.
    Diff::new(entry!(0x00b1_3a40, branch::build_blossom_vectors(Ptr)))
        .tree()
        .inputs(&[Input::Flag, Input::Flag])
        .setup(|e, c| {
            world(e);
            let t = textures();
            let list: &[Vec<u32>] = if c.word(0) == 1 { &t } else { &[] };
            leaf_info(
                e,
                &LeafInfo {
                    textures: list,
                    ..PLAIN_LEAVES
                },
            );
            let held: &[u32] = if c.word(1) == 1 { &[9, 8] } else { &[] };
            int_vector(e, BLOSSOM_INDICES, held, 1);
            int_vector(e, NON_BLOSSOM_INDICES, held, 0);
            vec![0x1234]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_is_blossom() {
    // The blossom level (0, 1 or 3); the node (none, a root, a branch two deep); the distance below
    // the percent or not (and NaN); the weighting against the draw.
    Diff::new(entry!(0x00b1_3b50, branch::is_blossom(Ptr, Ptr, f32) -> bool))
        .tree()
        .inputs(&[
            Input::Of(&[0, 1, 3]),
            Input::Of(&[0, 1, 2]),
            Input::Of(&[0x3e80_0000, 0x3f60_0000, NAN, 0]),
            Input::Of(&[0, 0x3f00_0000, ONE, NAN]),
            Input::F32Swept(0x3f40_0000),
        ])
        .max_cases(300)
        .float_sweep(16)
        .setup(|e, c| {
            world(e);
            leaf_info(
                e,
                &LeafInfo {
                    blossom: [c.word(2), c.word(3), c.word(0)],
                    ..PLAIN_LEAVES
                },
            );
            let node = match c.word(1) {
                0 => 0,
                1 => branch(e, 0, 0x3f00_0000),
                _ => {
                    let root = branch(e, 0, 0x3e00_0000);
                    let mid = branch(e, root, 0x3f20_0000);
                    branch(e, mid, 0x3e80_0000)
                }
            };
            vec![0x1234, node, bits(c, 4)]
        })
        .run()
        .assert_same();
}

/// A leaf (0x4c bytes) at `position` (`+4`).
fn leaf_at(e: &mut Engine, position: [u32; 3]) -> u32 {
    let l = block(e, 0x4c, &[0x0101_0101]);
    words(e, l + 4, &position);
    l
}

#[test]
fn speedtree_leaf_is_clear() {
    // No textures; the texture (the larger size first, second or NaN); the point inside or outside
    // a leaf's box on each axis (and on its edge), with none, one or three leaves listed.
    Diff::new(entry!(
        0x00b1_4280,
        branch::leaf_is_clear(Ptr, Ptr, u32, Ptr) -> bool
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 1, 2, 3]),
        Input::Of(&[0, 1, 2, 3, 4]),
        Input::Of(&[0, 1, 3]),
        Input::F32Swept(0x3f40_0000),
    ])
    .max_cases(400)
    .float_sweep(24)
    .setup(|e, c| {
        world(e);
        let t = textures();
        let list: &[Vec<u32>] = if c.word(0) == 0 { &[] } else { &t };
        leaf_info(
            e,
            &LeafInfo {
                textures: list,
                ..PLAIN_LEAVES
            },
        );
        let index = c.word(0).saturating_sub(1);
        // The texture's half width is 1.5 * 1.5 = 2.25 for the first: offsets inside, on the edge,
        // outside on x, y or z.
        let offset = [
            [ONE, 0, 0],
            [0x4010_0000, 0, 0],
            [0, 0x4040_0000, 0],
            [0, 0, 0xc040_0000],
            [bits(c, 3), bits(c, 3), bits(c, 3)],
        ][c.word(1) as usize];
        let point = block(e, 12, &[ONE, TWO, 0x4040_0000]);
        let leaves: Vec<u32> = (0..c.word(2))
            .map(|k| {
                let p = [ONE, TWO, 0x4040_0000].map(f);
                let o = offset.map(|w| f(w) * (k + 1) as f32);
                leaf_at(
                    e,
                    [
                        (p[0] + o[0]).to_bits(),
                        (p[1] + o[1]).to_bits(),
                        (p[2] + o[2]).to_bits(),
                    ],
                )
            })
            .collect();
        let list = block(e, 0x18, &[]);
        int_vector(e, list, &leaves, 0);
        vec![0x1234, point, index, list]
    })
    .run()
    .assert_same();
}

#[test]
fn rounding_leaf_is_clear() {
    // A half width of 2^-30 around a leaf at the point itself: `point < leaf + half` holds at 53
    // bits and fails at 24 (the sum rounds back to the leaf's own coordinate).
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x00b1_4280,
            branch::leaf_is_clear(Ptr, Ptr, u32, Ptr) -> bool
        ))
        .tree()
        .by(base)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            world(e);
            let t = vec![texture(0, [ONE, ONE], 0)];
            leaf_info(
                e,
                &LeafInfo {
                    textures: &t,
                    spacing: 0x3080_0000,
                    ..PLAIN_LEAVES
                },
            );
            let point = block(e, 12, &[ONE, ONE, ONE]);
            let l = leaf_at(e, [ONE, ONE, ONE]);
            let list = block(e, 0x18, &[]);
            int_vector(e, list, &[l], 0);
            vec![0x1234, point, 0, list]
        })
        .run()
        .assert_same();
    }
}

/// The leaf configurations of `MakeLeaf`'s tests: no textures; no blossoms and two other indices;
/// a blossom drawn from two (the leaf a blossom); one blossom index but the leaf no blossom and no
/// other index; a blossom drawn from three; one other index only.
const LEAF_CASES: &[u32] = &[0, 1, 2, 3, 4, 5];

/// Sets up the leaf info and index vectors of leaf configuration `which` (rule `rule`, dimmed or
/// not); answers whether a leaf is to be made at all.
fn leaf_world(e: &mut Engine, which: u32, rule: u32, dim: u32) {
    let t = textures();
    let list: &[Vec<u32>] = if which == 0 { &[] } else { &t };
    // A blossom distance of 0 below any percent and a weighting of 1 above any draw: a blossom;
    // a distance of 2: none.
    let blossom = match which {
        2 | 4 => [0, ONE, 0],
        _ => [TWO, ONE, 0],
    };
    leaf_info(
        e,
        &LeafInfo {
            dim,
            rule,
            textures: list,
            blossom,
            ..PLAIN_LEAVES
        },
    );
    let (blossoms, others): (&[u32], &[u32]) = match which {
        1 => (&[], &[2, 5]),
        2 => (&[0, 7], &[2]),
        3 => (&[6], &[]),
        4 => (&[0, 6, 7], &[3]),
        5 => (&[], &[4]),
        _ => (&[], &[]),
    };
    int_vector(e, BLOSSOM_INDICES, blossoms, 0);
    int_vector(e, NON_BLOSSOM_INDICES, others, 0);
}

#[test]
fn speedtree_make_leaf() {
    // The configurations; the collision rule (none, the local leaves, `leaves`) with the point
    // clear of the listed leaf or inside its box; dimmed or not; the start at the origin (its fast
    // length below 0.0001) or away.
    Diff::new(entry!(
        0x00b1_3c10,
        branch::make_leaf(Ptr, Ptr, f32, Ptr, Ptr, Ptr, f32, i32, Ptr)
    ))
    .tree()
    .inputs(&[
        Input::Of(LEAF_CASES),
        Input::Of(&[0, 1, 2]),
        Input::Flag,
        Input::Flag,
        Input::Flag,
        Input::F32Swept(0x3f2a_aaab),
        Input::F32Swept(0x3f4c_cccd),
    ])
    .max_cases(90)
    .float_sweep(8)
    .setup(|e, c| {
        world(e);
        leaf_world(e, c.word(0), c.word(1), c.word(3));
        let position = block(e, 12, &[ONE, TWO, 0x4040_0000]);
        let blocking = if c.word(2) == 1 {
            leaf_at(e, [ONE, TWO, 0x4040_0000])
        } else {
            leaf_at(e, [0x4200_0000, TWO, 0x4040_0000])
        };
        int_vector(e, LOCAL_LEAVES, &[blocking], 2);
        let leaves = block(e, 0x18, &[]);
        int_vector(e, leaves, &[blocking], 0);
        let root = branch(e, 0, 0x3e80_0000);
        let node = branch(e, root, 0x3f40_0000);
        let start = if c.word(4) == 1 {
            block(e, 12, &[0, 0, 0])
        } else {
            block(e, 12, &[0x3f99_999a, 0xbf00_0000, 0x3e80_0000])
        };
        let direction = block(e, 12, &[0x3f13_cd3a, 0x3f13_cd3a, 0x3f13_cd3a]);
        vec![
            0x1234,
            position,
            bits(c, 5),
            node,
            start,
            direction,
            bits(c, 6),
            7,
            leaves,
        ]
    })
    .run()
    .assert_same();
}

/// A flare (`SIdvBranchFlare`): the angle, the radial influence, its exponent, the length
/// influence (`+0xc`), its exponent and the distance (`+0x14`).
fn flare(e: &mut Engine, w: [u32; 6]) -> u32 {
    block(e, 0x18, &w)
}

#[test]
fn speedtree_flare_influence() {
    // The flare's angle against the ring angle: near, or more than pi apart either way; the
    // radial influence above or below the distance; the length influence above or below the param.
    Diff::new(entry!(
        0x00b1_4980,
        branch::flare_influence(Ptr, f32, f32) -> f32
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0x3f00_0000, 0x40a0_0000, 0x3dcc_cccd, NAN]),
        Input::Of(&[0x3f80_0000, 0x40c0_0000, 0x3e4c_cccd]),
        Input::Of(&[ONE, 0x3e80_0000]),
        Input::Of(&[0x3f40_0000, TWO, 0x3e80_0000]),
        Input::F32Swept(0x3f00_0000),
        Input::F32Swept(0x4000_0000),
    ])
    .max_cases(300)
    .float_sweep(24)
    .setup(|e, c| {
        world(e);
        let at = flare(
            e,
            [
                c.word(1),
                c.word(2),
                bits(c, 5),
                c.word(3),
                0x3fc0_0000,
                0x3f99_999a,
            ],
        );
        vec![at, c.word(0), bits(c, 4)]
    })
    .run()
    .assert_same();
}

#[test]
fn rounding_flare_influence() {
    // `1 - distance / radial`: 0x3cf5b740 rounded each step, 0x3cf5b743 once (the angles 0 and the
    // distance, the radial influence 0x3f091354); and `influence * pow * pow` with the powers of
    // exponent 1 and the influence chosen so the product parts too.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x00b1_4980,
            branch::flare_influence(Ptr, f32, f32) -> f32
        ))
        .tree()
        .by(base)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            world(e);
            let at = flare(e, [0, 0x3f09_1354, ONE, 0x4059_a9e2, ONE, 0xbf4c_f3e1]);
            vec![at, 0x3f04_f6c7, 0]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn speedtree_wind_helpers() {
    // The marker level matched or not.
    Diff::new(entry!(
        0x00b1_4ae0,
        branch::wind_at_marker(Ptr, i32, f32, f32) -> f32
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 1, 2]),
        Input::F32,
        Input::F32Swept(0x3f4c_cccd),
    ])
    .float_sweep(32)
    .setup(|e, c| {
        world(e);
        vec![0x1234, c.word(0), bits(c, 1), bits(c, 2)]
    })
    .run()
    .assert_same();
    Diff::new(entry!(0x00b1_4b10, branch::wind_blend(Ptr, f32, f32) -> f32))
        .tree()
        .inputs(&[Input::F32, Input::F32Swept(0x3f4c_cccd)])
        .float_sweep(32)
        .setup(|e, c| {
            world(e);
            vec![0x1234, bits(c, 0), bits(c, 1)]
        })
        .run()
        .assert_same();
}

#[test]
fn rounding_wind_helpers() {
    // `1 - a * b`: 0x3f6b8f52 rounded each step, 0x3f6b8f51 once; `(0 - a) * b + a`: 0x3e2cc8c6
    // against 0x3e2cc8c5.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x00b1_4ae0,
            branch::wind_at_marker(Ptr, i32, f32, f32) -> f32
        ))
        .tree()
        .by(base)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            world(e);
            vec![0x1234, 1, 0x3e84_66b0, 0x3e9e_15f2]
        })
        .run()
        .assert_same();
        Diff::new(entry!(0x00b1_4b10, branch::wind_blend(Ptr, f32, f32) -> f32))
            .tree()
            .by(base)
            .inputs(&[Input::Flag])
            .setup(|e, _| {
                world(e);
                vec![0x1234, 0x3edd_5a20, 0x3f1c_15c4]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn speedtree_random_between() {
    Diff::new(entry!(0x00b1_4e90, branch::random_between(f32, f32) -> f32))
        .tree()
        .inputs(&[
            Input::F32,
            Input::F32Swept(0x40a0_0000),
            Input::Of(&[1, 77]),
        ])
        .float_sweep(32)
        .setup(|e, c| {
            world(e);
            e.mem.set_u32(RAND_STATE, c.word(2));
            vec![bits(c, 0), bits(c, 1)]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_blended_percent() {
    // No branch, a root, and chains of two and four.
    Diff::new(entry!(0x00b1_5110, branch::blended_percent(Ptr) -> f32))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2, 4]), Input::F32Swept(0x3f2a_aaab)])
        .float_sweep(24)
        .setup(|e, c| {
            world(e);
            let mut node = 0;
            for k in 0..c.word(0) {
                let percent = if k == 0 { 0x3e80_0000 } else { bits(c, 1) };
                node = branch(e, node, percent);
            }
            vec![node]
        })
        .run()
        .assert_same();
}

#[test]
fn rounding_blended_percent() {
    // `(1 - p) * q + p` at the second link: 0x3f7a741a rounded each step, 0x3f7a741b once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(0x00b1_5110, branch::blended_percent(Ptr) -> f32))
            .tree()
            .by(base)
            .inputs(&[Input::Flag])
            .setup(|e, _| {
                world(e);
                let root = branch(e, 0, 0);
                let mid = branch(e, root, 0x3f66_89a3);
                vec![branch(e, mid, 0x3f48_3c48)]
            })
            .run()
            .assert_same();
    }
}

/// A branch with `count` vertices (from `operator new`), each its index in floats: the position
/// `(i, 2i, -i)`, the radius `0.25 + i`, the running length from `lengths`.
fn branch_with_vertices(e: &mut Engine, count: u32, lengths: &[u32]) -> u32 {
    let b = branch(e, 0, 0);
    let vertices = if count == 0 {
        0
    } else {
        heap(e, 0x48 * count, &[])
    };
    for i in 0..count {
        let v = vertices + 0x48 * i;
        let x = i as f32;
        words(
            e,
            v + 0x0c,
            &[
                x.to_bits(),
                (2.0 * x).to_bits(),
                (-x).to_bits(),
                (0.25 + x).to_bits(),
            ],
        );
        let length = lengths
            .get(i as usize)
            .copied()
            .unwrap_or((x * 1.5).to_bits());
        e.mem.set_u32(v + 0x40, length);
    }
    e.mem.set_u32(b + 0x20, vertices);
    e.mem.set_u32(b + 0x24, count);
    b
}

#[test]
fn speedtree_compute_volume() {
    // No vertex array, and one, two and four vertices.
    Diff::new(entry!(0x00b1_4b40, branch::compute_volume(Ptr)))
        .tree()
        .family(&scene::SCENE)
        .inputs(&[Input::Of(&[0, 1, 2, 4])])
        .setup(|e, c| {
            world(e);
            vec![branch_with_vertices(e, c.word(0), &[])]
        })
        .run()
        .assert_same();
}

#[test]
fn rounding_compute_volume() {
    // At z = 0xbfa1c149, the distance is 0x40298d2c at both precisions and the volume is
    // 0x412fe289 on main, 0x412fe288 off main. At z = 0xbfa1c142, the distance itself rounds
    // differently (0x40298d2a on main, 0x40298d29 off main).
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(0x00b1_4b40, branch::compute_volume(Ptr)))
            .tree()
            .family(&scene::SCENE)
            .by(base)
            .inputs(&[Input::Of(&[0xbfa1_c149, 0xbfa1_c142])])
            .setup(|e, c| {
                world(e);
                let b = branch_with_vertices(e, 2, &[]);
                let v = e.mem.u32(b + 0x20);
                e.mem.set_u32(v + 0x18, 0x3f16_d94b);
                words(e, v + 0x48 + 0x14, &[c.word(0), 0x4063_d9b7]);
                vec![b]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn speedtree_fill_branch() {
    // No vertex array, one vertex, and four with the length before the first running length,
    // inside, on one, and past the last (none above it).
    Diff::new(entry!(0x00b1_4be0, branch::fill_branch(Ptr, Ptr, f32)))
        .tree()
        .inputs(&[
            Input::Of(&[0, 1, 2, 4]),
            Input::Of(&[0xbf80_0000, 0x3fc0_0000, 0x4040_0000, 0x4120_0000, NAN]),
            Input::F32Swept(0x3f4c_cccd),
        ])
        .float_sweep(16)
        .setup(|e, c| {
            world(e);
            let b = branch_with_vertices(e, c.word(0), &[0, ONE, bits(c, 2) | 0x4000_0000]);
            let out = block(e, 8, &[0x5555_5555, 0x5555_5555]);
            vec![b, out, c.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn rounding_fill_branch() {
    // `(length - lower) / (upper - lower)`: 0xc0a12b32 rounded each step, 0xc0a12b33 once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(0x00b1_4be0, branch::fill_branch(Ptr, Ptr, f32)))
            .tree()
            .by(base)
            .inputs(&[Input::Flag])
            .setup(|e, _| {
                world(e);
                let b = branch_with_vertices(e, 2, &[0x405e_2970, 0x407e_747c]);
                let out = block(e, 8, &[0, 0]);
                vec![b, out, 0x3f6e_110f]
            })
            .run()
            .assert_same();
    }
}

/// `rand` answering 7798, for the random float's rounding check.
fn rand_7798(_: &mut Engine, _: &[u32]) -> Ret {
    ret(7798)
}

#[test]
fn rounding_random_between() {
    // `unit * span + low` with `rand()` 7798, low 0x3f3dba85 and high 0xc03d3939: 0xbe0e3514 rounded
    // each step, 0xbe0e3512 once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(0x00b1_4e90, branch::random_between(f32, f32) -> f32))
            .tree()
            .by(base)
            .inputs(&[Input::Flag])
            .setup(|e, _| {
                world(e);
                e.register(RAND, rand_7798);
                vec![0x3f3d_ba85, 0xc03d_3939]
            })
            .run()
            .assert_same();
    }
}

// ---- The rings, normals, flares and strips ----

/// The second texture coordinate's flip flag (`00b0d7a0` answers it).
const FLIP_TEXTURE_V: u32 = 0x011f_8b79;

/// A geometry (0x190 bytes from `operator new`) made by its constructor with a wind engine (starting
/// matrix 2, span 3) and the retain flag, then given the weighting flag, the wind method and
/// `levels` detail levels (`SetNumLodLevels`, the translation).
fn geometry(e: &mut Engine, retain: u32, weighting: u32, method: u32, levels: u32) -> u32 {
    let wind = block(e, 0x44, &[]);
    words(e, wind + 0x28, &[2, 3]);
    let g = heap(e, 0x190, &[]);
    e.call(GEOMETRY_CONSTRUCT, &args![g, wind, retain]);
    e.mem.set_u8(g + 8, weighting as u8);
    e.mem.set_u32(g + 0x14, method);
    if levels > 0 {
        e.call(SET_NUM_LOD_LEVELS, &args![g, levels]);
    }
    // Room in the per-vertex vectors, so the pushes don't reallocate through the inserts.
    for (offset, size) in [
        (0x70, 4),
        (0x88, 4),
        (0xa0, 4),
        (0xb8, 4),
        (0xd0, 4),
        (0xe8, 4),
        (0x100, 4),
        (0x118, 4),
        (0x130, 1),
        (0x148, 4),
        (0x160, 4),
        (0x178, 1),
    ] {
        fill_vector(e, g + offset, size, 0, 0x400, |_| 0);
    }
    g
}

/// A vertex (0x48 bytes): direction, position, radius, transform rows, running length, weight.
fn vertex_block(e: &mut Engine, position: [u32; 3], radius: u32, rows: [[u32; 3]; 3]) -> u32 {
    let mut w = vec![0x3f13_cd3a, 0x3f13_cd3a, 0x3f13_cd3a];
    w.extend_from_slice(&position);
    w.push(radius);
    for row in rows {
        w.extend_from_slice(&row);
    }
    w.extend_from_slice(&[0x3fc0_0000, 0x3f40_0000]);
    block(e, 0x48, &w)
}

/// A transform with rows that are not unit.
const ROWS: [[u32; 3]; 3] = [
    [0x3f6a_0000, 0x3e00_0000, 0xbe80_0000],
    [0x3e4c_cccd, 0x3f75_c28f, 0x3e19_999a],
    [0xbe4c_cccd, 0x3dcc_cccd, 0x3f7a_e148],
];

/// The ring emitter with `segments` segments; the rest of the cases swept.
fn emit_ring_case(segments: &'static [u32]) {
    // The segments (0, 1, 3); no leaf info or one; the level squared or not; no flares, one, two;
    // the geometry weighting its vertices or not, retaining texture coordinates and flipping.
    Diff::new(entry!(
        0x00b1_4450,
        branch::emit_ring(Ptr, Ptr, f32, f32, i32, Ptr, Ptr, f32, u32, f32, i32)
    ))
    .tree()
    .inputs(&[
        Input::Of(segments),
        Input::Flag,
        Input::Flag,
        Input::Of(&[0, 1, 2]),
        Input::Flag,
        Input::Flag,
        Input::F32Swept(0x3f2a_aaab),
        Input::F32Swept(0x3e99_999a),
    ])
    .max_cases(16)
    .float_sweep(2)
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        if c.word(1) == 1 {
            let t = textures();
            leaf_info(
                e,
                &LeafInfo {
                    textures: &t,
                    ..PLAIN_LEAVES
                },
            );
        }
        e.mem.set_u8(FLIP_TEXTURE_V, c.word(5) as u8);
        let b = branch(e, 0, 0);
        let flares: [&[u32]; 2] = [
            &[
                0x3f80_0000,
                0x3f99_999a,
                ONE,
                0x4000_0000,
                HALF,
                0x3e99_999a,
            ],
            &[0x4080_0000, 0x4000_0000, TWO, 0x3f00_0000, ONE, 0xbe4c_cccd],
        ];
        vector(e, b + 0x38, 0x18, &flares[..c.word(3) as usize], 2);
        let g = geometry(e, c.word(5), c.word(4), 1, 1);
        let v = vertex_block(e, [ONE, TWO, 0x4040_0000], 0x3e99_999a, ROWS);
        let profile = spline(e, 0x3fc0_0000, 0x3f40_0000, 0x3e80_0000);
        vec![
            b,
            v,
            bits(c, 6),
            bits(c, 7),
            c.word(0),
            g,
            profile,
            0x3f19_999a,
            0x1234_5607,
            0x3e80_0000,
            c.word(2),
        ]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_emit_ring_no_segments() {
    emit_ring_case(&[0]);
}

#[test]
fn speedtree_emit_ring_one_segment() {
    emit_ring_case(&[1]);
}

#[test]
fn speedtree_emit_ring_three_segments() {
    emit_ring_case(&[3]);
}

#[test]
fn rounding_emit_ring() {
    // At angle 0 the ring is the transform's second row: `ring * radius + position` for x is
    // 0x3fab3280 rounded each step and 0x3fab327e once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x00b1_4450,
            branch::emit_ring(Ptr, Ptr, f32, f32, i32, Ptr, Ptr, f32, u32, f32, i32)
        ))
        .tree()
        .by(base)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            world(e);
            let b = branch(e, 0, 0);
            let g = geometry(e, 0, 0, 1, 1);
            let rows = [ROWS[0], [0x4015_f443, 0, 0], ROWS[2]];
            let v = vertex_block(e, [0xc059_0f0c, 0, 0], 0x4001_2c5e, rows);
            let profile = spline(e, ONE, ONE, ONE);
            vec![b, v, HALF, HALF, 0, g, profile, ONE, 0, 0, 0]
        })
        .run()
        .assert_same();
    }
}

/// A geometry whose coordinate vector holds `count` triples starting two triples into its block
/// (so an index of -1 or -2 still reads the geometry's own memory).
fn geometry_with_coords(e: &mut Engine, count: u32) -> u32 {
    let g = geometry(e, 0, 0, 1, 0);
    let storage = heap(e, 12 * (count + 2), &[]);
    for i in 0..3 * (count + 2) {
        let value = (i as f32 * 0.37 - 2.0).to_bits();
        e.mem.set_u32(storage + 4 * i, value);
    }
    let first = storage + 24;
    words(
        e,
        g + 0x88 + 0x0c,
        &[first, first + 12 * count, first + 12 * count],
    );
    g
}

#[test]
fn speedtree_emit_normals() {
    // One to three rings of one to four points (ring length 0 to 3), starting at offset 0 or 2.
    Diff::new(entry!(0x00b1_4ed0, branch::emit_normals(Ptr, Ptr, u16)))
        .tree()
        .inputs(&[Input::Of(&[1, 3]), Input::Of(&[0, 3]), Input::Of(&[0, 2])])
        .max_calls(100_000)
        .setup(|e, c| {
            world(e);
            let b = branch(e, 0, 0);
            e.mem.set_u32(b + 0x24, c.word(0));
            e.mem.set_u32(b + 0x2c, c.word(2));
            let g = geometry_with_coords(e, 24);
            vec![b, g, c.word(1)]
        })
        .run()
        .assert_same();
}

/// A branch info (0x74 bytes): the cross-section segments, the segments, the first and last
/// branch, the frequency, the tiles and their flags, the twist, the packing exponent, the flares
/// and their parameters (`+0x28`..`+0x4c`), and the nine splines (`+0x50`..`+0x70`), each a
/// [`spline`] of `(a, b, scale)`.
struct Info {
    cross: u32,
    segments: u32,
    first: u32,
    last: u32,
    frequency: u32,
    flags: u32,
    flares: u32,
}

const INFO: Info = Info {
    cross: 3,
    segments: 2,
    first: 0x3e80_0000,
    last: 0x3f40_0000,
    frequency: 0x4000_0000,
    flags: 0,
    flares: 2,
};

/// A spline (`this`): the fields at `this`, `this + 4` and `this + 8`, with empty vectors, so
/// `Evaluate` and `ScaledVariance` answer 0 (their sample table is not 500 long).
fn spline(e: &mut Engine, a: u32, b: u32, scale: u32) -> u32 {
    block(e, 0x84, &[a, b, scale])
}

fn info_block(e: &mut Engine, info: &Info) -> u32 {
    let at = block(e, 0x74, &[]);
    words(
        e,
        at,
        &[
            info.cross,
            info.segments,
            info.first,
            info.last,
            info.frequency,
            0x3f80_0000,
            0x4000_0000,
            info.flags,
            0x3e99_999a,
            0x3fc0_0000,
            info.flares,
            0x3f40_0000,
            0x3f19_999a,
            0x3dcc_cccd,
            0x4000_0000,
            0x3f00_0000,
            0x3e4c_cccd,
            0x3f00_0000,
            0x3e00_0000,
            0x3fc0_0000,
        ],
    );
    let splines = [
        spline(e, 0x3e4c_cccd, 0x3dcc_cccd, 0x4120_0000), // disturbance
        spline(e, 0x3e99_999a, 0xbe4c_cccd, 0),           // gravity
        spline(e, 0x3f00_0000, 0x3e4c_cccd, 0),           // flexibility
        spline(e, ONE, 0xbf00_0000, 0),                   // flexibility scale
        spline(e, 0x4120_0000, 0x40a0_0000, 0),           // length
        spline(e, 0x3e4c_cccd, 0x3dcc_cccd, 0),           // radius
        spline(e, ONE, 0xbf40_0000, 0),                   // radius scale
        spline(e, 0x41f0_0000, 0x4120_0000, 0),           // start angle
        spline(e, 0x3f00_0000, 0x3e80_0000, 0),           // angle profile
    ];
    words(e, at + 0x50, &splines);
    at
}

#[test]
fn speedtree_build_flares() {
    // No flares, one, three; the start drawn near the period (so later angles wrap) or near zero;
    // the flare vector with room or without.
    Diff::new(entry!(0x00b1_4ca0, branch::build_flares(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 3]), Input::Of(&[1, 9]), Input::Flag])
        .max_calls(100_000)
        .setup(|e, c| {
            world(e);
            e.mem.set_u32(RAND_STATE, c.word(1));
            let b = branch(e, 0, 0);
            if c.word(2) == 1 {
                vector(e, b + 0x38, 0x18, &[], 4);
            }
            let info = info_block(
                e,
                &Info {
                    flares: c.word(0),
                    ..INFO
                },
            );
            vec![b, info]
        })
        .run()
        .assert_same();
}

/// `rand` answering 128 every time, for the flare builder's rounding check.
fn rand_128(_: &mut Engine, _: &[u32]) -> Ret {
    ret(128)
}

#[test]
fn rounding_build_flares() {
    // A period of 10 and four flares, every draw `rand()` 128: the start 0x3d200140 and the factor
    // 0x3ff05001, so the fourth flare's angle `factor * 3 + start` is 0x40b57c04 rounded each step
    // and 0x40b57c03 once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(0x00b1_4ca0, branch::build_flares(Ptr, Ptr)))
            .tree()
            .by(base)
            .inputs(&[Input::Flag])
            .setup(|e, _| {
                world(e);
                e.register(RAND, rand_128);
                e.mem.set_u32(ANGLE_PERIOD, 0x4120_0000);
                let b = branch(e, 0, 0);
                let info = info_block(e, &Info { flares: 4, ..INFO });
                vec![b, info]
            })
            .run()
            .assert_same();
    }
}

#[test]
fn speedtree_build_strips() {
    // Cross-section segments 0 to 3; one to three vertices; detail level 0 or 1; starting offsets.
    Diff::new(entry!(0x00b1_35a0, branch::build_strips(Ptr, u16, Ptr)))
        .tree()
        .inputs(&[
            Input::Of(&[0, 1, 3]),
            Input::Of(&[1, 3]),
            Input::Flag,
            Input::Of(&[5]),
        ])
        .max_calls(100_000)
        .setup(|e, c| {
            world(e);
            let b = branch(e, 0, 0);
            e.mem.set_u16(b + 0x28, c.word(0) as u16);
            e.mem.set_u32(b + 0x24, c.word(1));
            e.mem.set_u32(b + 0x2c, c.word(3));
            let g = geometry(e, 0, 0, 1, 2);
            vec![b, c.word(2), g]
        })
        .run()
        .assert_same();
}

// ---- The buds and the branches ----

/// The branch info list (`m_vBranchInfo`): `infos`, with room for two more holding the last one
/// (so an index past the count reads an info after the invalid-parameter call).
fn branch_infos(e: &mut Engine, infos: &[u32]) {
    let last = infos.last().copied().unwrap_or(0);
    int_vector(e, BRANCH_INFO_LIST, infos, 2);
    let data = e.mem.u32(BRANCH_INFO_LIST + 0x0c);
    let n = infos.len() as u32;
    words(e, data + 4 * n, &[last, last]);
}

#[test]
fn speedtree_compute_bud() {
    // The parent (none, one without vertices, one with); the blossom level (0, 1, 3: the ancestor
    // walk ends on a branch or runs out); the info index in range or past it; a short length
    // (the minimum wins) or a long one.
    Diff::new(entry!(
        0x00b1_3100,
        branch::compute_bud(Ptr, Ptr, f32, u32, Ptr, f32, Ptr, Ptr, Ptr, f32, i32)
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 1, 2]),
        Input::Of(&[0, 1, 3]),
        Input::Flag,
        Input::Of(&[0x3c23_d70a, 0x4120_0000]),
        Input::F32Swept(0x3f2a_aaab),
        Input::F32Swept(0x3f4c_cccd),
    ])
    .max_cases(40)
    .float_sweep(4)
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        leaf_world(e, 1, 0, 1);
        let leaf = e.mem.u32(LEAF_INFO);
        e.mem.set_u32(leaf + 0x34, c.word(1));
        let info = info_block(e, &INFO);
        e.mem.set_u32(e.mem.u32(info + 0x60), c.word(3));
        branch_infos(e, &[info]);
        let root = branch(e, 0, 0x3f00_0000);
        let mid = branch(e, root, 0x3e80_0000);
        let parent = match c.word(0) {
            0 => 0,
            1 => {
                e.mem.set_u32(mid + 0x24, 0);
                mid
            }
            _ => {
                let v = vertex_block(e, [0x4040_0000, ONE, TWO], ONE, ROWS);
                e.mem.set_u32(mid + 0x20, v);
                e.mem.set_u32(mid + 0x24, 1);
                let rv = vertex_block(e, [0xc000_0000, HALF, ONE], ONE, ROWS);
                e.mem.set_u32(root + 0x20, rv);
                e.mem.set_u32(root + 0x24, 1);
                mid
            }
        };
        let this = branch(e, parent, 0x3f00_0000);
        let position = block(e, 12, &[ONE, TWO, 0x4040_0000]);
        let matrix = block(e, 0x24, &ROWS.concat());
        let axis = block(e, 12, &[0x3f13_cd3a, 0, 0x3f50_0000]);
        let leaves = block(e, 0x18, &[]);
        int_vector(e, leaves, &[], 4);
        let index = if c.word(2) == 1 { 2 } else { 0 };
        vec![
            this,
            parent,
            0x40a0_0000,
            index,
            position,
            bits(c, 4),
            matrix,
            axis,
            leaves,
            bits(c, 5),
            3,
        ]
    })
    .run()
    .assert_same();
}

/// The frond engine at `[011f8c00]` (its flag at `+0x4c`, its level at `+0x48`).
fn frond_engine(e: &mut Engine, on: bool, level: u32) {
    let at = block(e, 0x84, &[]);
    e.mem.set_u32(at + 0x48, level);
    e.mem.set_u8(at + 0x4c, u8::from(on));
    e.mem.set_u32(FROND_ENGINE, at);
    // The guide, guide-lod and texture vectors with real proxies, as the constructor makes them.
    vector(e, at + 8, 0x38, &[], 0);
    vector(e, at + 0x20, 0x18, &[], 0);
    vector(e, at + 0x50, 0x2c, &[], 0);
}

/// The branch computations' cases: the level (0, the marker 1, the last 2); the frond guide (off,
/// from level 1); the wind blend flag; the expand flag; the radius cap (none, one below the radius);
/// the tile and offset flags; one vertex only (no segments); the seed's parity.
struct Grow {
    level: u32,
    frond: bool,
    blend: bool,
    expand: bool,
    cap: u32,
    flags: u32,
    segments: u32,
    seed: u32,
}

fn grow_world(e: &mut Engine, g: &Grow) -> Vec<u32> {
    grow_world_with(e, g, false)
}

/// [`grow_world`] on [`world_crt`] when `crt_direct`.
fn grow_world_with(e: &mut Engine, g: &Grow, crt_direct: bool) -> Vec<u32> {
    world_with(e, crt_direct);
    // The random generator is already seeded, so its constructor does not read the clock.
    e.mem.set_u8(0x011f_8eb8, 1);
    leaf_world(e, 4, 2, 1);
    frond_engine(e, g.frond, 1);
    e.mem.set_u8(WIND_BLEND_FLAG, u8::from(g.blend));
    e.mem.set_u8(EXPAND_LAST_FLAG, u8::from(g.expand));
    int_vector(e, LOCAL_LEAVES, &[], 4);
    let infos: Vec<u32> = (0..3)
        .map(|k| {
            info_block(
                e,
                &Info {
                    segments: g.segments,
                    flags: g.flags,
                    // Two children of the trunk, one of each branch, two buds on each twig (the
                    // lengths are about 100).
                    frequency: if k == 1 { 0x3dcc_cccd } else { 0x3e4c_cccd },
                    ..INFO
                },
            )
        })
        .collect();
    branch_infos(e, &infos);
    let this = branch(e, 0, 0);
    if g.seed == 1 {
        add_child(e, this, 0);
    }
    let position = block(e, 12, &[ONE, TWO, 0x4040_0000]);
    let matrix = block(e, 0x24, &ROWS.concat());
    let direction = block(e, 12, &[0, 0, ONE]);
    let geometry = geometry(e, 1, 1, 1, 1);
    let leaves = block(e, 0x18, &[]);
    int_vector(e, leaves, &[], 8);
    vec![
        this,
        g.seed,
        0x4120_0000,
        g.level,
        position,
        0x3f00_0000,
        0x3e80_0000,
        matrix,
        direction,
        geometry,
        leaves,
        0x3f40_0000,
        9,
        g.cap,
    ]
}

const GROWS: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9];

fn grow_case(k: u32) -> Grow {
    let plain = Grow {
        level: 0,
        frond: false,
        blend: false,
        expand: true,
        cap: 0,
        flags: 0,
        segments: 2,
        seed: 0,
    };
    match k {
        0 => plain,
        1 => Grow { level: 1, ..plain },
        2 => Grow { level: 2, ..plain },
        3 => Grow {
            level: 2,
            expand: false,
            ..plain
        },
        4 => Grow {
            frond: true,
            ..plain
        },
        5 => Grow {
            level: 1,
            frond: true,
            blend: true,
            ..plain
        },
        6 => Grow {
            blend: true,
            seed: 1,
            ..plain
        },
        7 => Grow {
            cap: 0x3c23_d70a,
            flags: 0x0001_0101,
            ..plain
        },
        8 => Grow {
            segments: 0,
            ..plain
        },
        _ => Grow {
            level: 1,
            cap: 0x4120_0000,
            flags: 0x0000_0100,
            seed: 1,
            ..plain
        },
    }
}

/// One of the branch computation's cases: a whole tree below it, so one test each (they run side
/// by side).
fn compute_case(k: usize) {
    Diff::new(entry!(
        0x00b1_1050,
        branch::compute(Ptr, i32, f32, i32, Ptr, f32, f32, Ptr, Ptr, Ptr, Ptr, f32, i32, f32)
    ))
    .tree()
    .family(&scene::SCENE)
    .inputs(&[Input::Of(&GROWS[k..=k])])
    .max_calls(1_000_000)
    .setup(|e, c| grow_world(e, &grow_case(c.word(0))))
    .run()
    .assert_same();
}

#[test]
fn speedtree_compute_trunk() {
    Diff::new(entry!(
        0x00b1_1050,
        branch::compute(Ptr, i32, f32, i32, Ptr, f32, f32, Ptr, Ptr, Ptr, Ptr, f32, i32, f32)
    ))
    .tree()
    .family(&scene::SCENE)
    .inputs(&[Input::Of(&GROWS[..1])])
    .max_calls(1_000_000)
    .setup(|e, c| grow_world(e, &grow_case(c.word(0))))
    .run()
    .assert_same();
}

#[test]
fn speedtree_compute_marker_level() {
    compute_case(1);
}

#[test]
fn speedtree_compute_last_level() {
    compute_case(2);
}

#[test]
fn speedtree_compute_last_level_unexpanded() {
    compute_case(3);
}

#[test]
fn speedtree_compute_frond_guide() {
    compute_case(4);
}

#[test]
fn speedtree_compute_frond_guide_below() {
    compute_case(5);
}

#[test]
fn speedtree_compute_wind_blend() {
    compute_case(6);
}

#[test]
fn speedtree_compute_radius_cap() {
    compute_case(7);
}

#[test]
fn speedtree_compute_no_segments() {
    compute_case(8);
}

#[test]
fn speedtree_compute_capped_branch() {
    compute_case(9);
}

// ---- The indexed geometry ----

/// Floats the geometry's arrays copy (through the x87 or as words): an ordinary one, a signalling
/// and a quiet NaN, -0 and the smallest denormal.
const COPY_FLOATS: &[u32] = &[ONE, 0x7f80_0001, NAN, 0x8000_0000, 1];

/// A colour channel whose product with 255 parts by precision (see [`rounding_pack_color`]).
const PACK_PARTS: u32 = 0x3f81_0101;
/// The wind blend's rotated coordinate, original coordinate and weight that part by precision.
const WIND_MOVED: u32 = 0x3f4b_f626;
const WIND_FROM: u32 = 0x406b_ca43;
const WIND_WEIGHT: u32 = 0xc048_080e;

/// Gives the vector at `at` (its proxy kept) `count` elements of `size` bytes, element `i` from
/// `word(i)` for each word, with `spare` elements of room more, its storage from `operator new`.
fn fill_vector(
    e: &mut Engine,
    at: u32,
    size: u32,
    count: u32,
    spare: u32,
    word: impl Fn(u32) -> u32,
) {
    let capacity = count + spare;
    let data = if capacity == 0 {
        0
    } else {
        heap(e, size * capacity, &[])
    };
    for i in 0..size * count / 4 {
        e.mem.set_u32(data + 4 * i, word(i));
    }
    words(
        e,
        at + 0x0c,
        &[data, data + size * count, data + size * capacity],
    );
}

/// A float with full mantissa bits for word `i` of a filled vector.
fn float_word(i: u32) -> u32 {
    ((i as f32) * 0.618_034 - 1.25).to_bits()
}

#[test]
fn speedtree_set_num_lod_levels() {
    // A fresh geometry or one with two levels already; zero, one or three levels.
    Diff::new(entry!(
        0x00b2_fb30,
        indexedgeometry::set_num_lod_levels(Ptr, u16)
    ))
    .tree()
    // The row vector the resizes insert from and tidy: the translation builds it in its own frame
    // and hands that area to the resize in place, the native builds it in a local and passes its
    // six words, which the resize's entry lays out in an area of its own. The two are other locals,
    // so the row's inserts and tidies are left out of the call comparison (the memory they leave
    // still compares) and a stack address stored in memory compares as one.
    .ignore_calls(&[0x00b3_3bd0, 0x00b3_4d90, 0x00b3_4450, 0x00b1_7f50])
    .local_at(0x00b3_36a0, 0, 0x18)
    .inputs(&[Input::Of(&[0, 2]), Input::Of(&[0, 1, 3])])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let g = geometry(e, 0, 0, 1, c.word(0));
        vec![g, c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_transform_coords() {
    // No coordinates, one triple, three; weighting off or on, with no original coordinates or with
    // them.
    Diff::new(entry!(
        0x00b2_fc50,
        indexedgeometry::transform_coords(Ptr, Ptr)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 3]), Input::Flag, Input::Flag])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let n = c.word(0);
        let g = geometry(e, 0, c.word(1), 1, 0);
        fill_vector(e, g + 0x88, 12, n, 0, float_word);
        let originals = if c.word(2) == 1 { n } else { 0 };
        fill_vector(e, g + 0xa0, 12, originals, 0, |i| float_word(i + 40));
        let matrix = block(
            e,
            0x40,
            &(0..16).map(|i| float_word(i + 7)).collect::<Vec<_>>(),
        );
        vec![g, matrix]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_add_strip() {
    // Level 0 or 1 of two; the strip counter at 0 or 2; a length of 2 or 300.
    Diff::new(entry!(
        0x00b2_fdc0,
        indexedgeometry::add_strip(Ptr, u16, u32, u16)
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Of(&[0, 2]), Input::Of(&[2, 300])])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let g = geometry(e, 0, 0, 1, 2);
        e.mem.set_u16(g + 0x26, c.word(1) as u16);
        vec![g, c.word(0), 0x00ab_cdef, c.word(2)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_colors() {
    // The packed colour of three channels (a NaN, the edges, ordinary values).
    Diff::new(entry!(
        0x00b3_0060,
        indexedgeometry::pack_color(Ptr, Ptr) -> u32
    ))
    .tree()
    .inputs(&inputs(&[&[Input::F32], &SWEPT[..2]]))
    .float_sweep(32)
    .setup(|e, c| {
        world(e);
        vec![0x1234, block(e, 12, &floats(c, 0, 3))]
    })
    .run()
    .assert_same();
    // Appended to the colours, with room and without.
    Diff::new(entry!(0x00b3_0020, indexedgeometry::add_color(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Flag, Input::F32Swept(0x3f2a_aaab)])
        .float_sweep(8)
        .setup(|e, c| {
            world(e);
            let g = geometry(e, 0, 0, 1, 0);
            fill_vector(e, g + 0x70, 4, 2, c.word(0) * 2, |i| i + 0x100);
            vec![g, block(e, 12, &[bits(c, 1), HALF, ONE])]
        })
        .run()
        .assert_same();
    Diff::new(entry!(0x00b3_2210, indexedgeometry::push_color(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            match c.word(0) {
                0 => int_vector(e, v, &[], 0),
                1 => int_vector(e, v, &[1, 2], 3),
                _ => int_vector(e, v, &[1, 2], 0),
            };
            vec![v, block(e, 4, &[0xff11_2233])]
        })
        .run()
        .assert_same();
}

#[test]
fn rounding_pack_color() {
    // `FLD c; FMUL qword 255` truncated: c = 0x3f810101 makes the product 257 - 2^-23, which 53 bits
    // keep (256) and 24 bits round to 257.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x00b3_0060,
            indexedgeometry::pack_color(Ptr, Ptr) -> u32
        ))
        .tree()
        .by(base)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            world(e);
            vec![0x1234, block(e, 12, &[PACK_PARTS, PACK_PARTS, PACK_PARTS])]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn speedtree_vertex_arrays() {
    // A position with weighting and wind method 1 or not.
    Diff::new(entry!(0x00b3_00c0, indexedgeometry::add_position(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Flag, Input::Of(&[1, 2]), Input::Of(COPY_FLOATS)])
        .setup(|e, c| {
            world(e);
            let g = geometry(e, 0, c.word(0), c.word(1), 0);
            vec![g, block(e, 12, &[c.word(2), HALF, ONE])]
        })
        .run()
        .assert_same();
    Diff::new(entry!(0x00b3_0190, indexedgeometry::add_normal(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(COPY_FLOATS)])
        .setup(|e, c| {
            world(e);
            let g = geometry(e, 0, 0, 1, 0);
            vec![g, block(e, 12, &[c.word(0), HALF, ONE])]
        })
        .run()
        .assert_same();
    Diff::new(entry!(0x00b3_05f0, indexedgeometry::add_tangent(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(COPY_FLOATS)])
        .setup(geometry_and_triple)
        .run()
        .assert_same();
    Diff::new(entry!(0x00b3_0660, indexedgeometry::add_binormal(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(COPY_FLOATS)])
        .setup(geometry_and_triple)
        .run()
        .assert_same();
    // The second texture coordinates, flipped or not.
    Diff::new(entry!(
        0x00b3_04f0,
        indexedgeometry::add_tex_coord1(Ptr, Ptr)
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Of(COPY_FLOATS)])
    .setup(|e, c| {
        world(e);
        e.mem.set_u8(FLIP_TEXTURE_V, c.word(0) as u8);
        let g = geometry(e, 0, 0, 1, 0);
        vec![g, block(e, 8, &[HALF, c.word(1)])]
    })
    .run()
    .assert_same();
    // The wind data: groups below, at and above the span.
    Diff::new(entry!(0x00b3_0560, indexedgeometry::add_wind(Ptr, f32, u8)))
        .tree()
        .inputs(&[Input::Of(COPY_FLOATS), Input::Of(&[0, 2, 3, 0xff])])
        .setup(|e, c| {
            world(e);
            let g = geometry(e, 0, 1, 1, 0);
            vec![g, c.word(0), c.word(1)]
        })
        .run()
        .assert_same();
}

/// A plain geometry and a triple whose first float is the case's.
fn geometry_and_triple(e: &mut Engine, c: &Case) -> Vec<u32> {
    world(e);
    let g = geometry(e, 0, 0, 1, 0);
    vec![g, block(e, 12, &[c.word(0), HALF, ONE])]
}

#[test]
fn speedtree_add_tex_coords() {
    // The vertex counter at half the coordinates (they grow) or below; the texture index -1, 0 or
    // 5 (only above -1 stored); retained or not; flipped or not.
    Diff::new(entry!(
        0x00b3_01f0,
        indexedgeometry::add_tex_coords(Ptr, Ptr, i16)
    ))
    .tree()
    .inputs(&[
        Input::Flag,
        Input::Of(&[u32::MAX, 0, 5]),
        Input::Flag,
        Input::Flag,
        Input::Of(COPY_FLOATS),
    ])
    .max_cases(40)
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        e.mem.set_u8(FLIP_TEXTURE_V, c.word(3) as u8);
        let g = geometry(e, c.word(2), 0, 1, 0);
        // Two vertices' coordinates (and originals, indices) already there; the counter at 2 (they
        // grow) or at 1.
        fill_vector(e, g + 0x100, 8, 2, 0, float_word);
        fill_vector(e, g + 0x118, 8, 2, 0, |i| float_word(i + 9));
        fill_vector(e, g + 0x130, 1, 4, 0, |_| 0x0101_0101);
        e.mem.set_u16(g + 0x22, if c.word(0) == 1 { 2 } else { 1 });
        vec![g, block(e, 8, &[c.word(4), 0x3f2a_aaab]), c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_levels_and_strips() {
    // The counter's level reset (level 0 or 1).
    Diff::new(entry!(
        0x00b3_06d0,
        indexedgeometry::reset_strip_counter(Ptr, u16)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let g = geometry(e, 0, 0, 1, 2);
        e.mem.set_u16(g + 0x26, 5);
        vec![g, c.word(0)]
    })
    .run()
    .assert_same();
    // A level's first strip: an empty row or one with strips.
    Diff::new(entry!(
        0x00b3_0730,
        indexedgeometry::first_strip(Ptr, u16) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let g = geometry(e, 0, 0, 1, 2);
        if c.word(0) == 1 {
            e.call(0x00b2_fdc0, &args![g, 1u32, 0x00ab_0000u32, 6u32]);
        }
        vec![g, 1]
    })
    .run()
    .assert_same();
    // A vertex's original coordinates: none (the invalid-parameter path) or some.
    Diff::new(entry!(
        0x00b3_1020,
        indexedgeometry::original_coords(Ptr, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Of(&[0, 2, 0x4000_0000])])
    .setup(|e, c| {
        world(e);
        let g = geometry(e, 0, 0, 1, 0);
        fill_vector(e, g + 0xa0, 12, 3 * c.word(0), 0, float_word);
        vec![g, c.word(1)]
    })
    .run()
    .assert_same();
}

/// A geometry for the wind effect: `vertices` coordinates and originals, their weights and matrix
/// indices, a level of two strips over them (one repeating a vertex), and the wind matrices.
/// The fixture's shape: already valid; the computed bytes there (zeroed) or to allocate; the
/// original coordinates there or an empty vector over their storage; the coordinates the same.
struct Wind {
    valid: bool,
    flags: bool,
    originals: bool,
    coords: bool,
}

fn wind_geometry(e: &mut Engine, vertices: u32, w: Wind) -> u32 {
    let Wind {
        valid,
        flags,
        originals,
        coords,
    } = w;
    let g = geometry(e, 0, 1, 1, 1);
    e.mem.set_u8(g + 0x12, u8::from(valid));
    fill_vector(e, g + 0x88, 12, vertices, 0, float_word);
    if !coords {
        // An empty vector over storage that holds the triples: the vertex count is then zero (no
        // bytes cleared), and the checked destination (00b30c1e) calls the invalid-parameter path
        // and writes the storage all the same.
        let first = e.mem.u32(g + 0x88 + 0x0c);
        e.mem.set_u32(g + 0x88 + 0x10, first);
    }
    fill_vector(e, g + 0xa0, 12, vertices, 0, |i| float_word(i + 30));
    if !originals {
        // An empty vector over storage that still holds the triples: the checked `[vertex]`
        // (00b30a69) calls the invalid-parameter path and reads them all the same.
        let first = e.mem.u32(g + 0xa0 + 0x0c);
        e.mem.set_u32(g + 0xa0 + 0x10, first);
    }
    fill_vector(e, g + 0x160, 4, vertices, 0, |i| float_word(i + 3));
    fill_vector(e, g + 0x178, 1, vertices.div_ceil(4) * 4, 0, |i| {
        0x0201_0003 + i
    });
    if flags {
        let bytes = heap(e, vertices.max(1), &[]);
        e.mem.set_u32(g + 0x0c, bytes);
    }
    let first = block(e, 8, &[0x0002_0000, 0x0003_0001]);
    let second = block(e, 4, &[0x0000_0003]);
    e.call(0x00b2_fdc0, &args![g, 0u32, first, 4u32]);
    e.mem.set_u16(g + 0x26, 1);
    e.call(0x00b2_fdc0, &args![g, 0u32, second, 2u32]);
    let table = block(
        e,
        0x40 * 8,
        &(0..0x80).map(|i| float_word(i + 11)).collect::<Vec<_>>(),
    );
    e.mem.set_u32(WIND_MATRICES, table);
    g
}

#[test]
fn speedtree_compute_wind_effect() {
    // Already valid; the computed bytes to allocate or there; four vertices; the original
    // coordinates there or an empty vector; the coordinates there or (with the bytes there) an
    // empty vector.
    Diff::new(entry!(
        0x00b3_0800,
        indexedgeometry::compute_wind_effect(Ptr, u16) -> bool
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Flag, Input::Flag, Input::Flag])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let w = Wind {
            valid: c.word(0) == 1,
            flags: c.word(1) == 1 || c.word(3) == 1,
            originals: c.word(2) == 0,
            coords: c.word(3) == 0,
        };
        let g = wind_geometry(e, 4, w);
        vec![g, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn rounding_compute_wind_effect() {
    // `(rotated - original) * weight + original` with the product stood in: 0x414b5853 rounded
    // each step, 0x414b5852 once.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x00b3_0800,
            indexedgeometry::compute_wind_effect(Ptr, u16) -> bool
        ))
        .tree()
        .by(base)
        .inputs(&[Input::Flag])
        .max_calls(100_000)
        .setup(|e, _| {
            world(e);
            let g = wind_geometry(
                e,
                4,
                Wind {
                    valid: false,
                    flags: false,
                    originals: true,
                    coords: true,
                },
            );
            // The wind effect's rotation is the vector-times-matrix product, now native and so
            // not standable in: give every wind matrix a zero linear part and the moved point as
            // its translation, so the product is the moved point exactly.
            let table = e.mem.u32(WIND_MATRICES);
            for index in 0..8u32 {
                let matrix = table + 0x40 * index;
                for word in 0..12u32 {
                    e.mem.set_u32(matrix + 4 * word, 0);
                }
                e.mem.set_u32(matrix + 0x30, WIND_MOVED);
                e.mem.set_u32(matrix + 0x34, WIND_MOVED);
                e.mem.set_u32(matrix + 0x38, WIND_MOVED);
            }
            let originals = e.mem.u32(g + 0xa0 + 0x0c);
            let weights = e.mem.u32(g + 0x160 + 0x0c);
            for v in 0..4 {
                words(e, originals + 12 * v, &[WIND_FROM, WIND_FROM, WIND_FROM]);
                e.mem.set_u32(weights + 4 * v, WIND_WEIGHT);
            }
            vec![g, 0]
        })
        .run()
        .assert_same();
    }
}

// ---- The NaN choice and the cross product's rounding ----

#[test]
fn speedtree_matrix_product_nan_choice() {
    // `FLD this[0]; FMUL other[0]`: a quiet NaN on the left, a signalling one on the right, all
    // else zero. The x87 answers the quiet one, 0x7fc00001, at either precision (loading both quiet
    // would answer 0x7fe00002, the larger significand).
    Diff::new(entry!(
        0x00b1_2940,
        branch::matrix_product(Ptr, Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, _| {
        world(e);
        let mut left = [0u32; 9];
        let mut right = [0u32; 9];
        left[0] = 0x7fc0_0001;
        right[0] = 0x7fa0_0002;
        let this = block(e, 0x24, &left);
        let other = block(e, 0x24, &right);
        let out = block(e, 0x24, &[0; 9]);
        vec![this, out, other]
    })
    .run()
    .assert_same();
}

#[test]
fn rounding_cross() {
    // `this.y = 0x3f000004`, `other.z = 0x00800001`, all else zero: `out.x` is 0x00400002 on main
    // (the product rounded to 24 bits, then to a denormal at the store) and 0x00400003 on the
    // other threads (rounded once, at the store).
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(0x00b1_2810, branch::cross(Ptr, Ptr, Ptr) -> Ptr))
            .tree()
            .by(base)
            .inputs(&[Input::Flag])
            .setup(|e, _| {
                world(e);
                let this = block(e, 12, &[0, 0x3f00_0004, 0]);
                let other = block(e, 12, &[0, 0, 0x0080_0001]);
                let out = block(e, 12, &[0; 3]);
                vec![this, out, other]
            })
            .run()
            .assert_same();
    }
}

// ---- The crt family's functions called directly ----
//
// The game calls the crt family's `sqrt`, `_ftol2`, `rand` and `memcpy` directly from these
// functions; the comparisons above call them by address. These name the crt family, so the typed
// runs take the direct route: every function of the family that calls one of them directly
// (normalize, pack_color, random_between, build_strips, emit_ring, transform_coords,
// compute_wind_effect, make_leaf, compute), on ordinary inputs (a NaN reaching `sqrt`'s translation
// stops at an import).

#[test]
fn crt_direct_normalize() {
    Diff::new(entry!(0x00b1_2790, branch::normalize(Ptr)))
        .tree_crt()
        .inputs(&SWEPT[..3])
        .float_sweep(8)
        .setup(|e, c| {
            world_crt(e);
            vec![block(e, 12, &floats(c, 0, 3))]
        })
        .run()
        .assert_same();
}

#[test]
fn crt_direct_pack_color() {
    // `_ftol2` of each channel times 255: ordinary channels, the parting one, a negative one.
    Diff::new(entry!(
        0x00b3_0060,
        indexedgeometry::pack_color(Ptr, Ptr) -> u32
    ))
    .tree_crt()
    .inputs(&[
        Input::Of(&[0x3f2a_aaab, PACK_PARTS, 0xbf00_0000, 0x4040_0000]),
        Input::F32Swept(0x3e99_999a),
    ])
    .float_sweep(4)
    .setup(|e, c| {
        world_crt(e);
        vec![0x1234, block(e, 12, &[c.word(0), bits(c, 1), ONE])]
    })
    .run()
    .assert_same();
}

#[test]
fn crt_direct_random_between() {
    // `rand` through `_getptd`'s thread data, from three states.
    Diff::new(entry!(0x00b1_4e90, branch::random_between(f32, f32) -> f32))
        .tree_crt()
        .inputs(&[
            Input::Of(&[1, 77, 0x1234_5678]),
            Input::F32Swept(0xc0a0_0000),
        ])
        .float_sweep(4)
        .setup(|e, c| {
            world_crt(e);
            e.mem.set_u32(THREAD_DATA + 0x14, c.word(0));
            vec![bits(c, 1), 0x40a0_0000]
        })
        .run()
        .assert_same();
}

#[test]
fn crt_direct_build_strips() {
    // `_ftol2` of the running position.
    Diff::new(entry!(0x00b1_35a0, branch::build_strips(Ptr, u16, Ptr)))
        .tree_crt()
        .inputs(&[Input::Of(&[2, 3]), Input::Of(&[2, 3])])
        .max_calls(100_000)
        .setup(|e, c| {
            world_crt(e);
            let b = branch(e, 0, 0);
            e.mem.set_u16(b + 0x28, c.word(0) as u16);
            e.mem.set_u32(b + 0x24, c.word(1));
            e.mem.set_u32(b + 0x2c, 5);
            let g = geometry(e, 0, 0, 1, 1);
            vec![b, 0, g]
        })
        .run()
        .assert_same();
}

#[test]
fn crt_direct_emit_ring() {
    // `memcpy` of the moved point and `sqrt` in the normalisation, with one and two flares.
    Diff::new(entry!(
        0x00b1_4450,
        branch::emit_ring(Ptr, Ptr, f32, f32, i32, Ptr, Ptr, f32, u32, f32, i32)
    ))
    .tree_crt()
    .inputs(&[Input::Of(&[1, 2])])
    .max_calls(100_000)
    .setup(|e, c| {
        world_crt(e);
        let b = branch(e, 0, 0);
        let flares: [&[u32]; 2] = [
            &[
                0x3f80_0000,
                0x3f99_999a,
                ONE,
                0x4000_0000,
                HALF,
                0x3e99_999a,
            ],
            &[0x4080_0000, 0x4000_0000, TWO, 0x3f00_0000, ONE, 0xbe4c_cccd],
        ];
        vector(e, b + 0x38, 0x18, &flares[..c.word(0) as usize], 2);
        let g = geometry(e, 0, 1, 1, 1);
        let v = vertex_block(e, [ONE, TWO, 0x4040_0000], 0x3e99_999a, ROWS);
        let profile = spline(e, 0x3fc0_0000, 0x3f40_0000, 0x3e80_0000);
        vec![
            b,
            v,
            0x3f2a_aaab,
            0x3e99_999a,
            1,
            g,
            profile,
            0x3f19_999a,
            0x1234_5607,
            0x3e80_0000,
            0,
        ]
    })
    .run()
    .assert_same();
}

#[test]
fn crt_direct_transform_coords() {
    // `memcpy` of each transformed triple: one triple, with weighting and the original triple.
    Diff::new(entry!(
        0x00b2_fc50,
        indexedgeometry::transform_coords(Ptr, Ptr)
    ))
    .tree_crt()
    .inputs(&[Input::Flag])
    .max_calls(100_000)
    .setup(|e, c| {
        world_crt(e);
        let g = geometry(e, 0, c.word(0), 1, 0);
        fill_vector(e, g + 0x88, 12, 1, 0, float_word);
        fill_vector(e, g + 0xa0, 12, 1, 0, |i| float_word(i + 40));
        let matrix = block(
            e,
            0x40,
            &(0..16).map(|i| float_word(i + 7)).collect::<Vec<_>>(),
        );
        vec![g, matrix]
    })
    .run()
    .assert_same();
}

#[test]
fn crt_direct_compute_wind_effect() {
    // `memcpy` of each blended triple: a geometry not yet valid with its strips, the bytes to
    // allocate or there.
    Diff::new(entry!(
        0x00b3_0800,
        indexedgeometry::compute_wind_effect(Ptr, u16) -> bool
    ))
    .tree_crt()
    .inputs(&[Input::Flag])
    .max_calls(100_000)
    .setup(|e, c| {
        world_crt(e);
        let w = Wind {
            valid: false,
            flags: c.word(0) == 1,
            originals: true,
            coords: true,
        };
        vec![wind_geometry(e, 4, w), 0]
    })
    .run()
    .assert_same();
}

#[test]
fn crt_direct_make_leaf() {
    // `_ftol2` of the random texture draw and of the colour scale, dimmed and not.
    Diff::new(entry!(
        0x00b1_3c10,
        branch::make_leaf(Ptr, Ptr, f32, Ptr, Ptr, Ptr, f32, i32, Ptr)
    ))
    .tree_crt()
    .inputs(&[Input::Of(&[1, 4]), Input::Flag])
    .setup(|e, c| {
        world_crt(e);
        leaf_world(e, c.word(0), 0, c.word(1));
        int_vector(e, LOCAL_LEAVES, &[], 2);
        let position = block(e, 12, &[ONE, TWO, 0x4040_0000]);
        let leaves = block(e, 0x18, &[]);
        int_vector(e, leaves, &[], 2);
        let root = branch(e, 0, 0x3e80_0000);
        let node = branch(e, root, 0x3f40_0000);
        let start = block(e, 12, &[0x3f99_999a, 0xbf00_0000, 0x3e80_0000]);
        let direction = block(e, 12, &[0x3f13_cd3a, 0x3f13_cd3a, 0x3f13_cd3a]);
        vec![
            0x1234,
            position,
            0x3f2a_aaab,
            node,
            start,
            direction,
            0x3f4c_cccd,
            7,
            leaves,
        ]
    })
    .run()
    .assert_same();
}

#[test]
fn crt_direct_compute() {
    // `_ftol2` of the child count, and every crt call of the tree below it.
    Diff::new(entry!(
        0x00b1_1050,
        branch::compute(Ptr, i32, f32, i32, Ptr, f32, f32, Ptr, Ptr, Ptr, Ptr, f32, i32, f32)
    ))
    .tree_crt()
    .family(&scene::SCENE)
    .inputs(&[Input::Of(&GROWS[..1])])
    .max_calls(1_000_000)
    .setup(|e, c| grow_world_with(e, &grow_case(c.word(0)), true))
    .run()
    .assert_same();
}

// ---- The tree object's accessors and the indexed geometry's fronts (speedtreert_c) ----

const STRLEN: u32 = 0x00ec_6130;
const STRING_ASSIGN_TEXT: u32 = 0x0044_a7f0;
const STRING_TIDY: u32 = 0x0044_a730;
const EXCEPTION_DESTRUCT: u32 = 0x00ec_79a1;
const EXCEPTION_COPY_CONSTRUCT: u32 = 0x00ac_a270;
const FROND_GEOMETRY_DESTRUCT: u32 = 0x00b2_e9c0;
const DEALLOCATE: u32 = 0x00aa_4060;
const COMPUTE_LEAF_STATIC_LIGHTING: u32 = 0x00b2_a210;
const DISCRETE_BRANCH_LOD: u32 = 0x00b0_8530;
const ATAN2: u32 = 0x00ec_9760;
const ANGLE_MATH_FUNCTION: u32 = 0x00ec_9610;
const LEAF_GEOMETRY_SETUP: u32 = 0x00b2_88f0;
const LEAF_GEOMETRY_LEVEL: u32 = 0x00b2_8e40;
const DISCRETE_LEAF_LOD_FLAG: u32 = 0x011f_8b78;

/// A `CSpeedTreeRT` block (0xA0 bytes) with word `fields` (offset, word).
fn speedtree_tree(e: &mut Engine, fields: &[(u32, u32)]) -> u32 {
    let tree = block(e, 0xA0, &[0; 40]);
    for (offset, value) in fields {
        e.mem.set_u32(tree + offset, *value);
    }
    tree
}

/// The string assign `SetError` uses, answered without a real error string.
fn error_doubles(e: &mut Engine) {
    e.register_double(STRLEN, |_, _| ret(3));
    e.register_double(STRING_ASSIGN_TEXT, |_, _| ret(0));
}

#[test]
fn speedtree_get_bounding_box() {
    // A destination, or none (the SetError path).
    Diff::new(entry!(
        0x00b0_8c80,
        speedtreert_c::get_bounding_box(Ptr, u32)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        world(e);
        error_doubles(e);
        let sizes = block(e, 0x18, &[1, 2, 3, 4, 5, 6]);
        let tree = speedtree_tree(e, &[(0x40, sizes)]);
        let out = if c.word(0) == 1 {
            block(e, 0x18, &[0xdead_beef; 6])
        } else {
            0
        };
        vec![tree, out]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_compute_leaf_static_lighting() {
    Diff::new(entry!(
        0x00b0_8cc0,
        speedtreert_c::compute_leaf_static_lighting(Ptr)
    ))
    .tree()
    .inputs(&[
        Input::F32Swept(0x3f9d_70a4),
        Input::F32Swept(0xbf40_0000),
        Input::F32Swept(0x3eaa_aaab),
        Input::F32Swept(0x4049_0fdb),
        Input::F32Swept(0xbe4c_cccd),
        Input::F32Swept(0x3f35_04f3),
    ])
    .float_sweep(16)
    .setup(|e, c| {
        world(e);
        e.register_double(COMPUTE_LEAF_STATIC_LIGHTING, |e, a| logged(e, a, 0xa210));
        let sizes = block(e, 0x18, &floats(c, 0, 6));
        let engine = block(e, 0x100, &[]);
        e.mem.set_u32(engine + 0xD8, 3);
        e.mem.set_u32(engine + 0xEC, 7);
        let lighting = block(e, 0x40, &[]);
        vec![speedtree_tree(
            e,
            &[(0x00, engine), (0x0C, lighting), (0x40, sizes)],
        )]
    })
    .run()
    .assert_same();
}

#[test]
fn rounding_compute_leaf_static_lighting() {
    // `(max + min) * 0.5`: 1 + 2^-23 rounds to 1 at 24 bits, so the centre is 0.5 there and
    // 0x3f000001 once rounded at the store.
    for base in ROUNDING_BY_THREAD {
        Diff::new(entry!(
            0x00b0_8cc0,
            speedtreert_c::compute_leaf_static_lighting(Ptr)
        ))
        .tree()
        .by(base)
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            world(e);
            e.register_double(COMPUTE_LEAF_STATIC_LIGHTING, |e, a| logged(e, a, 0xa210));
            let sizes = block(e, 0x18, &[0, 0, 0, 0x3f80_0001, 0, 0]);
            let engine = block(e, 0x100, &[]);
            e.mem.set_u32(engine + 0xD8, 3);
            e.mem.set_u32(engine + 0xEC, 7);
            let lighting = block(e, 0x40, &[]);
            vec![speedtree_tree(
                e,
                &[(0x00, engine), (0x0C, lighting), (0x40, sizes)],
            )]
        })
        .run()
        .assert_same();
    }
}

#[test]
fn speedtree_construct_parse_error() {
    Diff::new(entry!(0x00b0_96a0, speedtreert_c::construct_parse_error(Ptr, Ptr) -> Ptr))
        .tree()
        .family(&forms::FORMS)
        .ignore_calls(&STRING_IN_PLACE)
        // assign_range reads the length and allocator limit directly.
        .ignore_calls(&[0x0082_5c00, 0x0065_f7f0])
        .inputs(&[Input::Of(&[0, 3, u32::MAX])])
        .setup(|e, c| {
            e.map(0x0101_73f0, 4);
            e.mem.set_u32(0x0101_73f0, c.word(0));
            let object = block(e, 0x28, &[0xdead_beef; 10]);
            let message = block(e, 0x1c, &[]);
            e.mem.set_cstr(message + 4, b"parse error");
            e.mem.set_u32(message + 0x14, 11);
            e.mem.set_u32(message + 0x18, 15);
            vec![object, message]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_parse_error_destruct() {
    Diff::new(entry!(
        0x00b0_9780,
        speedtreert_c::parse_error_destruct(Ptr)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        world(e);
        e.register_double(STRING_TIDY, |e, a| logged(e, a, 0xa730));
        e.register_double(EXCEPTION_DESTRUCT, |e, a| logged(e, a, 0x79a1));
        vec![block(
            e,
            0x20,
            &[0x1111_2222, 0, 0, 0x3333_4444, 0, 0, c.word(0)],
        )]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_parse_error_copy_construct() {
    Diff::new(entry!(
        0x00b0_97b0,
        speedtreert_c::parse_error_copy_construct(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        world(e);
        e.register_double(EXCEPTION_COPY_CONSTRUCT, |e, a| logged(e, a, 0xa270));
        let this = block(e, 0x20, &[0; 8]);
        let other = block(e, 0x20, &[c.word(0), 0, 0, 0, 0x55, 0, 0, 0]);
        vec![this, other]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_string_destruct() {
    Diff::new(entry!(0x00b0_9f70, speedtreert_c::string_destruct(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            world(e);
            e.register_double(STRING_TIDY, |e, a| logged(e, a, 0xa730));
            vec![block(e, 0x1c, &[c.word(0), 0, 0, 0, 0x1234])]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_collision_object_count() {
    // No objects, or vectors of zero, one and three 0x1C-byte elements.
    Diff::new(entry!(
        0x00b0_a260,
        speedtreert_c::collision_object_count(Ptr) -> i32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        world(e);
        let count = c.word(0);
        let objects = if count == 0 {
            0
        } else {
            let vector = block(e, 0x40, &[]);
            fill_vector(e, vector, 0x1C, count, 0, |i| i + 0x100);
            vector
        };
        vec![speedtree_tree(e, &[(0x58, objects)])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_get_collision_object() {
    // Missing and empty vectors, first and last shapes, out-of-range indices, and a type output
    // aliasing the vector's begin pointer. The formatter can return inline or heap text.
    Diff::new(entry!(
        0x00b0_a2a0,
        speedtreert_c::get_collision_object(Ptr, u32, u32, u32, u32)
    ))
    .tree_crt()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4, 5, 6]), Input::Flag])
    .setup(|e, c| {
        world_crt(e);
        let scenario = c.word(0);
        let heap_text = if c.word(1) != 0 {
            block(e, 4, &[0x4142])
        } else {
            0
        };
        e.register_double(0x00ec_6cc4, move |e, a| {
            if heap_text != 0 {
                let text = e.mem.cstr(heap_text);
                e.mem.set_cstr(a[0], &text);
            } else {
                e.mem.set_u8(a[0], 0);
            }
            ret(0)
        });
        e.register_double(0x0044_a4c0, idv_string_from_c);
        e.register_double(STRING_ASSIGN_TEXT, quiet);
        e.register_double(STRING_TIDY, quiet);
        let objects = block(e, 0x18, &[]);
        let data = block(e, 0x38, &[1, ONE, TWO, 3, 4, 5, 6, 2, 8, 9, 10, 11, 12, 13]);
        let count = if scenario == 1 { 0 } else { 2 };
        words(e, objects + 0xc, &[data, data + count * 0x1c, data + 0x38]);
        let out = block(e, 0x1c, &[0xdead_beef; 7]);
        let type_out = if scenario == 6 {
            // Writing the type advances the vector to the second shape before the copies.
            e.mem.set_u32(data, data + 0x1c);
            objects + 0xc
        } else {
            out
        };
        let index = match scenario {
            3 => 1,
            4 => 2,
            5 => u32::MAX,
            _ => 0,
        };
        let tree = speedtree_tree(e, &[(0x58, if scenario == 0 { 0 } else { objects })]);
        vec![tree, index, type_out, out + 4, out + 0x10]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_delete_frond_geometry() {
    // Computed or not; a geometry or not; instance data or not; a shared count of none, 1 or 2.
    Diff::new(entry!(
        0x00b0_a7a0,
        speedtreert_c::delete_frond_geometry(Ptr)
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Flag, Input::Flag, Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        world(e);
        e.register_double(FROND_GEOMETRY_DESTRUCT, |e, a| logged(e, a, 0xe9c0));
        e.register_double(DEALLOCATE, |e, a| logged(e, a, 0x4060));
        let geometry = if c.word(1) == 1 {
            block(e, 0x20, &[1, 2, 3])
        } else {
            0
        };
        let instance = if c.word(2) == 1 {
            block(e, 0x14, &[])
        } else {
            0
        };
        let count = match c.word(3) {
            1 => block(e, 4, &[1]),
            2 => block(e, 4, &[2]),
            _ => 0,
        };
        let tree = speedtree_tree(e, &[(0x34, instance), (0x60, geometry), (0x30, count)]);
        e.mem.set_u8(tree + 0x45, c.word(0) as u8);
        vec![tree]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_strip_count_and_lengths() {
    // The strip count of a level: -1 (0), 0 and 1 (rows of 2 and 4 elements), 2 (past the rows).
    Diff::new(entry!(
        0x00b0_a9a0,
        speedtreert_c::strip_count(Ptr, i16) -> u16
    ))
    .tree()
    .inputs(&[Input::Of(&[0xffff_ffff, 0, 1, 2])])
    .setup(|e, c| {
        world(e);
        let g = geometry(e, 0, 0, 1, 2);
        for level in 0..2u32 {
            let row = e.mem.u32(g + 0x58 + 0x0c) + level * 0x18;
            fill_vector(e, row, 4, (level + 1) * 2, 0, |i| i + 10);
        }
        vec![g, c.word(0)]
    })
    .run()
    .assert_same();
    // The first strip length of a level: -1 and 2 (out of range, 0), 0 (empty, 0), 1 (its first).
    Diff::new(entry!(
        0x00b0_aa20,
        speedtreert_c::first_strip_length(Ptr, i16) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0xffff_ffff, 0, 1, 2])])
    .setup(|e, c| {
        world(e);
        let g = geometry(e, 0, 0, 1, 2);
        let row = e.mem.u32(g + 0x40 + 0x0c) + 0x18;
        fill_vector(e, row, 2, 3, 0, |i| i + 0x20);
        vec![g, c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_geometry_fronts() {
    // Each front-of-vector getter: an empty vector (null) or two elements (the first).
    Diff::new(entry!(0x00b0_b4b0, speedtreert_c::first_color(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 2])])
        .setup(|e, c| geometry_front(e, c, 0x70))
        .run()
        .assert_same();
    Diff::new(entry!(0x00b0_b530, speedtreert_c::first_coord(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 2])])
        .setup(|e, c| geometry_front(e, c, 0x88))
        .run()
        .assert_same();
    Diff::new(entry!(0x00b0_b5b0, speedtreert_c::first_normal(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 2])])
        .setup(|e, c| geometry_front(e, c, 0xb8))
        .run()
        .assert_same();
    Diff::new(entry!(0x00b0_b630, speedtreert_c::first_binormal(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 2])])
        .setup(|e, c| geometry_front(e, c, 0xd0))
        .run()
        .assert_same();
    Diff::new(entry!(0x00b0_b6b0, speedtreert_c::first_tangent(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 2])])
        .setup(|e, c| geometry_front(e, c, 0xe8))
        .run()
        .assert_same();
    Diff::new(entry!(0x00b0_b730, speedtreert_c::first_tex_coord(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 2])])
        .setup(|e, c| geometry_front(e, c, 0x100))
        .run()
        .assert_same();
    Diff::new(entry!(
        0x00b0_b7b0,
        speedtreert_c::first_tex_coord1(Ptr) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 2])])
    .setup(|e, c| geometry_front(e, c, 0x148))
    .run()
    .assert_same();
}

/// A geometry whose vector at `offset` holds the case's count (0 or 2) of 4-byte elements.
fn geometry_front(e: &mut Engine, c: &Case, offset: u32) -> Vec<u32> {
    world(e);
    let g = geometry(e, 0, 0, 1, 0);
    let count = c.word(0);
    if count > 0 {
        fill_vector(e, g + offset, 4, count, 0, float_word);
    }
    vec![g]
}

/// A tree with a branch geometry whose record vectors, strips and strip lengths are filled, for
/// the geometry-record tests.
fn branch_geometry_tree(e: &mut Engine) -> (u32, u32) {
    let g = geometry(e, 0, 0, 1, 2);
    fill_vector(e, g + 0x88, 4, 9, 0, float_word);
    for offset in [0x70u32, 0xb8, 0xd0, 0xe8, 0x100, 0x148] {
        fill_vector(e, g + offset, 4, 2, 0, |i| float_word(i + 5));
    }
    for level in 0..2u32 {
        let row = e.mem.u32(g + 0x58 + 0x0c) + level * 0x18;
        fill_vector(e, row, 4, 2, 0, |i| 0x1000 + i);
        let row = e.mem.u32(g + 0x40 + 0x0c) + level * 0x18;
        fill_vector(e, row, 2, 3, 0, |i| i + 1);
    }
    let engine = block(e, 0x100, &[]);
    e.mem.set_u32(engine + 0x14, 0x3f00_0000);
    e.mem.set_u32(engine + 0x78, 2);
    e.mem.set_u32(engine + 0xD8, 2);
    let tree = speedtree_tree(
        e,
        &[
            (0x00, engine),
            (0x04, g),
            (0x1C, 0x3f80_0000),
            (0x20, 0x3f00_0000),
            (0x28, 0x3e80_0000),
            (0x44, 0xff),
        ],
    );
    let out = block(e, 0x40, &[]);
    (tree, out)
}

#[test]
fn speedtree_get_branch_geometry() {
    // No branch geometry (SetError); then a branch geometry, with the discrete flag off and on.
    Diff::new(entry!(
        0x00b0_b1d0,
        speedtreert_c::get_branch_geometry(Ptr, u32, i16)
    ))
    .tree()
    .translation_calls_plainly(&[DISCRETE_BRANCH_LOD])
    .inputs(&[Input::Of(&[0xffff_ffff, 0, 1]), Input::Flag, Input::Flag])
    .max_cases(12)
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        error_doubles(e);
        e.map(0x0102_3000, 0x1000);
        e.mem.set_u32(0x0102_3cd8, 255.0f32.to_bits());
        e.mem.set_u32(0x0101_1590, 0x3f00_0000);
        let (tree, out) = branch_geometry_tree(e);
        if c.word(2) == 0 {
            e.mem.set_u32(tree + 0x04, 0);
        }
        e.mem.set_u8(DISCRETE_LEAF_LOD_FLAG, c.word(1) as u8);
        vec![tree, out, c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_get_geometry() {
    // No flags; each of the four parts; the 360-degree billboard with and without its bit.
    Diff::new(entry!(
        0x00b0_ab20,
        speedtreert_c::get_geometry(Ptr, u32, u32, u16, u16, u16)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 4, 8, 0x18])])
    .max_cases(8)
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        error_doubles(e);
        e.register_double(ATAN2, |_, _| ret_f(0.25));
        e.register_double(ANGLE_MATH_FUNCTION, |_, _| ret_f(0.5));
        e.register_double(LEAF_GEOMETRY_SETUP, |e, a| logged(e, a, 0x88f0));
        e.register_double(LEAF_GEOMETRY_LEVEL, |e, a| logged(e, a, 0x8e40));
        e.mem.set_u8(DISCRETE_LEAF_LOD_FLAG, 0);
        let (tree, out) = branch_geometry_tree(e);
        let leaf = block(e, 0x40, &[]);
        e.mem.set_u32(tree + 0x08, leaf);
        e.mem.set_u8(tree + 0x6C, 1);
        vec![tree, out, c.word(0), 0, 0, 0]
    })
    .run()
    .assert_same();
}

// ---- CSpeedTreeRT (speedtreert_b) ----

/// `CSpeedTreeRT`'s fields (the Xbox PDB offsets, unchanged on the PC).
const TREE_ENGINE: u32 = 0x00;
const TREE_BRANCH_GEOMETRY: u32 = 0x04;
const TREE_LEAF_GEOMETRY: u32 = 0x08;
const TREE_WIND_ENGINE: u32 = 0x10;
const TREE_INSTANCE_REF_COUNT: u32 = 0x30;
const TREE_INSTANCE_DATA: u32 = 0x34;
const TREE_COMPUTED: u32 = 0x45;
const TREE_FROND_GEOMETRY: u32 = 0x60;
const TREE_FROND_LEVELS: u32 = 0x64;
/// The engine's branch geometry (`+0x5C`).
const ENGINE_BRANCH_GEOMETRY: u32 = 0x5c;
/// The wind matrices' static: the count word and the array pointer (`011f8d84`).
const WIND_MATRIX_SPAN: u32 = 0x011f_8d84;
/// The block the wind-matrix allocate stand-in answers.
const WIND_ARRAY: u32 = LOG + 0x800;

/// A zeroed `CSpeedTreeRT` (0xA0 bytes) with `fields` as words.
fn speedtreert_tree(e: &mut Engine, fields: &[(u32, u32)]) -> u32 {
    let tree = e.mem.alloc(0xA0);
    for (offset, value) in fields {
        e.mem.set_u32(tree + offset, *value);
    }
    tree
}

/// A stand-in that does nothing and answers zero.
fn quiet(_: &mut Engine, _: &[u32]) -> Ret {
    Ret::default()
}

fn answer_zero(_: &mut Engine, _: &[u32]) -> Ret {
    ret(0)
}

/// `operator new` for the wind matrix array: a fixed mapped block.
fn allocate_wind(_: &mut Engine, _: &[u32]) -> Ret {
    ret(WIND_ARRAY)
}

/// `GetLodLevel`'s answer for the sentinel level cases.
fn lod_answer(_: &mut Engine, _: &[u32]) -> Ret {
    ret_f(0.25)
}

/// `_ftol2`: the truncation the C runtime does, the integer indefinite outside the range.
fn ftol_double(_: &mut Engine, a: &[u32]) -> Ret {
    let value = dbl(a, 0);
    let whole = if value.is_nan() || value >= 2147483648.0 || value <= -2147483649.0 {
        i32::MIN
    } else {
        value as i32
    };
    ret(whole as u32)
}

/// What the tree functions' `SetError` path calls: `strlen` and the string assign.
fn set_error_callees(e: &mut Engine) {
    e.register(0x00ec_6130, answer_zero);
    e.register(0x0044_a7f0, quiet);
}

#[test]
fn speedtreert_store_engine_cc() {
    Diff::new(entry!(
        0x00b0_7490,
        speedtreert_b::store_engine_cc(Ptr, f32)
    ))
    .tree()
    .inputs(&[Input::Flag, Input::F32])
    .setup(|e, c| {
        world(e);
        let engine = if c.word(0) != 0 {
            e.mem.alloc(0x100)
        } else {
            0
        };
        let tree = speedtreert_tree(e, &[(TREE_ENGINE, engine)]);
        vec![tree, c.f32(1).to_bits()]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_store_engine_d0() {
    Diff::new(entry!(
        0x00b0_74c0,
        speedtreert_b::store_engine_d0(Ptr, f32)
    ))
    .tree()
    .inputs(&[Input::Flag, Input::F32])
    .setup(|e, c| {
        world(e);
        let engine = if c.word(0) != 0 {
            e.mem.alloc(0x100)
        } else {
            0
        };
        let tree = speedtreert_tree(e, &[(TREE_ENGINE, engine)]);
        vec![tree, c.f32(1).to_bits()]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_leaf_wind_method() {
    Diff::new(entry!(
        0x00b0_74f0,
        speedtreert_b::leaf_wind_method(Ptr) -> u32
    ))
    .tree()
    .inputs(&[Input::Word])
    .setup(|e, c| {
        world(e);
        let wind = e.mem.alloc(0x20);
        e.mem.set_u32(wind + 0x10, c.word(0));
        vec![speedtreert_tree(e, &[(TREE_WIND_ENGINE, wind)])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_leaf_wind_method() {
    Diff::new(entry!(
        0x00b0_7510,
        speedtreert_b::set_leaf_wind_method(Ptr, u32)
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        world(e);
        set_error_callees(e);
        let wind = e.mem.alloc(0x20);
        let leaf = e.mem.alloc(0x20);
        let tree = speedtreert_tree(e, &[(TREE_WIND_ENGINE, wind), (TREE_LEAF_GEOMETRY, leaf)]);
        e.mem.set_u8(tree + TREE_COMPUTED, u8::from(c.word(0) != 0));
        vec![tree, c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_branch_wind_method() {
    Diff::new(entry!(
        0x00b0_76c0,
        speedtreert_b::branch_wind_method(Ptr) -> u32
    ))
    .tree()
    .inputs(&[Input::Word])
    .setup(|e, c| {
        world(e);
        let wind = e.mem.alloc(0x20);
        e.mem.set_u32(wind + 8, c.word(0));
        vec![speedtreert_tree(e, &[(TREE_WIND_ENGINE, wind)])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_branch_wind_method() {
    Diff::new(entry!(
        0x00b0_76e0,
        speedtreert_b::set_branch_wind_method(Ptr, u32)
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        world(e);
        set_error_callees(e);
        e.register(0x0040_1000, answer_zero);
        let wind = e.mem.alloc(0x20);
        let geometry = e.mem.alloc(0x20);
        e.mem.set_u32(wind + 8, 0);
        e.mem.set_u8(geometry + 0x12, 0x77);
        let tree = speedtreert_tree(
            e,
            &[(TREE_WIND_ENGINE, wind), (TREE_BRANCH_GEOMETRY, geometry)],
        );
        e.mem.set_u8(tree + TREE_COMPUTED, u8::from(c.word(0) != 0));
        vec![tree, c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_frond_wind_method() {
    Diff::new(entry!(
        0x00b0_78e0,
        speedtreert_b::frond_wind_method(Ptr) -> u32
    ))
    .tree()
    .inputs(&[Input::Word])
    .setup(|e, c| {
        world(e);
        let wind = e.mem.alloc(0x20);
        e.mem.set_u32(wind + 0xc, c.word(0));
        vec![speedtreert_tree(e, &[(TREE_WIND_ENGINE, wind)])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_frond_wind_method() {
    Diff::new(entry!(
        0x00b0_7900,
        speedtreert_b::set_frond_wind_method(Ptr, u32)
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        world(e);
        set_error_callees(e);
        e.register(0x0040_1000, answer_zero);
        let wind = e.mem.alloc(0x20);
        let geometry = e.mem.alloc(0x20);
        e.mem.set_u32(wind + 0xc, 0);
        e.mem.set_u8(geometry + 0x12, 0x77);
        let tree = speedtreert_tree(
            e,
            &[(TREE_WIND_ENGINE, wind), (TREE_FROND_GEOMETRY, geometry)],
        );
        e.mem.set_u8(tree + TREE_COMPUTED, u8::from(c.word(0) != 0));
        vec![tree, c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_num_wind_matrices() {
    // 2 is the count the world starts with: it takes the unchanged path; 0, 1 and 3 allocate.
    Diff::new(entry!(
        0x00b0_7db0,
        speedtreert_b::set_num_wind_matrices(u16)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        world(e);
        e.register(0x00aa_3e40, allocate_wind);
        e.register(0x00aa_4060, quiet);
        e.register(0x00b3_ccb0, quiet);
        e.register(0x00b3_ccd0, quiet);
        let old = e.mem.alloc(0x100);
        e.mem.set_u16(WIND_MATRIX_SPAN, 2);
        e.mem.set_u32(WIND_MATRIX_SPAN + 4, old);
        vec![c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_resize_wind_matrices() {
    // The real matrix constructor and reset run on non-identity input. A null allocation
    // skips construction and the first reset then stops on its write for any nonzero count.
    Diff::new(entry!(
        0x00b0_7f20,
        speedtreert_b::resize_wind_matrices(Ptr, u16)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 2]), Input::Of(&[0, 1, 2, 3]), Input::Flag])
    .expect_stops(|c| c.word(0) != c.word(1) && c.word(1) != 0 && c.word(2) == 0)
    .setup(|e, c| {
        world(e);
        let old_count = c.word(0);
        let old = if old_count == 0 {
            0
        } else {
            block(e, 0x80, &[TWO; 32])
        };
        let table = block(e, 8, &[old_count, old]);
        let allocates = c.word(2) != 0;
        e.register_double(0x00aa_3e40, move |e, a| {
            ret(if allocates {
                e.mem.alloc(a[1].max(4))
            } else {
                0
            })
        });
        e.register(0x00aa_4060, quiet);
        vec![table, c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_local_matrices() {
    Diff::new(entry!(
        0x00b0_8050,
        speedtreert_b::set_local_matrices(Ptr, u32, u32)
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Of(&[0, 1, 5]), Input::Of(&[0, 1, 3])])
    .setup(|e, c| {
        world(e);
        set_error_callees(e);
        e.register(0x00b3_7570, quiet);
        e.mem.set_u16(WIND_MATRIX_SPAN, 4);
        let wind = e.mem.alloc(0x20);
        let tree = speedtreert_tree(e, &[(TREE_WIND_ENGINE, wind)]);
        e.mem.set_u8(tree + TREE_COMPUTED, u8::from(c.word(0) != 0));
        vec![tree, c.word(1), c.word(2)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_discrete_leaf_flag() {
    Diff::new(entry!(
        0x00b0_84f0,
        speedtreert_b::set_discrete_leaf_flag(u32)
    ))
    .tree()
    .inputs(&[Input::Word])
    .setup(|e, c| {
        world(e);
        e.mem.set_u8(0x011f_8b78, 0x5a);
        vec![c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_two_engine_floats() {
    Diff::new(entry!(
        0x00b0_8500,
        speedtreert_b::set_two_engine_floats(Ptr, f32, f32)
    ))
    .tree()
    .inputs(&[Input::F32, Input::F32Swept(0x3f80_0000)])
    .float_sweep(24)
    .setup(|e, c| {
        world(e);
        let engine = e.mem.alloc(0x100);
        let tree = speedtreert_tree(e, &[(TREE_ENGINE, engine)]);
        vec![tree, c.f32(0).to_bits(), c.f32(1).to_bits()]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_discrete_frond_lod_level() {
    // The first word selects the sentinel level (the tree's own) or the given float; the third is
    // the frond level count.
    Diff::new(entry!(
        0x00b0_85a0,
        speedtreert_b::discrete_frond_lod_level(Ptr, f32) -> u16
    ))
    .tree()
    .inputs(&[Input::Flag, Input::F32, Input::Of(&[0, 1, 2, 3, 0xffff])])
    .float_sweep(32)
    .setup(|e, c| {
        world(e);
        e.register(0x00b0_8440, lod_answer);
        e.register(0x00ec_62c0, ftol_double);
        let tree = speedtreert_tree(e, &[]);
        e.mem.set_u16(tree + TREE_FROND_LEVELS, c.word(2) as u16);
        let level = if c.word(0) != 0 {
            0xbf80_0000
        } else {
            c.f32(1).to_bits()
        };
        vec![tree, level]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_frond_lod_levels() {
    Diff::new(entry!(
        0x00b0_8730,
        speedtreert_b::frond_lod_levels(Ptr) -> u16
    ))
    .tree()
    .inputs(&[Input::Word])
    .setup(|e, c| {
        world(e);
        let tree = speedtreert_tree(e, &[]);
        e.mem.set_u16(tree + TREE_FROND_LEVELS, c.word(0) as u16);
        vec![tree]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_clear_branch_colors() {
    Diff::new(entry!(0x00b0_8750, speedtreert_b::clear_branch_colors(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            world(e);
            e.register(0x00ac_2f70, quiet);
            let geometry = if c.word(0) != 0 {
                e.mem.alloc(0x200)
            } else {
                0
            };
            vec![speedtreert_tree(e, &[(TREE_BRANCH_GEOMETRY, geometry)])]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtreert_clear_branch_wind() {
    Diff::new(entry!(0x00b0_8780, speedtreert_b::clear_branch_wind(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            world(e);
            e.register(0x0044_a0a0, quiet);
            e.register(0x00b0_e510, quiet);
            let geometry = if c.word(0) != 0 {
                e.mem.alloc(0x200)
            } else {
                0
            };
            if geometry != 0 {
                let vector = geometry + 0x178;
                e.mem.set_u32(vector, 0x1234);
                e.mem.set_u32(vector + 0x0c, 0);
                e.mem.set_u32(vector + 0x10, 0);
                e.mem.set_u32(vector + 0x14, 0);
            }
            vec![speedtreert_tree(e, &[(TREE_BRANCH_GEOMETRY, geometry)])]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtreert_update_leaf_geometry() {
    Diff::new(entry!(
        0x00b0_88b0,
        speedtreert_b::update_leaf_geometry(Ptr)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        world(e);
        e.register(0x00b2_8ed0, quiet);
        let geometry = if c.word(0) != 0 {
            e.mem.alloc(0x200)
        } else {
            0
        };
        vec![speedtreert_tree(e, &[(TREE_LEAF_GEOMETRY, geometry)])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_delete_branch_geometry() {
    // Computed, branch geometry present, no instance data, the shared count, and the engine.
    Diff::new(entry!(
        0x00b0_88d0,
        speedtreert_b::delete_branch_geometry(Ptr)
    ))
    .tree()
    .inputs(&[
        Input::Flag,
        Input::Flag,
        Input::Flag,
        Input::Of(&[0, 1, 2]),
        Input::Flag,
    ])
    .setup(|e, c| {
        world(e);
        e.register(0x00b2_e9c0, quiet);
        e.register(0x00aa_4060, quiet);
        let geometry = if c.word(1) != 0 {
            e.mem.alloc(0x200)
        } else {
            0
        };
        let instance = if c.word(2) != 0 { e.mem.alloc(0x20) } else { 0 };
        let count = e.mem.alloc(0x10);
        e.mem.set_u32(count, c.word(3));
        let engine = if c.word(4) != 0 {
            e.mem.alloc(0x100)
        } else {
            0
        };
        if engine != 0 {
            e.mem.set_u32(engine + ENGINE_BRANCH_GEOMETRY, 0x99);
        }
        let tree = speedtreert_tree(
            e,
            &[
                (TREE_ENGINE, engine),
                (TREE_BRANCH_GEOMETRY, geometry),
                (TREE_INSTANCE_DATA, instance),
                (TREE_INSTANCE_REF_COUNT, count),
            ],
        );
        e.mem.set_u8(tree + TREE_COMPUTED, u8::from(c.word(0) != 0));
        vec![tree]
    })
    .run()
    .assert_same();
}

// ---- SpeedTreeRT (speedtreert_a) ----
//
// The tree object is a CSpeedTreeRT (0xA0 bytes) with its engine, geometries, lighting, wind and
// instance parts linked; the functions read them by the PC offsets the translation uses. The
// try-block functions report errors through SetError (0x00b09270), now native in the family: the
// string calls inside it are stand-ins.

/// The log page word that makes the instance allocation fail.
const MAKE_NULL: u32 = LOG + 0xfd0;

/// A CSpeedTreeRT with every part the converted functions read linked.
fn speed_tree(e: &mut Engine) -> u32 {
    let tree = block(e, 0xa0, &[0; 0x28]);
    let engine = block(e, 0x200, &[0; 0x80]);
    let branch = block(e, 0x200, &[0; 0x80]);
    let leaf = block(e, 0x80, &[0; 0x20]);
    let lighting = block(e, 0xb0, &[0; 0x2c]);
    let wind = block(e, 0x44, &[0; 0x11]);
    let frond_engine = block(e, 0x80, &[0; 0x20]);
    let frond_geometry = block(e, 0x200, &[0; 0x80]);
    let instance_data = block(e, 0x14, &[0; 5]);
    let instance_count = block(e, 4, &[0]);
    let instance_list = block(e, 0x10, &[0; 4]);
    for (offset, value) in [
        (0x00, engine),
        (0x04, branch),
        (0x08, leaf),
        (0x0c, lighting),
        (0x10, wind),
        (0x30, instance_count),
        (0x34, instance_data),
        (0x38, instance_list),
        (0x5c, frond_engine),
        (0x60, frond_geometry),
    ] {
        e.mem.set_u32(tree + offset, value);
    }
    tree
}

/// The string calls SetError makes: a zero length and an assign that does nothing.
/// `memcpy(destination, source, count)`.
fn memcpy_double(e: &mut Engine, a: &[u32]) -> Ret {
    let bytes = e.mem.bytes(a[1], a[2]);
    e.mem.write(a[0], &bytes);
    Ret::default()
}

/// `operator new` of the game's manager: a zeroed test block, or zero when [`MAKE_NULL`] is set.
fn allocate_double(e: &mut Engine, a: &[u32]) -> Ret {
    if e.mem.u32(MAKE_NULL) != 0 {
        return ret(0);
    }
    let block = e.mem.alloc(a[1]);
    for offset in (0..a[1]).step_by(4) {
        e.mem.set_u32(block + offset, 0);
    }
    ret(block)
}

#[test]
fn speedtreert_vector_times_matrix() {
    // The vector and the 4x4 matrix, the result fresh or over either operand.
    Diff::new(entry!(
        0x00b0_5000,
        speedtreert_a::vector_times_matrix_4x4(Ptr, Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&inputs(&[&[Input::Of(OUTS)], &[Input::F32; 19]]))
    .float_sweep(32)
    .setup(|e, c| {
        world(e);
        let this = block(e, 12, &floats(c, 1, 3));
        let matrix = block(e, 0x40, &floats(c, 4, 16));
        let out = out_for(e, c.word(0), this, matrix, 12);
        vec![this, out, matrix]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_destroy_embedded_tex_coords() {
    Diff::new(entry!(
        0x00b0_50d0,
        speedtreert_a::destroy_embedded_tex_coords(Ptr)
    ))
    .tree()
    .setup(|e, _| vec![block(e, 0x54, &[0x7777_7777; 0x15])])
    .run()
    .assert_same();
}

#[test]
fn speedtreert_construct_embedded_tex_coords() {
    // The 0x54-byte record over known words: the six leading words, the empty string member and
    // the eight floats from +0x34 are written.
    Diff::new(entry!(
        0x00b0_5130,
        speedtreert_a::construct_embedded_tex_coords(Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, _| {
        world(e);
        e.register(0x0044_a730, |_, _| Ret::default());
        vec![block(e, 0x54, &[0x7777_7777; 0x15])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_make_instance() {
    // The allocation fails (null answered) or succeeds, building the instance from the source.
    Diff::new(entry!(
        0x00b0_5210,
        speedtreert_a::make_instance(Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        world(e);
        let source = speed_tree(e);
        let source_engine = block(e, 0x20, &[0, 0x3f80_0000, 0x4000_0000, 0x4040_0000]);
        e.mem.set_u32(source, source_engine);
        e.mem.set_u32(MAKE_NULL, u32::from(c.word(0) == 0));
        e.register(0x00aa_3e40, allocate_double);
        e.register(0x00b0_ddc0, |_, _| Ret::default());
        e.register(0x00ec_44d0, memcpy_double);
        e.register(0x00b0_8440, |_, _| ret_f(0.5));
        vec![source]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_parse_bool() {
    // The index inside the four-byte vector (a zero and a set byte) or past its end (the checked
    // read reports, then reads the byte after it).
    Diff::new(entry!(0x00b0_6180, speedtreert_a::parse_bool(Ptr) -> bool))
        .tree()
        .inputs(&[Input::Of(&[0, 2, 3, 4])])
        .setup(|e, c| {
            world(e);
            let this = block(e, 0x18, &[0; 6]);
            let storage = heap(e, 8, &[]);
            for i in 0..8u32 {
                e.mem.set_u8(storage + i, u8::from(i % 3 == 0));
            }
            e.mem.set_u32(this, c.word(0));
            e.mem.set_u32(this + 4 + 0x0c, storage);
            e.mem.set_u32(this + 4 + 0x10, storage + 4);
            e.mem.set_u32(this + 4 + 0x14, storage + 8);
            vec![this]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtreert_set_size_outputs() {
    // The two output addresses handed to the engine.
    Diff::new(entry!(
        0x00b0_6260,
        speedtreert_a::set_size_outputs(Ptr, u32, u32)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, _| {
        world(e);
        let tree = speed_tree(e);
        let size = block(e, 4, &[0]);
        let variance = block(e, 4, &[0]);
        vec![tree, size, variance]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_tree_size() {
    // A size above zero, zero, negative or NaN, with the transient data intact or not.
    Diff::new(entry!(
        0x00b0_6280,
        speedtreert_a::set_tree_size(Ptr, f32, f32)
    ))
    .tree()
    .inputs(&[Input::F32, Input::F32Swept(0x3f00_0000), Input::Flag])
    .float_sweep(16)
    .setup(|e, c| {
        world(e);
        let tree = speed_tree(e);
        e.mem
            .set_u8(e.mem.u32(tree) + 0x21, u8::from(c.word(2) == 1));
        set_error_callees(e);
        vec![tree, bits(c, 0), bits(c, 1)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_branch_wind_level() {
    // The engine's +0x48 word, with the transient data intact or not.
    Diff::new(entry!(
        0x00b0_6440,
        speedtreert_a::branch_wind_level(Ptr) -> u32
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        world(e);
        let tree = speed_tree(e);
        let engine = e.mem.u32(tree);
        e.mem.set_u8(engine + 0x21, u8::from(c.word(0) == 1));
        e.mem.set_u32(engine + 0x48, 0x1234_5678);
        set_error_callees(e);
        vec![tree]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_branch_lighting_method() {
    // Methods 0, 1 and 2, before and after Compute.
    Diff::new(entry!(
        0x00b0_6660,
        speedtreert_a::set_branch_lighting_method(Ptr, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2]), Input::Flag])
    .setup(|e, c| {
        world(e);
        let tree = speed_tree(e);
        e.mem.set_u8(tree + 0x45, u8::from(c.word(1) == 1));
        set_error_callees(e);
        vec![tree, c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_leaf_lighting_method() {
    Diff::new(entry!(
        0x00b0_6810,
        speedtreert_a::set_leaf_lighting_method(Ptr, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2]), Input::Flag])
    .setup(|e, c| {
        world(e);
        let tree = speed_tree(e);
        e.mem.set_u8(tree + 0x45, u8::from(c.word(1) == 1));
        set_error_callees(e);
        vec![tree, c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_frond_lighting_method() {
    Diff::new(entry!(
        0x00b0_69c0,
        speedtreert_a::set_frond_lighting_method(Ptr, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2]), Input::Flag])
    .setup(|e, c| {
        world(e);
        let tree = speed_tree(e);
        e.mem.set_u8(tree + 0x45, u8::from(c.word(1) == 1));
        set_error_callees(e);
        vec![tree, c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_get_camera() {
    // Both outputs, one null or both: the camera is copied, or SetError is told.
    Diff::new(entry!(0x00b0_6b70, speedtreert_a::get_camera(u32, u32)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .setup(|e, c| {
            world(e);
            for i in 0..3u32 {
                e.mem.set_u32(0x011f_8e9c + 4 * i, 0x3f80_0000 + i);
                e.mem.set_u32(0x011f_8eac + 4 * i, 0x4000_0000 + i);
            }
            e.register(0x00ec_44d0, memcpy_double);
            set_error_callees(e);
            let position = if c.word(0) & 1 != 0 {
                block(e, 12, &[0; 3])
            } else {
                0
            };
            let direction = if c.word(0) & 2 != 0 {
                block(e, 12, &[0; 3])
            } else {
                0
            };
            vec![position, direction]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtreert_set_time() {
    // The time stored, then the (empty) list of trees notified.
    Diff::new(entry!(0x00b0_7060, speedtreert_a::set_time(f32)))
        .tree()
        .inputs(&[Input::F32])
        .float_sweep(8)
        // The iterator locals are written 8 bytes at a time; the rest of the 0x18-byte frame is
        // not, so compare only what the doubles write.
        .stack_bytes(8)
        .setup(|e, c| {
            world(e);
            e.register(0x00b1_0430, |e, a| {
                e.mem.set_u32(a[0], 0);
                e.mem.set_u32(a[0] + 4, 0);
                Ret::default()
            });
            e.register(0x00b0_eca0, |_, _| ret(1));
            e.register(0x00fd_f05c, |_, _| Ret::default());
            e.register(0x00fd_f100, |_, _| Ret::default());
            vec![bits(c, 0)]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtreert_set_rocking_leaves() {
    // The flag byte stored at the wind engine's +0x14.
    Diff::new(entry!(
        0x00b0_71c0,
        speedtreert_a::set_rocking_leaves(Ptr, u8)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 0xff])])
    .setup(|e, c| {
        world(e);
        vec![speed_tree(e), c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_num_leaf_rocking_groups() {
    // A count of zero (stored as one), one and five, before and after Compute.
    Diff::new(entry!(
        0x00b0_71f0,
        speedtreert_a::set_num_leaf_rocking_groups(Ptr, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 5]), Input::Flag])
    .setup(|e, c| {
        world(e);
        let tree = speed_tree(e);
        e.mem.set_u8(tree + 0x45, u8::from(c.word(1) == 1));
        set_error_callees(e);
        vec![tree, c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_engine_float_9c() {
    // The float stored at +0x9C, with an engine and without.
    Diff::new(entry!(
        0x00b0_7390,
        speedtreert_a::set_engine_float_9c(Ptr, f32)
    ))
    .tree()
    .inputs(&[Input::F32, Input::Flag])
    .float_sweep(8)
    .setup(|e, c| {
        world(e);
        let tree = speed_tree(e);
        if c.word(1) == 0 {
            e.mem.set_u32(tree, 0);
        }
        vec![tree, bits(c, 0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_engine_float_98() {
    // The float stored at +0x98, with an engine and without.
    Diff::new(entry!(
        0x00b0_73c0,
        speedtreert_a::set_engine_float_98(Ptr, f32)
    ))
    .tree()
    .inputs(&[Input::F32, Input::Flag])
    .float_sweep(8)
    .setup(|e, c| {
        world(e);
        let tree = speed_tree(e);
        if c.word(1) == 0 {
            e.mem.set_u32(tree, 0);
        }
        vec![tree, bits(c, 0)]
    })
    .run()
    .assert_same();
}

/// A tree for the trunk getters: the engine and its branch geometry present, or either null.
fn trunk_tree(e: &mut Engine, engine_null: bool, geometry_null: bool) -> u32 {
    let tree = speed_tree(e);
    let engine = e.mem.u32(tree);
    if engine_null {
        e.mem.set_u32(tree, 0);
    } else if geometry_null {
        e.mem.set_u32(engine + 0x5c, 0);
    } else {
        let geometry = block(e, 0x20, &[0; 8]);
        e.mem.set_u32(engine + 0x5c, geometry);
        e.mem.set_u32(geometry + 0x18, 0x3f80_0000);
        e.mem.set_u32(geometry + 0x1c, 0x4000_0000);
    }
    tree
}

#[test]
fn speedtreert_trunk_width() {
    // The geometry's +0x18 float, or zero without an engine or geometry.
    Diff::new(entry!(
        0x00b0_73f0,
        speedtreert_a::trunk_width(Ptr) -> f32
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Flag])
    .setup(|e, c| vec![trunk_tree(e, c.word(0) == 1, c.word(1) == 1)])
    .run()
    .assert_same();
}

#[test]
fn speedtreert_trunk_length() {
    // The geometry's +0x1C float, or zero without an engine or geometry.
    Diff::new(entry!(
        0x00b0_7440,
        speedtreert_a::trunk_length(Ptr) -> f32
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Flag])
    .setup(|e, c| vec![trunk_tree(e, c.word(0) == 1, c.word(1) == 1)])
    .run()
    .assert_same();
}

// ---- CSpeedTreeRT (speedtreert_d) ----

/// `CSpeedTreeRT`'s fields these functions read.
const TREE_LEAF_FACTORS: u32 = 0x2c;
const TREE_SIZES: u32 = 0x40;
const TREE_EMBEDDED: u32 = 0x4c;
const TREE_SHADOW: u32 = 0x50;
const TREE_FROND_ENGINE: u32 = 0x5c;
const TREE_HORIZONTAL: u32 = 0x6d;

/// The callees these functions reach, as stand-ins: the memory manager's allocate, the leaf level
/// count, the vector erase, the element construct and insert, the projected shadow's compute, the
/// C runtime's `atan2` and `strlen`.
const SPEEDTREERT_ALLOCATE: u32 = 0x00aa_3e40;
const SPEEDTREERT_LEAF_LEVELS: u32 = 0x00b0_8710;
const SPEEDTREERT_VECTOR_ERASE: u32 = 0x00b0_e510;
const SPEEDTREERT_CONSTRUCT: u32 = 0x00b1_0990;
const SPEEDTREERT_INSERT: u32 = 0x00b0_e880;
const SPEEDTREERT_SHADOW: u32 = 0x00b3_ea10;

fn atan2_double(_: &mut Engine, a: &[u32]) -> Ret {
    ret_f(dbl(a, 0).atan2(dbl(a, 2)))
}

fn strlen_double(e: &mut Engine, a: &[u32]) -> Ret {
    let mut at = a[0];
    let mut length = 0u32;
    while e.mem.u8(at) != 0 {
        length += 1;
        at += 1;
    }
    ret(length)
}

/// The shared world plus the constants and stand-ins these functions reach.
fn speedtreert_world(e: &mut Engine) {
    world(e);
    // The centre factor [01016248], as a float.
    e.mem.set_u32(0x0101_6248, 0x3f00_0000);
    e.register(ATAN2, atan2_double);
    e.register(STRLEN, strlen_double);
    e.register_double(SPEEDTREERT_ALLOCATE, |e, a| ret(e.mem.alloc(a[1].max(4))));
}

/// A `std::string` at `at`: inline (reserve 0) when `heap_text` is 0, else a heap text pointer
/// with a reserve of 0x10.
fn put_string(e: &mut Engine, at: u32, heap_text: u32) {
    e.mem.set_u32(at + 4, heap_text);
    e.mem
        .set_u32(at + 0x18, if heap_text == 0 { 0 } else { 0x10 });
}

/// The `std::vector<SShape>` fields at `at` over `capacity` elements (none when the capacity is
/// zero), `count` of them used.
fn shape_vector(e: &mut Engine, at: u32, count: u32, capacity: u32) -> u32 {
    e.mem.set_u32(at, 0x1234_5678);
    if capacity == 0 {
        e.mem.set_u32(at + 0x0c, 0);
        e.mem.set_u32(at + 0x10, 0);
        e.mem.set_u32(at + 0x14, 0);
        return 0;
    }
    let storage = heap(e, 0x1c * capacity, &[]);
    e.mem.set_u32(at + 0x0c, storage);
    e.mem.set_u32(at + 0x10, storage + 0x1c * count);
    e.mem.set_u32(at + 0x14, storage + 0x1c * capacity);
    storage
}

/// A checked iterator at `position` of a vector whose end is `end`.
fn iterator_at(e: &mut Engine, position: u32, end: u32) -> u32 {
    let vector = block(e, 0x20, &[]);
    let proxy = block(e, 8, &[]);
    e.mem.set_u32(proxy, vector);
    e.mem.set_u32(vector + 0x10, end);
    let iterator = block(e, 8, &[]);
    e.mem.set_u32(iterator, proxy);
    e.mem.set_u32(iterator + 4, position);
    iterator
}

#[test]
fn speedtree_wind_weights_first_or_null() {
    // An empty vector, and one with three elements.
    Diff::new(entry!(0x00b0_b830, speedtreert_d::wind_weights(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 3])])
        .setup(|e, c| {
            world(e);
            let count = c.word(0);
            let geometry = block(e, 0x180, &[]);
            let storage = heap(e, 16, &[1, 2, 3, 4]);
            let (first, last) = if count == 0 {
                (0, 0)
            } else {
                (storage, storage + 4 * count)
            };
            e.mem.set_u32(geometry + 0x160 + 0x0c, first);
            e.mem.set_u32(geometry + 0x160 + 0x10, last);
            e.mem.set_u32(geometry + 0x160 + 0x14, storage + 16);
            vec![geometry]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_azimuth() {
    // atan2 of a vector's y and x, scaled.
    Diff::new(entry!(0x00b0_c470, speedtreert_d::azimuth(Ptr) -> f32))
        .tree()
        .inputs(&inputs(&[&[Input::F32], &SWEPT[..2]]))
        .float_sweep(16)
        .setup(|e, c| {
            speedtreert_world(e);
            vec![block(e, 12, &floats(c, 0, 3))]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_billboard_vertices() {
    // The valid byte set or clear; two scales swept.
    Diff::new(entry!(
        0x00b0_c780,
        speedtreert_d::fill_billboard_vertices(Ptr, f32, f32) -> Ptr
    ))
    .tree()
    .inputs(&inputs(&[&[Input::Flag, Input::F32], &SWEPT[..2]]))
    .float_sweep(16)
    .setup(|e, c| {
        speedtreert_world(e);
        for i in 0..12u32 {
            e.mem.set_u32(0x011f_8d08 + 4 * i, float_word(i));
        }
        let billboard = block(e, 0x34, &[]);
        e.mem
            .set_u8(billboard + 0x30, if c.word(0) == 1 { 1 } else { 0 });
        vec![billboard, bits(c, 1), bits(c, 2)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_leaf_lod_size_factors() {
    // The table made for zero, one or four levels, or already there.
    Diff::new(entry!(
        0x00b0_cb10,
        speedtreert_d::leaf_lod_size_factors(Ptr) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 4]), Input::Flag])
    .max_calls(100_000)
    .setup(|e, c| {
        speedtreert_world(e);
        let levels = c.word(0);
        e.register_double(SPEEDTREERT_LEAF_LEVELS, move |_, _| ret(levels));
        let tree = block(e, 0xa0, &[]);
        e.mem.set_u32(tree + 0x24, 0x3f40_0000);
        if c.word(1) == 1 {
            let table = heap(e, 16, &[0x1111_1111, 0x2222_2222, 0x3333_3333, 0x4444_4444]);
            e.mem.set_u32(tree + TREE_LEAF_FACTORS, table);
        } else {
            e.mem.set_u32(tree + TREE_LEAF_FACTORS, 0);
        }
        vec![tree]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_parse_projected_shadow() {
    Diff::new(entry!(
        0x00b0_cd40,
        speedtreert_d::parse_projected_shadow(Ptr, Ptr)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        let tree = speedtree_tree(e, &[(TREE_SHADOW, 0xdead_beef)]);
        let access = block(e, 8, &[]);
        let storage = if c.word(0) == 0 {
            0
        } else {
            block(e, 0x40, &[])
        };
        e.register_double(SPEEDTREERT_ALLOCATE, move |_, _| ret(storage));
        // A distinct return value makes a caller storing the raw block detectable.
        e.register_double(0x00b3_e6c0, |_, a| ret(a[0] + 4));
        e.register_double(0x00b3_e750, |e, a| {
            e.mem.set_u32(a[1], a[0]);
            ret(0)
        });
        vec![tree, access]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_compute_self_shadow_tex_coords() {
    // Branch, frond and shadow present or not, embedded coordinates or not.
    Diff::new(entry!(
        0x00b0_cdd0,
        speedtreert_d::compute_self_shadow_tex_coords(Ptr)
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Flag, Input::Flag, Input::Flag])
    .max_calls(100_000)
    .setup(|e, c| {
        speedtreert_world(e);
        e.register(SPEEDTREERT_SHADOW, |_, _| ret(0));
        let tree = block(e, 0xa0, &[]);
        let geometry = if c.word(0) == 1 {
            block(e, 0x10, &[])
        } else {
            0
        };
        e.mem.set_u32(tree + TREE_BRANCH_GEOMETRY, geometry);
        let geometry = if c.word(1) == 1 {
            block(e, 0x10, &[])
        } else {
            0
        };
        e.mem.set_u32(tree + TREE_FROND_GEOMETRY, geometry);
        let shadow = if c.word(2) == 1 {
            block(e, 0x40, &[])
        } else {
            0
        };
        e.mem.set_u32(tree + TREE_SHADOW, shadow);
        let embedded = if c.word(3) == 1 {
            block(e, 0x40, &[])
        } else {
            0
        };
        e.mem.set_u32(tree + TREE_EMBEDDED, embedded);
        let sizes = block(
            e,
            0x18,
            &[
                0x3f80_0000,
                0xc000_0000,
                0x4040_0000,
                0x4000_0000,
                0xbf80_0000,
                0x3f00_0000,
            ],
        );
        e.mem.set_u32(tree + TREE_SIZES, sizes);
        vec![tree]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_vec3_add() {
    // The sum other + this into a fresh block or over an operand.
    Diff::new(entry!(0x00b0_cf90, speedtreert_d::vec3_add(Ptr, Ptr, Ptr) -> Ptr))
        .tree()
        .inputs(&inputs(&[&[Input::Of(OUTS), Input::F32], &SWEPT[..5]]))
        .float_sweep(24)
        .setup(|e, c| {
            world(e);
            let this = block(e, 12, &floats(c, 1, 3));
            let other = block(e, 12, &floats(c, 4, 3));
            let out = out_for(e, c.word(0), this, other, 12);
            vec![this, out, other]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_vec3_scale() {
    // this * scalar into a fresh block or over the vector.
    Diff::new(entry!(
        0x00b0_cff0,
        speedtreert_d::vec3_scale(Ptr, Ptr, f32) -> Ptr
    ))
    .tree()
    .inputs(&inputs(&[&[Input::Of(OUTS), Input::F32], &SWEPT[..3]]))
    .float_sweep(24)
    .setup(|e, c| {
        world(e);
        let this = block(e, 12, &floats(c, 2, 3));
        let out = out_for(e, c.word(0), this, this, 12);
        vec![this, out, bits(c, 1)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_texture_names() {
    // No leaf or frond textures, or some; shadow and embedded coordinates or not.
    Diff::new(entry!(0x00b0_d040, speedtreert_d::texture_names(Ptr, u32)))
        .tree()
        .inputs(&[
            Input::Of(&[0, 2]),
            Input::Of(&[0, 1]),
            Input::Flag,
            Input::Flag,
        ])
        .max_calls(100_000)
        .setup(|e, c| {
            speedtreert_world(e);
            let tree = block(e, 0xa0, &[]);
            let engine = block(e, 0x200, &[]);
            e.mem.set_u32(tree + TREE_ENGINE, engine);
            put_string(e, engine + 0x24, 0);
            let leaves = c.word(0);
            let leaf_storage = heap(e, 0x54 * leaves.max(1), &[]);
            let leaf_vector = engine + 0xa4;
            e.mem.set_u32(
                leaf_vector + 0x0c,
                if leaves == 0 { 0 } else { leaf_storage },
            );
            e.mem.set_u32(
                leaf_vector + 0x10,
                if leaves == 0 {
                    0
                } else {
                    leaf_storage + 0x54 * leaves
                },
            );
            e.mem.set_u32(
                leaf_vector + 0x14,
                if leaves == 0 {
                    0
                } else {
                    leaf_storage + 0x54 * leaves
                },
            );
            for i in 0..leaves {
                let entry = leaf_storage + 0x54 * i;
                let text = if i == 0 { 0 } else { heap(e, 8, &[]) };
                put_string(e, entry + 0x14, text);
            }
            let frond_engine = block(e, 0x80, &[]);
            e.mem.set_u32(tree + TREE_FROND_ENGINE, frond_engine);
            let fronds = c.word(1);
            let frond_storage = heap(e, 0x2c * fronds.max(1), &[]);
            let frond_vector = frond_engine + 0x50;
            e.mem.set_u32(
                frond_vector + 0x0c,
                if fronds == 0 { 0 } else { frond_storage },
            );
            e.mem.set_u32(
                frond_vector + 0x10,
                if fronds == 0 {
                    0
                } else {
                    frond_storage + 0x2c * fronds
                },
            );
            e.mem.set_u32(
                frond_vector + 0x14,
                if fronds == 0 {
                    0
                } else {
                    frond_storage + 0x2c * fronds
                },
            );
            for i in 0..fronds {
                let entry = frond_storage + 0x2c * i;
                let text = if i == 0 { 0 } else { heap(e, 8, &[]) };
                put_string(e, entry, text);
            }
            if c.word(2) == 1 {
                let shadow = block(e, 0x40, &[]);
                e.mem.set_u32(tree + TREE_SHADOW, shadow);
                put_string(e, shadow + 0x24, 0);
            } else {
                e.mem.set_u32(tree + TREE_SHADOW, 0);
            }
            if c.word(3) == 1 {
                let embedded = block(e, 0x40, &[]);
                e.mem.set_u32(tree + TREE_EMBEDDED, embedded);
                put_string(e, embedded + 0x18, 0);
            } else {
                e.mem.set_u32(tree + TREE_EMBEDDED, 0);
            }
            let out = block(e, 0x1c, &[0; 7]);
            vec![tree, out]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_frond_texture_name() {
    // Each entry of the vector, inline or on the heap.
    Diff::new(entry!(
        0x00b0_d490,
        speedtreert_d::frond_texture_name(Ptr, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        world(e);
        let frond = block(e, 0x80, &[]);
        let storage = heap(e, 0x2c * 3, &[]);
        e.mem.set_u32(frond + 0x50 + 0x0c, storage);
        e.mem.set_u32(frond + 0x50 + 0x10, storage + 0x2c * 3);
        e.mem.set_u32(frond + 0x50 + 0x14, storage + 0x2c * 3);
        for i in 0..3u32 {
            let text = if i == 1 { heap(e, 8, &[]) } else { 0 };
            put_string(e, storage + 0x2c * i, text);
        }
        vec![frond, c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_horizontal_billboard_corners() {
    // No horizontal billboard, or one with swept tree sizes.
    Diff::new(entry!(
        0x00b0_d5f0,
        speedtreert_d::horizontal_billboard_corners(Ptr)
    ))
    .tree()
    .inputs(&inputs(&[&[Input::Flag], &SWEPT[..6]]))
    .float_sweep(16)
    .setup(|e, c| {
        world(e);
        let tree = block(e, 0xa0, &[]);
        e.mem
            .set_u8(tree + TREE_HORIZONTAL, if c.word(0) == 1 { 1 } else { 0 });
        let sizes = block(e, 0x18, &floats(c, 1, 6));
        e.mem.set_u32(tree + TREE_SIZES, sizes);
        vec![tree]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_parse_user_data() {
    Diff::new(entry!(
        0x00b0_d500,
        speedtreert_d::parse_user_data(Ptr, Ptr)
    ))
    .tree()
    .family(&forms::FORMS)
    .ignore_calls(&STRING_IN_PLACE)
    .inputs(&[Input::Of(&[0, 1, 2]), Input::Flag])
    .setup(|e, c| {
        speedtreert_world(e);
        let tags: &[u32] = match c.word(0) {
            0 => &[17, 19001],
            1 => &[19002, 19001],
            _ => &[19002, 42, 19002, 19001],
        };
        let bytes = 4 * tags.len() as u32;
        let storage = block(e, bytes, tags);
        let access = block(
            e,
            0x1c,
            &[0, 0, 0, 0, storage, storage + bytes, storage + bytes],
        );
        e.mem.set_u32(HEAP_STRING, c.word(1));
        vec![speedtreert_tree(e, &[(0x68, 0x1234)]), access]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_copy_string() {
    // The empty string, and strings of 3 and 20 characters.
    Diff::new(entry!(0x00b0_d7c0, speedtreert_d::copy_string(u32) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 3, 20])])
        .setup(|e, c| {
            speedtreert_world(e);
            let length = c.word(0);
            let text = heap(e, length + 4, &[]);
            for i in 0..length {
                e.mem.set_u8(text + i, b'a' + (i % 26) as u8);
            }
            e.mem.set_u8(text + length, 0);
            vec![text]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_clear_vector() {
    // An empty vector or one with two elements.
    Diff::new(entry!(0x00b0_dc10, speedtreert_d::clear_vector(Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 2])])
        .setup(|e, c| {
            world(e);
            let vector = block(e, 0x20, &[]);
            let count = c.word(0);
            let proxy = block(e, 8, &[]);
            e.mem.set_u32(vector, proxy);
            let storage = heap(e, 0x1c * count.max(1), &[]);
            e.mem.set_u32(vector + 0x0c, storage);
            e.mem.set_u32(vector + 0x10, storage + 0x1c * count);
            e.mem.set_u32(vector + 0x14, storage + 0x1c * count);
            e.register(SPEEDTREERT_VECTOR_ERASE, |e, a| logged(e, a, 0xe510));
            vec![vector]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_construct_shape_vector() {
    Diff::new(entry!(
        0x00b0_dfb0,
        speedtreert_d::construct_shape_vector(Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        let proxy = if c.word(0) == 0 {
            0
        } else {
            block(e, 8, &[0x1111_1111, 0x2222_2222])
        };
        e.register_double(PROXY_ALLOCATE, move |_, _| ret(proxy));
        // Seed all vector fields so the real zero-count initializer's writes are observable.
        vec![block(e, 0x18, &[0xdead_beef; 6])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_push_shape() {
    // With room (two extra slots) or none, from an empty vector too.
    Diff::new(entry!(0x00b0_e090, speedtreert_d::push_shape(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 3]), Input::Of(&[0, 2])])
        .max_calls(100_000)
        .setup(|e, c| {
            world(e);
            let vector = block(e, 0x20, &[]);
            let count = c.word(0);
            shape_vector(e, vector, count, count + c.word(1));
            e.register(SPEEDTREERT_CONSTRUCT, |e, a| {
                e.mem.set_u32(a[0], 0xaaaa_aaaa);
                ret(0)
            });
            e.register(SPEEDTREERT_INSERT, |e, a| logged(e, a, 0xe880));
            let value = block(e, 0x1c, &[7, 8, 9, 10, 11, 12, 13]);
            vec![vector, value]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_shape_iterator_next() {
    // Inside the vector, and at its end (the invalid-parameter path).
    Diff::new(entry!(
        0x00b0_eb30,
        speedtreert_d::shape_iterator_next(Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 0x1c, 0x38])])
    .setup(|e, c| {
        world(e);
        vec![iterator_at(e, c.word(0), 0x38)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_shape_iterator_deref() {
    // Inside the vector, and at its end (the invalid-parameter path).
    Diff::new(entry!(
        0x00b0_ebb0,
        speedtreert_d::shape_iterator_deref(Ptr) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 0x1c, 0x38])])
    .setup(|e, c| {
        world(e);
        vec![iterator_at(e, c.word(0), 0x38)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_word_iterator_next() {
    // Inside the vector, and at its end (the invalid-parameter path).
    Diff::new(entry!(
        0x00b0_ec20,
        speedtreert_d::word_iterator_next(Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 4, 8])])
    .setup(|e, c| {
        world(e);
        vec![iterator_at(e, c.word(0), 8)]
    })
    .run()
    .assert_same();
}

// ---- SpeedTreeRT's transient data and SetError (speedtreert_g) ----

#[test]
fn speedtreert_free_transient_data() {
    // A projected shadow or not; branch and frond geometry or not.
    Diff::new(entry!(0x00b0_87d0, speedtreert_g::free_transient_data(Ptr)))
        .tree()
        .inputs(&[Input::Flag, Input::Flag, Input::Flag])
        .setup(|e, c| {
            world(e);
            e.register(STRING_TIDY, quiet);
            e.register(DEALLOCATE, quiet);
            e.register(0x0044_a0a0, quiet);
            let shadow = if c.word(0) == 1 {
                let shadow = block(e, 0x40, &[]);
                e.mem.set_u32(shadow + 0x24, 0xfeed_face);
                shadow
            } else {
                0
            };
            let branch = if c.word(1) == 1 {
                block(e, 0x200, &[])
            } else {
                0
            };
            let frond = if c.word(2) == 1 {
                block(e, 0x200, &[])
            } else {
                0
            };
            vec![speedtreert_tree(
                e,
                &[
                    (TREE_SHADOW, shadow),
                    (TREE_BRANCH_GEOMETRY, branch),
                    (TREE_FROND_GEOMETRY, frond),
                ],
            )]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtreert_set_error() {
    // The empty message, and messages of 3 and 20 characters.
    Diff::new(entry!(0x00b0_9270, speedtreert_g::set_error(u32)))
        .tree()
        .inputs(&[Input::Of(&[0, 3, 20])])
        .setup(|e, c| {
            world(e);
            e.register(STRLEN, strlen_double);
            e.register(STRING_ASSIGN_TEXT, quiet);
            let length = c.word(0);
            let message = heap(e, length + 4, &[]);
            for i in 0..length {
                e.mem.set_u8(message + i, b'a' + (i % 26) as u8);
            }
            e.mem.set_u8(message + length, 0);
            vec![message]
        })
        .run()
        .assert_same();
}

// ---- CSpeedTreeRT (speedtreert_e) ----

#[test]
fn speedtree_parse_error_deleting_destruct() {
    // The delete flag's bit clear and set, with other bits around it.
    Diff::new(entry!(
        0x00b0_9730,
        speedtreert_e::parse_error_deleting_destruct(Ptr, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        world(e);
        e.register_double(STRING_TIDY, |e, a| logged(e, a, 0xa730));
        e.register_double(EXCEPTION_DESTRUCT, |e, a| logged(e, a, 0x79a1));
        e.register_double(DEALLOCATE, |e, a| logged(e, a, 0x4060));
        vec![
            block(
                e,
                0x20,
                &[0x1111_2222, 0, 0, 0x3333_4444, 0, 0, 0x5555_6666],
            ),
            c.word(0),
        ]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_transform_collision_shapes() {
    // An empty shape vector, then one of each shape type (0, 1, 2 and an unknown one), each
    // moved through the matrix and scaled by its diagonal.
    Diff::new(entry!(
        0x00b0_4db0,
        speedtreert_e::transform_collision_shapes(Ptr, Ptr)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        e.register_double(0x00b1_0430, |e, a| {
            let proxy = e.mem.u32(a[2]);
            e.mem.set_u32(a[0], proxy);
            e.mem.set_u32(a[0] + 4, a[1]);
            Ret::default()
        });
        e.register_double(0x00b0_eca0, |e, a| {
            ret(u32::from(e.mem.u32(a[0] + 4) == e.mem.u32(a[1] + 4)))
        });
        let at = block(e, 0x20, &[]);
        if c.word(0) == 0 {
            vector(e, at, 0x1c, &[], 0);
        } else {
            let word = |value: f32| value.to_bits();
            let shapes: [[u32; 7]; 4] = [
                [
                    0,
                    word(1.0),
                    word(2.0),
                    word(3.0),
                    word(1.5),
                    word(2.5),
                    word(3.5),
                ],
                [
                    1,
                    word(-1.0),
                    word(0.5),
                    word(4.0),
                    word(2.0),
                    word(-2.0),
                    word(0.25),
                ],
                [
                    2,
                    word(0.25),
                    word(8.0),
                    word(-3.0),
                    word(4.0),
                    word(5.0),
                    word(-6.0),
                ],
                [
                    7,
                    word(9.0),
                    word(10.0),
                    word(11.0),
                    word(12.0),
                    word(13.0),
                    word(14.0),
                ],
            ];
            let refs: Vec<&[u32]> = shapes.iter().map(|shape| shape.as_slice()).collect();
            vector(e, at, 0x1c, &refs, 4);
        }
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            *word = ((i as f32) * 0.5 - 1.0).to_bits();
        }
        m[0] = 1.25f32.to_bits();
        m[5] = 2.5f32.to_bits();
        m[10] = (-1.5f32).to_bits();
        let matrix = block(e, 0x40, &m);
        vec![at, matrix]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_wind_strength() {
    // A strength below zero (the error path) and one at or above it; the second and third values
    // as given or the sentinel; the wind methods 1 or not; rocking leaves; geometries or none.
    Diff::new(entry!(
        0x00b0_7b00,
        speedtreert_e::set_wind_strength(Ptr, f32, f32, f32) -> f32
    ))
    .tree()
    .inputs(&[Input::F32, Input::Of(&[0, 1, 2, 4, 8, 16, 0x1c, 0x1f])])
    .float_sweep(8)
    .setup(|e, c| {
        wind_world(e);
        error_doubles(e);
        e.register_double(0x00b2_7820, quiet);
        let scenario = c.word(1);
        let wind = block(e, 0x44, &[]);
        e.mem.set_u32(wind, 2.0f32.to_bits());
        e.mem.set_u32(wind + 4, 3.0f32.to_bits());
        e.mem.set_u32(wind + 0x18, 1.5f32.to_bits());
        e.mem.set_u32(wind + 0x1c, 0.75f32.to_bits());
        if scenario & 4 != 0 {
            e.mem.set_u32(wind + 8, 1);
            e.mem.set_u32(wind + 0xc, 1);
            e.mem.set_u32(wind + 0x10, 1);
        }
        e.mem.set_u8(wind + 0x14, u8::from(scenario & 8 != 0));
        let geometry = |e: &mut Engine| {
            let g = block(e, 0x20, &[]);
            e.mem.set_u8(g + 0x12, 1);
            g
        };
        let (branch, frond, leaf) = if scenario & 16 != 0 {
            (0, 0, 0)
        } else {
            (geometry(e), geometry(e), geometry(e))
        };
        let tree = speedtree_tree(
            e,
            &[(0x04, branch), (0x08, leaf), (0x10, wind), (0x60, frond)],
        );
        let sentinel = (-1.0f32).to_bits();
        let second = if scenario & 1 != 0 {
            sentinel
        } else {
            0.5f32.to_bits()
        };
        let third = if scenario & 2 != 0 {
            sentinel
        } else {
            4.0f32.to_bits()
        };
        vec![tree, bits(c, 0), second, third]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_set_camera() {
    // Both outputs (one or both null), and new values equal to the stored camera or differing in
    // one part; the maths gets a finite and a NaN direction component.
    Diff::new(entry!(0x00b0_6c10, speedtreert_e::set_camera(u32, u32)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2, 3]), Input::Of(&[0, 1, 2, 3, 4])])
        .setup(|e, c| {
            world(e);
            error_doubles(e);
            e.map(0x0102_3000, 0x1000);
            e.mem.set_u32(0x011a_d11c, 0.25f32.to_bits());
            e.mem.set_u32(0x011a_d120, 1.5f32.to_bits());
            e.mem.set_u32(0x0102_3cd8, 2.0f32.to_bits());
            e.mem.set_u32(0x010a_4d88, 0.75f32.to_bits());
            e.register_double(0x00b2_7080, quiet);
            e.register_double(0x00ec_9610, |_, _| ret_f(0.6));
            e.register_double(0x00fd_f05c, quiet);
            e.register_double(0x00fd_f100, quiet);
            e.register_double(0x00b1_0430, |e, a| {
                let proxy = e.mem.u32(a[2]);
                e.mem.set_u32(a[0], proxy);
                e.mem.set_u32(a[0] + 4, a[1]);
                Ret::default()
            });
            e.register_double(0x00b0_eca0, |e, a| {
                ret(u32::from(e.mem.u32(a[0] + 4) == e.mem.u32(a[1] + 4)))
            });
            let stored_position = [1.0f32, 2.0, 3.0];
            let stored_direction = [0.5f32, 0.25, 0.125];
            for i in 0..3u32 {
                e.mem
                    .set_u32(0x011f_8e9c + 4 * i, stored_position[i as usize].to_bits());
                e.mem
                    .set_u32(0x011f_8eac + 4 * i, stored_direction[i as usize].to_bits());
            }
            let mut position = stored_position;
            let mut direction = stored_direction;
            let differ = c.word(1);
            if differ & 1 != 0 {
                position[0] += 0.5;
            }
            if differ & 2 != 0 {
                direction[0] += 0.5;
            }
            if differ == 4 {
                direction[2] = f32::NAN;
            }
            let position_out = if c.word(0) & 1 != 0 {
                block(e, 12, &position.map(f32::to_bits))
            } else {
                0
            };
            let direction_out = if c.word(0) & 2 != 0 {
                block(e, 12, &direction.map(f32::to_bits))
            } else {
                0
            };
            vec![position_out, direction_out]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_get_frond_geometry() {
    // No frond geometry (SetError); then a frond geometry, with the discrete flag off and on.
    Diff::new(entry!(
        0x00b0_b920,
        speedtreert_e::get_frond_geometry(Ptr, u32, i16)
    ))
    .tree()
    .translation_calls_plainly(&[0x00b0_85a0])
    .inputs(&[Input::Of(&[0, 1]), Input::Flag, Input::Flag])
    .max_cases(12)
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        error_doubles(e);
        e.map(0x0102_3000, 0x1000);
        e.mem.set_u32(0x0102_3cd8, 255.0f32.to_bits());
        e.mem.set_u32(0x0101_1590, 0x3f00_0000);
        let (tree, _) = branch_geometry_tree(e);
        let geometry = e.mem.u32(tree + 0x04);
        e.mem.set_u32(tree + 0x60, geometry);
        if c.word(2) == 0 {
            e.mem.set_u32(tree + 0x60, 0);
        }
        e.mem.set_u8(DISCRETE_LEAF_LOD_FLAG, c.word(1) as u8);
        let out = block(e, 0x80, &[]);
        vec![tree, out, c.word(0)]
    })
    .run()
    .assert_same();
}

// ---- CSpeedTreeRT (speedtreert_h) ----

#[test]
fn speedtreert_instance_constructor() {
    // The instance block's allocation fails or succeeds; the copied floats include a signalling
    // NaN (quieted through the x87).
    Diff::new(entry!(
        0x00b0_36d0,
        speedtreert_h::instance_constructor(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .local_at(0x00b0_ddc0, 1, 4)
    .inputs(&[Input::Flag])
    // A failed allocation leaves a null instance-data pointer, which the constructor stores
    // through: both sides stop on the unmapped write.
    .expect_stops(|case| case.word(0) == 0)
    .setup(|e, c| {
        world(e);
        e.register_double(0x00aa_3e40, allocate_double);
        e.register_double(0x00ec_44d0, memcpy_double);
        e.register_double(0x00b0_ddc0, quiet);
        e.register_double(0x00b0_8440, |_, _| ret_f(0.5));
        e.mem.set_u32(MAKE_NULL, u32::from(c.word(0) == 0));
        let engine = block(e, 0x20, &[0, ONE, TWO, 0x4040_0000]);
        let count = block(e, 4, &[7]);
        let list = block(e, 0x10, &[0; 4]);
        let source = block(e, 0xa0, &[0; 40]);
        for i in 0..40u32 {
            e.mem.set_u32(source + 4 * i, 0x1000_0000 + i);
        }
        e.mem.set_u32(source, engine);
        e.mem.set_u32(source + 0x1c, 0x7f80_0001);
        e.mem.set_u32(source + 0x30, count);
        e.mem.set_u32(source + 0x38, list);
        e.mem.set_u8(source + 0x44, 0x5a);
        e.mem.set_u8(source + 0x45, 0xa5);
        e.mem.set_u16(source + 0x54, 0x1234);
        e.mem.set_u16(source + 0x64, 0x5678);
        e.mem.set_u8(source + 0x6c, 0x11);
        e.mem.set_u8(source + 0x6d, 0x22);
        let this = block(e, 0xa0, &[0xdead_beef; 40]);
        vec![this, source]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_leaf_geometry() {
    // The level given (the early return), or -1 by the leaf lod method: 1 with both blended
    // levels in range, with the second out, and with neither (no levels, the discrete flag
    // making one); 3; and the discrete level below the level count or past it. No levels also
    // makes the first loop run zero times.
    Diff::new(entry!(
        0x00b0_bc00,
        speedtreert_h::leaf_geometry(Ptr, u32, i16)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4, 5, 6, 7, 8])])
    .max_cases(9)
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let (levels, level, method, flag, discrete, radius) = match c.word(0) {
            0 => (2u32, 0u32, 0u32, 0u32, 0u32, ONE),
            1 => (2, 0xffff_ffff, 1, 0, 0, ONE),
            2 => (2, 0xffff_ffff, 1, 0, 0, MINUS_ONE),
            3 => (2, 0xffff_ffff, 1, 1, 0, ONE),
            4 => (2, 0xffff_ffff, 3, 0, 0, ONE),
            5 => (2, 0xffff_ffff, 0, 0, 0, ONE),
            6 => (2, 0xffff_ffff, 0, 0, 5, ONE),
            7 => (0, 0xffff_ffff, 0, 0, 0, ONE),
            _ => (0, 0xffff_ffff, 1, 1, 0, ONE),
        };
        e.register_double(0x00b0_8710, move |_, _| ret(levels));
        e.register_double(0x00b0_8440, |_, _| ret_f(0.5));
        e.register_double(0x00b2_88f0, |e, a| logged(e, a, 0x88f0));
        e.register_double(0x00b2_8e40, |e, a| logged(e, a, 0x8e40));
        e.register_double(0x00b0_8610, move |_, _| ret(discrete));
        e.register_double(ATAN2, |_, _| ret_f(0.25));
        e.register_double(ANGLE_MATH_FUNCTION, |_, _| ret_f(0.5));
        // The transition values run for real (the translation calls them plainly): their own
        // constants.
        e.map(0x0102_3000, 0x1000);
        e.mem.set_u64(0x0101_1590, 0.5f64.to_bits());
        e.mem.set_u32(0x0102_3cd8, 255.0f32.to_bits());
        for (i, value) in [0x3f80_0000u32, 0xbf80_0000, 0x4000_0000]
            .into_iter()
            .enumerate()
        {
            let offset = 4 * u32::try_from(i).unwrap();
            e.mem.set_u32(0x011f_8eac + offset, value);
        }
        e.mem.set_u8(DISCRETE_LEAF_LOD_FLAG, u8::from(flag != 0));
        let leaf = block(e, 0x40, &[]);
        let tree = block(e, 0xa0, &[0; 40]);
        e.mem.set_u32(tree + 0x08, leaf);
        e.mem.set_u32(tree + 0x18, method);
        e.mem.set_u32(tree + 0x1c, radius);
        e.mem.set_u32(tree + 0x20, 0x3f00_0000);
        e.mem.set_u32(tree + 0x24, 0x3e80_0000);
        e.mem.set_u32(tree + 0x28, 0x3f40_0000);
        e.mem.set_u8(tree + 0x44, 0x80);
        let out = block(e, 0xc0, &[0x5555_5555; 0x30]);
        vec![tree, out, level]
    })
    .run()
    .assert_same();
}

// ---- CSpeedTreeRT (speedtreert_f) ----

/// `CSpeedTreeRT`'s fields this group reads beside the ones above.
const TREE_BILLBOARD: u32 = 0x14;
const TREE_360_COUNT: u32 = 0x54;
/// The static camera direction the leaf and billboard code reads.
const CAMERA_DIRECTION: u32 = 0x011f_8eac;

/// The callees this group reaches: the current level of detail, the discrete leaf level and the
/// leaf geometry's per-level function.
const SPEEDTREERT_LOD_LEVEL: u32 = 0x00b0_8440;
const SPEEDTREERT_DISCRETE_LEAF_LEVEL: u32 = 0x00b0_8610;

#[test]
fn speedtree_wind_matrix_indices_first_or_null() {
    // An empty byte vector, and one with three elements.
    Diff::new(entry!(
        0x00b0_b8b0,
        speedtreert_f::wind_matrix_indices(Ptr) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 3])])
    .setup(|e, c| {
        world(e);
        let count = c.word(0);
        let geometry = block(e, 0x180, &[]);
        let storage = heap(e, 16, &[1, 2, 3, 4]);
        let (first, last) = if count == 0 {
            (0, 0)
        } else {
            (storage, storage + count)
        };
        e.mem.set_u32(geometry + 0x178 + 0x0c, first);
        e.mem.set_u32(geometry + 0x178 + 0x10, last);
        e.mem.set_u32(geometry + 0x178 + 0x14, storage + 16);
        vec![geometry]
    })
    .run()
    .assert_same();
}

/// The shared world for this group's record tests: the constants the transitions read, and a tree
/// with the given discrete flag, leaf level count, level of detail, embedded coordinates and
/// horizontal billboard.
fn speedtreert_f_world(
    e: &mut Engine,
    discrete: bool,
    levels: u32,
    lod: f32,
    embedded: bool,
    horizontal: bool,
) -> u32 {
    world(e);
    e.map(0x0102_3000, 0x1000);
    e.map(0x0103_c000, 0x1000);
    e.mem.set_u32(0x0102_3cd8, 255.0f32.to_bits());
    e.mem.set_u32(0x0101_1590, 0x3f00_0000);
    e.mem.set_u32(0x011a_d124, 0x3f80_0000);
    e.register_double(SPEEDTREERT_LEAF_LEVELS, move |_, _| ret(levels));
    e.register_double(SPEEDTREERT_LOD_LEVEL, move |_, _| ret_f(f64::from(lod)));
    e.mem.set_u8(DISCRETE_LEAF_LOD_FLAG, u8::from(discrete));
    let sizes = block(
        e,
        0x18,
        &[
            0x3f80_0000,
            0x4000_0000,
            0x4040_0000,
            0x4080_0000,
            0x40a0_0000,
            0x40c0_0000,
        ],
    );
    let billboard = block(e, 0x34, &[]);
    let embedded = if embedded {
        let embedded = block(e, 0x40, &[]);
        e.mem.set_u32(embedded + 8, 3);
        e.mem.set_u32(embedded + 0x0c, 0x0102_0000);
        embedded
    } else {
        0
    };
    let tree = speedtree_tree(
        e,
        &[
            (TREE_BILLBOARD, billboard),
            (0x1c, 0x3f80_0000),
            (0x20, 0x3f00_0000),
            (0x28, 0x3e80_0000),
            (TREE_SIZES, sizes),
            (TREE_EMBEDDED, embedded),
            (0x44, 0x40),
        ],
    );
    e.mem.set_u8(tree + TREE_HORIZONTAL, u8::from(horizontal));
    tree
}

#[test]
fn speedtree_get_transition_values() {
    // Every branch of the blend: the two-level path (with the caps at one), the single level
    // beyond the radius, and the ends of the range.
    Diff::new(entry!(
        0x00b0_c8d0,
        speedtreert_f::get_transition_values(f32, u32, f32, f32, f32, f32, u32, u32, u32, u32)
    ))
    .tree()
    .inputs(&inputs(&[
        &[Input::F32],
        &[Input::Of(&[0, 1, 2, 3, 4])],
        &SWEPT[..1],
        &SWEPT[1..2],
        &SWEPT[2..3],
        &SWEPT[3..4],
    ]))
    .float_sweep(16)
    .setup(|e, c| {
        world(e);
        e.map(0x0102_3000, 0x1000);
        e.mem.set_u32(0x0102_3cd8, 255.0f32.to_bits());
        e.mem.set_u32(0x0101_1590, 0x3f00_0000);
        let first_value = block(e, 4, &[0x1111_1111]);
        let second_value = block(e, 4, &[0x2222_2222]);
        let first_level = block(e, 4, &[0x3333_3333]);
        let second_level = block(e, 4, &[0x4444_4444]);
        vec![
            bits(c, 0),
            c.word(1),
            bits(c, 2),
            bits(c, 3),
            bits(c, 4),
            bits(c, 5),
            first_value,
            second_value,
            first_level,
            second_level,
        ]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_billboard_geometry() {
    // The discrete flag off (the valid bytes cleared); on with a level matching the top one, the
    // second one, neither, and the horizontal billboard with and without embedded coordinates.
    Diff::new(entry!(
        0x00b0_c4f0,
        speedtreert_f::billboard_geometry(Ptr, u32)
    ))
    .tree()
    .inputs(&[
        Input::Flag,
        Input::Flag,
        Input::Flag,
        Input::Of(&[0, 1, 3, 5, 0xffff]),
        Input::Of(&[
            0x0000_0000,
            0x3e80_0000,
            0x3f00_0000,
            0x3f66_6666,
            0x3f80_0000,
        ]),
    ])
    .max_calls(100_000)
    .setup(|e, c| {
        let tree = speedtreert_f_world(
            e,
            c.word(0) == 1,
            c.word(3),
            f32::from_bits(c.word(4)),
            c.word(2) == 1,
            c.word(1) == 1,
        );
        let out = block(e, 0x140, &[0xcccc_cccc; 0x50]);
        vec![tree, out]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_billboard_geometry_360() {
    // The plain part invalid (early return), no 360-degree billboards (early return), a negative
    // azimuth (wrapped), the nearer-image bit set or clear, and embedded coordinates or not.
    Diff::new(entry!(
        0x00b0_c050,
        speedtreert_f::billboard_geometry_360(Ptr, u32, u32)
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 0x20]),
        Input::Of(&[3, 5, 0xffff]),
        Input::Of(&[0x0000_0000, 0x3e80_0000, 0x3f00_0000, 0x3f66_6666]),
        Input::Of(&[0, 4]),
        Input::Flag,
        Input::Of(&[0xbf00_0000, 0x3f00_0000]),
    ])
    .max_calls(100_000)
    .setup(|e, c| {
        let tree = speedtreert_f_world(e, true, c.word(1), f32::from_bits(c.word(2)), true, false);
        e.mem.set_u16(tree + TREE_360_COUNT, c.word(3) as u16);
        words(e, CAMERA_DIRECTION, &[0x3f80_0000, 0x3f80_0000, 0]);
        let angle = f32::from_bits(c.word(5));
        e.register_double(ATAN2, move |_, _| ret_f(f64::from(angle)));
        let out = block(e, 0x140, &[0xcccc_cccc; 0x50]);
        vec![tree, out, c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_leaf_geometry_for_lod() {
    // The leaf lod method 1, 3 and the discrete one; the discrete flag off and on; a level below
    // zero (the early return); and leaf levels of none, one, two, four and 0xffff.
    Diff::new(entry!(
        0x00b0_ad00,
        speedtreert_f::leaf_geometry_for_lod(Ptr, u32, f32)
    ))
    .tree()
    .inputs(&[
        Input::Flag,
        Input::Of(&[0, 1, 2, 4, 0xffff]),
        Input::F32,
        Input::Of(&[0, 1, 3]),
        Input::Of(&[0, 1]),
    ])
    .max_calls(100_000)
    .setup(|e, c| {
        let tree = speedtreert_f_world(e, c.word(0) == 1, c.word(1), c.f32(2), false, false);
        let discrete = c.word(4);
        e.register_double(SPEEDTREERT_DISCRETE_LEAF_LEVEL, move |_, _| ret(discrete));
        e.register_double(LEAF_GEOMETRY_LEVEL, |e, a| logged(e, a, 0x8e40));
        e.register_double(ATAN2, |_, _| ret_f(0.25));
        e.register_double(ANGLE_MATH_FUNCTION, |_, _| ret_f(0.5));
        words(e, CAMERA_DIRECTION, &[0x3f80_0000, 0x3f80_0000, 0]);
        let leaf = block(e, 0x40, &[]);
        e.mem.set_u32(tree + 0x08, leaf);
        e.mem.set_u32(tree + 0x18, c.word(3));
        let out = block(e, 0x140, &[0xcccc_cccc; 0x50]);
        vec![tree, out, bits(c, 2)]
    })
    .run()
    .assert_same();
}

// ---- The frond engine's getters and vector clears (frond_a) ----

#[test]
fn speedtree_frond_level() {
    // Every word value, all bits kept.
    Diff::new(entry!(0x00b1_8300, frond_a::level(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 7, 0xffff_ffff])])
        .setup(|e, c| {
            world(e);
            let this = block(e, 0x84, &[]);
            e.mem.set_u32(this + 0x48, c.word(0));
            vec![this]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_frond_enabled() {
    // The flag byte clear, set, and every bit set.
    Diff::new(entry!(0x00b1_8320, frond_a::enabled(Ptr) -> u8))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 0xff])])
        .setup(|e, c| {
            world(e);
            let this = block(e, 0x84, &[]);
            e.mem.set_u8(this + 0x4c, c.word(0) as u8);
            vec![this]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_clear_guide_vector() {
    // An empty vector, one with two elements, and a partial range.
    Diff::new(entry!(0x00b1_de20, frond_a::clear_guide_vector(Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            let mode = c.word(0);
            let at = block(e, 0x18, &[]);
            let proxy = block(e, 8, &[]);
            e.mem.set_u32(proxy, at);
            e.mem.set_u32(at, proxy);
            let storage = heap(e, 0x38 * 2, &[]);
            let (first, last) = match mode {
                0 => (storage, storage),
                1 => (storage, storage + 0x70),
                _ => (storage + 0x38, storage + 0x70),
            };
            e.mem.set_u32(at + 0x0c, first);
            e.mem.set_u32(at + 0x10, last);
            e.mem.set_u32(at + 0x14, storage + 0x70);
            vec![at]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_clear_texture_vector() {
    // An empty vector, one with three elements, and a partial range.
    Diff::new(entry!(0x00b1_e2f0, frond_a::clear_texture_vector(Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            let mode = c.word(0);
            let at = block(e, 0x18, &[]);
            let proxy = block(e, 8, &[]);
            e.mem.set_u32(proxy, at);
            e.mem.set_u32(at, proxy);
            let storage = heap(e, 0x2c * 3, &[]);
            let (first, last) = match mode {
                0 => (storage, storage),
                1 => (storage, storage + 0x84),
                _ => (storage + 0x2c, storage + 0x84),
            };
            e.mem.set_u32(at + 0x0c, first);
            e.mem.set_u32(at + 0x10, last);
            e.mem.set_u32(at + 0x14, storage + 0x84);
            vec![at]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_frond_vec3_store() {
    // Three floats stored through the x87 stack (a signalling NaN is quieted).
    Diff::new(entry!(0x00b1_add0, frond_c::vec3_store(Ptr, f32, f32, f32)))
        .tree()
        .inputs(&[
            Input::F32,
            Input::F32Swept(0x3f9d_70a4),
            Input::F32Swept(0xbf40_0000),
        ])
        .float_sweep(24)
        .setup(|e, c| {
            world(e);
            vec![
                block(e, 12, &[0x5555_5555; 3]),
                c.f32(0).to_bits(),
                c.f32(1).to_bits(),
                c.f32(2).to_bits(),
            ]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_frond_texture_push_back() {
    // `push_back` of the 0x2C-byte texture vector: into an empty vector (the checked insert),
    // with spare room (the element construct), full (the insert), and an empty vector with
    // storage (the insert at its first element).
    Diff::new(entry!(0x00b1_e1e0, frond_c::push_texture(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            match c.word(0) {
                0 => {
                    vector(e, v, 0x2c, &[], 0);
                }
                1 => {
                    vector(e, v, 0x2c, &[&[ONE; 11]], 3);
                }
                2 => {
                    let one = texture_words(0x1000_0000);
                    let two = texture_words(0x2000_0000);
                    vector(e, v, 0x2c, &[&one, &two], 2);
                }
                _ => {
                    vector(e, v, 0x2c, &[], 2);
                }
            }
            e.register(0x00b2_43a0, |e, a| {
                e.mem.set_u32(a[0], 0xaaaa_aaaa);
                ret(0)
            });
            let value = block(e, 0x2c, &[HALF, ONE, TWO, 0, NAN, MINUS_ONE, 0, 0, 0, 0, 0]);
            vec![v, value]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_frond_float_vector_push_back() {
    // The same branches for the vector of 0x18-byte float vectors.
    Diff::new(entry!(0x00b1_e640, frond_c::push_float_vector(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            match c.word(0) {
                0 => {
                    vector(e, v, 0x18, &[], 0);
                }
                1 => {
                    vector(e, v, 0x18, &[&[ONE; 6]], 3);
                }
                2 => {
                    vector(e, v, 0x18, &[&[ONE; 6], &[TWO; 6]], 2);
                }
                _ => {
                    vector(e, v, 0x18, &[&[ONE; 6]], 2);
                    let first = e.mem.u32(v + 0x0c);
                    e.mem.set_u32(v + 0x10, first.wrapping_sub(0x18));
                }
            }
            e.register(0x00b2_4580, |e, a| {
                e.mem.set_u32(a[0], 0xbbbb_bbbb);
                ret(0)
            });
            e.register(0x00b1_fd50, |e, a| logged(e, a, 0xfd50));
            let value = block(e, 0x18, &[HALF, ONE, TWO, 0, NAN, MINUS_ONE]);
            vec![v, value]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_push_vertex() {
    // `push_back` with spare capacity, into an empty vector (the insert path) and into a full one.
    let element: &[u32] = &[
        HALF, ONE, TWO, 0, NAN, MINUS_ONE, ONE, HALF, TWO, 0, NAN, MINUS_ONE, ONE, HALF,
    ];
    Diff::new(entry!(0x00b1_d980, frond_b::push_vertex(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            match c.word(0) {
                0 => vector(e, v, 0x38, &[], 0),
                1 => vector(e, v, 0x38, &[element], 3),
                _ => vector(e, v, 0x38, &[element, element], 2),
            };
            let value = block(e, 0x38, element);
            vec![v, value]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_element_at() {
    // An index in range (the first and the second element) and one past the end (invalid).
    Diff::new(entry!(0x00b1_db00, frond_b::element_at(Ptr, u32) -> Ptr))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            vector(e, v, 0x38, &[&[ONE; 14], &[TWO; 14]], 4);
            vec![v, c.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_push_guide() {
    // `push_back` with spare capacity, into an empty vector (the insert path) and into a full one.
    // The elements' vertex vectors are empty (a zero proxy and no storage), so a copy builds its
    // own proxy and the frees are of null.
    Diff::new(entry!(0x00b1_db40, frond_b::push_guide(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            match c.word(0) {
                0 => vector(e, v, 0x38, &[], 0),
                1 => vector(e, v, 0x38, &[&[0u32; 14]], 3),
                _ => vector(e, v, 0x38, &[&[0u32; 14], &[0u32; 14]], 2),
            };
            let value = block(e, 0x38, &[0u32; 14]);
            e.mem.set_u32(value + 0x18, ONE);
            e.mem.set_u32(value + 0x1c, HALF);
            e.mem.set_u8(value + 0x20, 2);
            e.mem.set_u32(value + 0x24, TWO);
            e.mem.set_u32(value + 0x28, NAN);
            e.mem.set_u32(value + 0x2c, MINUS_ONE);
            e.mem.set_u32(value + 0x30, 7);
            e.mem.set_u32(value + 0x34, 3);
            vec![v, value]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_push_guide_lod() {
    // `push_back` of the guide-lod vector with spare capacity, into an empty vector (the insert
    // path) and into a full one; the elements are empty guide vectors.
    Diff::new(entry!(0x00b1_df80, frond_b::push_guide_lod(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            let v = block(e, 0x18, &[]);
            // An empty guide vector whose begin/end/capacity all point at a real block, so the
            // full-vector insert copies it without reading address 0.
            let empty = e.mem.alloc(4);
            let element = [empty, empty, empty, empty, empty, empty];
            match c.word(0) {
                0 => vector(e, v, 0x18, &[], 0),
                1 => vector(e, v, 0x18, &[&element], 3),
                _ => vector(e, v, 0x18, &[&element, &element], 2),
            };
            let value = block(e, 0x18, &[0u32; 6]);
            vec![v, value]
        })
        .run()
        .assert_same();
}

// ---- The frond engine's spline assignment and vector template code (frond_g) ----

/// A `std::vector` at `at`: `count` elements of `size` bytes (word `w` of element `i` is
/// `seed + 0x100 * i + w`), with room for `capacity`.
fn frond_vector_at(e: &mut Engine, at: u32, size: u32, count: u32, capacity: u32, seed: u32) {
    let elements: Vec<Vec<u32>> = (0..count)
        .map(|i| {
            (0..size / 4)
                .map(|w| seed.wrapping_add(0x100 * i + w))
                .collect()
        })
        .collect();
    let refs: Vec<&[u32]> = elements.iter().map(|v| v.as_slice()).collect();
    vector(e, at, size, &refs, capacity);
}

/// A fresh block holding such a vector.
fn frond_vector(e: &mut Engine, size: u32, count: u32, capacity: u32, seed: u32) -> u32 {
    let at = block(e, 0x18, &[]);
    frond_vector_at(e, at, size, count, capacity, seed);
    at
}

/// What one `operator=` case has: the target's and source's element counts and capacities.
fn assign_counts(mode: u32) -> (u32, u32, u32, u32) {
    match mode {
        0 => (1, 1, 0, 0),
        1 => (2, 2, 1, 1),
        2 => (1, 4, 3, 3),
        _ => (1, 1, 3, 3),
    }
}

#[test]
fn frond_g_vec3_construct() {
    // Three floats stored through the x87 stack (a signalling NaN is quieted).
    Diff::new(entry!(
        0x00b1_ada0,
        frond_g::vec3_construct(Ptr, f32, f32, f32) -> Ptr
    ))
    .tree()
    .inputs(&[
        Input::F32,
        Input::F32Swept(0x3f9d_70a4),
        Input::F32Swept(0xbf40_0000),
    ])
    .float_sweep(24)
    .setup(|e, c| {
        world(e);
        vec![
            block(e, 0x18, &[0x5555_5555; 6]),
            bits(c, 0),
            bits(c, 1),
            bits(c, 2),
        ]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_g_rotate_x() {
    // The rotation about X of a fixed matrix, the angle swept.
    Diff::new(entry!(0x00b1_ae00, frond_g::rotate_x(Ptr, f32)))
        .tree()
        .inputs(&[Input::F32])
        .float_sweep(8)
        .setup(|e, c| {
            world(e);
            let this = block(e, 0x24, &[HALF, ONE, TWO, 0, ONE, HALF, TWO, 0, ONE]);
            vec![this, bits(c, 0)]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_g_spline_assign() {
    // The three floats (a signalling NaN copied through the x87) and the five vector fields,
    // with the source empty, shorter than the target, fitting its capacity and needing a
    // reallocation.
    Diff::new(entry!(0x00b1_c7a0, frond_g::spline_assign(Ptr, Ptr) -> Ptr))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .max_calls(100_000)
        .setup(|e, c| {
            world(e);
            let (target_count, target_capacity, source_count, source_capacity) =
                assign_counts(c.word(0));
            let target = block(e, 0x84, &[0x5555_5555; 0x21]);
            let source = block(e, 0x84, &[]);
            for (offset, value) in [(0u32, 0x3f80_0000), (4, 0x7f80_0001), (8, 0xc000_0000)] {
                e.mem.set_u32(target + offset, 0x4000_0000);
                e.mem.set_u32(source + offset, value);
            }
            for offset in [0x0c, 0x24, 0x54, 0x6c] {
                frond_vector_at(
                    e,
                    target + offset,
                    0x18,
                    target_count,
                    target_capacity,
                    0x1111_0000,
                );
                frond_vector_at(
                    e,
                    source + offset,
                    0x18,
                    source_count,
                    source_capacity,
                    0x2222_0000,
                );
            }
            frond_vector_at(
                e,
                target + 0x3c,
                4,
                target_count,
                target_capacity,
                0x3333_0000,
            );
            frond_vector_at(
                e,
                source + 0x3c,
                4,
                source_count,
                source_capacity,
                0x4444_0000,
            );
            vec![target, source]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_g_cvec_vector_assign() {
    // A self-assignment, an empty source, a source no longer than the target, one that fits the
    // capacity and one that has to reallocate.
    Diff::new(entry!(
        0x00b1_d130,
        frond_g::cvec_vector_assign(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let mode = c.word(0);
        let (target_count, target_capacity, source_count, source_capacity) = assign_counts(mode);
        let target = frond_vector(e, 0x18, target_count, target_capacity, 0x1111_0000);
        let source = if mode == 0 {
            target
        } else {
            frond_vector(e, 0x18, source_count, source_capacity, 0x2222_0000)
        };
        vec![target, source]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_g_float_vector_assign() {
    // The same branches for the 4-byte float vector.
    Diff::new(entry!(
        0x00b1_d5d0,
        frond_g::float_vector_assign(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let mode = c.word(0);
        let (target_count, target_capacity, source_count, source_capacity) = assign_counts(mode);
        let target = frond_vector(e, 4, target_count, target_capacity, 0x5555_0000);
        let source = if mode == 0 {
            target
        } else {
            frond_vector(e, 4, source_count, source_capacity, 0x6666_0000)
        };
        vec![target, source]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_g_vector_constructors() {
    // The proxy allocated and pointed at the vector, then the empty reserve.
    Diff::new(entry!(
        0x00b1_d8a0,
        frond_g::guide_vector_construct(Ptr) -> Ptr
    ))
    .tree()
    .setup(|e, _| {
        world(e);
        vec![block(e, 0x18, &[0x5555_5555; 6])]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b1_e090,
        frond_g::texture_vector_construct(Ptr) -> Ptr
    ))
    .tree()
    .setup(|e, _| {
        world(e);
        vec![block(e, 0x18, &[0x5555_5555; 6])]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_g_vector_destructors() {
    // The tidy and the proxy's free.
    Diff::new(entry!(0x00b1_da90, frond_g::guide_vector_destruct(Ptr)))
        .tree()
        .setup(|e, _| {
            world(e);
            vec![frond_vector(e, 0x38, 0, 0, 0)]
        })
        .run()
        .assert_same();
    Diff::new(entry!(0x00b1_df10, frond_g::guide_lod_vector_destruct(Ptr)))
        .tree()
        .setup(|e, _| {
            world(e);
            vec![frond_vector(e, 0x18, 0, 0, 0)]
        })
        .run()
        .assert_same();
    Diff::new(entry!(0x00b1_e170, frond_g::texture_vector_destruct(Ptr)))
        .tree()
        .setup(|e, _| {
            world(e);
            vec![frond_vector(e, 0x2c, 0, 0, 0)]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_g_cvec_range_copy() {
    // No element, one and three: the copy and the returned end.
    Diff::new(entry!(
        0x00b2_3e80,
        frond_g::cvec_range_copy(u32, u32, u32, u32, u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 3])])
    .setup(|e, c| {
        world(e);
        let count = c.word(0);
        let source = block(e, 0x18 * 3, &[0x1111_1111; 18]);
        let destination = block(e, 0x18 * 3, &[0x2222_2222; 18]);
        let last = source + 0x18 * count;
        vec![source, last, destination, 0, 0, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_g_const_iterator() {
    // The iterator at the first, second and last element, and below and above the range (the
    // invalid-parameter path, then the position still stored).
    Diff::new(entry!(
        0x00b4_2980,
        frond_g::const_iterator(Ptr, u32, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        world(e);
        let list = block(e, 0x18, &[]);
        vector(e, list, 0x38, &[&[ONE; 14], &[TWO; 14]], 4);
        let first = e.mem.u32(list + 0x0c);
        let last = e.mem.u32(list + 0x10);
        let position = match c.word(0) {
            0 => first,
            1 => first + 0x38,
            2 => last,
            3 => first.wrapping_sub(0x38),
            _ => last.wrapping_add(0x38),
        };
        let this = block(e, 8, &[0xaaaa_aaaa; 2]);
        vec![this, position, list]
    })
    .run()
    .assert_same();
}

// ---- The frond engine's guide, guide-lod and texture vector code (frond_h) ----

/// A guide element's words: an empty vertex vector (zero proxy and no storage) and distinct
/// field values.
fn guide_words(seed: u32) -> [u32; 14] {
    let mut words = [0u32; 14];
    for (i, word) in words.iter_mut().enumerate().skip(6) {
        *word = seed.wrapping_add(i as u32);
    }
    words
}

/// A texture element's words: an empty inline string and distinct float fields.
fn texture_words(seed: u32) -> [u32; 11] {
    let mut words = [0u32; 11];
    words[6] = 0x0f;
    for (i, word) in words.iter_mut().enumerate().skip(7) {
        *word = seed.wrapping_add(i as u32);
    }
    words
}

/// The vector's first and last element addresses and its proxy.
fn vector_words(e: &Engine, vector: u32) -> (u32, u32, u32) {
    (
        e.mem.u32(vector + 0x0c),
        e.mem.u32(vector + 0x10),
        e.mem.u32(vector),
    )
}

#[test]
fn frond_h_insert_guide() {
    // An empty vector, spare capacity at the first and middle element, a full vector (it grows),
    // and an insert at the end.
    let value = guide_words(0x9000_0000);
    Diff::new(entry!(
        0x00b1_dc50,
        frond_h::insert_guide(Ptr, Ptr, u32, u32, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .max_calls(100_000)
    .setup(move |e, c| {
        world(e);
        let v = block(e, 0x18, &[]);
        match c.word(0) {
            0 => vector(e, v, 0x38, &[], 0),
            1 => vector(e, v, 0x38, &[&[0u32; 14]], 3),
            2 => vector(e, v, 0x38, &[&[0u32; 14], &[0u32; 14]], 2),
            3 => vector(e, v, 0x38, &[&[0u32; 14], &[0u32; 14]], 6),
            _ => vector(e, v, 0x38, &[&[0u32; 14], &[0u32; 14]], 6),
        };
        let (first, last, proxy) = vector_words(e, v);
        let position = match c.word(0) {
            0 => 0,
            1 | 2 => first,
            3 => last,
            _ => first + 0x38,
        };
        let out = block(e, 8, &[]);
        let value = block(e, 0x38, &value);
        vec![v, out, proxy, position, value]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_h_erase_guide() {
    // One element and three, erasing the first, the middle and the last.
    Diff::new(entry!(
        0x00b1_dd80,
        frond_h::erase_guide(Ptr, Ptr, u32, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let v = block(e, 0x18, &[]);
        let count = if c.word(0) == 0 { 1 } else { 3 };
        let elements: Vec<[u32; 14]> = (0..count).map(guide_words).collect();
        let refs: Vec<&[u32]> = elements.iter().map(|w| w.as_slice()).collect();
        vector(e, v, 0x38, &refs, count);
        let first = e.mem.u32(v + 0x0c);
        let position = first + 0x38 * c.word(0).min(count - 1);
        let out = block(e, 8, &[]);
        vec![v, out, 0, position]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_h_insert_vertex() {
    // The same shapes as the guide insert, over vertex elements (no embedded vector).
    let value = [0x1234_5678u32, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];
    Diff::new(entry!(
        0x00b1_e840,
        frond_h::insert_vertex(Ptr, Ptr, u32, u32, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .max_calls(100_000)
    .setup(move |e, c| {
        world(e);
        let v = block(e, 0x18, &[]);
        match c.word(0) {
            0 => vector(e, v, 0x38, &[], 0),
            1 => vector(e, v, 0x38, &[&value], 3),
            2 => vector(e, v, 0x38, &[&value, &value], 2),
            _ => vector(e, v, 0x38, &[&value, &value], 6),
        };
        let (first, last, proxy) = vector_words(e, v);
        let position = match c.word(0) {
            0 => 0,
            1 | 2 => first,
            _ => last,
        };
        let out = block(e, 8, &[]);
        let value = block(e, 0x38, &value);
        vec![v, out, proxy, position, value]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_h_erase_guide_range() {
    // An empty range at the first element, one element, two and the whole vector.
    Diff::new(entry!(
        0x00b1_ea20,
        frond_h::erase_guide_range(Ptr, Ptr, u32, u32, u32, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let v = block(e, 0x18, &[]);
        let elements: Vec<[u32; 14]> = (0..3).map(guide_words).collect();
        let refs: Vec<&[u32]> = elements.iter().map(|w| w.as_slice()).collect();
        vector(e, v, 0x38, &refs, 3);
        let first = e.mem.u32(v + 0x0c);
        let last = e.mem.u32(v + 0x10);
        let (from, to) = match c.word(0) {
            0 => (first, first),
            1 => (first, first + 0x38),
            2 => (first, first + 0x70),
            _ => (first + 0x38, last),
        };
        let out = block(e, 8, &[]);
        vec![v, out, 0, from, 0, to]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_h_insert_n() {
    // A zero count, the length error, a vector that has to grow, and the two in-place cases
    // (fewer elements after the position than inserted, and enough).
    let value = guide_words(0x7000_0000);
    Diff::new(entry!(
        0x00b1_ecf0,
        frond_h::insert_n(Ptr, u32, u32, u32, Ptr)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4, 5])])
    .max_calls(100_000)
    .setup(move |e, c| {
        world(e);
        e.register(0x00b0_fb80, |_, _| Ret::default());
        let v = block(e, 0x18, &[]);
        let (count, capacity, position_index, insert) = match c.word(0) {
            0 => (1, 4, 0, 0),
            1 => (1, 1, 0, 0xffff_ffff),
            2 => (1, 1, 0, 2),
            3 => (1, 4, 1, 2),
            4 => (3, 6, 0, 2),
            _ => (2, 6, 1, 3),
        };
        let elements: Vec<[u32; 14]> = (0..count).map(guide_words).collect();
        let refs: Vec<&[u32]> = elements.iter().map(|w| w.as_slice()).collect();
        vector(e, v, 0x38, &refs, capacity);
        let first = e.mem.u32(v + 0x0c);
        let last = e.mem.u32(v + 0x10);
        let position = if position_index == 0 { first } else { last };
        let value = block(e, 0x38, &value);
        vec![v, 0, position, insert, value]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_h_insert_guide_lod() {
    // An empty vector, spare capacity, a full vector (it grows) and an insert at the end; the
    // elements are empty guide vectors with real storage pointers.
    Diff::new(entry!(
        0x00b1_f460,
        frond_h::insert_guide_lod(Ptr, Ptr, u32, u32, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let empty = e.mem.alloc(4);
        let element = [empty, empty, empty, empty, empty, empty];
        let v = block(e, 0x18, &[]);
        match c.word(0) {
            0 => vector(e, v, 0x18, &[], 0),
            1 => vector(e, v, 0x18, &[&element], 3),
            2 => vector(e, v, 0x18, &[&element, &element], 2),
            _ => vector(e, v, 0x18, &[&element, &element], 6),
        };
        let (first, last, proxy) = vector_words(e, v);
        let position = match c.word(0) {
            0 => 0,
            1 | 2 => first,
            _ => last,
        };
        let out = block(e, 8, &[]);
        let value = block(e, 0x18, &element);
        vec![v, out, proxy, position, value]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_h_tidy_guide_lod() {
    // No storage, then two empty guide vectors in storage (destroyed and freed, then zeroed).
    Diff::new(entry!(0x00b1_f650, frond_h::tidy_guide_lod(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            world(e);
            let at = block(e, 0x18, &[]);
            if c.word(0) == 0 {
                vector(e, at, 0x18, &[], 0);
            } else {
                let element = [0u32; 6];
                vector(e, at, 0x18, &[&element, &element], 2);
            }
            vec![at]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_h_insert_texture() {
    // An empty vector, spare capacity, a full vector (it grows) and an insert at the end.
    let value = texture_words(0x5000_0000);
    Diff::new(entry!(
        0x00b1_f6d0,
        frond_h::insert_texture(Ptr, Ptr, u32, u32, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .max_calls(100_000)
    .setup(move |e, c| {
        world(e);
        let element = texture_words(0x1000_0000);
        let v = block(e, 0x18, &[]);
        match c.word(0) {
            0 => vector(e, v, 0x2c, &[], 0),
            1 => vector(e, v, 0x2c, &[&element], 3),
            2 => vector(e, v, 0x2c, &[&element, &element], 2),
            _ => vector(e, v, 0x2c, &[&element, &element], 6),
        };
        let (first, last, proxy) = vector_words(e, v);
        let position = match c.word(0) {
            0 => 0,
            1 | 2 => first,
            _ => last,
        };
        let out = block(e, 8, &[]);
        let value = block(e, 0x2c, &value);
        vec![v, out, proxy, position, value]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_h_erase_texture_range() {
    // An empty range, one element and the whole vector.
    Diff::new(entry!(
        0x00b1_f800,
        frond_h::erase_texture_range(Ptr, Ptr, u32, u32, u32, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        let v = block(e, 0x18, &[]);
        let elements: Vec<[u32; 11]> = (0..3).map(texture_words).collect();
        let refs: Vec<&[u32]> = elements.iter().map(|w| w.as_slice()).collect();
        vector(e, v, 0x2c, &refs, 3);
        let first = e.mem.u32(v + 0x0c);
        let last = e.mem.u32(v + 0x10);
        let (from, to) = match c.word(0) {
            0 => (first, first),
            1 => (first, first + 0x2c),
            _ => (first, last),
        };
        let out = block(e, 8, &[]);
        vec![v, out, 0, from, 0, to]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_h_reserve_textures() {
    // A zero count, a real reservation and one above the maximum size (the length error).
    Diff::new(entry!(
        0x00b1_f920,
        frond_h::reserve_textures(Ptr, u32) -> bool
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 2, 0xffff_ffff])])
    .setup(|e, c| {
        world(e);
        e.register(0x00b0_fb80, |_, _| Ret::default());
        let at = block(e, 0x18, &[0x5555_5555; 6]);
        vec![at, c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_h_tidy_textures() {
    // No storage, then two textures in storage (their strings destroyed, the storage freed).
    Diff::new(entry!(0x00b1_f9e0, frond_h::tidy_textures(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            world(e);
            let at = block(e, 0x18, &[]);
            if c.word(0) == 0 {
                vector(e, at, 0x2c, &[], 0);
            } else {
                let element = texture_words(0x2000_0000);
                vector(e, at, 0x2c, &[&element, &element], 2);
            }
            vec![at]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_h_iterator_difference() {
    // The same proxy with positions 0, one and two elements apart, a null proxy and two
    // different proxies (both take the invalid-parameter path).
    Diff::new(entry!(
        0x00b1_ff00,
        frond_h::iterator_difference(Ptr, Ptr) -> i32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        world(e);
        let a = block(e, 8, &[]);
        let b = block(e, 8, &[]);
        let proxy: u32 = 0x1234_5678;
        let (a_proxy, b_proxy, distance) = match c.word(0) {
            0 => (proxy, proxy, 0),
            1 => (proxy, proxy, 0x38),
            2 => (proxy, proxy, 0x70),
            3 => (0, 0, 0),
            _ => (proxy, proxy.wrapping_add(4), 0),
        };
        e.mem.set_u32(a, a_proxy);
        e.mem.set_u32(a + 4, 0x1000 + distance);
        e.mem.set_u32(b, b_proxy);
        e.mem.set_u32(b + 4, 0x1000);
        vec![a, b]
    })
    .run()
    .assert_same();
}

// ---- The frond engine's guide building (frond_e) ----

/// A guide element (14 words) whose vertex vector is the vector at `at`: `vertices` elements of
/// 0x38 bytes with room for `capacity`, and distinct field values from `seed`.
fn frond_guide_words(
    e: &mut Engine,
    at: u32,
    vertices: &[&[u32]],
    capacity: u32,
    seed: u32,
) -> [u32; 14] {
    vector(e, at, 0x38, vertices, capacity);
    let mut guide = [0u32; 14];
    for (i, word) in guide.iter_mut().enumerate() {
        *word = e.mem.u32(at + 4 * i as u32);
    }
    guide[6] = seed;
    guide[7] = seed.wrapping_add(1);
    guide[8] = seed.wrapping_add(2);
    guide[9] = seed.wrapping_add(3);
    guide[10] = seed.wrapping_add(4);
    guide
}

#[test]
fn frond_e_texture_construct() {
    // An empty inline string and a non-empty one.
    Diff::new(entry!(0x00b1_d100, frond_e::texture_construct(Ptr) -> Ptr))
        .tree()
        .inputs(&[Input::Of(&[0, 1])])
        .setup(|e, c| {
            world(e);
            let this = block(e, 0x2c, &[0x5555_5555; 11]);
            if c.word(0) == 0 {
                e.mem.set_u32(this + 0x14, 0);
                e.mem.set_u32(this + 0x18, 0x0f);
            } else {
                e.mem.set_u32(this + 0x14, 3);
                e.mem.set_u32(this + 0x18, 0x0f);
                e.mem.set_u32(this + 4, 0x0063_6261);
            }
            vec![this]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_e_vertex_construct() {
    // The position zeroed (in the exe's order), the identity transform and the two fields.
    Diff::new(entry!(
        0x00b1_8b20,
        frond_e::vertex_construct(Ptr) -> Ptr
    ))
    .tree()
    .setup(|e, _| {
        world(e);
        vec![block(e, 0x38, &[0x5555_5555; 14])]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_e_guide_construct() {
    // The vertex vector constructed and every field zeroed.
    Diff::new(entry!(
        0x00b1_8970,
        frond_e::guide_construct(Ptr) -> Ptr
    ))
    .tree()
    .setup(|e, _| {
        world(e);
        vec![block(e, 0x38, &[0x5555_5555; 14])]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_e_guide_destruct() {
    // An empty vertex vector and one with two elements.
    Diff::new(entry!(0x00b1_89f0, frond_e::guide_destruct(Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 2])])
        .setup(|e, c| {
            world(e);
            vec![frond_vector(e, 0x38, c.word(0), c.word(0), 0x1234_0000)]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_e_begin_guide() {
    // Into an empty guide vector (the checked insert) and with spare capacity (the construct).
    Diff::new(entry!(0x00b1_88d0, frond_e::begin_guide(Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1])])
        .max_calls(100_000)
        .setup(|e, c| {
            world(e);
            let this = block(e, 0x84, &[]);
            let guides = this + 8;
            match c.word(0) {
                0 => vector(e, guides, 0x38, &[], 0),
                _ => vector(e, guides, 0x38, &[&[0u32; 14]], 3),
            };
            vec![this]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_e_add_point() {
    // A guide with an empty vertex vector (the construct), a full one (the insert) and an empty
    // guide vector (the invalid-parameter path, whose guide address is made to land on a real
    // vertex vector).
    Diff::new(entry!(
        0x00b1_8a60,
        frond_e::add_point(
            Ptr, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, f32, u32
        )
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 1, 2]),
        Input::Of(&[0x4000_0000]),
        Input::Of(&[0x4040_0000]),
        Input::Of(&[1]),
        Input::Of(&[2]),
        Input::Of(&[3]),
        Input::Of(&[4]),
        Input::Of(&[5]),
        Input::Of(&[6]),
        Input::Of(&[7]),
        Input::Of(&[8]),
        Input::Of(&[9]),
        Input::F32Swept(0x7f80_0001),
        Input::Of(&[0x0000_0007]),
    ])
    .float_sweep(8)
    .setup(|e, c| {
        world(e);
        let this = block(e, 0x84, &[]);
        let guides = this + 8;
        match c.word(0) {
            0 | 1 => {
                let at = block(e, 0x38, &[]);
                if c.word(0) == 0 {
                    vector(e, at, 0x38, &[], 1);
                } else {
                    vector(e, at, 0x38, &[&[0u32; 14]], 1);
                }
                let mut guide = [0u32; 14];
                for (i, word) in guide.iter_mut().enumerate() {
                    *word = e.mem.u32(at + 4 * i as u32);
                }
                vector(e, guides, 0x38, &[&guide], 1);
            }
            _ => {
                let safe = block(e, 0x38, &[]);
                vector(e, safe, 0x38, &[], 1);
                vector(e, guides, 0x38, &[], 0);
                e.mem.set_u32(guides + 0x0c, safe + 0x38);
                e.mem.set_u32(guides + 0x10, safe + 0x38);
                e.mem.set_u32(guides + 0x14, safe + 0x38);
            }
        }
        vec![
            this,
            c.word(0),
            c.word(1),
            c.word(2),
            c.word(3),
            c.word(4),
            c.word(5),
            c.word(6),
            c.word(7),
            c.word(8),
            c.word(9),
            c.word(10),
            c.word(11),
            c.f32(12).to_bits(),
            c.word(13),
        ]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_e_end_guide() {
    // No textures (odd guide count), textures with an odd guide count (the mirror), textures
    // with an even count, and one vertex only (the distance loop does not run).
    static AREAS: [u32; 5] = [
        0x3f80_0000,
        0x4000_0000,
        0x4040_0000,
        0x4080_0000,
        0x40a0_0000,
    ];
    Diff::new(entry!(0x00b1_8b70, frond_e::end_guide(Ptr, f32)))
        .tree()
        .inputs(&[Input::Of(&AREAS)])
        .max_calls(100_000)
        .setup(|e, c| {
            world(e);
            // The random generator is already seeded, so its constructor does not read the clock.
            e.mem.set_u8(0x011f_8eb8, 1);
            let this = block(e, 0x84, &[]);
            let guides = this + 8;
            let vertex = |x: u32| {
                let mut w = [0u32; 14];
                w[0] = x;
                w[1] = 0x4000_0000;
                w[2] = 0x4040_0000;
                w
            };
            match c.word(0) {
                0 => {
                    let a = vertex(0x3f80_0000);
                    let b = vertex(0x4040_0000);
                    let at = block(e, 0x38, &[]);
                    let g = frond_guide_words(e, at, &[&a, &b], 2, 0x3f00_0000);
                    vector(e, guides, 0x38, &[&g], 2);
                }
                1 => {
                    let a = vertex(0x3f80_0000);
                    let b = vertex(0x4040_0000);
                    let at = block(e, 0x38, &[]);
                    let g = frond_guide_words(e, at, &[&a, &b], 2, 0x3f00_0000);
                    vector(e, guides, 0x38, &[&g], 1);
                    let textures: Vec<[u32; 11]> = (0..3)
                        .map(|k| {
                            let mut w = texture_words(0x3000_0000 + k);
                            w[7] = 0x3f80_0000 + k;
                            w[8] = 0x4000_0000 + k;
                            w[9] = 0x4040_0000 + k;
                            w[10] = 0x4080_0000 + k;
                            w
                        })
                        .collect();
                    let refs: Vec<&[u32]> = textures.iter().map(|w| w.as_slice()).collect();
                    vector(e, this + 0x50, 0x2c, &refs, 3);
                }
                2 => {
                    let a = vertex(0x3f80_0000);
                    let b = vertex(0x4040_0000);
                    let at = block(e, 0x38, &[]);
                    let first = frond_guide_words(e, at, &[&a], 1, 0x3f00_0000);
                    let at = block(e, 0x38, &[]);
                    let last = frond_guide_words(e, at, &[&a, &b], 2, 0x3f80_0000);
                    vector(e, guides, 0x38, &[&first, &last], 2);
                    let textures: Vec<[u32; 11]> = (0..2)
                        .map(|k| {
                            let mut w = texture_words(0x4000_0000 + k);
                            w[7] = 0x3f80_0000 + k;
                            w[8] = 0x4000_0000 + k;
                            w[9] = 0x4040_0000 + k;
                            w[10] = 0x4080_0000 + k;
                            w
                        })
                        .collect();
                    let refs: Vec<&[u32]> = textures.iter().map(|w| w.as_slice()).collect();
                    vector(e, this + 0x50, 0x2c, &refs, 2);
                }
                3 => {
                    let a = vertex(0x3f80_0000);
                    let at = block(e, 0x38, &[]);
                    let g = frond_guide_words(e, at, &[&a], 1, 0x3f00_0000);
                    vector(e, guides, 0x38, &[&g], 1);
                }
                _ => {
                    let a = vertex(0x3f80_0000);
                    let at = block(e, 0x38, &[]);
                    let g = frond_guide_words(e, at, &[&a], 1, 0x3f00_0000);
                    vector(e, guides, 0x38, &[&g], 1);
                    let textures: Vec<[u32; 11]> = (0..2)
                        .map(|k| {
                            let mut w = texture_words(0x5000_0000 + k);
                            w[7] = 0x3f80_0000 + k;
                            w[8] = 0x4000_0000 + k;
                            w[9] = 0x4040_0000 + k;
                            w[10] = 0x4080_0000 + k;
                            w
                        })
                        .collect();
                    let refs: Vec<&[u32]> = textures.iter().map(|w| w.as_slice()).collect();
                    vector(e, this + 0x50, 0x2c, &refs, 2);
                }
            }
            vec![this, c.word(0)]
        })
        .run()
        .assert_same();
}

// ---- CSpeedTreeRT (speedtreert_i) ----

#[test]
fn speedtreert_delete_transient_data() {
    // The transient data intact (the engine's release runs) or not (SetError is told).
    Diff::new(entry!(
        0x00b0_53e0,
        speedtreert_i::delete_transient_data(Ptr)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        world(e);
        error_doubles(e);
        let engine = block(e, 0x128, &[]);
        e.mem.set_u8(engine + 0x21, u8::from(c.word(0) == 1));
        vec![speedtreert_tree(e, &[(TREE_ENGINE, engine)])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtreert_notify_all_trees_of_event() {
    // Three trees in the unique-trees list under each mode: 0 invalidates the wind geometries and
    // updates the leaves by method or rocking flag; 1 updates and clears the billboard; 2 does
    // nothing. Every element read and iterator step is the exe's.
    const UNIQUE_TREES: u32 = 0x011f_8bdc;
    Diff::new(entry!(
        0x00b0_8ec0,
        speedtreert_i::notify_all_trees_of_event(i32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .max_calls(100_000)
    .setup(|e, c| {
        world(e);
        e.register_double(0x00fd_f05c, quiet);
        e.register_double(0x00fd_f100, quiet);
        e.register_double(0x00b2_7820, quiet);
        e.register_double(0x00b1_0430, |e, a| {
            let proxy = e.mem.u32(a[2]);
            e.mem.set_u32(a[0], proxy);
            e.mem.set_u32(a[0] + 4, a[1]);
            Ret::default()
        });
        e.register_double(0x00b0_eca0, |e, a| {
            ret(u32::from(e.mem.u32(a[0] + 4) == e.mem.u32(a[1] + 4)))
        });
        let make_tree =
            |e: &mut Engine, branch: u32, frond: u32, leaf_method: u32, rocking: u8| -> u32 {
                let wind = block(e, 0x20, &[]);
                e.mem.set_u32(wind + 8, branch);
                e.mem.set_u32(wind + 0xc, frond);
                e.mem.set_u32(wind + 0x10, leaf_method);
                e.mem.set_u8(wind + 0x14, rocking);
                let branch_geometry = block(e, 0x20, &[0xffff_ffff; 8]);
                let frond_geometry = block(e, 0x20, &[0xffff_ffff; 8]);
                let leaf_geometry = block(e, 0x20, &[]);
                let billboard = block(e, 0x40, &[0xffff_ffff; 0x10]);
                speedtreert_tree(
                    e,
                    &[
                        (TREE_WIND_ENGINE, wind),
                        (TREE_BRANCH_GEOMETRY, branch_geometry),
                        (TREE_FROND_GEOMETRY, frond_geometry),
                        (TREE_LEAF_GEOMETRY, leaf_geometry),
                        (0x14, billboard),
                    ],
                )
            };
        let first = make_tree(e, 1, 1, 1, 0);
        let second = make_tree(e, 0, 0, 0, 1);
        let third = make_tree(e, 0, 0, 0, 0);
        let storage = block(e, 0x20, &[first, second, third]);
        e.mem.set_u32(UNIQUE_TREES, UNIQUE_TREES);
        e.mem.set_u32(UNIQUE_TREES + 0x0c, storage);
        e.mem.set_u32(UNIQUE_TREES + 0x10, storage + 12);
        e.mem.set_u32(UNIQUE_TREES + 0x14, storage + 12);
        vec![c.word(0)]
    })
    .run()
    .assert_same();
}

/// A file object as `LoadTree` uses it: the vtable's deleting destructor (`+0`) and size
/// (`+0x28`), and the stream's own read word at `+8` of the object (filling the buffer with 7s
/// and returning `read`).
fn speedtreert_i_file(e: &mut Engine, size: u32, read: u32) -> u32 {
    let (destroy, read_slot, size_slot) = (0x0f10_0000, 0x0f10_0010, 0x0f10_0020);
    e.register_double(destroy, quiet);
    e.register_double(size_slot, move |_, _| ret(size));
    e.register_double(read_slot, move |e, a| {
        for offset in 0..a[2] {
            e.mem.set_u8(a[1] + offset, 7);
        }
        ret(read)
    });
    let vtable = 0x0f10_0100;
    let mut slots = [0u32; 11];
    slots[0] = destroy;
    slots[10] = size_slot;
    e.put_vtable(vtable, &slots);
    let file = e.mem.alloc(0x10);
    e.mem.set_u32(file, vtable);
    e.mem.set_u32(file + 8, read_slot);
    file
}

#[test]
fn speedtreert_load_tree() {
    // A null name; a file that reads and whose memory form loads nothing; an empty file, a short
    // read, a file that will not open and a negative size, each throwing a std::exception (the
    // first flag) or an unknown exception (the second); the catch reports and deletes the file.
    Diff::new(entry!(0x00b0_5420, speedtreert_i::load_tree(Ptr, u32) -> u8))
        // The tree engine's Parse is a stand-in here, so the speedtree family is not named: the
        // typed calls run by address against their translations.
        .family(&leaf::LEAVES)
        .goes_by_address(&CRT_CALLS)
        .goes_by_address(LOAD_TREE_TYPED_CALLS)
        .max_calls(20_000)
        .inputs(&[Input::Of(&[0, 1, 2, 3, 4, 5]), Input::Flag])
        .max_cases(12)
        .max_calls(100_000)
        .setup(|e, c| {
            world(e);
            error_doubles(e);
            e.map(0x0116_f000, 0x1000);
            if c.word(1) == 0 {
                engine_core::cxx_exception::write_throw_info(
                    e,
                    0x0116_f904,
                    0,
                    &[engine_core::cxx_exception::STD_EXCEPTION_NAME],
                );
            } else {
                engine_core::cxx_exception::write_throw_info(e, 0x0116_f904, 0, &[b".?AVOther@@"]);
            }
            e.register_double(0x0f20_0010, |_, _| ret(0x1111_0000));
            e.put_vtable(0x0f20_0100, &[0, 0x0f20_0010]);
            e.register_double(0x00ec_6cc4, |e, a| {
                e.mem.set_u8(a[0], 0);
                Ret::default()
            });
            e.register_double(0x0044_a4c0, idv_string_from_c);
            e.register_double(0x00ec_78f1, |e, a| {
                e.mem.set_u32(a[0], 0x0f20_0100);
                Ret::default()
            });
            e.register_double(0x0044_a730, quiet);
            e.register_double(0x00ec_7894, |e, a| {
                engine_core::cxx_exception::throw(e, a[0], a[1])
            });
            let errno = block(e, 4, &[2]);
            e.register_double(0x00ec_85e3, move |_, _| ret(errno));
            e.register_double(0x00ec_db42, |_, _| ret(0x1234_0000));
            // The memory form's own callees: the access vector's constructor, growth and clear,
            // the header check and the buffer free.
            e.register_double(0x0065_7b50, |e, a| {
                for i in 0..6 {
                    e.mem.set_u32(a[0] + 4 * i, 0);
                }
                Ret::default()
            });
            e.register_double(0x00b0_e200, |e, a| {
                let storage = e.mem.alloc(a[1].max(8));
                e.mem.set_u32(a[0] + 0x0c, storage);
                e.mem.set_u32(a[0] + 0x10, storage + a[1]);
                e.mem.set_u32(a[0] + 0x14, storage + a[1]);
                Ret::default()
            });
            e.register_double(0x0065_7f60, quiet);
            e.register_double(0x00b2_b550, |_, _| ret(0));
            e.register_double(0x00aa_3e40, allocate_double);
            e.register_double(0x00aa_4060, quiet);
            let (size, read, finder) = match c.word(0) {
                0 => (0, 0, 0),
                1 => (4, 4, 1),
                2 => (0, 0, 1),
                3 => (8, 3, 1),
                4 => (0, 0, 0),
                _ => (0xffff_ffff, 0, 1),
            };
            let file = if finder == 1 {
                speedtreert_i_file(e, size, read)
            } else {
                0
            };
            e.register_double(0x00af_df20, move |_, _| ret(file));
            let filename = if c.word(0) == 0 { 0 } else { block(e, 8, &[]) };
            vec![speed_tree(e), filename]
        })
        .run()
        .assert_same();
}

// ---- CSpeedTreeRT (speedtreert_j): Compute and the memory LoadTree ----

/// `CSpeedTreeRT`'s lighting engine (`+0x0C`) and the fields these two functions touch.
const TREE_LIGHTING_ENGINE: u32 = 0x0c;
/// The callees of `Compute` that are not native, by address.
const COMPUTE_SEED: u32 = 0x00b2_c0c0;
const COMPUTE_LEAF_FLOAT: u32 = 0x00b2_af80;
const WIND_SET_UP: u32 = 0x00b3_7510;
const LEAF_TABLE_BUILD: u32 = 0x00b2_8480;
const LEAF_TEX_COORD: u32 = 0x00b2_8720;
const GEOMETRY_PASS: u32 = 0x00b2_ed70;
const MATRIX_IDENTITY: u32 = 0x00b3_ccb0;
const LEAF_TRANSFORM: u32 = 0x00b2_8280;
const EXTENTS_INIT: u32 = 0x00b3_c930;
const EXTENTS_ADD: u32 = 0x00b2_fa30;
const LEAF_EXTENTS: u32 = 0x00b2_7910;
const VEC3_DISTANCE: u32 = 0x00b0_4d40;
const TRIVIAL_DESTRUCTOR: u32 = 0x00aa_7830;
const WIND_MATRICES_SET: u32 = 0x00b3_7570;
const CLEAR_BYTE_VECTOR: u32 = 0x0065_7f60;

/// The memory `LoadTree`'s file access and parsers, by address.
const ACCESS_VECTOR_CTOR: u32 = 0x0065_7b50;
const ACCESS_VECTOR_RESIZE: u32 = 0x00b0_e200;
const PARSE_HEADER: u32 = 0x00b2_b550;

/// The throw machinery and the catch block's callees.
const CXX_THROW_EXCEPTION: u32 = 0x00ec_7894;
const EXCEPTION_THROW_INFO: u32 = 0x0116_f904;
const WHAT_ADDRESS: u32 = 0x0f20_0010;
const WHAT_TEXT: u32 = 0x1111_0000;

/// `memcpy(destination, source, count)`.
fn j_memcpy(e: &mut Engine, a: &[u32]) -> Ret {
    let bytes = e.mem.bytes(a[1], a[2]);
    e.mem.write(a[0], &bytes);
    Ret::default()
}

/// The `Compute` callees that do nothing and answer zero, and the distance function's float.
fn compute_callees(e: &mut Engine) {
    for address in [
        COMPUTE_SEED,
        COMPUTE_LEAF_FLOAT,
        WIND_SET_UP,
        LEAF_TABLE_BUILD,
        LEAF_TEX_COORD,
        GEOMETRY_PASS,
        MATRIX_IDENTITY,
        LEAF_TRANSFORM,
        EXTENTS_INIT,
        EXTENTS_ADD,
        LEAF_EXTENTS,
        TRIVIAL_DESTRUCTOR,
        WIND_MATRICES_SET,
    ] {
        e.register(address, quiet);
    }
    e.register_double(VEC3_DISTANCE, |_, _| ret_f(1.25));
    e.register(0x00ec_44d0, j_memcpy);
}

/// The shared `Compute` memory: a tree whose engine, lighting, frond engine and geometry, wind
/// engine, leaf and branch geometry and sizes are all real blocks.
fn j_compute_tree(e: &mut Engine, fields: &[(u32, u32)]) -> u32 {
    let engine = block(e, 0x120, &[]);
    let lighting = block(e, 0x80, &[]);
    let frond_engine = block(e, 0x10, &[]);
    let frond_geometry = block(e, 0x30, &[]);
    let wind = block(e, 0x50, &[]);
    let leaf = block(e, 0x10, &[]);
    let branch = block(e, 0x30, &[]);
    let sizes = block(
        e,
        0x18,
        &[
            0x3f80_0000,
            0x4000_0000,
            0x4040_0000,
            0xc000_0000,
            0xbf80_0000,
            0x3f00_0000,
        ],
    );
    let mut all = vec![
        (TREE_ENGINE, engine),
        (TREE_LIGHTING_ENGINE, lighting),
        (TREE_FROND_ENGINE, frond_engine),
        (TREE_FROND_GEOMETRY, frond_geometry),
        (TREE_WIND_ENGINE, wind),
        (TREE_LEAF_GEOMETRY, leaf),
        (TREE_BRANCH_GEOMETRY, branch),
        (TREE_SIZES, sizes),
    ];
    all.extend_from_slice(fields);
    speedtreert_tree(e, &all)
}

#[test]
fn speedtree_compute_second_time() {
    // A tree already computed: only the SetError path runs.
    Diff::new(entry!(
        0x00b0_44a0,
        speedtreert_j::compute(Ptr, Ptr, u32, bool) -> u8
    ))
    .tree()
    .inputs(&[])
    .setup(|e, _| {
        speedtreert_world(e);
        e.register(STRING_ASSIGN_TEXT, quiet);
        let tree = speedtreert_tree(e, &[(TREE_COMPUTED, 1)]);
        vec![tree, 0, 7, 0]
    })
    .run()
    .assert_same();
}

/// Gives `tree` a frond engine and geometry the real `Compute` can walk: one empty guide lod.
fn frond_compute_engine(e: &mut Engine, tree: u32) {
    e.mem.set_u8(0x011f_8eb8, 1);
    let frond = block(e, 0x84, &[]);
    vector(e, frond + 8, 0x38, &[], 0);
    let row = block(e, 0x18, &[]);
    vector(e, row, 0x38, &[], 0);
    let mut header = [0u32; 6];
    for (i, word) in header.iter_mut().enumerate() {
        *word = e.mem.u32(row + 4 * i as u32);
    }
    vector(e, frond + 0x20, 0x18, &[&header], 1);
    vector(e, frond + 0x50, 0x2c, &[], 0);
    e.mem.set_u32(tree + TREE_FROND_ENGINE, frond);
    let geometry = geometry(e, 0, 0, 1, 2);
    e.mem.set_u32(tree + TREE_FROND_GEOMETRY, geometry);
}

#[test]
fn speedtree_compute_minimal() {
    // Nothing optional: no matrix, no embedded coordinates, no shadow, no horizontal billboard,
    // and the leaf lighting method not 1.
    Diff::new(entry!(
        0x00b0_44a0,
        speedtreert_j::compute(Ptr, Ptr, u32, bool) -> u8
    ))
    // The tree engine's Compute and SetSeed are stand-ins here, so the speedtree family is not
    // named: the typed calls run by address against their translations.
    .family(&leaf::LEAVES)
    .goes_by_address(&CRT_CALLS)
    .goes_by_address(&[0x00b0_d5f0])
    .max_calls(20_000)
    .ignore_calls(&[0x00b3_3bd0, 0x00b3_4d90, 0x00b3_4450, 0x00b1_7f50])
    .local_at(0x00b3_36a0, 0, 0x18)
    .inputs(&[])
    .setup(|e, _| {
        speedtreert_world(e);
        compute_callees(e);
        let tree = j_compute_tree(e, &[]);
        frond_compute_engine(e, tree);
        vec![tree, 0, 3, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_compute_lighting_and_shadow() {
    // The leaf lighting method 1 (the static lighting runs) and a projected shadow (its texture
    // coordinates are computed).
    Diff::new(entry!(
        0x00b0_44a0,
        speedtreert_j::compute(Ptr, Ptr, u32, bool) -> u8
    ))
    // The tree engine's Compute and SetSeed are stand-ins here, so the speedtree family is not
    // named: the typed calls run by address against their translations.
    .family(&leaf::LEAVES)
    .goes_by_address(&CRT_CALLS)
    .goes_by_address(&[0x00b0_8cc0, 0x00b0_cdd0, 0x00b0_d5f0])
    .max_calls(20_000)
    .ignore_calls(&[0x00b3_3bd0, 0x00b3_4d90, 0x00b3_4450, 0x00b1_7f50])
    .local_at(0x00b3_36a0, 0, 0x18)
    .inputs(&[])
    .setup(|e, _| {
        speedtreert_world(e);
        compute_callees(e);
        e.register(COMPUTE_LEAF_STATIC_LIGHTING, quiet);
        e.register(SPEEDTREERT_SHADOW, quiet);
        let shadow = block(e, 0x40, &[]);
        let tree = j_compute_tree(e, &[(TREE_SHADOW, shadow)]);
        frond_compute_engine(e, tree);
        let engine = e.mem.u32(tree + TREE_ENGINE);
        e.mem.set_u32(engine + 0xd8, 3);
        e.mem.set_u32(engine + 0xec, 7);
        let lighting = e.mem.u32(tree + TREE_LIGHTING_ENGINE);
        e.mem.set_u32(lighting + 0x38, 1);
        vec![tree, 0, 3, 0]
    })
    .run()
    .assert_same();
}

/// The `CTreeFileAccess` the memory `LoadTree` builds: the byte vector's constructor and its
/// resize, over `size` bytes.
fn access_callees(e: &mut Engine, size: u32) {
    e.register_double(ACCESS_VECTOR_CTOR, |e, a| {
        e.mem.set_u32(a[0], 0);
        e.mem.set_u32(a[0] + 0x0c, 0);
        e.mem.set_u32(a[0] + 0x10, 0);
        e.mem.set_u32(a[0] + 0x14, 0);
        Ret::default()
    });
    e.register_double(ACCESS_VECTOR_RESIZE, move |e, a| {
        let storage = e.mem.alloc(size.max(4));
        e.mem.set_u32(a[0], storage);
        e.mem.set_u32(a[0] + 0x0c, storage);
        e.mem.set_u32(a[0] + 0x10, storage + size);
        e.mem.set_u32(a[0] + 0x14, storage + size);
        Ret::default()
    });
}

/// The typed calls the memory `LoadTree` reaches (its own and its callees'): with the tree
/// engine's Parse a stand-in in these tests, the speedtree family is not named and they run by
/// address against their translations.
const LOAD_TREE_TYPED_CALLS: &[u32] = &[
    0x00b0_6090,
    0x00b0_6180,
    0x00b0_61e0,
    0x00b0_6660,
    0x00b0_6810,
    0x00b0_69c0,
    0x00b0_92a0,
    0x00b0_9270,
    0x00b0_97e0,
    0x00b0_9960,
    0x00b0_a490,
    0x00b0_cd40,
    0x00b0_d500,
    0x00b0_d810,
    0x00b1_8300,
    0x00b1_8340,
    0x00b2_a940,
    0x00b2_b550,
    0x00b2_d090,
    0x00b2_d2e0,
    0x00b2_daf0,
    0x00b3_7570,
    0x00b3_ed20,
    0x00b3_ed80,
];

#[test]
fn speedtree_load_tree_from_memory_parse_fails() {
    // The engine's header check rejects the data: the access object is destroyed and 0 returned.
    Diff::new(entry!(
        0x00b0_59e0,
        speedtreert_j::load_tree_from_memory(Ptr, u32, u32) -> u8
    ))
    .family(&leaf::LEAVES)
    .goes_by_address(&CRT_CALLS)
    .goes_by_address(LOAD_TREE_TYPED_CALLS)
    .max_calls(20_000)
    .inputs(&[])
    .setup(|e, _| {
        speedtreert_world(e);
        let size = 8;
        access_callees(e, size);
        e.register(PARSE_HEADER, answer_zero);
        e.register(CLEAR_BYTE_VECTOR, quiet);
        e.register(DEALLOCATE, quiet);
        let data = block(e, size, &[0x0102_0304, 0x0506_0708]);
        let engine = block(e, 0x10, &[]);
        let tree = speedtreert_tree(e, &[(TREE_ENGINE, engine)]);
        vec![tree, data, size]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_load_tree_from_memory_catches() {
    // The header check throws a std::exception: the access object is destroyed by the catch
    // block and the failure reported through SetError.
    Diff::new(entry!(
        0x00b0_59e0,
        speedtreert_j::load_tree_from_memory(Ptr, u32, u32) -> u8
    ))
    .family(&leaf::LEAVES)
    .goes_by_address(&CRT_CALLS)
    .goes_by_address(LOAD_TREE_TYPED_CALLS)
    .max_calls(20_000)
    .inputs(&[])
    .setup(|e, _| {
        speedtreert_world(e);
        let size = 8;
        access_callees(e, size);
        e.register_double(CXX_THROW_EXCEPTION, |e, a| {
            engine_core::cxx_exception::throw(e, a[0], a[1])
        });
        e.map(EXCEPTION_THROW_INFO, 0x10);
        engine_core::cxx_exception::write_throw_info(
            e,
            EXCEPTION_THROW_INFO,
            EXCEPTION_DESTRUCT,
            &[engine_core::cxx_exception::STD_EXCEPTION_NAME],
        );
        e.register(EXCEPTION_DESTRUCT, quiet);
        e.register(WHAT_ADDRESS, |_, _| ret(WHAT_TEXT));
        let vtable = block(e, 8, &[0, WHAT_ADDRESS]);
        let object = block(e, 0x0c, &[vtable]);
        e.register_double(PARSE_HEADER, move |e, _| {
            e.call(CXX_THROW_EXCEPTION, &args![object, EXCEPTION_THROW_INFO]);
            Ret::default()
        });
        e.register(STRING_ASSIGN_TEXT, quiet);
        e.register(STRING_TIDY, quiet);
        e.register_double(0x00ec_6cc4, |e, a| {
            e.mem.set_u8(a[0], 0);
            Ret::default()
        });
        e.register_double(0x0044_a4c0, idv_string_from_c);
        e.register(CLEAR_BYTE_VECTOR, quiet);
        e.register(DEALLOCATE, quiet);
        let data = block(e, size, &[0x0102_0304, 0x0506_0708]);
        let engine = block(e, 0x10, &[]);
        let tree = speedtreert_tree(e, &[(TREE_ENGINE, engine)]);
        vec![tree, data, size]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_construct_memory_access() {
    Diff::new(entry!(0x00b0_6090, speedtreert_j::construct_memory_access(Ptr, u32, i32) -> Ptr))
        .tree()
        .inputs(&[Input::Of(&[u32::MAX, 0, 1, 7]), Input::Flag])
        .setup(|e, c| {
            world(e);
            let size = c.word(0);
            let reported_len = if c.word(1) == 1 { 1 } else { 7 };
            access_callees(e, reported_len);
            let this = block(e, 0x20, &[0xdead_beef; 8]);
            // A returning invalid-parameter handler can relocate the vector before the store.
            e.register_double(0x00ec_7c56, move |e, _| {
                let storage = e.mem.alloc(8);
                e.mem.set_u32(this + 0x10, storage);
                e.mem.set_u32(this + 0x14, storage + 8);
                e.mem.set_u32(this + 0x18, storage + 8);
                ret(0)
            });
            let data = block(e, 8, &[0x1234_5678, 0x90ab_cdef]);
            vec![this, data, size]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_destruct_memory_access() {
    Diff::new(entry!(
        0x00b0_61e0,
        speedtreert_j::destruct_memory_access(Ptr)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 0x1357_2468])])
    .setup(|e, c| {
        world(e);
        let after_clear = c.word(0);
        e.register_double(CLEAR_BYTE_VECTOR, move |e, a| {
            e.mem.set_u32(a[0], after_clear);
            ret(0)
        });
        e.register(DEALLOCATE, quiet);
        vec![block(e, 0x20, &[0, 0xaaaa_5555])]
    })
    .run()
    .assert_same();
}

// ---- The tree file's remaining chunks (speedtreert_k) ----

/// `_CxxThrowException`, the parse-error throw info, the string operations of the parse helpers,
/// `_errno` and `strerror`, the exception base constructor and the engine's own lod parser.
const K_CXX_THROW: u32 = 0x00ec_7894;
const K_STRING_ASSIGN: u32 = 0x0044_a580;
const K_STRING_FROM_C: u32 = 0x0044_a4c0;
const K_STRING_PLUS_TEXT: u32 = 0x00ad_4210;
const K_STRING_PLUS_STRING: u32 = 0x00ad_42e0;
const K_STRING_COPY: u32 = 0x0044_a500;
const K_STRCPY: u32 = 0x00ec_6370;
const K_ERRNO: u32 = 0x00ec_85e3;
const K_STRERROR: u32 = 0x00ec_db42;
const K_EXCEPTION_DEFAULT: u32 = 0x00ec_78e0;
/// The block `_errno` and `strerror` answer from.
const K_ERRNO_BLOCK: u32 = LOG + 0x40;
const K_ERROR_TEXT: u32 = LOG + 0x80;
/// The object the throw stand-in reports (the same on both sides, so the stop compares).
const K_THROWN_OBJECT: u32 = LOG + 0x100;
/// The `std::string` npos word.
const K_NPOS: u32 = 0x0101_73f0;

/// The world of the file chunks: the shared one, the string operations as simple stand-ins and a
/// throw stand-in that unwinds with a fixed object, so a malformed chunk's stop compares.
fn k_parse_world(e: &mut Engine) {
    speedtreert_world(e);
    e.mem.set_u32(K_NPOS, u32::MAX);
    e.mem.set_u32(K_ERRNO_BLOCK, 2);
    e.register_double(K_STRING_ASSIGN, |e, a| {
        for i in 0..7u32 {
            let word = e.mem.u32(a[1].wrapping_add(4 * i));
            e.mem.set_u32(a[0].wrapping_add(4 * i), word);
        }
        ret(a[0])
    });
    e.register_double(STRING_TIDY, quiet);
    e.register_double(K_STRING_FROM_C, |e, a| {
        e.mem.set_u32(a[0].wrapping_add(0x18), 0);
        ret(a[0])
    });
    e.register_double(K_STRING_PLUS_TEXT, |_, a| ret(a[0]));
    e.register_double(K_STRING_PLUS_STRING, |_, a| ret(a[0]));
    e.register_double(K_STRING_COPY, |e, a| {
        for i in 0..7u32 {
            let word = e.mem.u32(a[1].wrapping_add(4 * i));
            e.mem.set_u32(a[0].wrapping_add(4 * i), word);
        }
        ret(a[0])
    });
    e.register_double(K_STRCPY, |e, a| {
        let mut i = 0u32;
        loop {
            let byte = e.mem.u8(a[1].wrapping_add(i));
            e.mem.set_u8(a[0].wrapping_add(i), byte);
            if byte == 0 {
                break;
            }
            i += 1;
        }
        ret(a[0])
    });
    e.register_double(K_ERRNO, |_, _| ret(K_ERRNO_BLOCK));
    e.register_double(K_STRERROR, |_, _| ret(K_ERROR_TEXT));
    e.register_double(K_EXCEPTION_DEFAULT, quiet);
    e.register_double(K_CXX_THROW, |_, a| {
        std::panic::resume_unwind(Box::new(engine_core::cxx_exception::Thrown {
            object: K_THROWN_OBJECT,
            throw_info: a[1],
        }))
    });
}

/// A `CTreeFileAccess` over `words`: the cursor at 0 and the byte vector holding them.
fn k_access(e: &mut Engine, words: &[u32]) -> u32 {
    let bytes = 4 * u32::try_from(words.len()).unwrap();
    let storage = block(e, bytes.max(4), words);
    block(
        e,
        0x1c,
        &[
            0,
            0,
            0,
            0,
            storage,
            storage.wrapping_add(bytes),
            storage.wrapping_add(bytes),
        ],
    )
}

/// A `CTreeFileAccess` over `bytes`: the cursor at 0 and the byte vector holding them.
fn k_access_bytes(e: &mut Engine, bytes: &[u8]) -> u32 {
    let length = u32::try_from(bytes.len()).unwrap();
    let storage = e.mem.alloc(length.max(4));
    for (i, byte) in bytes.iter().enumerate() {
        e.mem.set_u8(storage + u32::try_from(i).unwrap(), *byte);
    }
    block(
        e,
        0x1c,
        &[
            0,
            0,
            0,
            0,
            storage,
            storage.wrapping_add(length),
            storage.wrapping_add(length),
        ],
    )
}

/// A `std::string` at `at`: `text` inline, or on the heap when `heap_text` is set.
fn k_string(e: &mut Engine, at: u32, text: &[u8], heap_text: bool) {
    let length = u32::try_from(text.len()).unwrap();
    if heap_text {
        let buffer = heap(e, length + 1, &[]);
        for (i, byte) in text.iter().enumerate() {
            e.mem.set_u8(buffer + u32::try_from(i).unwrap(), *byte);
        }
        e.mem.set_u8(buffer + length, 0);
        e.mem.set_u32(at + 4, buffer);
        e.mem.set_u32(at + 0x18, 0x10);
    } else {
        for (i, byte) in text.iter().enumerate() {
            e.mem.set_u8(at + 4 + u32::try_from(i).unwrap(), *byte);
        }
        e.mem.set_u8(at + 4 + length, 0);
        e.mem.set_u32(at + 0x18, 0x0f);
    }
    e.mem.set_u32(at + 0x14, length);
}

#[test]
fn speedtree_string_construct_by_value() {
    Diff::new(entry!(
        0x00b0_9ef0,
        speedtreert_k::string_construct_by_value(Ptr, u32, u32, u32, u32, u32, u32, u32) -> Ptr
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1])])
    .setup(|e, c| {
        k_parse_world(e);
        let this = block(e, 0x1c, &[0xdead_beef; 7]);
        let base = c.word(0);
        vec![
            this,
            base,
            base + 1,
            base + 2,
            base + 3,
            base + 4,
            base + 5,
            base + 6,
        ]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_filename_no_path() {
    // No separator, a slash, a backslash, an empty name, a separator last and a heap text.
    Diff::new(entry!(
        0x00b0_9f90,
        speedtreert_k::filename_no_path(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4]), Input::Flag])
    .setup(|e, c| {
        k_parse_world(e);
        let name = block(e, 0x1c, &[]);
        let text: &[u8] = match c.word(0) {
            0 => b"plain",
            1 => b"dir/file",
            2 => b"dir\\file",
            3 => b"",
            _ => b"dir/",
        };
        k_string(e, name, text, c.word(1) != 0);
        let result = block(e, 0x1c, &[]);
        vec![name, result]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_parse_lod_info() {
    // Every entry tag, a malformed one, and a chunk that ends without its end tag.
    Diff::new(entry!(0x00b0_92a0, speedtreert_k::parse_lod_info(Ptr, Ptr)))
        .tree()
        .goes_by_address(&[0x0044_a730])
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .expect_stops(|case| case.word(0) == 1 || case.word(0) == 2)
        .setup(|e, c| {
            k_parse_world(e);
            let float = 0x3f80_0000;
            let words: &[u32] = match c.word(0) {
                0 => &[
                    9002, 5, 9003, float, 9004, float, 9009, float, 9005, 0x2333, 4, 0x232e, 9001,
                ],
                1 => &[42],
                2 => &[9002, 5],
                _ => &[9005, 0x2333, 4, 0x232e, 9001],
            };
            let access = k_access(e, words);
            let engine = block(e, 0x120, &[]);
            vec![speedtreert_tree(e, &[(TREE_ENGINE, engine)]), access]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_parse_wind_info() {
    // A wind level, a malformed tag and a chunk that ends without its end tag.
    Diff::new(entry!(
        0x00b0_97e0,
        speedtreert_k::parse_wind_info(Ptr, Ptr)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1, 2])])
    .expect_stops(|case| case.word(0) != 0)
    .setup(|e, c| {
        k_parse_world(e);
        let words: &[u32] = match c.word(0) {
            0 => &[11002, 7, 11001],
            1 => &[42],
            _ => &[11002, 7],
        };
        let access = k_access(e, words);
        let engine = block(e, 0x120, &[]);
        vec![speedtreert_tree(e, &[(TREE_ENGINE, engine)]), access]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_parse_embedded_tex_coords() {
    // A failed record allocation, leaf maps, billboards with the odd flip, frond maps, a file
    // name, the two flags, a malformed tag and a chunk that ends without its end tag.
    Diff::new(entry!(
        0x00b0_9960,
        speedtreert_k::parse_embedded_tex_coords(Ptr, Ptr)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4, 5, 6, 7])])
    .expect_stops(|case| case.word(0) >= 6)
    .setup(|e, c| {
        k_parse_world(e);
        let scenario = c.word(0);
        if scenario == 0 {
            e.register_double(SPEEDTREERT_ALLOCATE, |_, _| ret(0));
        }
        e.mem.set_u8(0x011f_8b79, u8::from(scenario == 2));
        e.register(PARSE_STRING, |e, a| {
            let index = e.mem.u32(a[0]);
            e.mem.set_u32(a[0], index + 8);
            let out = a[1];
            let text = b"a/b";
            for (i, byte) in text.iter().enumerate() {
                e.mem.set_u8(out + 4 + u32::try_from(i).unwrap(), *byte);
            }
            e.mem.set_u8(out + 4 + 3, 0);
            e.mem.set_u32(out + 0x14, 3);
            e.mem.set_u32(out + 0x18, 0x0f);
            ret(out)
        });
        let floats = [0x3f80_0000u32; 16];
        let words: Vec<u32> = match scenario {
            0 => vec![10006, 0, 10001],
            1 => {
                let mut w = vec![10002, 2];
                w.extend_from_slice(&floats);
                w.push(10001);
                w
            }
            2 => {
                let mut w = vec![10003, 1];
                w.extend_from_slice(&floats[..8]);
                w.push(10001);
                w
            }
            3 => vec![10004, 0, 10001],
            4 => vec![10005, 0, 0, 10001],
            5 => vec![10007, 1, 10001],
            6 => vec![42],
            _ => vec![10002, 0],
        };
        let bytes: Vec<u8> = if scenario == 0 {
            let mut bytes = 10006u32.to_le_bytes().to_vec();
            bytes.push(0);
            bytes.extend_from_slice(&10001u32.to_le_bytes());
            bytes
        } else if scenario == 5 {
            let mut bytes = 10007u32.to_le_bytes().to_vec();
            bytes.push(1);
            bytes.extend_from_slice(&10001u32.to_le_bytes());
            bytes
        } else {
            words.iter().flat_map(|word| word.to_le_bytes()).collect()
        };
        let access = k_access_bytes(e, &bytes);
        vec![speedtreert_tree(e, &[]), access]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_parse_collision_objects() {
    // A failed objects allocation, each shape type, a malformed tag and a truncated chunk.
    Diff::new(entry!(
        0x00b0_a490,
        speedtreert_k::parse_collision_objects(Ptr, Ptr)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4, 5])])
    .expect_stops(|case| matches!(case.word(0), 0 | 4 | 5))
    .setup(|e, c| {
        k_parse_world(e);
        let scenario = c.word(0);
        if scenario == 0 {
            e.register_double(SPEEDTREERT_ALLOCATE, |_, _| ret(0));
        }
        e.register_double(PROXY_ALLOCATE, |e, _| ret(e.mem.alloc(8)));
        e.register_double(0x00b0_e9c0, |e, a| {
            let vector = a[0];
            let storage = e.mem.alloc(0x1c * 4);
            e.mem.set_u32(vector + 0x0c, storage);
            e.mem.set_u32(vector + 0x10, storage);
            e.mem.set_u32(vector + 0x14, storage + 0x1c * 4);
            Ret::default()
        });
        e.register_double(SPEEDTREERT_CONSTRUCT, |e, a| {
            let position = a[0];
            let value = a[2];
            for i in 0..7u32 {
                let word = e.mem.u32(value + 4 * i);
                e.mem.set_u32(position + 4 * i, word);
            }
            Ret::default()
        });
        let words: &[u32] = match scenario {
            1 => &[12002, 1, 2, 3, 4, 12001],
            2 => &[12003, 1, 2, 3, 4, 5, 12001],
            3 => &[12004, 1, 2, 3, 4, 5, 6, 12001],
            4 => &[42],
            5 => &[12002, 1, 2, 3, 4],
            _ => &[42],
        };
        let access = k_access(e, words);
        vec![speedtreert_tree(e, &[]), access]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_parse_composite_map() {
    // No embedded coordinates, the two flags, the shadow coordinates, a file name, a malformed
    // tag and a truncated chunk.
    Diff::new(entry!(
        0x00b0_d810,
        speedtreert_k::parse_composite_map(Ptr, Ptr)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4, 5, 6])])
    .expect_stops(|case| case.word(0) == 5 || case.word(0) == 6)
    .setup(|e, c| {
        k_parse_world(e);
        e.register(PARSE_STRING, |e, a| {
            let index = e.mem.u32(a[0]);
            e.mem.set_u32(a[0], index + 8);
            let out = a[1];
            let text = b"x/y";
            for (i, byte) in text.iter().enumerate() {
                e.mem.set_u8(out + 4 + u32::try_from(i).unwrap(), *byte);
            }
            e.mem.set_u8(out + 4 + 3, 0);
            e.mem.set_u32(out + 0x14, 3);
            e.mem.set_u32(out + 0x18, 0x0f);
            ret(out)
        });
        let scenario = c.word(0);
        let words: &[u32] = match scenario {
            1 => &[20003, 0, 20001],
            2 => &[20004, 1, 20001],
            3 => &[20005, 1, 2, 3, 4, 5, 6, 7, 8, 20001],
            4 => &[20002, 0, 0, 20001],
            5 => &[42],
            6 => &[20005, 1, 2, 3, 4, 5, 6, 7, 8],
            _ => &[20003, 0, 20001],
        };
        let bytes: Vec<u8> = if scenario == 1 {
            let mut bytes = 20003u32.to_le_bytes().to_vec();
            bytes.push(0);
            bytes.extend_from_slice(&20001u32.to_le_bytes());
            bytes
        } else if scenario == 2 {
            let mut bytes = 20004u32.to_le_bytes().to_vec();
            bytes.push(1);
            bytes.extend_from_slice(&20001u32.to_le_bytes());
            bytes
        } else {
            words.iter().flat_map(|word| word.to_le_bytes()).collect()
        };
        let access = k_access_bytes(e, &bytes);
        let embedded = block(e, 0x54, &[]);
        let tree = speedtreert_tree(
            e,
            &[(TREE_EMBEDDED, if scenario == 0 { 0 } else { embedded })],
        );
        vec![tree, access]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_parse_error_construct() {
    // The message with the empty reason and with `strerror(errno)`.
    Diff::new(entry!(
        0x00b0_9480,
        speedtreert_k::parse_error_construct(Ptr, Ptr, u32) -> Ptr
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        k_parse_world(e);
        let this = block(e, 0x28, &[0xdead_beef; 10]);
        let message = block(e, 0x1c, &[]);
        k_string(e, message, b"parse error", false);
        vec![this, message, c.word(0)]
    })
    .run()
    .assert_same();
}

// ---- idvspline: the Bezier spline and CVec ----

const IDV_SAMPLE_SCALE: u32 = 0x010a_57e0;
const IDV_SAMPLE_SPACING: u32 = 0x010a_57dc;
const IDV_HALF: u32 = 0x0101_1588;
const IDV_FORMAT: u32 = 0x0101_9f08;
const IDV_TAG: u32 = 0x010a_57e8;
const IDV_CACHE: u32 = 0x011f_8e2c;
const IDV_ISSPACE: u32 = 0x00ec_8965;
const IDV_SSCANF: u32 = 0x00ec_a4a6;
const IDV_STRLEN: u32 = 0x00ec_6130;
const IDV_STRCMP: u32 = 0x00ec_6da0;
const IDV_ATOF: u32 = 0x00ec_a573;
const IDV_ATOL: u32 = 0x00ec_a6d3;
const IDV_MAP_INDEX: u32 = 0x00b3_9210;
const IDV_VEC_CVEC_CTOR: u32 = 0x00b3_1270;
const IDV_VEC_FLOAT_CTOR: u32 = 0x0044_9fd0;
const IDV_VEC_FLOAT_TIDY: u32 = 0x0065_f240;
const IDV_VEC_FLOAT_PUSH: u32 = 0x0065_78e0;
const IDV_CVEC_LENGTH: u32 = 0x00b3_c5a0;
const IDV_TRIVIAL_DESTRUCT: u32 = 0x00aa_7830;
const IDV_OPERATOR_DELETE: u32 = 0x0040_1030;

/// A choice word for the stand-ins, in the log page.
const IDV_CHOICE: u32 = LOG + 0xfc0;

/// The constants the spline reads, and the pages they live on.
fn idv_world(e: &mut Engine) {
    world(e);
    e.map(0x010a_5000, 0x1000);
    e.mem.set_u64(IDV_SAMPLE_SCALE, 499.0f64.to_bits());
    e.mem
        .set_u32(IDV_SAMPLE_SPACING, (1.0f32 / 499.0).to_bits());
    e.mem.set_u64(IDV_HALF, 0.5f64.to_bits());
    e.mem.set_cstr(IDV_FORMAT, b"%s");
    e.mem.set_cstr(IDV_TAG, b"BezierSpline");
}

fn idv_isspace(_: &mut Engine, a: &[u32]) -> Ret {
    ret(u32::from((a[0] as u8).is_ascii_whitespace()))
}

fn idv_strlen(e: &mut Engine, a: &[u32]) -> Ret {
    ret(e.mem.cstr(a[0]).len() as u32)
}

fn idv_sscanf(e: &mut Engine, a: &[u32]) -> Ret {
    let (text, token) = (a[0], a[2]);
    let mut at = text;
    while e.mem.u8(at) != 0 && !e.mem.u8(at).is_ascii_whitespace() {
        at += 1;
    }
    for i in 0..at - text {
        let byte = e.mem.u8(text + i);
        e.mem.set_u8(token + i, byte);
    }
    e.mem.set_u8(token + (at - text), 0);
    ret(at - text)
}

fn idv_strcmp(e: &mut Engine, a: &[u32]) -> Ret {
    let order = e.mem.cstr(a[0]).cmp(&e.mem.cstr(a[1]));
    ret(order as i32 as u32)
}

fn idv_atof(e: &mut Engine, a: &[u32]) -> Ret {
    let text = String::from_utf8_lossy(&e.mem.cstr(a[0])).into_owned();
    ret_f(text.trim().parse::<f64>().unwrap_or(0.0))
}

fn idv_atol(e: &mut Engine, a: &[u32]) -> Ret {
    let text = String::from_utf8_lossy(&e.mem.cstr(a[0])).into_owned();
    ret(text.trim().parse::<i32>().unwrap_or(0) as u32)
}

fn idv_string_doubles(e: &mut Engine) {
    e.register(IDV_ISSPACE, idv_isspace);
    e.register(IDV_SSCANF, idv_sscanf);
    e.register(IDV_STRLEN, idv_strlen);
    e.register(IDV_STRCMP, idv_strcmp);
    e.register(IDV_ATOF, idv_atof);
    e.register(IDV_ATOL, idv_atol);
}

/// A `std::string` at `at` holding `text` inline.
fn idv_string(e: &mut Engine, text: &[u8]) -> u32 {
    let at = block(e, text.len() as u32 + 0x20, &[]);
    e.mem.set_cstr(at + 4, text);
    e.mem.set_u32(at + 0x14, text.len() as u32);
    e.mem.set_u32(at + 0x18, 0x0f);
    at
}

/// A sample table of `count` `CVec`s whose second component is `y(k)`.
fn idv_samples(e: &mut Engine, count: u32, y: impl Fn(u32) -> f32) -> u32 {
    let buffer = e.mem.alloc(count * 0x18);
    for k in 0..count {
        e.mem.set_f32(buffer + 0x18 * k, k as f32 / count as f32);
        e.mem.set_f32(buffer + 0x18 * k + 4, y(k));
        e.mem.set_i32(buffer + 0x18 * k + 0x14, 2);
    }
    buffer
}

/// A spline with the fields `min`, `max`, `variance` and a `count`-sample table.
fn idv_spline_with_samples(
    e: &mut Engine,
    count: u32,
    min: u32,
    max: u32,
    variance: u32,
    y: impl Fn(u32) -> f32,
) -> u32 {
    let spline = block(e, 0x84, &[min, max, variance]);
    let buffer = idv_samples(e, count, y);
    words(
        e,
        spline + 0x54 + 0x0c,
        &[buffer, buffer + count * 0x18, buffer + count * 0x18],
    );
    spline
}

/// A `CVec` at a fresh block: five floats and the size.
fn idv_cvec(e: &mut Engine, values: &[u32], size: u32) -> u32 {
    let at = block(e, 0x18, values);
    e.mem.set_i32(at + 0x14, size as i32);
    at
}

#[test]
fn idvspline_next_token() {
    Diff::new(entry!(0x00b3_7f50, idvspline::next_token(u32, u32) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            idv_world(e);
            idv_string_doubles(e);
            let text = match c.word(0) {
                0 => b"  \t first  second".to_vec(),
                1 => b"word".to_vec(),
                _ => b"   ".to_vec(),
            };
            let text = idv_string(e, &text);
            vec![text, block(e, 0x20, &[])]
        })
        .run()
        .assert_same();
}

#[test]
fn idvspline_cvec_constructors() {
    Diff::new(entry!(
        0x00b3_c500,
        idvspline::cvec_from_two(Ptr, f32, f32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::F32Swept(0x3f9d_70a4), Input::F32Swept(0xbf40_0000)])
    .float_sweep(8)
    .setup(|e, c| vec![block(e, 0x18, &[0x7777_7777; 6]), bits(c, 0), bits(c, 1)])
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_c550,
        idvspline::cvec_from_five(Ptr, f32, f32, f32, f32, f32) -> Ptr
    ))
    .tree()
    .inputs(&[
        Input::F32Swept(0x3f9d_70a4),
        Input::F32Swept(0xbf40_0000),
        Input::F32Swept(0x3eaa_aaab),
        Input::F32Swept(0x4049_0fdb),
        Input::F32Swept(0xbe4c_cccd),
    ])
    .float_sweep(8)
    .setup(|e, c| {
        vec![
            block(e, 0x18, &[0x7777_7777; 6]),
            bits(c, 0),
            bits(c, 1),
            bits(c, 2),
            bits(c, 3),
            bits(c, 4),
        ]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_cvec_normalize() {
    Diff::new(entry!(0x00b3_c600, idvspline::cvec_normalize(Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2, 3]), Input::Of(&[0, 3, 5])])
        .setup(|e, c| {
            idv_world(e);
            e.mem.set_u32(IDV_CHOICE, c.word(0));
            e.register(IDV_CVEC_LENGTH, |e, _| {
                let answer = match e.mem.u32(IDV_CHOICE) {
                    0 => 0.0f32,
                    1 => 2.0,
                    2 => f32::NAN,
                    _ => -1.5,
                };
                ret_f(f64::from(answer))
            });
            let at = block(
                e,
                0x100,
                &[
                    0x3f80_0000,
                    0x4000_0000,
                    0x4040_0000,
                    0x4080_0000,
                    0x40a0_0000,
                ],
            );
            e.mem.set_i32(at + 0x14, c.word(1) as i32);
            vec![at]
        })
        .run()
        .assert_same();
}

#[test]
fn idvspline_cvec_operators() {
    Diff::new(entry!(
        0x00b3_c660,
        idvspline::cvec_add(Ptr, Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 1, 2]),
        Input::Of(&[0, 1, 3, 5]),
        Input::Of(&[0, 2, 4, 5]),
    ])
    .setup(|e, c| {
        idv_world(e);
        let this = idv_cvec(
            e,
            &[
                0x3f80_0000,
                0x4000_0000,
                0x4040_0000,
                0x4080_0000,
                0x40a0_0000,
            ],
            c.word(1),
        );
        let other = idv_cvec(
            e,
            &[0xbf80_0000, 0x3f00_0000, 0xbe80_0000, 0x4040_0000, 0],
            c.word(2),
        );
        let out = out_for(e, c.word(0), this, other, 0x18);
        vec![this, out, other]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_c750,
        idvspline::cvec_subtract(Ptr, Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 1, 2]),
        Input::Of(&[0, 1, 3, 5]),
        Input::Of(&[0, 2, 4, 5]),
    ])
    .setup(|e, c| {
        idv_world(e);
        let this = idv_cvec(
            e,
            &[
                0x3f80_0000,
                0x4000_0000,
                0x4040_0000,
                0x4080_0000,
                0x40a0_0000,
            ],
            c.word(1),
        );
        let other = idv_cvec(
            e,
            &[0xbf80_0000, 0x3f00_0000, 0xbe80_0000, 0x4040_0000, 0],
            c.word(2),
        );
        let out = out_for(e, c.word(0), this, other, 0x18);
        vec![this, out, other]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_c840,
        idvspline::cvec_scale(Ptr, Ptr, f32) -> Ptr
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 1, 2]),
        Input::Of(&[0, 1, 3, 5]),
        Input::F32Swept(0x3f9d_70a4),
    ])
    .float_sweep(8)
    .setup(|e, c| {
        idv_world(e);
        let this = idv_cvec(
            e,
            &[
                0x3f80_0000,
                0x4000_0000,
                0x4040_0000,
                0x4080_0000,
                0x40a0_0000,
            ],
            c.word(1),
        );
        let out = out_for(e, c.word(0), this, this, 0x18);
        vec![this, out, bits(c, 2)]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_bezier() {
    Diff::new(entry!(
        0x00b3_8f40,
        idvspline::bezier(Ptr, Ptr, Ptr, Ptr, Ptr, Ptr, f32) -> Ptr
    ))
    .tree()
    .inputs(&inputs(&[&[Input::F32Swept(0x3f00_0000)], &SWEPT[..8]]))
    .float_sweep(8)
    .setup(|e, c| {
        idv_world(e);
        let p0 = block(e, 12, &floats(c, 1, 2));
        let p1 = block(e, 12, &floats(c, 3, 2));
        let p2 = block(e, 12, &floats(c, 5, 2));
        let p3 = block(e, 12, &floats(c, 7, 2));
        let out = block(e, 0x18, &[0x5555_5555; 6]);
        vec![0, out, p0, p1, p2, p3, bits(c, 0)]
    })
    .run()
    .assert_same();
}

/// A two-point spline with the control points, tangents, lengths and four spline points of the
/// translation's fixture.
fn idv_two_point_spline(e: &mut Engine) -> u32 {
    let spline = block(e, 0x84, &[]);
    vector(
        e,
        spline + 0x0c,
        0x18,
        &[&[0, 0, 0, 0, 0, 2], &[0x3f80_0000, 0x3f80_0000, 0, 0, 0, 2]],
        4,
    );
    vector(
        e,
        spline + 0x24,
        0x18,
        &[&[0x3f80_0000, 0, 0, 0, 0, 2], &[0, 0x3f80_0000, 0, 0, 0, 2]],
        4,
    );
    vector(e, spline + 0x3c, 4, &[&[0x3e80_0000], &[0x3f00_0000]], 4);
    vector(
        e,
        spline + 0x6c,
        0x18,
        &[
            &[0, 0, 0, 0, 0, 2],
            &[0x3e80_0000, 0, 0, 0, 0, 2],
            &[0x3f80_0000, 0x3f00_0000, 0, 0, 0, 2],
            &[0x3f80_0000, 0x3f80_0000, 0, 0, 0, 2],
        ],
        8,
    );
    spline
}

#[test]
fn idvspline_point_at() {
    Diff::new(entry!(0x00b3_8b50, idvspline::point_at(Ptr, Ptr, f32) -> Ptr))
        .tree()
        .inputs(&[Input::Of(&[0, 1]), Input::F32Swept(0x3f00_0000)])
        .float_sweep(8)
        .setup(|e, c| {
            idv_world(e);
            let spline = if c.word(0) == 0 {
                idv_two_point_spline(e)
            } else {
                let one = block(e, 0x84, &[]);
                vector(
                    e,
                    one + 0x0c,
                    0x18,
                    &[&[0x40a0_0000, 0x40c0_0000, 0, 0, 0, 2]],
                    1,
                );
                one
            };
            let out = block(e, 0x18, &[0x5555_5555; 6]);
            vec![spline, out, bits(c, 1)]
        })
        .run()
        .assert_same();
}

#[test]
fn idvspline_resample() {
    Diff::new(entry!(0x00b3_8430, idvspline::resample(Ptr, u32)))
        .tree()
        .inputs(&[Input::Of(&[3, 4, 8])])
        .max_calls(100_000)
        .setup(|e, c| {
            idv_world(e);
            let spline = idv_two_point_spline(e);
            vec![spline, c.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn idvspline_evaluate() {
    Diff::new(entry!(0x00b3_7ad0, idvspline::evaluate(Ptr, f32) -> f32))
        .tree()
        .inputs(&[
            Input::Of(&[0, 1]),
            Input::Of(&[0, 0x3f00_0000, 0x3f7f_c000, 0x3f80_0000]),
        ])
        .setup(|e, c| {
            idv_world(e);
            let spline = if c.word(0) == 0 {
                idv_spline_with_samples(e, 500, 0x4000_0000, 0x4080_0000, 0x3f00_0000, |k| {
                    k as f32 / 499.0
                })
            } else {
                idv_spline_with_samples(e, 10, 0, 0x3f80_0000, 0, |k| k as f32)
            };
            vec![spline, c.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn idvspline_scaled_variance() {
    Diff::new(entry!(
        0x00b3_7fa0,
        idvspline::scaled_variance(Ptr, f32) -> f32
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 1]),
        Input::Of(&[0, 0x3f00_0000, 0x3f7f_c000, 0x3f80_0000]),
    ])
    .setup(|e, c| {
        idv_world(e);
        let spline = if c.word(0) == 0 {
            idv_spline_with_samples(e, 500, 0, 0x3f80_0000, 0x4000_0000, |k| k as f32 / 100.0)
        } else {
            idv_spline_with_samples(e, 3, 0, 0x3f80_0000, 0x4000_0000, |_| 1.0)
        };
        vec![spline, c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_add_point() {
    Diff::new(entry!(
        0x00b3_80e0,
        idvspline::add_point(Ptr, Ptr, Ptr, f32)
    ))
    .tree()
    .inputs(&[Input::Flag, Input::F32Swept(0x3f00_0000)])
    .float_sweep(8)
    .setup(|e, c| {
        idv_world(e);
        idv_insert_doubles(e);
        e.register(IDV_VEC_FLOAT_PUSH, |e, a| logged(e, a, 0x78e0));
        e.register(IDV_TRIVIAL_DESTRUCT, |e, a| logged(e, a, 0x7830));
        let spline = block(e, 0x84, &[]);
        if c.word(0) != 0 {
            vector(e, spline + 0x0c, 0x18, &[&[0, 0, 0, 0, 0, 2]], 2);
            vector(e, spline + 0x24, 0x18, &[&[0x3f80_0000, 0, 0, 0, 0, 2]], 2);
            vector(e, spline + 0x3c, 4, &[&[0x3e80_0000]], 2);
            vector(e, spline + 0x6c, 0x18, &[&[0, 0, 0, 0, 0, 2]], 2);
        }
        let point = idv_cvec(e, &[0x4000_0000, 0x4040_0000, 0, 0, 0], 2);
        let tangent = idv_cvec(e, &[0x4080_0000, 0x40a0_0000, 0, 0, 0], 2);
        vec![spline, point, tangent, bits(c, 1)]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_parse() {
    Diff::new(entry!(0x00b3_7cc0, idvspline::parse(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .max_calls(100_000)
        .setup(|e, c| {
            idv_world(e);
            idv_string_doubles(e);
            e.register(IDV_VEC_FLOAT_PUSH, |e, a| logged(e, a, 0x78e0));
            e.register(IDV_TRIVIAL_DESTRUCT, |e, a| logged(e, a, 0x7830));
            idv_insert_doubles(e);
            let spline = block(e, 0x84, &[]);
            vector(e, spline + 0x0c, 0x18, &[&[0, 0, 0, 0, 0, 2]], 3);
            vector(e, spline + 0x24, 0x18, &[&[0x3f80_0000, 0, 0, 0, 0, 2]], 3);
            vector(e, spline + 0x3c, 4, &[&[0x3e80_0000]], 3);
            vector(e, spline + 0x6c, 0x18, &[&[0, 0, 0, 0, 0, 2]], 3);
            let text: &[u8] = match c.word(0) {
                0 => b"BezierSpline 2 4 0.5 { 2 0 0 1 0 0.25 1 1 0 1 0.5 }",
                1 => b"Other 2 4 0.5 { 1 0 0 1 0 0.25 }",
                _ => b"BezierSpline 1 3 0 [ 1 0 0 1 0 0.25 ]",
            };
            let text = idv_string(e, text);
            vec![spline, text]
        })
        .run()
        .assert_same();
}

#[test]
fn idvspline_copy_construct_and_destruct() {
    Diff::new(entry!(
        0x00b3_77c0,
        idvspline::copy_construct(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .setup(|e, _| {
        idv_world(e);
        for address in [
            IDV_VEC_CVEC_CTOR,
            IDV_VEC_FLOAT_CTOR,
            0x00b1_e750,
            0x0044_a0a0,
        ] {
            e.register_double(address, move |e, a| logged(e, a, address));
        }
        vec![block(e, 0x84, &[]), block(e, 0x84, &[])]
    })
    .run()
    .assert_same();
    Diff::new(entry!(0x00b3_7880, idvspline::destruct(Ptr)))
        .tree()
        .setup(|e, _| {
            idv_world(e);
            for address in [IDV_VEC_FLOAT_TIDY, IDV_OPERATOR_DELETE] {
                e.register_double(address, move |e, a| logged(e, a, address));
            }
            let spline = block(e, 0x84, &[]);
            for (i, offset) in [0x0c, 0x24, 0x3c, 0x54, 0x6c].into_iter().enumerate() {
                e.mem.set_u32(spline + offset, 0x100 + i as u32);
            }
            vec![spline]
        })
        .run()
        .assert_same();
}

#[test]
fn idvspline_construct_cache_hit() {
    Diff::new(entry!(0x00b3_7660, idvspline::construct(Ptr, Ptr) -> Ptr))
        .tree()
        .setup(|e, _| {
            idv_container_world(e);
            for address in [
                IDV_VEC_CVEC_CTOR,
                IDV_VEC_FLOAT_CTOR,
                0x00b1_e750,
                0x0044_a0a0,
            ] {
                e.register_double(address, move |e, a| logged(e, a, address));
            }
            let comparator = block(e, 4, &[0]);
            e.call(0x00b3_b770, &args![IDV_CACHE, comparator, 0u32]);
            let cached = block(e, 0x84, &[0x1234_5678]);
            let slot = idv_map_index(e, IDV_CACHE, b"");
            e.mem.set_u32(slot, cached);
            vec![block(e, 0x84, &[]), idv_string(e, b"")]
        })
        .run()
        .assert_same();
}

#[test]
fn idvspline_construct_miss_null_allocation() {
    Diff::new(entry!(0x00b3_7660, idvspline::construct(Ptr, Ptr) -> Ptr))
        .goes_by_address(&[0x00b3_7cc0, 0x00b3_8430, 0x00b3_77c0, 0x00b3_9210])
        .setup(|e, _| {
            idv_world(e);
            for address in [IDV_VEC_CVEC_CTOR, IDV_VEC_FLOAT_CTOR] {
                e.register_double(address, move |e, a| logged(e, a, address));
            }
            e.register(0x00b3_7cc0, |e, a| logged(e, a, 0x7cc0));
            e.register(0x00b3_8430, |e, a| logged(e, a, 0x8430));
            e.register(0x00b3_77c0, |e, a| logged(e, a, 0x77c0));
            let slot = block(e, 4, &[0]);
            e.register_double(IDV_MAP_INDEX, move |_, _| ret(slot));
            e.register(OPERATOR_NEW, |_, _| ret(0));
            vec![block(e, 0x84, &[]), block(e, 0x20, &[])]
        })
        .run()
        .assert_same();
}

#[test]
fn idvspline_clear_cache() {
    Diff::new(entry!(0x00b3_7a00, idvspline::clear_cache()))
        .tree()
        .setup(|e, _| {
            idv_container_world(e);
            let comparator = block(e, 4, &[0]);
            e.call(0x00b3_b770, &args![IDV_CACHE, comparator, 0u32]);
            let spline = block(e, 0x84, &[]);
            for offset in [0x0c, 0x24, 0x54, 0x6c] {
                let buffer = heap(e, 0x18, &[]);
                e.mem.set_u32(spline + offset + 0x0c, buffer);
                e.mem.set_u32(spline + offset + 0x10, buffer);
                e.mem.set_u32(spline + offset + 0x14, buffer);
            }
            let lengths = heap(e, 4, &[]);
            e.mem.set_u32(spline + 0x3c + 0x0c, lengths);
            e.mem.set_u32(spline + 0x3c + 0x10, lengths);
            e.mem.set_u32(spline + 0x3c + 0x14, lengths);
            let slot = idv_map_index(e, IDV_CACHE, b"x");
            e.mem.set_u32(slot, spline);
            vec![]
        })
        .run()
        .assert_same();
}

// ---- idvspline: the std::vector and std::map template code ----

const IDV_STRING_NPOS: u32 = 0x0101_73f0;
const IDV_VECTOR_LENGTH_ERROR: u32 = 0x00b0_fb80;
const IDV_VECTOR_ALLOCATE: u32 = 0x00b2_3aa0;
const IDV_ITERATOR_ADVANCE: u32 = 0x00b1_6890;
const IDV_VECTOR_CVEC_ERASE: u32 = 0x00b1_ffd0;
const IDV_COPY_BACKWARD: u32 = 0x00b1_6a10;
const IDV_STRING_FROM_C: u32 = 0x0044_a4c0;
const IDV_STRING_ASSIGN: u32 = 0x0044_a580;
const IDV_STRING_TIDY: u32 = 0x0044_a730;
const IDV_STRING_COMPARE: u32 = 0x00ac_9da0;
const IDV_ITERATOR_EQUAL: u32 = 0x00b2_ac30;
const IDV_ITERATOR_NOTEQUAL: u32 = 0x00b1_6830;
const IDV_RUNTIME_ERROR: u32 = 0x0044_a310;
const IDV_CXX_THROW: u32 = 0x00ec_7894;

/// The data of a `std::string` (`c_str()`).
fn idv_string_data(e: &Engine, string: u32) -> u32 {
    if e.mem.u32(string + 0x18) < 0x10 {
        string + 4
    } else {
        e.mem.u32(string + 4)
    }
}

/// Writes `text` into the `std::string` at `at` inline.
fn idv_write_string(e: &mut Engine, at: u32, text: &[u8]) {
    e.mem.set_cstr(at + 4, text);
    e.mem.set_u32(at + 0x14, text.len() as u32);
    e.mem.set_u32(at + 0x18, 0x0f);
}

/// `std::vector<CVec>::vector()` and `std::vector<float>::vector()`.
fn idv_construct_vector(e: &mut Engine, a: &[u32]) -> Ret {
    let this = a[0];
    for i in 0..6 {
        e.mem.set_u32(this + 4 * i, 0);
    }
    let proxy = e.mem.alloc(8);
    e.mem.set_u32(proxy, this);
    e.mem.set_u32(this, proxy);
    ret(this)
}

fn idv_tidy_float_vector(e: &mut Engine, a: &[u32]) -> Ret {
    let first = e.mem.u32(a[0] + 0x0c);
    e.mem.free(first);
    for i in 3..6 {
        e.mem.set_u32(a[0] + 4 * i, 0);
    }
    Ret::default()
}

fn idv_push_back_float(e: &mut Engine, a: &[u32]) -> Ret {
    let this = a[0];
    let value = e.mem.u32(a[1]);
    let first = e.mem.u32(this + 0x0c);
    let count = (e.mem.u32(this + 0x10) - first) / 4;
    let buffer = e.mem.alloc((count + 1) * 4);
    for i in 0..count {
        let word = e.mem.u32(first + 4 * i);
        e.mem.set_u32(buffer + 4 * i, word);
    }
    e.mem.set_u32(buffer + 4 * count, value);
    e.mem.free(first);
    e.mem.set_u32(this + 0x0c, buffer);
    e.mem.set_u32(this + 0x10, buffer + 4 * (count + 1));
    e.mem.set_u32(this + 0x14, buffer + 4 * (count + 1));
    Ret::default()
}

/// `vector<CVec>::erase(first, last)`: moves the tail down.
fn idv_erase_cvecs(e: &mut Engine, a: &[u32]) -> Ret {
    let (this, out, position, last) = (a[0], a[1], a[3], a[5]);
    let end = e.mem.u32(this + 0x10);
    let removed = last - position;
    let mut from = last;
    let mut to = position;
    while from != end {
        for i in 0..6 {
            let word = e.mem.u32(from + 4 * i);
            e.mem.set_u32(to + 4 * i, word);
        }
        from += 0x18;
        to += 0x18;
    }
    e.mem.set_u32(this + 0x10, end - removed);
    e.mem.set_u32(out, a[2]);
    e.mem.set_u32(out + 4, position);
    ret(out)
}

fn idv_uninit_copy(e: &mut Engine, a: &[u32]) -> Ret {
    let bytes = e.mem.bytes(a[0], a[1] - a[0]);
    e.mem.write(a[2], &bytes);
    ret(a[2] + (a[1] - a[0]))
}

fn idv_copy_backward(e: &mut Engine, a: &[u32]) -> Ret {
    let bytes = e.mem.bytes(a[0], a[1] - a[0]);
    e.mem.write(a[2] - (a[1] - a[0]), &bytes);
    ret(a[2] - (a[1] - a[0]))
}

fn idv_construct_sized_cvec(e: &mut Engine, a: &[u32]) -> Ret {
    for i in 0..5 {
        e.mem.set_u32(a[0] + 4 * i, 0);
    }
    let size = (a[1] as i32).min(5);
    e.mem.set_i32(a[0] + 0x14, size);
    ret(a[0])
}

fn idv_default_cvec(e: &mut Engine, a: &[u32]) -> Ret {
    for i in 0..5 {
        e.mem.set_u32(a[0] + 4 * i, 0);
    }
    e.mem.set_i32(a[0] + 0x14, 3);
    ret(a[0])
}

fn idv_cvec_length(e: &mut Engine, a: &[u32]) -> Ret {
    let size = e.mem.i32(a[0] + 0x14);
    let mut sum = 0.0f64;
    for i in 0..size.max(0) as u32 {
        let x = e.mem.f32(a[0] + 4 * i) as f64;
        sum += x * x;
    }
    Ret {
        st0: (sum.sqrt() as f32) as f64,
        ..Ret::default()
    }
}

fn idv_string_from_c(e: &mut Engine, a: &[u32]) -> Ret {
    let text = e.mem.cstr(a[1]);
    idv_write_string(e, a[0], &text);
    ret(a[0])
}

fn idv_string_tidy(e: &mut Engine, a: &[u32]) -> Ret {
    for i in 0..7 {
        e.mem.set_u32(a[0] + 4 * i, 0);
    }
    Ret::default()
}

fn idv_string_assign(e: &mut Engine, a: &[u32]) -> Ret {
    for i in 0..7 {
        let word = e.mem.u32(a[1] + 4 * i);
        e.mem.set_u32(a[0] + 4 * i, word);
    }
    ret(a[0])
}

fn idv_string_compare(e: &mut Engine, a: &[u32]) -> Ret {
    let left = e.mem.cstr(idv_string_data(e, a[0]));
    let right = e.mem.cstr(idv_string_data(e, a[1]));
    ret(left.cmp(&right) as i32 as u32)
}

fn idv_iterator_equal(e: &mut Engine, a: &[u32]) -> Ret {
    ret(u32::from(e.mem.u32(a[0] + 4) == e.mem.u32(a[1] + 4)))
}

fn idv_iterator_not_equal(e: &mut Engine, a: &[u32]) -> Ret {
    ret(u32::from(e.mem.u32(a[0] + 4) != e.mem.u32(a[1] + 4)))
}

/// The constants and the doubles the spline unit's container code reads.
fn idv_container_world(e: &mut Engine) {
    idv_world(e);
    e.mem.set_u32(IDV_STRING_NPOS, u32::MAX);
    e.register(INVALID_PARAMETER, invalid_parameter);
    e.register(OPERATOR_NEW, |e, a| ret(e.mem.alloc(a[0].max(4))));
    e.register(IDV_OPERATOR_DELETE, |e, a| {
        if a[0] != 0 {
            e.mem.free(a[0]);
        }
        Ret::default()
    });
    e.register(PROXY_ALLOCATE, |e, _| ret(e.mem.alloc(8)));
    e.register(0x00b3_1270, idv_construct_vector);
    e.register(0x0044_9fd0, idv_construct_vector);
    e.register(0x0065_f240, idv_tidy_float_vector);
    e.register(0x0065_78e0, idv_push_back_float);
    e.register(0x00b1_e750, |e, a| {
        let first = e.mem.u32(a[0] + 0x0c);
        e.mem.set_u32(a[0] + 0x10, first);
        Ret::default()
    });
    e.register(IDV_VECTOR_CVEC_ERASE, idv_erase_cvecs);
    e.register(IDV_ITERATOR_ADVANCE, |e, a| {
        let node = e.mem.u32(a[0] + 4);
        e.mem
            .set_u32(a[0] + 4, node.wrapping_add(a[1].wrapping_mul(0x18)));
        Ret::default()
    });
    e.register(0x00b3_c4b0, idv_construct_sized_cvec);
    e.register(0x00b3_c470, idv_default_cvec);
    e.register(0x00b3_c5a0, idv_cvec_length);
    e.register(0x00aa_7830, |_, _| Ret::default());
    e.register(IDV_VECTOR_ALLOCATE, |e, a| ret(e.mem.alloc(a[0] * 0x18)));
    e.register(0x00b2_5a90, idv_uninit_copy);
    e.register(IDV_COPY_BACKWARD, idv_copy_backward);
    e.register(IDV_VECTOR_LENGTH_ERROR, |_, _| Ret::default());
    e.register(0x00ec_62c0, |_, a| {
        let value = f64::from_bits(u64::from(a[0]) | (u64::from(a[1]) << 32));
        ret(value as i32 as u32)
    });
    e.register(0x00ec_658f, |_, _| Ret::default());
    e.register(0x00ec_8965, |_, a| {
        ret(u32::from(matches!(a[0], 9..=13 | 32)))
    });
    e.register(0x00ec_a4a6, |e, a| {
        let text = e.mem.cstr(a[0]);
        let word: Vec<u8> = text
            .iter()
            .copied()
            .take_while(|c| !c.is_ascii_whitespace())
            .collect();
        e.mem.set_cstr(a[2], &word);
        ret(1)
    });
    e.register(0x00ec_6130, |e, a| ret(e.mem.cstr(a[0]).len() as u32));
    e.register(0x00ec_6da0, |e, a| {
        ret(e.mem.cstr(a[0]).cmp(&e.mem.cstr(a[1])) as i32 as u32)
    });
    e.register(0x00ec_a573, |e, a| {
        let text = String::from_utf8_lossy(&e.mem.cstr(a[0])).into_owned();
        ret_f(text.trim().parse::<f64>().unwrap_or(0.0))
    });
    e.register(0x00ec_a6d3, |e, a| {
        let text = String::from_utf8_lossy(&e.mem.cstr(a[0])).into_owned();
        ret(text.trim().parse::<i32>().unwrap_or(0) as u32)
    });
    e.register(IDV_STRING_FROM_C, idv_string_from_c);
    e.register(IDV_STRING_TIDY, idv_string_tidy);
    e.register(IDV_STRING_ASSIGN, idv_string_assign);
    e.register(IDV_STRING_COMPARE, idv_string_compare);
    e.register(IDV_ITERATOR_EQUAL, idv_iterator_equal);
    e.register(IDV_ITERATOR_NOTEQUAL, idv_iterator_not_equal);
    e.register(IDV_RUNTIME_ERROR, |_, a| ret(a[0]));
    e.register(IDV_CXX_THROW, |_, a| panic!("thrown {:#x}", a[1]));
}

/// The vector insert's callees, for a test that doesn't build the whole container world.
fn idv_insert_doubles(e: &mut Engine) {
    e.register(IDV_VECTOR_ALLOCATE, |e, a| ret(e.mem.alloc(a[0] * 0x18)));
    e.register(0x00b2_5a90, idv_uninit_copy);
    e.register(IDV_ITERATOR_ADVANCE, |e, a| {
        let node = e.mem.u32(a[0] + 4);
        e.mem
            .set_u32(a[0] + 4, node.wrapping_add(a[1].wrapping_mul(0x18)));
        Ret::default()
    });
    e.register(IDV_COPY_BACKWARD, idv_copy_backward);
    e.register(IDV_OPERATOR_DELETE, |e, a| {
        if a[0] != 0 {
            e.mem.free(a[0]);
        }
        Ret::default()
    });
    e.register(IDV_VECTOR_CVEC_ERASE, idv_erase_cvecs);
}

/// A `std::vector` at a fresh block with `count` elements of `size` bytes in a buffer of
/// `capacity`, then the proxy made by the vector's constructor.
fn idv_vector(e: &mut Engine, size: u32, count: u32, capacity: u32) -> u32 {
    let vector = block(e, 0x18, &[]);
    e.call(0x00b3_1270, &args![vector]);
    if capacity > 0 {
        let buffer = heap(e, size * capacity, &[]);
        for i in 0..count {
            for w in 0..size / 4 {
                e.mem
                    .set_u32(buffer + size * i + 4 * w, 0x1000 + 0x10 * i + w);
            }
            e.mem.set_i32(buffer + size * i + 0x14, 2);
        }
        e.mem.set_u32(vector + 0x0c, buffer);
        e.mem.set_u32(vector + 0x10, buffer + size * count);
        e.mem.set_u32(vector + 0x14, buffer + size * capacity);
    }
    vector
}

#[test]
fn idvspline_vector_push_back() {
    Diff::new(entry!(
        0x00b3_9100,
        idvspline_vector::cvec_vector_push_back(Ptr, Ptr)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        idv_container_world(e);
        let capacity = if c.word(0) != 0 { 3 } else { 1 };
        let vector = idv_vector(e, 0x18, 1, capacity);
        let value = idv_cvec(e, &[0x3f80_0000, 0x4000_0000, 0, 0, 0], 2);
        vec![vector, value]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_vector_tidy_destruct_and_proxy() {
    Diff::new(entry!(0x00b3_97f0, idvspline_vector::cvec_vector_tidy(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            idv_container_world(e);
            let count = if c.word(0) != 0 { 2 } else { 0 };
            vec![idv_vector(e, 0x18, count, count)]
        })
        .run()
        .assert_same();
    Diff::new(entry!(
        0x00b3_9090,
        idvspline_vector::cvec_vector_destruct(Ptr)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        idv_container_world(e);
        let count = if c.word(0) != 0 { 2 } else { 0 };
        vec![idv_vector(e, 0x18, count, count)]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_9460,
        idvspline_vector::vector_proxy_delete(Ptr)
    ))
    .tree()
    .setup(|e, _| {
        idv_container_world(e);
        vec![idv_vector(e, 0x18, 0, 0)]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_vector_resize() {
    Diff::new(entry!(
        0x00b3_9490,
        idvspline_vector::cvec_vector_resize(Ptr, u32, idvspline_vector::CVecArg)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2]), Input::Of(&[5, 1, 2])])
    .setup(|e, c| {
        idv_container_world(e);
        let count = if c.word(0) == 1 { 3 } else { 2 };
        let vector = idv_vector(e, 0x18, count, 8);
        vec![vector, c.word(1), 0x4000_0000, 0x4040_0000, 0, 0, 0, 2]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_vector_insert_one() {
    Diff::new(entry!(
        0x00b3_96c0,
        idvspline_vector::cvec_vector_insert_one(Ptr, Ptr, u32, u32, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        idv_container_world(e);
        let value = idv_cvec(e, &[0x3f80_0000, 0x4000_0000, 0, 0, 0], 2);
        if c.word(0) != 0 {
            let vector = idv_vector(e, 0x18, 3, 3);
            let proxy = e.mem.u32(vector);
            let first = e.mem.u32(vector + 0x0c);
            let out = block(e, 8, &[]);
            vec![vector, out, proxy, first + 0x18, value]
        } else {
            let vector = idv_vector(e, 0x18, 0, 0);
            let proxy = e.mem.u32(vector);
            let out = block(e, 8, &[]);
            vec![vector, out, proxy, 0, value]
        }
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_vector_insert_n() {
    Diff::new(entry!(
        0x00b3_a0d0,
        idvspline_vector::cvec_vector_insert_n(Ptr, u32, u32, u32, Ptr)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        idv_container_world(e);
        let value = idv_cvec(e, &[0x4100_0000, 0, 0, 0, 0], 1);
        match c.word(0) {
            0 => {
                let vector = idv_vector(e, 0x18, 3, 6);
                let first = e.mem.u32(vector + 0x0c);
                vec![vector, 0, first + 0x18, 2, value]
            }
            1 => {
                let vector = idv_vector(e, 0x18, 2, 8);
                let first = e.mem.u32(vector + 0x0c);
                vec![vector, 0, first + 0x18, 3, value]
            }
            2 => {
                let vector = idv_vector(e, 0x18, 2, 2);
                let first = e.mem.u32(vector + 0x0c);
                vec![vector, 0, first + 0x18, 2, value]
            }
            3 => {
                let vector = idv_vector(e, 0x18, 1, 1);
                let first = e.mem.u32(vector + 0x0c);
                vec![vector, 0, first, 0x0aaa_aaaa, value]
            }
            _ => {
                let vector = idv_vector(e, 0x18, 1, 4);
                let last = e.mem.u32(vector + 0x10);
                vec![vector, 0, last, 0, value]
            }
        }
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_vector_range_copies_and_fill() {
    Diff::new(entry!(
        0x00b3_b5a0,
        idvspline_vector::cvec_range_copy(u32, u32, u32, u32) -> u32
    ))
    .tree()
    .setup(|e, _| {
        idv_container_world(e);
        let source = block(e, 0x30, &[0x1111_1111; 12]);
        let destination = block(e, 0x30, &[]);
        vec![source, source + 0x30, destination, 0x2000]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_b6f0,
        idvspline_vector::cvec_range_copy_alias(u32, u32, u32, u32) -> u32
    ))
    .tree()
    .setup(|e, _| {
        idv_container_world(e);
        let source = block(e, 0x18, &[0x2222_2222; 6]);
        let destination = block(e, 0x18, &[]);
        vec![source, source + 0x18, destination, 0x3000]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_b5f0,
        idvspline_vector::cvec_uninit_fill_n(u32, u32, Ptr, u32, u32, u32)
    ))
    .inputs(&[Input::Of(&[0, 1, 3])])
    .tree()
    .setup(|e, c| {
        idv_container_world(e);
        let value = idv_cvec(e, &[0x3f80_0000, 0x4000_0000, 0, 0, 0], 2);
        let destination = if c.word(0) == 0 {
            0
        } else {
            block(e, 0x48, &[])
        };
        vec![destination, c.word(0), value, 0x4000, 0, 0]
    })
    .run()
    .assert_same();
}

// ---- run_00b32410: the checked-iterator std::vector code ----

/// The callees of the vector code outside the family, doubled as the translation's own unit
/// tests double them: the allocators, `memmove_s`, the iterator helpers, the proxy helpers, the
/// 32-bit element vector's buy/tidy/copy and the throws.
fn vector_world(e: &mut Engine) {
    world(e);
    e.register(0x0040_1000, |e, a| ret(e.mem.alloc(a[0].max(4))));
    e.register(0x0040_1030, |e, a| {
        if a[0] != 0 {
            e.mem.free(a[0]);
        }
        Ret::default()
    });
    e.register(0x00ec_7ce3, |e, a| {
        let bytes = e.mem.bytes(a[2], a[3]);
        e.mem.write(a[0], &bytes);
        Ret::default()
    });
    e.register(0x0044_d670, |e, a| ret(e.mem.alloc(4 * a[0])));
    e.register(0x00b1_6830, |e, a| {
        let differ =
            e.mem.u32(a[0]) != e.mem.u32(a[1]) || e.mem.u32(a[0] + 4) != e.mem.u32(a[1] + 4);
        ret(u32::from(differ))
    });
    e.register(0x00b2_e330, |e, a| {
        let position = e.mem.u32(a[0] + 4).wrapping_add(a[1].wrapping_mul(4));
        e.mem.set_u32(a[0] + 4, position);
        ret(a[0])
    });
    e.register(0x00ac_1000, |e, a| {
        let position = e.mem.u32(a[0] + 4).wrapping_add(a[1].wrapping_mul(4));
        e.mem.set_u32(a[0] + 4, position);
        ret(a[0])
    });
    e.register(0x00b1_6070, |_, _| Ret::default());
    e.register(0x00ab_c320, |_, _| Ret::default());
    e.register(0x00b4_2e50, |e, a| {
        let bytes = e.mem.bytes(a[0], a[1].wrapping_sub(a[0]));
        e.mem.write(a[2], &bytes);
        ret(a[2].wrapping_add(bytes.len() as u32))
    });
    e.register(0x00b2_4960, |e, a| {
        let bytes = e.mem.bytes(a[1], a[3].wrapping_sub(a[1]));
        e.mem.write(a[4], &bytes);
        ret(a[4].wrapping_add(bytes.len() as u32))
    });
    e.register(0x00b1_7e90, |e, a| {
        for offset in [0x0c, 0x10, 0x14] {
            e.mem.set_u32(a[0] + offset, 0);
        }
        if a[1] == 0 {
            return ret(0);
        }
        let storage = e.mem.alloc(a[1] * 4);
        e.mem.set_u32(a[0] + 0x0c, storage);
        e.mem.set_u32(a[0] + 0x10, storage);
        e.mem.set_u32(a[0] + 0x14, storage + a[1] * 4);
        ret(1)
    });
    e.register(0x00b1_7f50, |e, a| {
        let first = e.mem.u32(a[0] + 0x0c);
        if first != 0 {
            e.mem.free(first);
        }
        for offset in [0x0c, 0x10, 0x14] {
            e.mem.set_u32(a[0] + offset, 0);
        }
        Ret::default()
    });
    e.register(0x00b1_77e0, |e, a| {
        let bytes = e.mem.bytes(a[0], a[1].wrapping_sub(a[0]));
        e.mem.write(a[2], &bytes);
        ret(a[2].wrapping_add(bytes.len() as u32))
    });
    e.register(0x00b2_0ba0, |e, a| {
        let proxy = e.mem.alloc(4);
        e.mem.set_u32(proxy, a[0]);
        e.mem.set_u32(a[0], proxy);
        ret(a[0])
    });
    e.register(0x00b1_f590, |e, a| {
        for offset in [0x0c, 0x10, 0x14] {
            e.mem.set_u32(a[0] + offset, 0);
        }
        if a[1] == 0 {
            return ret(0);
        }
        let storage = e.mem.alloc(a[1] * 0x18);
        e.mem.set_u32(a[0] + 0x0c, storage);
        e.mem.set_u32(a[0] + 0x10, storage);
        e.mem.set_u32(a[0] + 0x14, storage + a[1] * 0x18);
        ret(1)
    });
    e.register(0x00b2_3aa0, |e, a| ret(e.mem.alloc(a[0].max(1) * 0x18)));
    e.register(0x00b1_6890, |e, a| {
        let position = e.mem.u32(a[0] + 4).wrapping_add(a[1].wrapping_mul(0x18));
        e.mem.set_u32(a[0] + 4, position);
        ret(a[0])
    });
    e.register(0x00b0_fb80, |_, _| Ret::default());
    e.register(0x00ec_78f1, |_, a| ret(a[0]));
    e.register(0x00ec_7894, |_, a| -> Ret { panic!("thrown {:#x}", a[1]) });
}

/// A `std::vector` object with a proxy and `values` (elements of `size` bytes), room for
/// `spare` more elements; no storage at all for an empty, spare-less one.
fn checked_vector(e: &mut Engine, values: &[u32], size: u32, spare: u32) -> u32 {
    let vector = block(e, 0x18, &[]);
    let proxy = e.mem.alloc(4);
    e.mem.set_u32(proxy, vector);
    e.mem.set_u32(vector, proxy);
    let count = values.len() as u32;
    if count + spare > 0 {
        let storage = e.mem.alloc((count + spare) * size);
        for (i, value) in values.iter().enumerate() {
            let at = storage + size * i as u32;
            if size == 2 {
                e.mem.set_u16(at, *value as u16);
            } else {
                e.mem.set_u32(at, *value);
            }
        }
        e.mem.set_u32(vector + 0x0c, storage);
        e.mem.set_u32(vector + 0x10, storage + count * size);
        e.mem
            .set_u32(vector + 0x14, storage + (count + spare) * size);
    }
    vector
}

/// A block holding one 16-bit value.
fn checked_value16(e: &mut Engine, value: u16) -> u32 {
    let at = e.mem.alloc(4);
    e.mem.set_u16(at, value);
    at
}

/// A block holding one 32-bit value.
fn checked_value32(e: &mut Engine, value: u32) -> u32 {
    let at = e.mem.alloc(4);
    e.mem.set_u32(at, value);
    at
}

/// One assignment case (`which`), for a vector of `size`-byte elements.
fn assignment_case(e: &mut Engine, which: u32, size: u32) -> Vec<u32> {
    match which {
        0 => {
            let a = checked_vector(e, &[1, 2], size, 0);
            vec![a, a]
        }
        1 => {
            let a = checked_vector(e, &[1, 2], size, 0);
            let empty = checked_vector(e, &[], size, 0);
            vec![a, empty]
        }
        2 => {
            let a = checked_vector(e, &[1], size, 0);
            let long = checked_vector(e, &[7, 8, 9], size, 0);
            vec![a, long]
        }
        3 => {
            // Exactly the room the source needs: the elements are copied over and the rest
            // constructed after them, without a new buffer.
            let a = checked_vector(e, &[1], size, 2);
            let long = checked_vector(e, &[7, 8, 9], size, 0);
            vec![a, long]
        }
        _ => {
            let a = checked_vector(e, &[1, 2, 3], size, 0);
            let short = checked_vector(e, &[5], size, 0);
            vec![a, short]
        }
    }
}

#[test]
fn run_b32410_short_push_back() {
    Diff::new(entry!(0x00b3_2410, run_b32410::fn_00b32410(Ptr, u32)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            vector_world(e);
            let spare = if c.word(0) != 0 { 1 } else { 0 };
            let vector = checked_vector(e, &[1, 2], 2, spare);
            let value = checked_value16(e, 7);
            vec![vector, value]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_clear() {
    Diff::new(entry!(0x00b3_2540, run_b32410::fn_00b32540(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            vector_world(e);
            let values: &[u32] = if c.word(0) != 0 { &[1, 2, 3] } else { &[] };
            vec![checked_vector(e, values, 2, 0)]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_word_constructor() {
    Diff::new(entry!(0x00b3_2600, run_b32410::fn_00b32600(Ptr, u32, u32)))
        .tree()
        .inputs(&[Input::Of(&[0, 3])])
        .setup(|e, c| {
            vector_world(e);
            let vector = checked_vector(e, &[], 4, 0);
            let value = checked_value32(e, 0x55);
            vec![vector, c.word(0), value]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_word_insert_one() {
    Diff::new(entry!(
        0x00b3_3240,
        run_b32410::fn_00b33240(Ptr, Ptr, u32, u32, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        vector_world(e);
        let out = block(e, 8, &[]);
        if c.word(0) != 0 {
            let vector = checked_vector(e, &[1, 2, 3], 4, 1);
            let proxy = e.mem.u32(vector);
            let first = e.mem.u32(vector + 0x0c);
            vec![vector, out, proxy, first + 4, 0xabcd]
        } else {
            let vector = checked_vector(e, &[], 4, 0);
            let proxy = e.mem.u32(vector);
            vec![vector, out, proxy, 0, 1]
        }
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_destructor() {
    Diff::new(entry!(0x00b3_3370, run_b32410::fn_00b33370(Ptr)))
        .tree()
        .setup(|e, _| {
            vector_world(e);
            vec![checked_vector(e, &[1, 2], 4, 0)]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_word_resize() {
    Diff::new(entry!(0x00b3_33e0, run_b32410::fn_00b333e0(Ptr, u32, u32)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            vector_world(e);
            if c.word(0) != 0 {
                vec![checked_vector(e, &[1, 2], 4, 0), 5, 0x77]
            } else {
                vec![checked_vector(e, &[1, 2, 3, 4], 4, 0), 2, 0x77]
            }
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_word_erase() {
    Diff::new(entry!(
        0x00b3_35c0,
        run_b32410::fn_00b335c0(Ptr, Ptr, u32, u32, u32, u32) -> Ptr
    ))
    .tree()
    .setup(|e, _| {
        vector_world(e);
        let vector = checked_vector(e, &[1, 2, 3, 4], 4, 0);
        let proxy = e.mem.u32(vector);
        let first = e.mem.u32(vector + 0x0c);
        let out = block(e, 8, &[]);
        vec![vector, out, proxy, first + 4, proxy, first + 12]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_default_constructor() {
    Diff::new(entry!(0x00b3_36a0, run_b32410::fn_00b336a0(Ptr) -> Ptr))
        .tree()
        .setup(|e, _| {
            vector_world(e);
            vec![block(e, 0x18, &[])]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_destructor() {
    Diff::new(entry!(0x00b3_3780, run_b32410::fn_00b33780(Ptr)))
        .tree()
        .setup(|e, _| {
            vector_world(e);
            vec![checked_vector(e, &[1, 2], 2, 0)]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_resize() {
    Diff::new(entry!(0x00b3_37f0, run_b32410::fn_00b337f0(Ptr, u32, u32)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            vector_world(e);
            if c.word(0) != 0 {
                vec![checked_vector(e, &[1, 2], 2, 0), 4, 7]
            } else {
                vec![checked_vector(e, &[1, 2, 3, 4], 2, 0), 2, 7]
            }
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_insert_one() {
    Diff::new(entry!(
        0x00b3_39d0,
        run_b32410::fn_00b339d0(Ptr, Ptr, u32, u32, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        vector_world(e);
        let out = block(e, 8, &[]);
        if c.word(0) != 0 {
            let vector = checked_vector(e, &[1, 3], 2, 1);
            let proxy = e.mem.u32(vector);
            let first = e.mem.u32(vector + 0x0c);
            let value = checked_value16(e, 2);
            vec![vector, out, proxy, first + 2, value]
        } else {
            let vector = checked_vector(e, &[], 2, 0);
            let proxy = e.mem.u32(vector);
            let value = checked_value16(e, 2);
            vec![vector, out, proxy, 0, value]
        }
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_erase() {
    Diff::new(entry!(
        0x00b3_3af0,
        run_b32410::fn_00b33af0(Ptr, Ptr, u32, u32, u32, u32) -> Ptr
    ))
    .tree()
    .setup(|e, _| {
        vector_world(e);
        let vector = checked_vector(e, &[1, 2, 3, 4], 2, 0);
        let proxy = e.mem.u32(vector);
        let first = e.mem.u32(vector + 0x0c);
        let out = block(e, 8, &[]);
        vec![vector, out, proxy, first + 2, proxy, first + 6]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_buy() {
    Diff::new(entry!(0x00b3_4cd0, run_b32410::fn_00b34cd0(Ptr, u32) -> bool))
        .tree()
        .inputs(&[Input::Of(&[0, 3, 0x8000_0000])])
        .setup(|e, c| {
            vector_world(e);
            vec![block(e, 0x18, &[]), c.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_tidy() {
    Diff::new(entry!(0x00b3_4d90, run_b32410::fn_00b34d90(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            vector_world(e);
            let values: &[u32] = if c.word(0) != 0 { &[1, 2] } else { &[] };
            vec![checked_vector(e, values, 2, 1)]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_insert_n() {
    Diff::new(entry!(
        0x00b3_4e10,
        run_b32410::fn_00b34e10(Ptr, u32, u32, u32, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        vector_world(e);
        let value = checked_value16(e, 5);
        match c.word(0) {
            0 => {
                let vector = checked_vector(e, &[1, 2], 2, 0);
                let proxy = e.mem.u32(vector);
                let first = e.mem.u32(vector + 0x0c);
                vec![vector, proxy, first + 2, 2, value]
            }
            1 => {
                let vector = checked_vector(e, &[1, 2], 2, 3);
                let proxy = e.mem.u32(vector);
                let first = e.mem.u32(vector + 0x0c);
                vec![vector, proxy, first + 2, 3, value]
            }
            2 => {
                let vector = checked_vector(e, &[1, 2, 3], 2, 2);
                let proxy = e.mem.u32(vector);
                let first = e.mem.u32(vector + 0x0c);
                vec![vector, proxy, first + 2, 1, value]
            }
            3 => {
                let vector = checked_vector(e, &[1, 2], 2, 0);
                let proxy = e.mem.u32(vector);
                let first = e.mem.u32(vector + 0x0c);
                vec![vector, proxy, first + 2, 0, value]
            }
            _ => {
                let vector = checked_vector(e, &[1, 2], 2, 0);
                let proxy = e.mem.u32(vector);
                let first = e.mem.u32(vector + 0x0c);
                vec![vector, proxy, first, 0x7fff_ffff, value]
            }
        }
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_fill_construction() {
    Diff::new(entry!(
        0x00b3_5580,
        run_b32410::fn_00b35580(Ptr, u32, u32, u32) -> u32
    ))
    .tree()
    .setup(|e, _| {
        vector_world(e);
        let vector = checked_vector(e, &[], 2, 0);
        let destination = e.mem.alloc(8);
        let value = checked_value16(e, 5);
        vec![vector, destination, 3, value]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_copy_constructor() {
    Diff::new(entry!(
        0x00b3_55d0,
        run_b32410::fn_00b355d0(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .setup(|e, _| {
        vector_world(e);
        let source = checked_vector(e, &[4, 5, 6], 4, 0);
        let this = block(e, 0x18, &[]);
        vec![this, source]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_copy_constructor() {
    Diff::new(entry!(
        0x00b3_57d0,
        run_b32410::fn_00b357d0(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .setup(|e, _| {
        vector_world(e);
        let source = checked_vector(e, &[4, 5, 6], 2, 0);
        let this = block(e, 0x18, &[]);
        vec![this, source]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_iterator_advance() {
    Diff::new(entry!(0x00b3_59d0, run_b32410::fn_00b359d0(Ptr, u32) -> Ptr))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            vector_world(e);
            let vector = checked_vector(e, &[1, 2, 3, 4], 2, 0);
            let proxy = e.mem.u32(vector);
            let first = e.mem.u32(vector + 0x0c);
            let iterator = block(e, 8, &[]);
            match c.word(0) {
                0 => {
                    // Exactly to the last pointer: the upper check allows equality.
                    e.mem.set_u32(iterator, proxy);
                    e.mem.set_u32(iterator + 4, first);
                    vec![iterator, 4]
                }
                1 => {
                    e.mem.set_u32(iterator, proxy);
                    e.mem.set_u32(iterator + 4, first);
                    vec![iterator, 5]
                }
                _ => {
                    // A null proxy: the code reads the container's fields through address 0.
                    e.map(0, 0x1000);
                    e.mem.set_u32(iterator, 0);
                    e.mem.set_u32(iterator + 4, first);
                    vec![iterator, 1]
                }
            }
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_copy() {
    Diff::new(entry!(
        0x00b3_5c30,
        run_b32410::fn_00b35c30(u32, u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        vector_world(e);
        let source = block(e, 8, &[0x0002_0001, 0x0004_0003]);
        let destination = e.mem.alloc(8);
        match c.word(0) {
            0 => vec![source, source + 6, destination],
            1 => vec![source, source, destination],
            _ => vec![source + 6, source, destination],
        }
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_fill_wrapper() {
    Diff::new(entry!(
        0x00b3_5ca0,
        run_b32410::fn_00b35ca0(u32, u32, u32, u32)
    ))
    .tree()
    .setup(|e, _| {
        vector_world(e);
        let destination = e.mem.alloc(16);
        let value = checked_value32(e, 0xfeed);
        vec![destination, 3, value, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_backward_copy() {
    Diff::new(entry!(
        0x00b3_5e60,
        run_b32410::fn_00b35e60(u32, u32, u32) -> u32
    ))
    .tree()
    .setup(|e, _| {
        vector_world(e);
        let block = e.mem.alloc(16);
        for i in 0..4 {
            e.mem.set_u16(block + 2 * i, i as u16 + 1);
        }
        vec![block, block + 6, block + 8]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_allocator() {
    Diff::new(entry!(0x00b3_5f00, run_b32410::fn_00b35f00(u32, u32) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 4])])
        .setup(|e, c| {
            vector_world(e);
            vec![c.word(0), 0]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_checked_short_copy() {
    Diff::new(entry!(
        0x00b3_62c0,
        run_b32410::fn_00b362c0(u32, u32, u32, u32, u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        vector_world(e);
        let source = block(e, 8, &[0x0002_0009, 0x0004_0008]);
        let destination = e.mem.alloc(8);
        let last = if c.word(0) != 0 { source + 4 } else { source };
        vec![0, source, 0, last, destination, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_assignment() {
    Diff::new(entry!(
        0x00b3_6330,
        run_b32410::fn_00b36330(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        vector_world(e);
        assignment_case(e, c.word(0), 4)
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_assignment() {
    Diff::new(entry!(
        0x00b3_6600,
        run_b32410::fn_00b36600(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        vector_world(e);
        assignment_case(e, c.word(0), 2)
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_fill() {
    Diff::new(entry!(0x00b3_6b10, run_b32410::fn_00b36b10(u32, u32, u32)))
        .tree()
        .setup(|e, _| {
            vector_world(e);
            let destination = e.mem.alloc(16);
            let value = checked_value32(e, 0x1234_5678);
            vec![destination, 3, value]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_fill() {
    Diff::new(entry!(0x00b3_6b80, run_b32410::fn_00b36b80(u32, u32, u32)))
        .tree()
        .setup(|e, _| {
            vector_world(e);
            let destination = e.mem.alloc(8);
            let value = checked_value16(e, 0x1234);
            vec![destination, 3, value]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_unchecked_copy() {
    Diff::new(entry!(
        0x00b3_6ef0,
        run_b32410::fn_00b36ef0(u32, u32, u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        vector_world(e);
        let source = block(e, 8, &[0x0002_0003, 0x0004_0005]);
        let destination = e.mem.alloc(8);
        let last = if c.word(0) != 0 { source + 2 } else { source };
        vec![source, last, destination, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_swap() {
    Diff::new(entry!(0x00b3_6f60, run_b32410::fn_00b36f60(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            vector_world(e);
            let a = checked_vector(e, &[1, 2], 4, 0);
            if c.word(0) != 0 {
                let b = checked_vector(e, &[3, 4, 5], 4, 1);
                vec![a, b]
            } else {
                vec![a, a]
            }
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_swap() {
    Diff::new(entry!(0x00b3_7190, run_b32410::fn_00b37190(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            vector_world(e);
            let a = checked_vector(e, &[1, 2], 2, 0);
            if c.word(0) != 0 {
                let b = checked_vector(e, &[3, 4, 5], 2, 1);
                vec![a, b]
            } else {
                vec![a, a]
            }
        })
        .run()
        .assert_same();
}

/// A vector of vectors at a fresh block: `rows` element vectors (each `values` of `size`-byte
/// elements) live in the storage, with room for `spare` more; each row's proxy names its slot.
fn rows_vector(e: &mut Engine, rows: &[&[u32]], size: u32, spare: u32) -> u32 {
    let vector = block(e, 0x18, &[]);
    let proxy = e.mem.alloc(4);
    e.mem.set_u32(proxy, vector);
    e.mem.set_u32(vector, proxy);
    let count = rows.len() as u32;
    if count + spare > 0 {
        let storage = e.mem.alloc((count + spare) * 0x18);
        for (i, values) in rows.iter().enumerate() {
            let slot = storage + 0x18 * i as u32;
            let row_proxy = e.mem.alloc(4);
            e.mem.set_u32(row_proxy, slot);
            e.mem.set_u32(slot, row_proxy);
            if !values.is_empty() {
                let data = e.mem.alloc(values.len() as u32 * size);
                for (j, value) in values.iter().enumerate() {
                    let at = data + size * j as u32;
                    if size == 2 {
                        e.mem.set_u16(at, *value as u16);
                    } else {
                        e.mem.set_u32(at, *value);
                    }
                }
                e.mem.set_u32(slot + 0x0c, data);
                e.mem
                    .set_u32(slot + 0x10, data + values.len() as u32 * size);
                e.mem
                    .set_u32(slot + 0x14, data + values.len() as u32 * size);
            }
        }
        e.mem.set_u32(vector + 0x0c, storage);
        e.mem.set_u32(vector + 0x10, storage + count * 0x18);
        e.mem
            .set_u32(vector + 0x14, storage + (count + spare) * 0x18);
    }
    vector
}

/// The storage of the vector of vectors at `vector`.
fn rows_storage(e: &Engine, vector: u32) -> u32 {
    e.mem.u32(vector + 0x0c)
}

#[test]
fn run_b32410_proxy_constructor() {
    Diff::new(entry!(0x00b3_26e0, run_b32410::fn_00b326e0(Ptr, u32) -> Ptr))
        .tree()
        .setup(|e, _| {
            vector_world(e);
            vec![block(e, 0x18, &[]), 0]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_vectors_constructor() {
    Diff::new(entry!(0x00b3_2780, run_b32410::fn_00b32780(Ptr, u32, u32)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            vector_world(e);
            let value = checked_vector(e, &[3, 4], 2, 0);
            vec![block(e, 0x18, &[]), c.word(0), value]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_vectors_resize() {
    Diff::new(entry!(
        0x00b3_2880,
        run_b32410::resize_short_vectors(Ptr, u32, u32, u32, u32, u32, u32, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        vector_world(e);
        let (values, new_size, spare): (&[u32], u32, u32) = match c.word(0) {
            0 => (&[1, 2], 3, 0),
            1 => (&[1, 2, 3], 1, 0),
            2 => (&[1, 2], 2, 0),
            _ => (&[1], 2, 1),
        };
        let rows = rows_vector(e, &[values], 2, spare);
        let value = checked_vector(e, &[7], 2, 0);
        let mut words = vec![rows, new_size];
        for offset in [0u32, 4, 8, 12, 16, 20] {
            words.push(e.mem.u32(value + offset));
        }
        words
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_vectors_erase() {
    Diff::new(entry!(
        0x00b3_2ad0,
        run_b32410::fn_00b32ad0(Ptr, Ptr, u32, u32, u32, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        vector_world(e);
        let rows = rows_vector(e, &[&[1, 2], &[3], &[4, 5]], 2, 0);
        let storage = rows_storage(e, rows);
        let proxy = e.mem.u32(rows);
        let out = block(e, 8, &[]);
        let first = if c.word(0) != 0 {
            storage
        } else {
            storage + 0x18
        };
        let last = if c.word(0) != 0 {
            storage + 0x30
        } else {
            storage + 0x18
        };
        vec![rows, out, proxy, first, proxy, last]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_vectors_destroy() {
    Diff::new(entry!(0x00b3_2bb0, run_b32410::fn_00b32bb0(Ptr, u32, u32)))
        .tree()
        .setup(|e, _| {
            vector_world(e);
            let rows = rows_vector(e, &[&[1, 2], &[3]], 2, 0);
            let storage = rows_storage(e, rows);
            vec![rows, storage, storage + 0x30]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_vectors_tidy() {
    Diff::new(entry!(0x00b3_2c60, run_b32410::fn_00b32c60(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            vector_world(e);
            if c.word(0) != 0 {
                vec![rows_vector(e, &[&[1, 2], &[3]], 2, 1)]
            } else {
                vec![rows_vector(e, &[], 2, 0)]
            }
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_word_vectors_constructor() {
    Diff::new(entry!(0x00b3_2ce0, run_b32410::fn_00b32ce0(Ptr, u32, u32)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            vector_world(e);
            let value = checked_vector(e, &[3, 4], 4, 0);
            vec![block(e, 0x18, &[]), c.word(0), value]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_word_vectors_resize() {
    Diff::new(entry!(
        0x00b3_2de0,
        run_b32410::resize_word_vectors(Ptr, u32, u32, u32, u32, u32, u32, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        vector_world(e);
        let (values, new_size, spare): (&[u32], u32, u32) = match c.word(0) {
            0 => (&[1, 2], 3, 0),
            1 => (&[1, 2, 3], 1, 0),
            2 => (&[1, 2], 2, 0),
            _ => (&[1], 2, 1),
        };
        let rows = rows_vector(e, &[values], 4, spare);
        let value = checked_vector(e, &[7], 4, 0);
        let mut words = vec![rows, new_size];
        for offset in [0u32, 4, 8, 12, 16, 20] {
            words.push(e.mem.u32(value + offset));
        }
        words
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_vectors_erase() {
    Diff::new(entry!(
        0x00b3_3030,
        run_b32410::fn_00b33030(Ptr, Ptr, u32, u32, u32, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        vector_world(e);
        let rows = rows_vector(e, &[&[1, 2], &[3], &[4, 5]], 4, 0);
        let storage = rows_storage(e, rows);
        let proxy = e.mem.u32(rows);
        let out = block(e, 8, &[]);
        let first = if c.word(0) != 0 {
            storage
        } else {
            storage + 0x18
        };
        let last = if c.word(0) != 0 {
            storage + 0x30
        } else {
            storage + 0x18
        };
        vec![rows, out, proxy, first, proxy, last]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_vectors_destroy() {
    Diff::new(entry!(0x00b3_3110, run_b32410::fn_00b33110(Ptr, u32, u32)))
        .tree()
        .setup(|e, _| {
            vector_world(e);
            let rows = rows_vector(e, &[&[1, 2], &[3]], 4, 0);
            let storage = rows_storage(e, rows);
            vec![rows, storage, storage + 0x30]
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_word_vectors_tidy() {
    Diff::new(entry!(0x00b3_31c0, run_b32410::fn_00b331c0(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            vector_world(e);
            if c.word(0) != 0 {
                vec![rows_vector(e, &[&[1, 2], &[3]], 4, 1)]
            } else {
                vec![rows_vector(e, &[], 4, 0)]
            }
        })
        .run()
        .assert_same();
}

#[test]
fn run_b32410_short_vectors_insert() {
    Diff::new(entry!(
        0x00b3_3bd0,
        run_b32410::fn_00b33bd0(Ptr, u32, u32, u32, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        vector_world(e);
        let value = checked_vector(e, &[9, 8], 2, 0);
        let (rows, spare, count): (Vec<&[u32]>, u32, u32) = match c.word(0) {
            0 => (vec![&[1], &[2]], 0, 0),
            1 => (vec![&[1], &[2]], 0, 1),
            2 => (vec![&[1], &[2]], 2, 2),
            _ => (vec![&[1], &[2]], 2, 1),
        };
        let rows = rows_vector(e, &rows, 2, spare);
        let storage = rows_storage(e, rows);
        let proxy = e.mem.u32(rows);
        let position = if c.word(0) >= 2 {
            storage + 0x18
        } else {
            storage
        };
        vec![rows, proxy, position, count, value]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_vectors_insert() {
    Diff::new(entry!(
        0x00b3_4450,
        run_b32410::fn_00b34450(Ptr, u32, u32, u32, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        vector_world(e);
        let value = checked_vector(e, &[9, 8], 4, 0);
        let (rows, spare, count): (Vec<&[u32]>, u32, u32) = match c.word(0) {
            0 => (vec![&[1], &[2]], 0, 0),
            1 => (vec![&[1], &[2]], 0, 1),
            2 => (vec![&[1], &[2]], 2, 2),
            _ => (vec![&[1], &[2]], 2, 1),
        };
        let rows = rows_vector(e, &rows, 4, spare);
        let storage = rows_storage(e, rows);
        let proxy = e.mem.u32(rows);
        let position = if c.word(0) >= 2 {
            storage + 0x18
        } else {
            storage
        };
        vec![rows, proxy, position, count, value]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_vectors_assign() {
    Diff::new(entry!(
        0x00b3_5a90,
        run_b32410::fn_00b35a90(u32, u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        vector_world(e);
        let (source, dest): (Vec<&[u32]>, Vec<&[u32]>) = match c.word(0) {
            0 => (vec![&[1, 2], &[3]], vec![&[4], &[5]]),
            1 => (vec![], vec![&[4], &[5]]),
            _ => (vec![&[1], &[2], &[3]], vec![&[4]]),
        };
        let source = rows_vector(e, &source, 2, 0);
        let dest = rows_vector(e, &dest, 2, 3);
        let first = rows_storage(e, source);
        let last = first + 0x18 * source_count(source, e);
        vec![first, last, rows_storage(e, dest)]
    })
    .run()
    .assert_same();
}

/// The number of rows of a vector of vectors.
fn source_count(vector: u32, e: &Engine) -> u32 {
    (e.mem.u32(vector + 0x10) - e.mem.u32(vector + 0x0c)) / 0x18
}

#[test]
fn run_b32410_word_vectors_assign() {
    Diff::new(entry!(
        0x00b3_5b60,
        run_b32410::fn_00b35b60(u32, u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        vector_world(e);
        let (source, dest): (Vec<&[u32]>, Vec<&[u32]>) = match c.word(0) {
            0 => (vec![&[1, 2], &[3]], vec![&[4], &[5]]),
            1 => (vec![], vec![&[4], &[5]]),
            _ => (vec![&[1], &[2], &[3]], vec![&[4]]),
        };
        let source = rows_vector(e, &source, 4, 0);
        let dest = rows_vector(e, &dest, 4, 3);
        let first = rows_storage(e, source);
        let last = first + 0x18 * source_count(source, e);
        vec![first, last, rows_storage(e, dest)]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_vectors_backward() {
    Diff::new(entry!(
        0x00b3_5ce0,
        run_b32410::fn_00b35ce0(u32, u32, u32) -> u32
    ))
    .tree()
    .setup(|e, _| {
        vector_world(e);
        let source = rows_vector(e, &[&[1, 2], &[3]], 2, 0);
        let dest = rows_vector(e, &[&[4], &[5], &[6]], 2, 0);
        let first = rows_storage(e, source);
        let dest_end = rows_storage(e, dest) + 0x30;
        vec![first, first + 0x30, dest_end]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_vectors_backward() {
    Diff::new(entry!(
        0x00b3_5da0,
        run_b32410::fn_00b35da0(u32, u32, u32) -> u32
    ))
    .tree()
    .setup(|e, _| {
        vector_world(e);
        let source = rows_vector(e, &[&[1, 2], &[3]], 4, 0);
        let dest = rows_vector(e, &[&[4], &[5], &[6]], 4, 0);
        let first = rows_storage(e, source);
        let dest_end = rows_storage(e, dest) + 0x30;
        vec![first, first + 0x30, dest_end]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_vectors_assign_second() {
    Diff::new(entry!(
        0x00b3_5f60,
        run_b32410::fn_00b35f60(u32, u32, u32, u32, u32, u32) -> u32
    ))
    .tree()
    .setup(|e, _| {
        vector_world(e);
        let source = rows_vector(e, &[&[1, 2], &[3]], 2, 0);
        let dest = rows_vector(e, &[&[4], &[5]], 2, 0);
        let first = rows_storage(e, source);
        vec![first, first + 0x30, rows_storage(e, dest), 0, 0, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_vectors_assign_second() {
    Diff::new(entry!(
        0x00b3_6000,
        run_b32410::fn_00b36000(u32, u32, u32, u32, u32, u32) -> u32
    ))
    .tree()
    .setup(|e, _| {
        vector_world(e);
        let source = rows_vector(e, &[&[1, 2], &[3]], 4, 0);
        let dest = rows_vector(e, &[&[4], &[5]], 4, 0);
        let first = rows_storage(e, source);
        vec![first, first + 0x30, rows_storage(e, dest), 0, 0, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_vectors_fill_construct() {
    Diff::new(entry!(
        0x00b3_60a0,
        run_b32410::fn_00b360a0(u32, u32, u32, u32, u32, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        vector_world(e);
        let value = checked_vector(e, &[3, 4], 2, 0);
        let count = c.word(0);
        let dest = block(e, 0x18 * count.max(1), &[]);
        vec![dest, count, value, 0, 0, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_vectors_fill_construct() {
    Diff::new(entry!(
        0x00b3_61b0,
        run_b32410::fn_00b361b0(u32, u32, u32, u32, u32, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        vector_world(e);
        let value = checked_vector(e, &[3, 4], 4, 0);
        let count = c.word(0);
        let dest = block(e, 0x18 * count.max(1), &[]);
        vec![dest, count, value, 0, 0, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_vectors_uninit_copy() {
    Diff::new(entry!(
        0x00b3_68d0,
        run_b32410::fn_00b368d0(u32, u32, u32, u32, u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        vector_world(e);
        let source = rows_vector(e, &[&[1, 2], &[3]], 2, 0);
        let first = rows_storage(e, source);
        let last = if c.word(0) != 0 { first + 0x30 } else { first };
        let dest = block(e, 0x30, &[]);
        vec![first, last, dest, 0, 0, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_vectors_uninit_copy() {
    Diff::new(entry!(
        0x00b3_69f0,
        run_b32410::fn_00b369f0(u32, u32, u32, u32, u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        vector_world(e);
        let source = rows_vector(e, &[&[1, 2], &[3]], 4, 0);
        let first = rows_storage(e, source);
        let last = if c.word(0) != 0 { first + 0x30 } else { first };
        let dest = block(e, 0x30, &[]);
        vec![first, last, dest, 0, 0, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_short_vectors_move_construct() {
    Diff::new(entry!(
        0x00b3_6bf0,
        run_b32410::fn_00b36bf0(u32, u32, u32, u32, u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        vector_world(e);
        let source = rows_vector(e, &[&[1, 2], &[3]], 2, 0);
        let first = rows_storage(e, source);
        let last = if c.word(0) != 0 { first + 0x30 } else { first };
        let dest = block(e, 0x30, &[]);
        vec![first, last, dest, 0, 0, 0]
    })
    .run()
    .assert_same();
}

#[test]
fn run_b32410_word_vectors_move_construct() {
    Diff::new(entry!(
        0x00b3_6d70,
        run_b32410::fn_00b36d70(u32, u32, u32, u32, u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        vector_world(e);
        let source = rows_vector(e, &[&[1, 2], &[3]], 4, 0);
        let first = rows_storage(e, source);
        let last = if c.word(0) != 0 { first + 0x30 } else { first };
        let dest = block(e, 0x30, &[]);
        vec![first, last, dest, 0, 0, 0]
    })
    .run()
    .assert_same();
}

/// The wind engine's world: the exe's constants (`m_fTime`, the two leaf scales and the default
/// strength) and the mapped pages.
fn wind_world(e: &mut Engine) {
    world(e);
    e.mem.set_u32(0x0101_622c, 0x3f80_0000); // 1.0
    e.mem.set_u32(0x010a_5784, 0x3e80_0000); // 0.25
    e.mem.set_u32(0x010a_5788, 0x3f00_0000); // 0.5
    e.mem.set_u32(0x011f_8d80, 0x4000_0000); // 2.0
}

#[test]
fn wind_engine_constructor() {
    Diff::new(entry!(0x00b3_73c0, wind_engine::fn_00b373c0(Ptr) -> Ptr))
        .tree()
        .setup(|e, _| {
            wind_world(e);
            vec![block(e, 0x44, &[])]
        })
        .run()
        .assert_same();
}

#[test]
fn wind_engine_set_strength() {
    Diff::new(entry!(
        0x00b3_7470,
        wind_engine::fn_00b37470(Ptr, f32, f32, f32) -> f32
    ))
    .tree()
    .inputs(&[Input::F32, Input::F32, Input::F32])
    .max_cases(96)
    .float_sweep(24)
    .setup(|e, c| {
        wind_world(e);
        let this = block(e, 0x44, &[]);
        e.mem.set_f32(this + 0x18, 1.5);
        e.mem.set_f32(this + 0x1c, 0.75);
        vec![
            this,
            c.f32(0).to_bits(),
            c.f32(1).to_bits(),
            c.f32(2).to_bits(),
        ]
    })
    .run()
    .assert_same();
}

#[test]
fn wind_engine_set_from_info() {
    Diff::new(entry!(0x00b3_7510, wind_engine::fn_00b37510(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            wind_world(e);
            let this = block(e, 0x44, &[]);
            let info = block(e, 0x1c, &[]);
            let (first, second, strength): (u32, u32, u32) = match c.word(0) {
                0 => (0x3f80_0000, 0x4000_0000, 0x3f00_0000),
                1 => (0x0000_0000, 0xbf80_0000, 0x4040_0000),
                _ => (0x7fc0_0000, 0x3e80_0000, 0xc000_0000),
            };
            e.mem.set_u32(info, first);
            e.mem.set_u32(info + 4, second);
            e.mem.set_u32(info + 0x18, strength);
            vec![this, info]
        })
        .run()
        .assert_same();
}

/// A map object built by its translated constructor.
fn idv_new_map(e: &mut Engine) -> u32 {
    let map = block(e, 0x20, &[]);
    let comparator = block(e, 4, &[0]);
    e.call(0x00b3_b770, &args![map, comparator, 0u32]);
    map
}

/// A key and a mapped value as the insert functions take them.
fn idv_pair(e: &mut Engine, text: &[u8], value: u32) -> u32 {
    let pair = block(e, 0x20, &[]);
    idv_write_string(e, pair, text);
    e.mem.set_u32(pair + 0x1c, value);
    pair
}

/// `map[key]` through the translation: the address of the mapped pointer.
fn idv_map_index(e: &mut Engine, map: u32, text: &[u8]) -> u32 {
    let key = idv_string(e, text);
    let slot = e.call(0x00b3_9210, &args![map, key]).u32();
    e.mem.free(key);
    slot
}

/// The node whose key is `text`, or the head.
fn idv_map_find(e: &mut Engine, map: u32, text: &[u8]) -> u32 {
    let key = idv_string(e, text);
    let node = e.call(0x00b3_afe0, &args![map, key]).u32();
    e.mem.free(key);
    node
}

/// A map holding `keys`, built by the translation's `operator[]`.
fn idv_map_with(e: &mut Engine, keys: &[&[u8]]) -> u32 {
    let map = idv_new_map(e);
    for key in keys {
        idv_map_index(e, map, key);
    }
    map
}

/// The keys `k000`, `k001`, ... as bytes.
fn idv_key(i: u32) -> Vec<u8> {
    format!("k{i:03}").into_bytes()
}

/// The nodes of the tree in order, then the head.
fn idv_nodes_in_order(e: &Engine, map: u32) -> Vec<u32> {
    fn walk(e: &Engine, node: u32, head: u32, out: &mut Vec<u32>) {
        if node != head {
            walk(e, e.mem.u32(node), head, out);
            out.push(node);
            walk(e, e.mem.u32(node + 8), head, out);
        }
    }
    let head = e.mem.u32(map + 0x18);
    let mut out = Vec::new();
    walk(e, e.mem.u32(head + 4), head, &mut out);
    out.push(head);
    out
}

#[test]
fn idvspline_map_begin_and_iterator_new() {
    Diff::new(entry!(0x00b3_93b0, idvspline_map::map_begin(Ptr, Ptr) -> Ptr))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            idv_container_world(e);
            let map = if c.word(0) != 0 {
                idv_map_with(e, &[b"a", b"c", b"e"])
            } else {
                idv_new_map(e)
            };
            vec![map, block(e, 8, &[])]
        })
        .run()
        .assert_same();
    Diff::new(entry!(
        0x00b3_b050,
        idvspline_map::map_iterator_new(Ptr, u32, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_map_with(e, &[b"a"]);
        let container = if c.word(0) != 0 { map } else { 0 };
        vec![block(e, 8, &[0xdead_beef; 2]), 0x1234, container]
    })
    .expect_stops(|c| c.word(0) == 0)
    .run()
    .assert_same();
}

#[test]
fn idvspline_map_iterator_value_and_steps() {
    Diff::new(entry!(
        0x00b3_b090,
        idvspline_map::map_iterator_value(Ptr) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_map_with(e, &[b"a", b"b", b"c", b"d", b"e"]);
        let nodes = idv_nodes_in_order(e, map);
        let node = if c.word(0) < 4 {
            nodes[c.word(0) as usize]
        } else {
            nodes[nodes.len() - 1]
        };
        vec![block(e, 8, &[e.mem.u32(map), node])]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_b100,
        idvspline_map::map_iterator_increment(Ptr)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4, 5])])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_map_with(e, &[b"a", b"b", b"c", b"d", b"e"]);
        let nodes = idv_nodes_in_order(e, map);
        let node = if c.word(0) < 5 {
            nodes[c.word(0) as usize]
        } else {
            nodes[5]
        };
        vec![block(e, 8, &[e.mem.u32(map), node])]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_b440,
        idvspline_map::map_iterator_decrement(Ptr)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4, 5, 6])])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_map_with(e, &[b"a", b"b", b"c", b"d", b"e"]);
        let nodes = idv_nodes_in_order(e, map);
        let node = if c.word(0) < 5 {
            nodes[c.word(0) as usize]
        } else if c.word(0) == 5 {
            nodes[5]
        } else {
            nodes[0]
        };
        vec![block(e, 8, &[e.mem.u32(map), node])]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_map_lower_bound_and_rotations() {
    Diff::new(entry!(
        0x00b3_afe0,
        idvspline_map::map_lower_bound(Ptr, Ptr) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        idv_container_world(e);
        let map = if c.word(0) == 4 {
            idv_new_map(e)
        } else {
            let mut keys = Vec::new();
            for i in (0..20).step_by(2) {
                keys.push(idv_key(i));
            }
            let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
            idv_map_with(e, &refs)
        };
        let key: Vec<u8> = match c.word(0) {
            0 => idv_key(4),
            1 => idv_key(5),
            2 => idv_key(0),
            3 => b"zzz".to_vec(),
            _ => idv_key(7),
        };
        vec![map, idv_string(e, &key)]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_b1d0,
        idvspline_map::map_rotate_left(Ptr, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_map_with(e, &[b"a", b"b", b"c", b"d", b"e"]);
        let head = e.mem.u32(map + 0x18);
        let root = e.mem.u32(head + 4);
        let node = match c.word(0) {
            0 => root,
            1 => e.mem.u32(root),
            _ => e.mem.u32(root + 8),
        };
        vec![map, node]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_b280,
        idvspline_map::map_rotate_right(Ptr, u32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_map_with(e, &[b"a", b"b", b"c", b"d", b"e"]);
        let head = e.mem.u32(map + 0x18);
        let root = e.mem.u32(head + 4);
        let node = match c.word(0) {
            0 => root,
            1 => e.mem.u32(root),
            _ => e.mem.u32(root + 8),
        };
        vec![map, node]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_map_nodes_and_construction() {
    Diff::new(entry!(
        0x00b3_b330,
        idvspline_map::map_buy_node(Ptr, u32, u32, u32, Ptr, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_new_map(e);
        let pair = idv_pair(e, b"hello", 0xcafe);
        if c.word(0) != 0 {
            e.register(OPERATOR_NEW, |_, _| Ret::default());
        }
        vec![map, 1, 2, 3, pair, 0x1_0001]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_b540,
        idvspline_map::map_allocate_node(u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[1, 3, 0, 0x0555_5555])])
    .setup(|e, c| {
        idv_container_world(e);
        e.register(OPERATOR_NEW, |e, a| ret(e.mem.alloc(a[0].clamp(4, 0x1000))));
        vec![c.word(0), 0]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_b540,
        idvspline_map::map_allocate_node(u32, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[0x0555_5556])])
    .expect_stops(|_| true)
    .setup(|e, c| {
        idv_container_world(e);
        e.register(0x00ec_78f1, |_, a| ret(a[0]));
        vec![c.word(0), 0]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_b9d0,
        idvspline_map::map_allocate_head(Ptr, u32) -> u32
    ))
    .tree()
    .inputs(&[Input::Of(&[5])])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_new_map(e);
        vec![map, c.word(0)]
    })
    .run()
    .assert_same();
    Diff::new(entry!(0x00b3_b880, idvspline_map::map_buy_head(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            idv_container_world(e);
            let map = idv_new_map(e);
            if c.word(0) != 0 {
                e.register(OPERATOR_NEW, |_, _| Ret::default());
            }
            vec![map]
        })
        .expect_stops(|c| c.word(0) != 0)
        .run()
        .assert_same();
    Diff::new(entry!(0x00b3_b810, idvspline_map::map_init(Ptr)))
        .tree()
        .setup(|e, _| {
            idv_container_world(e);
            vec![block(e, 0x20, &[])]
        })
        .run()
        .assert_same();
    Diff::new(entry!(
        0x00b3_b9f0,
        idvspline_map::map_proxy_new(Ptr, u32, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        idv_container_world(e);
        if c.word(0) != 0 {
            e.register(PROXY_ALLOCATE, |_, _| Ret::default());
        }
        let map = block(e, 0x20, &[]);
        e.mem.set_u32(map, 0x1234);
        vec![map, 0, 0]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_b770,
        idvspline_map::map_construct(Ptr, Ptr, u32) -> Ptr
    ))
    .tree()
    .setup(|e, _| {
        idv_container_world(e);
        vec![block(e, 0x20, &[]), block(e, 4, &[7]), 0]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_map_insert_node() {
    Diff::new(entry!(
        0x00b3_ac00,
        idvspline_map::map_insert_node(Ptr, Ptr, u32, u32, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_new_map(e);
        let head = e.mem.u32(map + 0x18);
        let alloc = |e: &mut Engine| e.call(0x00b3_b540, &args![1u32, 0u32]).u32();
        let out = block(e, 8, &[]);
        let pair = idv_pair(e, b"new", 5);
        let (place, left) = match c.word(0) {
            0 => (head, 1),
            1 => {
                let root = alloc(e);
                e.mem.set_u32(root, head);
                e.mem.set_u32(root + 4, head);
                e.mem.set_u32(root + 8, head);
                e.mem.set_u8(root + 0x2c, 1);
                e.mem.set_u8(root + 0x2d, 0);
                e.mem.set_u32(head + 4, root);
                e.mem.set_u32(head, root);
                e.mem.set_u32(head + 8, root);
                (root, 1)
            }
            n => {
                let root = alloc(e);
                let left = alloc(e);
                let right = alloc(e);
                for node in [root, left, right] {
                    e.mem.set_u32(node, head);
                    e.mem.set_u32(node + 4, head);
                    e.mem.set_u32(node + 8, head);
                    e.mem.set_u8(node + 0x2c, 1);
                    e.mem.set_u8(node + 0x2d, 0);
                }
                e.mem.set_u32(head + 4, root);
                e.mem.set_u32(head, left);
                e.mem.set_u32(head + 8, right);
                e.mem.set_u32(root, left);
                e.mem.set_u32(root + 8, right);
                e.mem.set_u32(left + 4, root);
                e.mem.set_u32(right + 4, root);
                if n == 2 {
                    // Both children red: the uncle-red repair.
                    e.mem.set_u8(left + 0x2c, 0);
                    e.mem.set_u8(right + 0x2c, 0);
                    (left, 1)
                } else if n == 3 {
                    // The left child red, the right black: the rotations.
                    e.mem.set_u8(left + 0x2c, 0);
                    (left, 0)
                } else {
                    // The right child red, the left black: the mirror rotations.
                    e.mem.set_u8(right + 0x2c, 0);
                    (right, 0)
                }
            }
        };
        vec![map, out, left, place, pair]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_map_insert_unique_and_hint() {
    Diff::new(entry!(
        0x00b3_a9b0,
        idvspline_map::map_insert_unique(Ptr, Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_map_with(e, &[b"m", b"c", b"t", b"a", b"z"]);
        let key: &[u8] = match c.word(0) {
            0 => b"0",
            1 => b"m",
            2 => b"c",
            3 => b"zz",
            _ => b"e",
        };
        vec![map, block(e, 12, &[]), idv_pair(e, key, 3)]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_98c0,
        idvspline_map::map_insert_hint(Ptr, Ptr, u32, u32, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 1, 2, 3, 4, 5, 6]),
        Input::Of(&[0, 1, 2, 3, 4, 5, 6]),
    ])
    .max_cases(64)
    .setup(|e, c| {
        idv_container_world(e);
        let existing: Vec<u32> = (1..=6).map(|i| i * 20).collect();
        let keys: Vec<Vec<u8>> = existing.iter().map(|&k| idv_key(k)).collect();
        let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
        let map = idv_map_with(e, &refs);
        let nodes = idv_nodes_in_order(e, map);
        let hint = nodes[c.word(0) as usize];
        let new_keys = [5u32, 30, 50, 70, 90, 110, 130];
        let pair = idv_pair(e, &idv_key(new_keys[c.word(1) as usize]), 77);
        vec![map, block(e, 8, &[]), e.mem.u32(map), hint, pair]
    })
    .run()
    .assert_same();
}

#[test]
fn idvspline_map_index() {
    Diff::new(entry!(0x00b3_9210, idvspline_map::map_index(Ptr, Ptr) -> u32))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .setup(|e, c| {
            idv_container_world(e);
            let map = idv_map_with(e, &[b"a", b"c", b"e"]);
            let key: &[u8] = match c.word(0) {
                0 => b"a",
                1 => b"b",
                2 => b"e",
                _ => b"zz",
            };
            vec![map, idv_string(e, key)]
        })
        .run()
        .assert_same();
}

#[test]
fn idvspline_map_erase() {
    Diff::new(entry!(
        0x00b3_a050,
        idvspline_map::map_erase_subtree(Ptr, u32)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_new_map(e);
        for i in 0..7 {
            let key = idv_key(i);
            idv_map_index(e, map, &key);
        }
        let head = e.mem.u32(map + 0x18);
        let node = if c.word(0) != 0 {
            e.mem.u32(e.mem.u32(head + 4))
        } else {
            head
        };
        vec![map, node]
    })
    .run()
    .assert_same();
    Diff::new(entry!(0x00b3_9400, idvspline_map::map_clear(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            idv_container_world(e);
            let map = idv_new_map(e);
            if c.word(0) != 0 {
                for i in 0..9 {
                    let key = idv_key(i);
                    idv_map_index(e, map, &key);
                }
            }
            vec![map]
        })
        .run()
        .assert_same();
    Diff::new(entry!(
        0x00b3_bb90,
        idvspline_map::map_erase_range(Ptr, Ptr, u32, u32, u32, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_new_map(e);
        for i in 0..9 {
            let key = idv_key(i);
            idv_map_index(e, map, &key);
        }
        let proxy = e.mem.u32(map);
        let head = e.mem.u32(map + 0x18);
        let out = block(e, 8, &[]);
        match c.word(0) {
            0 => {
                let first = idv_map_find(e, map, &idv_key(2));
                let last = idv_map_find(e, map, &idv_key(5));
                vec![map, out, proxy, first, proxy, last]
            }
            1 => {
                let first = idv_map_find(e, map, &idv_key(4));
                vec![map, out, proxy, first, proxy, first]
            }
            2 => {
                let begin = e.mem.u32(head);
                vec![map, out, proxy, begin, proxy, head]
            }
            _ => {
                let begin = e.mem.u32(head);
                vec![map, out, 0, begin, 0, head]
            }
        }
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_bd80,
        idvspline_map::map_erase_one(Ptr, Ptr, u32, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9])])
    .setup(|e, c| {
        idv_container_world(e);
        let map = idv_new_map(e);
        for i in (0..10).map(|i| (i * 7 + 3) % 10) {
            let key = idv_key(i);
            idv_map_index(e, map, &key);
        }
        let victim = idv_map_find(e, map, &idv_key(c.word(0)));
        vec![map, block(e, 8, &[]), e.mem.u32(map), victim]
    })
    .run()
    .assert_same();
    Diff::new(entry!(
        0x00b3_bd80,
        idvspline_map::map_erase_one(Ptr, Ptr, u32, u32) -> Ptr
    ))
    .tree()
    .expect_stops(|_| true)
    .setup(|e, _| {
        idv_container_world(e);
        let map = idv_new_map(e);
        let head = e.mem.u32(map + 0x18);
        vec![map, block(e, 8, &[]), e.mem.u32(map), head]
    })
    .run()
    .assert_same();
    Diff::new(entry!(0x00b3_ba90, idvspline_map::map_tidy(Ptr)))
        .tree()
        .setup(|e, _| {
            idv_container_world(e);
            let map = idv_new_map(e);
            for i in 0..5 {
                let key = idv_key(i);
                idv_map_index(e, map, &key);
            }
            vec![map]
        })
        .run()
        .assert_same();
}

// ---- The frond engine's geometry building (frond_f) ----

/// `CFrondEngine`'s fields the geometry builders read.
const FROND_GEOMETRY: u32 = 0x00;
const FROND_LIGHTING: u32 = 0x04;
const FROND_BLADES: u32 = 0x3c;
const FROND_PROFILE: u32 = 0x40;
const FROND_PROFILE_SEGMENTS: u32 = 0x44;
const FROND_LOD_LEVELS: u32 = 0x68;
const FROND_MIN_LENGTH: u32 = 0x7c;
const FROND_MIN_CROSS: u32 = 0x80;
/// `SFrondGuide`'s fields.
const GUIDE_RADIUS: u32 = 0x1c;
const GUIDE_MAP_INDEX: u32 = 0x20;
const GUIDE_OFFSET_ANGLE: u32 = 0x24;
const GUIDE_VERTICES_PER_VERTEX: u32 = 0x34;
/// The exe's constants these functions read.
const FROND_BLADE_ANGLE: u32 = 0x0104_ed58;
const FROND_HALF_FLOAT: u32 = 0x0101_6248;
const FROND_MINIMUM_NORMAL: u32 = 0x010a_54ec;
const FROND_TEXTURE_SCALE: u32 = 0x010a_54e8;
const FROND_ANGLE_OFFSET: u32 = 0x011f_8c9c;
const FLIP_TEXTURE_FLAG: u32 = 0x011f_8b79;
/// The C runtime's `atan2`.
const FROND_ATAN2: u32 = 0x00ec_9760;

/// A frond engine block with the geometry and lighting engine at their offsets.
fn frond_building_engine(e: &mut Engine, geometry: u32, lighting: u32) -> u32 {
    let this = block(e, 0x84, &[]);
    e.mem.set_u32(this + FROND_GEOMETRY, geometry);
    e.mem.set_u32(this + FROND_LIGHTING, lighting);
    this
}

/// A guide at `at` whose vertex vector holds `vertices` of 0x38 bytes, with `spare` room.
fn frond_guide(e: &mut Engine, at: u32, vertices: &[&[u32]], spare: u32) -> u32 {
    vector(e, at, 0x38, vertices, spare);
    at
}

/// A guide vertex (14 words): position, transform rows, cross-section weight, wind group.
fn frond_vertex(position: [u32; 3], rows: [[u32; 3]; 3], weight: u32, group: u32) -> [u32; 14] {
    let mut w = [0u32; 14];
    w[..3].copy_from_slice(&position);
    for (r, row) in rows.iter().enumerate() {
        w[3 + 3 * r..6 + 3 * r].copy_from_slice(row);
    }
    w[12] = weight;
    w[13] = group;
    w
}

/// The identity transform's nine words.
const FROND_IDENTITY: [[u32; 3]; 3] = [[ONE, 0, 0], [0, ONE, 0], [0, 0, ONE]];

/// The constants and stand-ins the frond geometry builders share.
fn frond_geometry_world(e: &mut Engine) {
    world(e);
    e.mem.set_u64(FROND_BLADE_ANGLE, 180.0f64.to_bits());
    e.mem.set_u32(FROND_HALF_FLOAT, 0.5f32.to_bits());
    e.mem.set_u32(FROND_MINIMUM_NORMAL, 0.1f32.to_bits());
    e.mem.set_u32(FROND_TEXTURE_SCALE, 0.999f32.to_bits());
    e.mem.set_u32(FROND_ANGLE_OFFSET, 0.0f32.to_bits());
    e.mem.set_u8(FLIP_TEXTURE_FLAG, 0);
}

/// The `atan2` stand-in the profile builder reaches, and a real sample spline for its profile.
fn frond_profile_doubles(e: &mut Engine) -> u32 {
    e.register(FROND_ATAN2, |_, a| ret_f(dbl(a, 0).atan2(dbl(a, 2))));
    idv_world(e);
    e.mem.set_f32(R_TABLE, 0.25);
    idv_spline_with_samples(e, 500, 0x4000_0000, 0x4080_0000, 0x3f00_0000, |k| {
        k as f32 / 499.0
    })
}

#[test]
fn frond_f_blade_strips() {
    // No geometry; then one or two blades over a one- or three-vertex guide, at two offsets.
    Diff::new(entry!(
        0x00b1_aed0,
        frond_f::blade_strips(Ptr, u16, u32, Ptr)
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 1, 2]),
        Input::Of(&[1, 3]),
        Input::Of(&[0, 1]),
        Input::Of(&[7, 100]),
    ])
    .max_cases(8)
    .max_calls(1_000_000)
    .setup(|e, c| {
        world(e);
        let geometry = if c.word(0) == 0 {
            0
        } else {
            geometry(e, 0, 0, 0, 2)
        };
        let this = frond_building_engine(e, geometry, 0);
        e.mem
            .set_u32(this + FROND_BLADES, if c.word(0) == 2 { 2 } else { 1 });
        let at = block(e, 0x38, &[]);
        let elements: Vec<[u32; 14]> = (0..c.word(1)).map(|_| [0u32; 14]).collect();
        let refs: Vec<&[u32]> = elements.iter().map(|w| w.as_slice()).collect();
        frond_guide(e, at, &refs, c.word(1));
        vec![this, c.word(2), c.word(3), at]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_f_cross_section_strips() {
    // No geometry; one lod level and three, at levels 0 and 1; the guide has three vertices.
    Diff::new(entry!(
        0x00b1_b960,
        frond_f::cross_section_strips(Ptr, u32, u32, Ptr)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2]), Input::Of(&[0, 1])])
    .max_cases(6)
    .max_calls(1_000_000)
    .setup(|e, c| {
        world(e);
        let geometry = if c.word(0) == 0 {
            0
        } else {
            geometry(e, 0, 0, 0, 2)
        };
        let this = frond_building_engine(e, geometry, 0);
        e.mem
            .set_u32(this + FROND_LOD_LEVELS, if c.word(0) == 1 { 1 } else { 3 });
        e.mem.set_u32(this + FROND_MIN_LENGTH, 1);
        e.mem.set_u32(this + FROND_MIN_CROSS, 1);
        let at = block(e, 0x38, &[]);
        let elements: Vec<[u32; 14]> = (0..3).map(|_| [0u32; 14]).collect();
        let refs: Vec<&[u32]> = elements.iter().map(|w| w.as_slice()).collect();
        frond_guide(e, at, &refs, 3);
        e.mem.set_u32(at + GUIDE_VERTICES_PER_VERTEX, 5);
        vec![this, c.word(1), 100, at]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_f_upload_tex_coords() {
    // The coordinate vector holds 0, 3 or 9 floats (0, 1 or 3 vertices); flip off and on; two
    // texture indices. The eight floats include a signalling NaN, -0 and negatives.
    Diff::new(entry!(
        0x00b1_c6d0,
        frond_f::upload_tex_coords(Ptr, Ptr, u8, Ptr, u8)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 3, 9]), Input::Flag, Input::Of(&[0, 2])])
    .max_cases(12)
    .max_calls(1_000_000)
    .setup(|e, c| {
        world(e);
        e.mem.set_u8(FLIP_TEXTURE_FLAG, 0);
        let g = geometry(e, 0, 0, 0, 1);
        fill_vector(e, g + 0x88, 4, c.word(0), 0, float_word);
        let coords = block(
            e,
            8,
            &[ONE, 0x8000_0000, TWO, 0x7f80_0001, HALF, MINUS_ONE, 0, NAN],
        );
        vec![0, g, c.word(2), coords, c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_f_profile_points() {
    // One, two and three profile segments; the radius swept.
    Diff::new(entry!(
        0x00b1_be50,
        frond_f::profile_points(Ptr, Ptr, Ptr, Ptr)
    ))
    .tree()
    .inputs(&[Input::Of(&[1, 2, 3]), Input::F32Swept(0x3f80_0000)])
    .float_sweep(4)
    .max_cases(3)
    .max_calls(1_000_000)
    .setup(|e, c| {
        frond_geometry_world(e);
        let profile = frond_profile_doubles(e);
        e.mem.set_u32(FROND_ANGLE_OFFSET, 0.25f32.to_bits());
        let this = block(e, 0x84, &[]);
        e.mem.set_u32(this + FROND_PROFILE, profile);
        e.mem.set_u32(this + FROND_PROFILE_SEGMENTS, c.word(0));
        let guide = block(e, 0x38, &[]);
        e.mem.set_u32(guide + GUIDE_RADIUS, c.f32(1).to_bits());
        let points = block(e, 0x18, &[]);
        vector(e, points, 0x0c, &[], 16);
        let normals = block(e, 0x18, &[]);
        vector(e, normals, 0x0c, &[], 16);
        vec![this, guide, points, normals]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_f_blade_geometry() {
    // One or two blades, a guide of two or three vertices, weighting off and on.
    Diff::new(entry!(0x00b1_9ad0, frond_f::blade_geometry(Ptr, Ptr)))
        .tree()
        .family(&scene::SCENE)
        .inputs(&[
            Input::Of(&[1, 2]),
            Input::Of(&[2, 3]),
            Input::Flag,
            Input::Of(&[0, 3]),
        ])
        .max_cases(8)
        .max_calls(1_000_000)
        .setup(|e, c| {
            frond_geometry_world(e);
            let g = geometry(e, 0, c.word(2), 0, 1);
            let lighting = block(e, 4, &[]);
            let this = frond_building_engine(e, g, lighting);
            e.mem.set_u32(this + FROND_BLADES, c.word(0));
            let at = block(e, 0x38, &[]);
            let vertices: Vec<[u32; 14]> = (0..c.word(1))
                .map(|k| {
                    frond_vertex(
                        [0, 0, 0x4000_0000 + k],
                        FROND_IDENTITY,
                        0x3f00_0000 + k,
                        k + 1,
                    )
                })
                .collect();
            let refs: Vec<&[u32]> = vertices.iter().map(|w| w.as_slice()).collect();
            frond_guide(e, at, &refs, c.word(1));
            e.mem.set_u32(at + GUIDE_RADIUS, 0x3f80_0000);
            e.mem.set_u8(at + GUIDE_MAP_INDEX, c.word(3) as u8);
            e.mem.set_u32(at + GUIDE_OFFSET_ANGLE, 0x3e80_0000);
            vec![this, at]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_f_cross_section_geometry() {
    // A guide of two vertices, three profile segments, weighting off and on.
    Diff::new(entry!(
        0x00b1_b000,
        frond_f::cross_section_geometry(Ptr, Ptr)
    ))
    .tree()
    .family(&scene::SCENE)
    .inputs(&[Input::Flag, Input::Of(&[1, 3])])
    .max_calls(1_000_000)
    .setup(|e, c| {
        frond_geometry_world(e);
        let profile = frond_profile_doubles(e);
        let g = geometry(e, 0, c.word(0), 0, 1);
        let lighting = block(e, 4, &[]);
        let this = frond_building_engine(e, g, lighting);
        e.mem.set_u32(this + FROND_PROFILE, profile);
        e.mem.set_u32(this + FROND_PROFILE_SEGMENTS, 3);
        let at = block(e, 0x38, &[]);
        let vertices: Vec<[u32; 14]> = (0..2)
            .map(|k| {
                frond_vertex(
                    [0, 0, 0x4000_0000 + k],
                    FROND_IDENTITY,
                    0x3f00_0000 + k,
                    k + 1,
                )
            })
            .collect();
        let refs: Vec<&[u32]> = vertices.iter().map(|w| w.as_slice()).collect();
        frond_guide(e, at, &refs, 2);
        e.mem.set_u32(at + GUIDE_RADIUS, c.word(1));
        e.mem.set_u8(at + GUIDE_MAP_INDEX, 3);
        e.mem.set_u32(at + GUIDE_OFFSET_ANGLE, 0x3e80_0000);
        vec![this, at]
    })
    .run()
    .assert_same();
}

// ---- The frond engine's constructor, parser and orchestration (frond_d) ----

/// `CFrondEngine` fields the frond_d functions read or write but no earlier test names.
const FROND_TYPE: u32 = 0x38;
const FROND_LOD_VECTOR: u32 = 0x20;
const FROND_TEXTURE_VECTOR: u32 = 0x50;
const FROND_MAX_SURFACE: u32 = 0x6c;
const FROND_MIN_SURFACE: u32 = 0x70;
const FROND_FUZZINESS: u32 = 0x74;
const FROND_LARGE_RETENTION: u32 = 0x78;
const FROND_LARGE_RETENTION_DEFAULT: u32 = 0x0101_81bc;
const FROND_DEFAULT_PROFILE_TEXT: u32 = 0x010a_54f0;
const FROND_STRING_NPOS: u32 = 0x0101_73f0;
const FROND_VSPRINTF: u32 = 0x00ec_6cc4;
const FROND_STRING_FROM_C: u32 = 0x0044_a4c0;
const FROND_STRING_TIDY: u32 = 0x0044_a730;
const FROND_STRING_ASSIGN: u32 = 0x0044_a580;
const FROND_STRCPY: u32 = 0x00ec_6370;
const FROND_BASE_EXCEPTION_CONSTRUCT: u32 = 0x00ec_78e0;
const FROND_THROW: u32 = 0x00ec_7894;
const FROND_STRING_COPY: u32 = 0x0044_a500;
const FROND_OPERATOR_DELETE: u32 = 0x0040_1030;
const FROND_RANDOM_SEEDED: u32 = 0x011f_8eb8;

/// A stand-in for a reader that answers `script` one word at a time, in call order.
fn scripted_words(e: &mut Engine, addr: u32, script: &[u32]) {
    let storage = block(e, 4 * script.len() as u32, script);
    let cursor = block(e, 4, &[0]);
    e.register_double(addr, move |e, _| {
        let i = e.mem.u32(cursor);
        e.mem.set_u32(cursor, i.wrapping_add(1));
        ret(e.mem.u32(storage.wrapping_add(4 * i)))
    });
}

/// The same for a reader that answers floats in `ST0` (their bits in `script`).
fn scripted_floats(e: &mut Engine, addr: u32, script: &[u32]) {
    let storage = block(e, 4 * script.len() as u32, script);
    let cursor = block(e, 4, &[0]);
    e.register_double(addr, move |e, _| {
        let i = e.mem.u32(cursor);
        e.mem.set_u32(cursor, i.wrapping_add(1));
        Ret {
            st0: f64::from(f32::from_bits(e.mem.u32(storage.wrapping_add(4 * i)))),
            ..Ret::default()
        }
    });
}

/// A file access object whose byte vector holds `bytes` (the bool parse reads one byte).
fn file_access(e: &mut Engine, bytes: &[u8]) -> u32 {
    let file = block(e, 0x18, &[]);
    let storage = block(e, bytes.len() as u32 + 8, &[]);
    for (i, byte) in bytes.iter().enumerate() {
        e.mem.set_u8(storage + i as u32, *byte);
    }
    e.mem.set_u32(file, 0);
    e.mem.set_u32(file + 0x10, storage);
    e.mem.set_u32(file + 0x14, storage + bytes.len() as u32);
    file
}

/// The string and throw operations Parse reaches, as simple stand-ins.
fn frond_d_string_world(e: &mut Engine) {
    e.mem.set_u32(FROND_STRING_NPOS, u32::MAX);
    e.register_double(FROND_STRING_FROM_C, idv_string_from_c);
    e.register_double(FROND_STRING_TIDY, idv_string_tidy);
    e.register_double(FROND_STRING_ASSIGN, idv_string_assign);
    e.register_double(FROND_STRCPY, |e, a| {
        let text = e.mem.cstr(a[1]);
        for (i, byte) in text.iter().enumerate() {
            e.mem.set_u8(a[0] + i as u32, *byte);
        }
        e.mem.set_u8(a[0] + text.len() as u32, 0);
        ret(a[0])
    });
    e.register_double(FROND_VSPRINTF, |e, a| {
        let value = e.mem.u32(a[2]);
        let text = format!("token {value}");
        e.mem.set_cstr(a[0], text.as_bytes());
        ret(text.len() as u32)
    });
}

#[test]
fn frond_d_construct() {
    // A profile built (the cache hit) and an allocation that fails.
    Diff::new(entry!(
        0x00b1_7fd0,
        frond_d::frond_engine_construct(Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        idv_container_world(e);
        for address in [
            IDV_VEC_CVEC_CTOR,
            IDV_VEC_FLOAT_CTOR,
            0x00b1_e750,
            0x0044_a0a0,
        ] {
            e.register_double(address, move |e, a| logged(e, a, address));
        }
        let comparator = block(e, 4, &[0]);
        e.call(0x00b3_b770, &args![IDV_CACHE, comparator, 0u32]);
        let cached = block(e, 0x84, &[0x1234_5678]);
        let slot = idv_map_index(e, IDV_CACHE, b"");
        e.mem.set_u32(slot, cached);
        e.mem.set_u8(FROND_DEFAULT_PROFILE_TEXT, 0);
        e.map(0x0101_8000, 0x1000);
        e.mem.set_f32(FROND_LARGE_RETENTION_DEFAULT, 0.05);
        if c.word(0) == 1 {
            e.register(OPERATOR_NEW, |e, a| {
                if a[0] == 0x84 {
                    ret(0)
                } else {
                    ret(e.mem.alloc(a[0].max(4)))
                }
            });
        }
        vec![block(e, 0x84, &[0xcdcd_cdcd; 33])]
    })
    .run()
    .assert_same();
}

#[test]
fn frond_d_destruct() {
    // No profile, and a profile with real vectors behind it.
    Diff::new(entry!(0x00b1_81b0, frond_d::frond_engine_destruct(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            world(e);
            let this = block(e, 0x84, &[]);
            if c.word(0) != 0 {
                let profile = block(e, 0x84, &[]);
                e.mem.set_u32(this + FROND_PROFILE, profile);
            }
            let guides = frond_vector(e, 0x38, 0, 0, 0);
            let lods = frond_vector(e, 0x18, 0, 0, 0);
            let textures = frond_vector(e, 0x2c, 0, 0, 0);
            e.mem.set_u32(this + 8, guides);
            e.mem.set_u32(this + FROND_LOD_VECTOR, lods);
            e.mem.set_u32(this + FROND_TEXTURE_VECTOR, textures);
            vec![this]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_d_set_profile() {
    // The same spline (nothing), a different one over a profile, and one over none.
    Diff::new(entry!(0x00b1_8f60, frond_d::set_profile(Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .setup(|e, c| {
            world(e);
            e.register_double(FROND_OPERATOR_DELETE, quiet);
            let this = block(e, 0x84, &[]);
            let old = block(e, 0x84, &[]);
            let replacement = block(e, 4, &[]);
            let (current, spline) = match c.word(0) {
                0 => (old, old),
                1 => (old, replacement),
                _ => (0, replacement),
            };
            if current != 0 {
                e.mem.set_u32(this + FROND_PROFILE, current);
            }
            vec![this, spline]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_d_format_string() {
    // One and two variable arguments, formatted into the buffer and made into the string.
    Diff::new((0x00b1_8860, frond_d::idv_format_string_entry as AbiFn))
        .tree()
        .inputs(&[Input::Of(&[1, 2])])
        .setup(|e, c| {
            world(e);
            frond_d_string_world(e);
            let out = block(e, 0x20, &[]);
            let format = block(e, 8, &[]);
            e.mem.set_cstr(format, b"%d");
            let mut words = vec![out, format, 7];
            if c.word(0) == 2 {
                words.push(9);
            }
            words
        })
        .run()
        .assert_same();
}

#[test]
fn frond_d_parse() {
    // Every setting, a texture list, an unknown token and an unknown texture token.
    Diff::new(entry!(0x00b1_8340, frond_d::parse(Ptr, Ptr)))
        .tree()
        .goes_by_address(&[0x0044_a730])
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .max_calls(100_000)
        .setup(|e, c| {
            world(e);
            frond_d_string_world(e);
            e.map(0x0106_3000, 0x1000);
            e.mem.set_cstr(0x0106_3e18, b"]");
            e.mem.set_cstr(0x010a_51e8, b"[");
            e.mem.set_cstr(0x0101_1584, b"");
            e.mem.set_f32(FROND_HALF_FLOAT, 0.5);
            e.register_double(FROND_THROW, quiet);
            e.register_double(0x00b3_ee40, |e, a| {
                idv_write_string(e, a[1], b"oak");
                ret(a[1])
            });
            let this = block(e, 0x84, &[]);
            vector(e, this + FROND_TEXTURE_VECTOR, 0x2c, &[], 0);
            let file = file_access(e, &[1, 0, 0, 0, 0, 0, 0, 0]);
            match c.word(0) {
                0 => {
                    scripted_words(
                        e,
                        0x00b3_ed80,
                        &[
                            0x32ca, 5, 0x32cb, 1, 0x32cc, 3, 0x32ce, 7, 0x32cf, 0x32d1, 6, 0x32d2,
                            0x32d3, 0x32d4, 0x32d5, 0x36b7, 9, 0x36b8, 2, 0x32c9,
                        ],
                    );
                    scripted_floats(
                        e,
                        0x00b3_ed20,
                        &[0x3e80_0000, 0x3f00_0000, 0x3f40_0000, 0x3e00_0000],
                    );
                }
                1 => {
                    scripted_words(
                        e,
                        0x00b3_ed80,
                        &[
                            0x32d0, 1, 0xdead, 0x36b2, 0x36b3, 0x36b4, 0x36b5, 0x36b6, 0x36b1,
                            0x32c9,
                        ],
                    );
                    scripted_floats(
                        e,
                        0x00b3_ed20,
                        &[0x3fc0_0000, 0x4020_0000, 0x4120_0000, 0x41a0_0000],
                    );
                }
                2 => scripted_words(e, 0x00b3_ed80, &[0x1234]),
                _ => scripted_words(e, 0x00b3_ed80, &[0x32d0, 1, 0, 0x9999]),
            }
            vec![this, file]
        })
        .run()
        .assert_same();
}

/// A zeroed guide vertex, for the vertex vectors of the guides below.
const ZERO_FROND_VERTEX: [u32; 14] = [0; 14];

/// A guide element (14 words) whose vertex vector holds `vertices` zeroed vertices.
fn frond_guide_element(e: &mut Engine, vertices: u32, start: u32, per_vertex: u32) -> [u32; 14] {
    let at = block(e, 0x38, &[]);
    let refs = vec![&ZERO_FROND_VERTEX[..]; vertices as usize];
    vector(e, at, 0x38, &refs, vertices);
    let mut guide = [0u32; 14];
    for (i, word) in guide.iter_mut().enumerate() {
        *word = e.mem.u32(at + 4 * i as u32);
    }
    guide[6] = 0x3f00_0000;
    guide[7] = 0x3f80_0000;
    guide[12] = start;
    guide[13] = per_vertex;
    guide
}

/// Builds the guide-lod vector at `this + 0x20`: one row per lod, each a guide vector of
/// (vertex count, start index, vertices per guide vertex).
fn frond_guide_lods(e: &mut Engine, this: u32, lods: &[Vec<(u32, u32, u32)>]) {
    let mut rows: Vec<[u32; 6]> = Vec::new();
    for guides in lods {
        let row = block(e, 0x18, &[]);
        let elements: Vec<[u32; 14]> = guides
            .iter()
            .map(|(vertices, start, per_vertex)| {
                frond_guide_element(e, *vertices, *start, *per_vertex)
            })
            .collect();
        let refs: Vec<&[u32]> = elements.iter().map(|w| w.as_slice()).collect();
        vector(e, row, 0x38, &refs, elements.len() as u32);
        let mut header = [0u32; 6];
        for (i, word) in header.iter_mut().enumerate() {
            *word = e.mem.u32(row + 4 * i as u32);
        }
        rows.push(header);
    }
    let refs: Vec<&[u32]> = rows.iter().map(|w| w.as_slice()).collect();
    vector(e, this + FROND_LOD_VECTOR, 0x18, &refs, lods.len() as u32);
}

#[test]
fn frond_d_compute() {
    // Blades, cross sections, an unknown type (the default-reached throw) and too many vertices
    // (the overflow throw).
    Diff::new(entry!(0x00b1_8fd0, frond_d::compute(Ptr, Ptr, Ptr)))
        .tree()
        .family(&scene::SCENE)
        .goes_by_address(&[0x0044_a730])
        .ignore_calls(&[0x00b3_3bd0, 0x00b3_4d90, 0x00b3_4450, 0x00b1_7f50])
        .local_at(0x00b3_36a0, 0, 0x18)
        .inputs(&[Input::Of(&[0, 1, 2, 3])])
        .max_calls(2_000_000)
        .setup(|e, c| {
            frond_geometry_world(e);
            e.mem.set_u8(FROND_RANDOM_SEEDED, 1);
            e.map(0x0106_3000, 0x1000);
            e.mem.set_cstr(0x0106_3e18, b"]");
            e.mem.set_cstr(0x010a_51e8, b"[");
            e.mem.set_cstr(0x0101_1584, b"");
            frond_d_string_world(e);
            e.register_double(FROND_BASE_EXCEPTION_CONSTRUCT, quiet);
            e.register_double(FROND_STRING_COPY, quiet);
            e.register_double(FROND_THROW, quiet);
            let this = block(e, 0x84, &[]);
            let guides = frond_vector(e, 0x38, 0, 0, 0);
            e.mem.set_u32(this + 8, guides);
            let geometry = geometry(e, 0, 0, 0, 2);
            let lighting = block(e, 4, &[]);
            match c.word(0) {
                0 => {
                    frond_guide_lods(
                        e,
                        this,
                        &[vec![(3, 0x10, 0), (2, 0x40, 0)], vec![(2, 0x99, 0)]],
                    );
                    e.mem.set_u32(this + FROND_TYPE, 0);
                    e.mem.set_u32(this + FROND_BLADES, 2);
                }
                1 => {
                    let profile = frond_profile_doubles(e);
                    frond_guide_lods(
                        e,
                        this,
                        &[vec![(3, 0x10, 5), (2, 0x40, 5)], vec![(2, 0x99, 0)]],
                    );
                    e.mem.set_u32(this + FROND_TYPE, 1);
                    e.mem.set_u32(this + FROND_PROFILE, profile);
                    e.mem.set_u32(this + FROND_PROFILE_SEGMENTS, 3);
                }
                2 => {
                    frond_guide_lods(e, this, &[vec![(3, 0, 0)]]);
                    e.mem.set_u32(this + FROND_TYPE, 7);
                }
                _ => {
                    frond_guide_lods(e, this, &[vec![(1, 0, 0)]]);
                    e.mem.set_u32(this + FROND_TYPE, 0);
                    e.mem.set_u32(this + FROND_BLADES, 2);
                    let row = e.mem.u32(this + FROND_LOD_VECTOR + 0x0c);
                    let guide = e.mem.u32(row + 0x0c);
                    e.mem.set_u32(guide + 0x10, guide + 0x38 * 40_000);
                }
            }
            vec![this, geometry, lighting]
        })
        .run()
        .assert_same();
}

#[test]
fn frond_d_build_guide_lods() {
    // The large guides kept out of the reduction, one lod (the maximum percent) and a zero
    // budget (an empty list).
    Diff::new(entry!(0x00b1_c850, frond_d::build_guide_lods(Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .max_calls(1_000_000)
        .setup(|e, c| {
            world(e);
            e.mem.set_u8(FROND_RANDOM_SEEDED, 1);
            let this = block(e, 0x84, &[]);
            let (areas, levels, settings, capacity): (&[u32], u32, [u32; 4], u32) = match c.word(0)
            {
                0 => (
                    &[0x4120_0000, 0x40c0_0000, 0x4040_0000, 0x4000_0000],
                    2,
                    [0x3f80_0000, 0x3e4c_cccd, 0x3e99_999a, 0x3e80_0000],
                    8,
                ),
                1 => (&[0x4080_0000, 0x4000_0000], 1, [0x3f00_0000, 0, 0, 0], 4),
                _ => (&[0x4080_0000], 1, [0, 0, 0, 0], 4),
            };
            let elements: Vec<[u32; 14]> = areas
                .iter()
                .map(|area| {
                    let mut guide = [0u32; 14];
                    guide[10] = *area;
                    guide
                })
                .collect();
            let refs: Vec<&[u32]> = elements.iter().map(|w| w.as_slice()).collect();
            vector(e, this + 8, 0x38, &refs, capacity);
            vector(e, this + FROND_LOD_VECTOR, 0x18, &[], 4);
            e.mem.set_u32(this + FROND_LOD_LEVELS, levels);
            e.mem.set_u32(this + FROND_MAX_SURFACE, settings[0]);
            e.mem.set_u32(this + FROND_MIN_SURFACE, settings[1]);
            e.mem.set_u32(this + FROND_FUZZINESS, settings[2]);
            e.mem.set_u32(this + FROND_LARGE_RETENTION, settings[3]);
            vec![this]
        })
        .run()
        .assert_same();
}

// ---- The tree engine ----

/// `CTreeEngine`'s fields the tree engine tests set (the PC offsets).
const TE_RANDOM: u32 = 0x20;
const TE_INTACT: u32 = 0x21;
const TE_SEED: u32 = 0x48;
const TE_SIZE: u32 = 0x4C;
const TE_VARIANCE: u32 = 0x50;
const TE_FLARE_SEED: u32 = 0x54;
const TE_BRANCH: u32 = 0x58;
const TE_GEOMETRY: u32 = 0x5C;
const TE_BRANCH_INFO: u32 = 0x60;
const TE_BRANCH_LOD_LEVELS: u32 = 0x78;
const TE_BILLBOARD_LEAVES: u32 = 0x7C;
const TE_LEAF_INFO: u32 = 0x94;
const TE_LEAF_LOD_LEVELS: u32 = 0xD8;
const TE_LEAF_LODS: u32 = 0xEC;
const TE_PARSED: u32 = 0xF0;
const TE_MIN_BRANCH_VOLUME: u32 = 0xF4;
const TE_MAX_BRANCH_VOLUME: u32 = 0xF8;
const TE_LEAF_REDUCTION: u32 = 0xFC;
const TE_BRANCH_FUZZINESS: u32 = 0x100;
const TE_LARGE_BRANCH: u32 = 0x104;
const TE_WEIGHT_LEVEL: u32 = 0x108;
const TE_WIND_FACTOR_X: u32 = 0x10C;
const TE_WIND_X: u32 = 0x118;

const TE_TEN_FLOAT: u32 = 0x0101_7b78;
const TE_LOD_SCALE_DOUBLE: u32 = 0x0102_0758;
const TE_SEED_LOW_FLOAT: u32 = 0x0101_62c0;
const TE_SEED_HIGH_FLOAT: u32 = 0x0108_cb00;
const TE_WIND_SCALE_FIRST: u32 = 0x010a_5664;
const TE_WIND_SCALE_SECOND: u32 = 0x010a_5668;
const TE_EXPAND_LAST_FLAG: u32 = 0x011a_d148;
const TE_LEVEL_MARKER: u32 = 0x011a_d14c;

/// The constants the tree engine's functions load.
fn tree_engine_constants(e: &mut Engine) {
    e.map(0x0102_0000, 0x1000);
    e.mem.set_u32(TE_TEN_FLOAT, 0x4120_0000);
    e.mem.set_u64(TE_LOD_SCALE_DOUBLE, 0.5f64.to_bits());
    e.mem.set_u32(TE_SEED_LOW_FLOAT, 0xc248_0000);
    e.mem.set_u32(TE_SEED_HIGH_FLOAT, 0x4974_2400);
    e.mem.set_u32(TE_WIND_SCALE_FIRST, 0x3f80_0000);
    e.mem.set_u32(TE_WIND_SCALE_SECOND, 0x4000_0000);
}

/// The tree engine's world: the SpeedTree world plus the constants these functions load.
fn tree_engine_world(e: &mut Engine) {
    world(e);
    tree_engine_constants(e);
}

/// [`tree_engine_world`] with the crt family running directly (no `sqrt`/`rand` stand-in).
fn tree_engine_world_crt(e: &mut Engine) {
    world_crt(e);
    tree_engine_constants(e);
}

/// A zeroed `CTreeEngine` (0x128 bytes) in test memory.
fn tree_engine(e: &mut Engine) -> u32 {
    block(e, 0x128, &[])
}

/// The leaf info at `at`: the textures vector at `+0x10`, the spacing at `+0x28`, the texture
/// count at `+0x40` and the leaf lod level count at `+0x44`.
fn tree_engine_leaf_info(
    e: &mut Engine,
    at: u32,
    textures: &[Vec<u32>],
    spacing: u32,
    lod_levels: u32,
) {
    words(e, at, &[1, 0x3e4c_cccd, 0x3f19_999a, 0]);
    let refs: Vec<&[u32]> = textures.iter().map(|t| t.as_slice()).collect();
    vector(e, at + 0x10, 0x54, &refs, 0);
    words(e, at + 0x28, &[spacing, 0x3e80_0000, 0x3f40_0000, 0]);
    e.mem.set_u32(at + 0x40, textures.len() as u32);
    e.mem.set_u32(at + 0x44, lod_levels);
}

/// Stand-ins for the calls the destructor tests make, each logging under its own tag.
fn tree_engine_destruct_world(e: &mut Engine) {
    tree_engine_world(e);
    e.register(0x00b3_ce30, |e, a| logged(e, a, 0xce30));
    e.register(0x00b1_7f50, |e, a| logged(e, a, 0x7f50));
    e.register(0x0044_a730, |e, a| logged(e, a, 0xa730));
    e.register(0x00aa_7830, |e, a| logged(e, a, 0x7830));
    e.register(0x00b3_f0a0, |e, a| logged(e, a, 0xf0a0));
    e.register(0x0040_1030, |e, a| logged(e, a, 0x1030));
}

#[test]
fn speedtree_treeengine_accessors() {
    // SetSize: both floats.
    Diff::new(entry!(0x00b2_bd20, treeengine::set_size(Ptr, f32, f32)))
        .tree()
        .inputs(&inputs(&[&[Input::F32], &SWEPT]))
        .float_sweep(32)
        .setup(|e, c| {
            tree_engine_world(e);
            let t = tree_engine(e);
            words(e, t + TE_SIZE, &[0x1111_1111, 0x2222_2222]);
            vec![t, bits(c, 0), bits(c, 1)]
        })
        .run()
        .assert_same();

    // The size getter: the outputs separate or the same block.
    Diff::new(entry!(0x00b2_bcf0, treeengine::size_outputs(Ptr, Ptr, Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            tree_engine_world(e);
            let t = tree_engine(e);
            words(e, t + TE_SIZE, &[0x4120_0000, 0x3e80_0000]);
            let size = block(e, 8, &[0x5555_5555; 2]);
            let variance = if c.word(0) == 1 {
                size
            } else {
                block(e, 8, &[0x6666_6666; 2])
            };
            vec![t, size, variance]
        })
        .run()
        .assert_same();

    // The lod distances: near then far.
    Diff::new(entry!(
        0x00b2_bdc0,
        treeengine::set_lod_distances(Ptr, f32, f32)
    ))
    .tree()
    .inputs(&inputs(&[&[Input::F32], &SWEPT]))
    .float_sweep(32)
    .setup(|e, c| {
        tree_engine_world(e);
        let t = tree_engine(e);
        words(e, t + 0x40, &[0x1111_1111, 0x2222_2222]);
        vec![t, bits(c, 0), bits(c, 1)]
    })
    .run()
    .assert_same();

    // The wind strength: the oscillation's three floats from the leaf factors.
    Diff::new(entry!(0x00b2_bc70, treeengine::set_wind_strength(Ptr, f32)))
        .tree()
        .inputs(&inputs(&[&[Input::F32], &SWEPT]))
        .float_sweep(32)
        .setup(|e, c| {
            tree_engine_world(e);
            let t = tree_engine(e);
            words(e, t + TE_WIND_FACTOR_X, &[0x3f80_0000, 0xbf00_0000]);
            words(e, t + TE_WIND_X, &[0x5555_5555; 3]);
            vec![t, bits(c, 0)]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_treeengine_set_seed() {
    // 0 draws one, 1 leaves it, any other stores it.
    Diff::new(entry!(0x00b2_c0c0, treeengine::set_seed(Ptr, u32)))
        .tree()
        .family(&crt::CRT)
        .inputs(&[Input::Of(&[0, 1, 2, u32::MAX])])
        .setup(|e, c| {
            tree_engine_world_crt(e);
            let t = tree_engine(e);
            e.mem.set_u32(t + TE_SEED, 0x1234_5678);
            vec![t, c.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_treeengine_8_byte_vector() {
    // The tidy: storage or none.
    Diff::new(entry!(0x00b2_e1b0, treeengine::tidy_8_byte_vector(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            tree_engine_world(e);
            let v = block(e, 0x18, &[]);
            if c.word(0) == 1 {
                vector(e, v, 8, &[&[1, 2], &[3, 4]], 3);
            } else {
                vector(e, v, 8, &[], 0);
            }
            vec![v]
        })
        .run()
        .assert_same();

    // The destructor: tidy then free the proxy.
    Diff::new(entry!(0x00b2_cb50, treeengine::vector_8_byte_destruct(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            tree_engine_world(e);
            let v = block(e, 0x18, &[]);
            if c.word(0) == 1 {
                vector(e, v, 8, &[&[1, 2], &[3, 4]], 3);
            } else {
                vector(e, v, 8, &[], 0);
            }
            vec![v]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_treeengine_vector_deleting_destructor() {
    // The flags: the one vector (tidy, proxy free, this free) or the array (count word before,
    // element destructor, block free); the array empty or one element.
    Diff::new(entry!(
        0x00b2_b490,
        treeengine::vector_deleting_destructor(Ptr, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3]), Input::Of(&[0, 1])])
    .setup(|e, c| {
        tree_engine_world(e);
        e.register(0x00ec_5fce, |e, a| logged(e, a, 0x5fce));
        let flags = c.word(0);
        let with_element = c.word(1) == 1;
        if flags & 2 != 0 {
            let count = u32::from(with_element);
            let block = heap(e, 4 + 0x18 * count, &[count]);
            let array = block + 4;
            if with_element {
                vector(e, array, 0x18, &[], 0);
            }
            vec![array, flags]
        } else {
            let v = block(e, 0x18, &[]);
            if with_element {
                vector(e, v, 0x18, &[], 4);
            } else {
                vector(e, v, 0x18, &[], 0);
            }
            vec![v, flags]
        }
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_treeengine_destruct() {
    // The destructor: every field it tears down.
    Diff::new(entry!(0x00b2_ae90, treeengine::destruct(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            tree_engine_destruct_world(e);
            let t = tree_engine(e);
            e.mem.set_u32(t + TE_BILLBOARD_LEAVES, 0x7000_0000);
            e.mem.set_u32(t + TE_BRANCH_INFO, 0x7000_0004);
            e.mem.set_u32(t + 0x24, 0x7000_0008);
            if c.word(0) == 1 {
                e.mem.set_u32(t + TE_RANDOM, 0x7000_000c);
            }
            vec![t]
        })
        .run()
        .assert_same();

    // The scalar deleting destructor: destroy, then free when bit 0 is set.
    Diff::new(entry!(
        0x00b2_ae60,
        treeengine::scalar_deleting_destructor(Ptr, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        tree_engine_destruct_world(e);
        let t = tree_engine(e);
        e.mem.set_u32(t + TE_BILLBOARD_LEAVES, 0x7000_0000);
        e.mem.set_u32(t + TE_BRANCH_INFO, 0x7000_0004);
        vec![t, c.word(0)]
    })
    .run()
    .assert_same();
}

/// A leaf whose virtual destructor (slot 0) is `destructor`: a vtable with that address.
fn tree_engine_leaf(e: &mut Engine, destructor: u32) -> u32 {
    let vtable = block(e, 4, &[destructor]);
    block(e, 4, &[vtable])
}

#[test]
fn speedtree_treeengine_free_transient_data() {
    // Not intact; intact with no branch, no leaf lods, no infos; intact with all of them.
    Diff::new(entry!(0x00b2_b940, treeengine::free_transient_data(Ptr)))
        .tree()
        .inputs(&[Input::Of(&[0, 1, 2])])
        .max_calls(200_000)
        .setup(|e, c| {
            tree_engine_world(e);
            e.register(0x00b3_f620, |e, a| logged(e, a, 0xf620));
            e.register(0x0040_1030, |e, a| logged(e, a, 0x1030));
            e.register(0x0300_1000, |e, a| logged(e, a, 0x1000));
            let t = tree_engine(e);
            match c.word(0) {
                0 => {}
                1 => e.mem.set_u8(t + TE_INTACT, 1),
                _ => {
                    e.mem.set_u8(t + TE_INTACT, 1);
                    let branch = tree(e, 0);
                    e.mem.set_u32(t + TE_BRANCH, branch);
                    int_vector(e, t + TE_BRANCH_INFO, &[0x7000_0010], 1);
                    let array = block(e, 4 + 0x18, &[1]);
                    let leaf = tree_engine_leaf(e, 0x0300_1000);
                    vector(e, array, 0x18, &[&[leaf]], 4);
                    e.mem.set_u32(t + TE_LEAF_LODS, array);
                    e.mem.set_i32(t + TE_LEAF_LOD_LEVELS, 1);
                }
            }
            vec![t]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_treeengine_reduce() {
    // The branch's volume (moved to the front, or blended) and the lod level count (none, one
    // empty level).
    Diff::new(entry!(0x00b2_c130, treeengine::reduce(Ptr)))
        .tree()
        .inputs(&[
            Input::Of(&[0, 0x3f80_0000, 0x3e80_0000]),
            Input::Of(&[0, 1]),
        ])
        .max_calls(200_000)
        .setup(|e, c| {
            tree_engine_world(e);
            e.mem.set_u8(0x011f_8eb8, 1);
            let t = tree_engine(e);
            let root = tree(e, 1);
            e.mem.set_u32(root + 0x30, c.word(0));
            let geometry = geometry(e, 1, 1, 1, 1);
            // Three 16-bit indices: one triangle.
            let first = e.mem.u32(geometry + 0x88 + 0x0c);
            e.mem.set_u32(geometry + 0x88 + 0x10, first + 12);
            e.mem.set_u32(t + TE_BRANCH, root);
            e.mem.set_u32(t + TE_GEOMETRY, geometry);
            e.mem.set_u32(t + TE_BRANCH_LOD_LEVELS, c.word(1));
            e.mem.set_u32(t + TE_MIN_BRANCH_VOLUME, 0);
            e.mem.set_u32(t + TE_MAX_BRANCH_VOLUME, 0x3f80_0000);
            e.mem.set_u32(t + TE_BRANCH_FUZZINESS, 0x3f00_0000);
            e.mem.set_u32(t + TE_LARGE_BRANCH, 0x3f00_0000);
            e.mem.set_u8(TE_EXPAND_LAST_FLAG, 1);
            e.mem.set_u32(TE_LEVEL_MARKER, 1);
            vec![t]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_treeengine_build_leaf_lods() {
    // No textures (10 is the largest) or two; no lod array or two levels with a vector each.
    Diff::new(entry!(0x00b2_c890, treeengine::build_leaf_lods(Ptr, f32)))
        .tree()
        .inputs(&[
            Input::Of(&[0, 1]),
            Input::Of(&[0, 1]),
            Input::Of(&[0x3f80_0000]),
        ])
        .max_calls(100_000)
        .setup(|e, c| {
            tree_engine_world(e);
            e.register(0x00b4_0ad0, |e, a| logged(e, a, 0x0ad0));
            e.register(0x00b1_7f50, |e, a| logged(e, a, 0x7f50));
            e.register(0x0040_1030, |e, a| logged(e, a, 0x1030));
            e.register(0x00b4_0b30, |e, a| {
                logged(e, a, 0x0b30);
                ret(a[1])
            });
            let t = tree_engine(e);
            let textures = if c.word(0) == 1 {
                textures()
            } else {
                Vec::new()
            };
            let levels = c.word(1) * 2;
            tree_engine_leaf_info(e, t + TE_LEAF_INFO, &textures, 0x3fc0_0000, levels);
            e.mem.set_u32(t + TE_LEAF_REDUCTION, 0x3f00_0000);
            int_vector(e, t + TE_BILLBOARD_LEAVES, &[], 4);
            if levels > 0 {
                let array = block(e, 4 + 0x18 * levels, &[levels]);
                for level in 0..levels {
                    vector(e, array + level * 0x18, 0x18, &[], 0);
                }
                e.mem.set_u32(t + TE_LEAF_LODS, array);
            }
            vec![t, c.word(2)]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_treeengine_compute() {
    // Parsed leaf lods (no array, no leaf lod builder) with a non-positive size, or unparsed with
    // a positive size and leaf textures; no branch lod levels.
    Diff::new(entry!(0x00b2_af80, treeengine::compute(Ptr, f32)))
        .tree()
        .family(&scene::SCENE)
        // The geometry level resize's row vector: the translation builds it in its own frame and
        // the native in a local, so the row's inserts and tidies are left out of the call
        // comparison (the memory they leave still compares).
        .ignore_calls(&[0x00b3_3bd0, 0x00b3_4d90, 0x00b3_4450, 0x00b1_7f50])
        .local_at(0x00b3_36a0, 0, 0x18)
        .inputs(&[Input::Of(&[0, 1]), Input::Of(&[0x3f80_0000])])
        .max_calls(1_000_000)
        .setup(|e, c| {
            tree_engine_world(e);
            e.mem.set_u8(0x011f_8eb8, 1);
            e.register(0x00ec_ada6, |e, a| logged(e, a, 0xada6));
            e.register(0x00ec_adda, |e, a| {
                logged(e, a, 0xadda);
                ret(0x1234)
            });
            frond_engine(e, false, 1);
            e.mem.set_u8(WIND_BLEND_FLAG, 0);
            e.mem.set_u8(TE_EXPAND_LAST_FLAG, 1);
            int_vector(e, LOCAL_LEAVES, &[], 4);
            int_vector(e, BLOSSOM_INDICES, &[], 4);
            int_vector(e, NON_BLOSSOM_INDICES, &[], 4);
            int_vector(e, 0x011f_8c50, &[], 8);
            let infos: Vec<u32> = (0..3)
                .map(|k| {
                    info_block(
                        e,
                        &Info {
                            frequency: if k == 1 { 0x3dcc_cccd } else { 0x3e4c_cccd },
                            ..INFO
                        },
                    )
                })
                .collect();
            let t = tree_engine(e);
            tree_engine_leaf_info(e, t + TE_LEAF_INFO, &textures(), 0x3fc0_0000, 0);
            int_vector(e, t + TE_BRANCH_INFO, &infos, 2);
            int_vector(e, t + TE_BILLBOARD_LEAVES, &[], 8);
            words(e, t + 4, &[ONE, TWO, 0x4040_0000]);
            e.mem.set_u32(t + TE_SEED, 9);
            e.mem.set_u32(t + TE_SIZE, c.word(0) * 0x3f80_0000);
            e.mem.set_u32(t + TE_VARIANCE, 0x3e80_0000);
            e.mem.set_u32(t + TE_FLARE_SEED, 5);
            let geometry = geometry(e, 1, 1, 1, 1);
            e.mem.set_u32(t + TE_GEOMETRY, geometry);
            e.mem.set_u32(t + TE_BRANCH_LOD_LEVELS, 0);
            e.mem.set_u32(t + TE_MIN_BRANCH_VOLUME, 0);
            e.mem.set_u32(t + TE_MAX_BRANCH_VOLUME, 0x3f80_0000);
            e.mem.set_u32(t + TE_LEAF_REDUCTION, 0);
            e.mem.set_u32(t + TE_BRANCH_FUZZINESS, 0x3f00_0000);
            e.mem.set_u32(t + TE_LARGE_BRANCH, 0x7fc0_0000);
            e.mem.set_u32(t + TE_WEIGHT_LEVEL, 0);
            e.mem.set_u8(t + TE_PARSED, u8::from(c.word(0) == 0));
            vec![t, c.word(1)]
        })
        .run()
        .assert_same();
}

// ---- The tree engine's file parsing (treeengine_parse) ----

/// The tree file's readers and the string/throw operations the parsers reach.
const TP_PARSE_INT: u32 = 0x00b3_ed80;
const TP_PARSE_FLOAT: u32 = 0x00b3_ed20;
const TP_PEEK_INT: u32 = 0x00b3_efe0;
const TP_PARSE_STRING: u32 = 0x00b3_ee40;
const TP_STRING_FROM_C: u32 = 0x0044_a4c0;
const TP_STRING_TIDY: u32 = 0x0044_a730;
const TP_STRING_ASSIGN: u32 = 0x0044_a580;
const TP_STRING_COMPARE: u32 = 0x00ac_9da0;
const TP_STRING_NPOS: u32 = 0x0101_73f0;
const TP_HEADER_TEXT_POINTER: u32 = 0x011a_d36c;
const TP_WIND_INFO_PARSE: u32 = 0x00b4_08b0;
const TP_BRANCH_INFO_PARSE: u32 = 0x00b3_f8e0;
const TP_CXX_THROW: u32 = 0x00ec_7894;
const TP_DEFAULT_LEAF_REDUCTION: u32 = 0x0101_e2bc;
const TP_TEXTURES_CLEAR: u32 = 0x00b2_df90;
const TP_TEXTURES_DESTROY_RANGE: u32 = 0x00b2_e140;
const TP_TEXTURES_BUY: u32 = 0x00b2_e080;
const TP_TEXTURES_ASSIGN_CHECKED: u32 = 0x00b2_e500;
const TP_TEXTURES_ASSIGN_RANGE: u32 = 0x00b2_e3f0;
const TP_TEXTURES_CONSTRUCT_RANGE: u32 = 0x00b2_e570;
const TP_WORD_COPY: u32 = 0x00b4_2e50;
const TP_OPERATOR_DELETE: u32 = 0x0040_1030;
const TP_EH_VECTOR_CONSTRUCT: u32 = 0x00ec_782f;
const TP_EH_VECTOR_DESTRUCT: u32 = 0x00ec_5fce;
/// The object the throw stand-in reports (the same on both sides, so the stop compares).
const TP_THROWN_OBJECT: u32 = LOG + 0x180;
/// The word the header text pointer points at, equal to and different from ParseString's text.
const TP_HEADER_EQUAL: &[u8] = b"oak";
const TP_HEADER_OTHER: &[u8] = b"pine";

/// The tree engine's world plus the string operations, the allocation and the throw stand-in the
/// parsers reach.
fn tp_world(e: &mut Engine) {
    tree_engine_world(e);
    e.mem.set_u32(TP_STRING_NPOS, u32::MAX);
    e.register_double(TP_PARSE_STRING, parse_string);
    e.register_double(TP_STRING_FROM_C, idv_string_from_c);
    e.register_double(TP_STRING_TIDY, idv_string_tidy);
    e.register_double(TP_STRING_ASSIGN, idv_string_assign);
    e.register_double(TP_STRING_COMPARE, idv_string_compare);
    // The parse-error constructor is native in the family: its own string callees are stand-ins.
    e.mem.set_u32(K_ERRNO_BLOCK, 2);
    e.register_double(K_STRING_PLUS_TEXT, |_, a| ret(a[0]));
    e.register_double(K_STRING_PLUS_STRING, |_, a| ret(a[0]));
    e.register_double(K_STRING_COPY, |e, a| {
        for i in 0..7u32 {
            let word = e.mem.u32(a[1].wrapping_add(4 * i));
            e.mem.set_u32(a[0].wrapping_add(4 * i), word);
        }
        ret(a[0])
    });
    e.register_double(K_STRCPY, |e, a| {
        let text = e.mem.cstr(a[1]);
        for (i, byte) in text.iter().enumerate() {
            e.mem.set_u8(a[0] + u32::try_from(i).unwrap(), *byte);
        }
        e.mem.set_u8(a[0] + text.len() as u32, 0);
        ret(a[0])
    });
    e.register_double(K_ERRNO, |_, _| ret(K_ERRNO_BLOCK));
    e.register_double(K_STRERROR, |_, _| ret(K_ERROR_TEXT));
    e.register_double(K_EXCEPTION_DEFAULT, quiet);
    e.register_double(TP_CXX_THROW, |_, a| {
        std::panic::resume_unwind(Box::new(engine_core::cxx_exception::Thrown {
            object: TP_THROWN_OBJECT,
            throw_info: a[1],
        }))
    });
    e.register(OPERATOR_NEW, |e, a| ret(e.mem.alloc(a[0].max(4))));
    e.register(TP_OPERATOR_DELETE, |e, a| {
        if e.mem.block_size(a[0]).is_some() {
            e.mem.free(a[0]);
        }
        Ret::default()
    });
    e.register(PROXY_ALLOCATE, |e, _| ret(e.mem.alloc(8)));
}

#[test]
fn speedtree_treeengine_parse_assignments() {
    // The destination is emptied first only by the first assignment; an inline and a heap source.
    Diff::new(entry!(
        0x00b2_b8d0,
        treeengine_parse::assign_after_empty(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        tp_world(e);
        let this = block(e, 0x1c, &[]);
        idv_write_string(e, this, b"dest");
        let other = block(e, 0x1c, &[]);
        idv_write_string(e, other, if c.word(0) == 1 { b"source" } else { b"a" });
        vec![this, other]
    })
    .run()
    .assert_same();

    Diff::new(entry!(0x00b2_b910, treeengine_parse::assign(Ptr, Ptr) -> Ptr))
        .tree()
        .goes_by_address(&[0x0044_a730])
        .inputs(&[Input::Flag])
        .setup(|e, c| {
            tp_world(e);
            let this = block(e, 0x1c, &[]);
            idv_write_string(e, this, b"dest");
            let other = block(e, 0x1c, &[]);
            idv_write_string(e, other, if c.word(0) == 1 { b"source" } else { b"a" });
            vec![this, other]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_treeengine_parse() {
    // Every section with an override size, the leaf clusters when the file has more bytes, a
    // missing begin tag, another header and an unknown section.
    Diff::new(entry!(0x00b2_b550, treeengine_parse::parse(Ptr, Ptr) -> bool))
        .tree()
        .goes_by_address(&[0x0044_a730])
        .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
        .expect_stops(|case| case.word(0) >= 2)
        .setup(|e, c| {
            tp_world(e);
            let scenario = c.word(0);
            let header = if scenario == 3 {
                TP_HEADER_OTHER
            } else {
                TP_HEADER_EQUAL
            };
            let text = block(e, 8, &[]);
            e.mem.set_cstr(text, header);
            e.mem.set_u32(TP_HEADER_TEXT_POINTER, text);
            let (ints, floats, bytes): (&[u32], &[u32], &[u8]) = match scenario {
                0 => (
                    &[
                        0x3e8, 0x3ea, 0x7d1, 0x3eb, 0x3ec, 0xbc0, 5, 0x3ed, 0x3f3, 0x3e9,
                    ],
                    &[0x4248_0000],
                    &[],
                ),
                1 => (
                    &[0x3e8, 0x3ec, 0xbc0, 5, 0x3ed, 0x3e9, 0x1b58, 0, 0x1b59],
                    &[],
                    &[0],
                ),
                2 => (&[0x3e7], &[], &[]),
                3 => (&[0x3e8], &[], &[]),
                _ => (&[0x3e8, 0x1234], &[], &[]),
            };
            scripted_words(e, TP_PARSE_INT, ints);
            scripted_floats(e, TP_PARSE_FLOAT, floats);
            e.register_double(TP_PEEK_INT, |_, _| ret(0x1b58));
            e.register_double(TP_WIND_INFO_PARSE, |_, _| Ret::default());
            let t = tree_engine(e);
            if scenario == 0 {
                e.mem.set_f32(t + 0x18, 20.0);
                e.mem.set_f32(t + 0x1C, 3.0);
            } else {
                e.mem.set_f32(t + 0x18, -1.0);
            }
            let file = file_access(e, bytes);
            vec![t, file]
        })
        .run()
        .assert_same();
}

#[test]
fn speedtree_treeengine_parse_tree_info() {
    // Every tag, an unknown tag and a tag past the last one.
    Diff::new(entry!(
        0x00b2_bde0,
        treeengine_parse::parse_tree_info(Ptr, Ptr)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1, 2])])
    .expect_stops(|case| case.word(0) != 0)
    .setup(|e, c| {
        tp_world(e);
        let text = block(e, 8, &[]);
        e.mem.set_cstr(text, TP_HEADER_EQUAL);
        e.mem.set_u32(TP_HEADER_TEXT_POINTER, text);
        let (ints, floats, bytes): (&[u32], &[u32], &[u8]) = match c.word(0) {
            0 => (
                &[
                    0x7d0, 0x7d1, 0x7d2, 0x7d3, 0x7d4, 99, 0x7d5, 777, 0x7d6, 0x7d7, 0x3f6, 1,
                    0x3f7, 0x3eb,
                ],
                &[0x4248_0000, 0x40a0_0000, 0x41f0_0000, 0x4080_0000],
                &[1],
            ),
            1 => (&[0x1], &[], &[]),
            _ => (&[0x7d8], &[], &[]),
        };
        scripted_words(e, TP_PARSE_INT, ints);
        scripted_floats(e, TP_PARSE_FLOAT, floats);
        e.register_double(TP_BRANCH_INFO_PARSE, |_, _| ret(0xb1));
        let t = tree_engine(e);
        int_vector(e, t + TE_BRANCH_INFO, &[], 4);
        let file = file_access(e, bytes);
        vec![t, file]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_treeengine_parse_branch_info() {
    // Two infos appended, and a missing end tag.
    Diff::new(entry!(
        0x00b2_c790,
        treeengine_parse::parse_branch_info(Ptr, Ptr)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1])])
    .expect_stops(|case| case.word(0) == 1)
    .setup(|e, c| {
        tp_world(e);
        let ints: &[u32] = if c.word(0) == 0 {
            &[2, 0x3f7]
        } else {
            &[0, 0x3f8]
        };
        scripted_words(e, TP_PARSE_INT, ints);
        let counter = block(e, 4, &[0xb0]);
        e.register_double(TP_BRANCH_INFO_PARSE, move |e, _| {
            let n = e.mem.u32(counter).wrapping_add(1);
            e.mem.set_u32(counter, n);
            ret(n)
        });
        let t = tree_engine(e);
        int_vector(e, t + TE_BRANCH_INFO, &[0x99], 4);
        let file = file_access(e, &[]);
        vec![t, file]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_treeengine_parse_leaf_cluster() {
    // Two levels filled from an old array, more levels than announced and an unknown tag.
    Diff::new(entry!(
        0x00b2_cbc0,
        treeengine_parse::parse_leaf_cluster(Ptr, Ptr)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1, 2])])
    .expect_stops(|case| case.word(0) != 0)
    .setup(|e, c| {
        tp_world(e);
        e.register_double(TP_EH_VECTOR_CONSTRUCT, |e, a| {
            let (array, size, count) = (a[0], a[1], a[2]);
            for i in 0..count {
                let at = array.wrapping_add(size.wrapping_mul(i));
                let proxy = e.mem.alloc(4);
                e.mem.set_u32(proxy, at);
                e.mem.set_u32(at, proxy);
                for word in 1..6u32 {
                    e.mem.set_u32(at.wrapping_add(4 * word), 0);
                }
            }
            Ret::default()
        });
        e.register_double(TP_EH_VECTOR_DESTRUCT, quiet);
        let ints: &[u32] = match c.word(0) {
            0 => &[
                2, 0x1b5a, 0x1b5c, 0x1b65, 77, 0x1b5d, 0x1b5c, 0x1b65, 77, 0x1b5d, 0x1b5b, 0x1b5a,
                0x1b5b, 0x1b59,
            ],
            1 => &[1, 0x1b5a, 0x1b5b, 0x1b5a],
            _ => &[1, 0x7],
        };
        scripted_words(e, TP_PARSE_INT, ints);
        let t = tree_engine(e);
        if c.word(0) == 0 {
            let block = block(e, 4 + 0x18 * 3, &[3]);
            let old = block + 4;
            vector(e, old, 0x18, &[], 0);
            e.mem.set_u32(t + TE_LEAF_LODS, old);
        }
        let file = file_access(e, &[]);
        vec![t, file]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_treeengine_parse_lod_info() {
    // Every tag with a zero leaf reduction (the default), a nonzero one and an unknown tag.
    Diff::new(entry!(
        0x00b2_ceb0,
        treeengine_parse::parse_lod_info(Ptr, Ptr)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1, 2])])
    .expect_stops(|case| case.word(0) == 2)
    .setup(|e, c| {
        tp_world(e);
        e.mem.set_u32(TP_DEFAULT_LEAF_REDUCTION, 0x3e4c_cccd);
        let (ints, floats): (&[u32], &[u32]) = match c.word(0) {
            0 => (
                &[
                    0x232f, 3, 0x2330, 0x2332, 0x2333, 4, 0x2334, 0x2335, 0x2336, 0x232e,
                ],
                &[0x3e80_0000, 0, 0x3f66_6666, 0x3dcc_cccd, 0x3e99_999a],
            ),
            1 => (&[0x2332, 0x232e], &[0x3f19_999a]),
            _ => (&[0x2331], &[]),
        };
        scripted_words(e, TP_PARSE_INT, ints);
        scripted_floats(e, TP_PARSE_FLOAT, floats);
        let t = tree_engine(e);
        let file = file_access(e, &[]);
        vec![t, file]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_treeengine_parse_texture_controls() {
    // Two branch infos, an unknown tag and no infos with the end tag.
    Diff::new(entry!(
        0x00b2_d090,
        treeengine_parse::parse_texture_controls(Ptr, Ptr)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1, 2])])
    .expect_stops(|case| case.word(0) == 1)
    .setup(|e, c| {
        tp_world(e);
        let (ints, floats, bytes): (&[u32], &[u32], &[u8]) = match c.word(0) {
            0 => (
                &[0x3a9a, 0x3a9b, 0x3a9a, 0x3a9b, 0x3a99],
                &[0x3f00_0000, 0x3fc0_0000],
                &[1, 0],
            ),
            1 => (&[0x1], &[], &[1]),
            _ => (&[0x3a99], &[], &[]),
        };
        scripted_words(e, TP_PARSE_INT, ints);
        scripted_floats(e, TP_PARSE_FLOAT, floats);
        let t = tree_engine(e);
        if c.word(0) == 2 {
            int_vector(e, t + TE_BRANCH_INFO, &[], 0);
        } else {
            let (first, second) = (block(e, 0x50, &[]), block(e, 0x50, &[]));
            int_vector(e, t + TE_BRANCH_INFO, &[first, second], 0);
        }
        let file = file_access(e, bytes);
        vec![t, file]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_treeengine_parse_flare_info() {
    // Every tag on one branch info, and an unknown tag.
    Diff::new(entry!(
        0x00b2_d2e0,
        treeengine_parse::parse_flare_info(Ptr, Ptr)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1])])
    .expect_stops(|case| case.word(0) == 1)
    .setup(|e, c| {
        tp_world(e);
        let (ints, floats): (&[u32], &[u32]) = if c.word(0) == 0 {
            (
                &[
                    0x3e82, 0x3e83, 7, 0x3e84, 0x3e85, 0x3e86, 0x3e87, 0x3e88, 0x3e89, 0x3e8a,
                    0x3e8b, 0x3e8c, 0x3e81,
                ],
                &[
                    0x3f80_0000,
                    0x4000_0000,
                    0x4040_0000,
                    0x4080_0000,
                    0x40a0_0000,
                    0x40c0_0000,
                    0x40e0_0000,
                    0x4100_0000,
                    0x4110_0000,
                    0x4120_0000,
                ],
            )
        } else {
            (&[0x1], &[])
        };
        scripted_words(e, TP_PARSE_INT, ints);
        scripted_floats(e, TP_PARSE_FLOAT, floats);
        let t = tree_engine(e);
        let info = block(e, 0x50, &[]);
        int_vector(e, t + TE_BRANCH_INFO, &[info], 0);
        let file = file_access(e, &[]);
        vec![t, file]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_treeengine_assign_textures() {
    // Itself, an empty source, a larger source within and beyond the capacity, and a smaller one.
    Diff::new(entry!(
        0x00b2_db10,
        treeengine_parse::assign_textures(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        tp_world(e);
        e.register_double(TP_TEXTURES_CLEAR, quiet);
        e.register_double(TP_TEXTURES_DESTROY_RANGE, quiet);
        e.register_double(TP_TEXTURES_ASSIGN_RANGE, quiet);
        e.register_double(TP_TEXTURES_ASSIGN_CHECKED, |_, a| ret(a[2] + 2 * 0x54));
        e.register_double(TP_TEXTURES_CONSTRUCT_RANGE, |_, _| ret(0x7777_0000));
        e.register_double(TP_TEXTURES_BUY, |e, a| {
            e.mem.set_u32(a[0] + 0x0c, 0x8888_0000);
            ret(1)
        });
        let v = block(e, 0x18, &[]);
        let o = block(e, 0x18, &[]);
        match c.word(0) {
            0 => {
                vector(e, v, 0x54, &[], 2);
                vector(e, o, 0x54, &[], 2);
                return vec![v, v];
            }
            1 => {
                vector(e, v, 0x54, &[], 2);
                vector(e, o, 0x54, &[], 0);
            }
            2 => {
                vector(e, v, 0x54, &[&[1]], 3);
                vector(e, o, 0x54, &[&[1], &[2], &[3]], 3);
            }
            3 => {
                vector(e, v, 0x54, &[&[1]], 1);
                vector(e, o, 0x54, &[&[1], &[2], &[3]], 3);
            }
            _ => {
                vector(e, v, 0x54, &[&[1], &[2], &[3]], 3);
                vector(e, o, 0x54, &[&[1], &[2]], 2);
            }
        }
        vec![v, o]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_treeengine_erase_one() {
    // An element in the middle, one near the end and a position past the end (the checked path).
    Diff::new(entry!(
        0x00b2_def0,
        treeengine_parse::erase_one(Ptr, Ptr, u32, u32) -> Ptr
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        tp_world(e);
        e.register_double(TP_WORD_COPY, |e, a| {
            if a[1] > a[0] {
                let bytes = e.mem.bytes(a[0], a[1] - a[0]);
                e.mem.write(a[2], &bytes);
                ret(a[2] + bytes.len() as u32)
            } else {
                ret(a[2])
            }
        });
        let v = block(e, 0x18, &[]);
        vector(e, v, 4, &[&[10], &[20], &[30], &[40]], 4);
        let first = e.mem.u32(v + 0x0c);
        let out = block(e, 8, &[]);
        let position = match c.word(0) {
            0 => first + 4,
            1 => first + 8,
            _ => first + 20,
        };
        vec![v, out, 0, position]
    })
    .run()
    .assert_same();
}

// ---- The billboard leaf, the leaf info and the leaf lod (billboardleaf, leafinfo, leaflod) ----

const BL_CAMERA_CONSTRUCTOR: u32 = 0x00b3_f030;
const BL_CAMERA_DESTRUCTOR: u32 = 0x00b3_f0a0;
const BL_CAMERA_ASSIGN: u32 = 0x00b3_f0c0;
const BL_OPERATOR_DELETE: u32 = 0x0040_1030;
const BL_VEC3_SCALE_IN_PLACE: u32 = 0x00b2_8440;
const BL_PARSE_WORD: u32 = 0x00b3_ede0;
const BL_PARSE_VECTOR3: u32 = 0x00b3_ef80;
const BL_TEXTURE_VECTOR_CLEAR: u32 = 0x00b2_df90;
const BL_TEXTURE_COPY: u32 = 0x00b2_e680;
const BL_TEXTURE_VECTOR_INSERT: u32 = 0x00b3_dbd0;
const BL_TEXTURE_ITERATOR_ADVANCE: u32 = 0x00b3_e390;
const BL_TEXTURE_VECTOR_ERASE: u32 = 0x00b2_e250;
const BL_FTOL: u32 = 0x00ec_62c0;
const BL_RUNTIME_ERROR_FROM_STRING: u32 = 0x0044_a310;
const BL_STRING_FROM_C: u32 = 0x0044_a4c0;
const BL_TIME_OFFSET_RANGE: u32 = 0x0102_2958;
const BL_DEFAULT_COLOR: u32 = 0x0103_0ff0;
const BL_DEFAULT_COLOR_VARIANCE: u32 = 0x0101_df44;
const BL_DEFAULT_ORIGIN_X: u32 = 0x0101_6248;
const BL_DEFAULT_SIZE: u32 = 0x010a_587c;
const BL_DEFAULT_SIZE_USED: u32 = 0x0101_7b78;
const BL_STRING_NPOS: u32 = 0x0101_73f0;

/// The leaf-info globals the texture constructor reads.
fn bl_leaf_constants(e: &mut Engine) {
    e.map(0x0101_d000, 0x1000);
    e.mem.set_u32(BL_TIME_OFFSET_RANGE, 10000.0f32.to_bits());
    e.mem.set_u32(BL_DEFAULT_COLOR, 0.8f32.to_bits());
    e.mem.set_u32(BL_DEFAULT_COLOR_VARIANCE, 0.2f32.to_bits());
    e.mem.set_u32(BL_DEFAULT_ORIGIN_X, 0.5f32.to_bits());
    e.mem.set_u32(BL_DEFAULT_SIZE, 0.12f32.to_bits());
    e.mem.set_u32(BL_DEFAULT_SIZE_USED, 10.0f32.to_bits());
    e.mem.set_u32(BL_STRING_NPOS, u32::MAX);
}

/// A `CVec3` at `at` from three floats.
fn bl_vec3(e: &mut Engine, at: u32, values: [f32; 3]) {
    for (i, value) in values.iter().enumerate() {
        e.mem.set_f32(at + 4 * i as u32, *value);
    }
}

#[test]
fn speedtree_billboard_leaf_destructor() {
    Diff::new(entry!(
        0x00b3_f070,
        billboardleaf::cbillboard_leaf_scalar_deleting_destructor(
            Ptr<layout::CBillboardLeaf>,
            u32,
        )
            -> Ptr<layout::CBillboardLeaf>
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        world(e);
        e.register(BL_CAMERA_DESTRUCTOR, quiet);
        e.register(BL_OPERATOR_DELETE, quiet);
        let leaf = block(e, 0x4c, &[]);
        vec![leaf, c.word(0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_billboard_leaf_constructor() {
    Diff::new(entry!(
        0x00b4_0150,
        billboardleaf::fn_00b40150(Ptr<layout::CBillboardLeaf>) -> Ptr<layout::CBillboardLeaf>
    ))
    .tree()
    .inputs(&[Input::Word])
    .setup(|e, _| {
        world(e);
        e.register(BL_CAMERA_CONSTRUCTOR, quiet);
        vec![block(e, 0x4c, &[0xdead_beef; 0x13])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_billboard_leaf_get_color() {
    Diff::new(entry!(
        0x00b4_0430,
        billboardleaf::cbillboard_leaf_get_color(Ptr<layout::CBillboardLeaf>, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, c| {
        world(e);
        let leaf = block(e, 0x4c, &[]);
        e.mem.set_u32(leaf + 0x14, c.word(0));
        vec![leaf, block(e, 12, &[])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_billboard_leaf_set_color() {
    // A colour above 1, below 0, a NaN and an ordinary one, scaled and not.
    const SCENARIOS: [([f32; 3], u8); 6] = [
        ([2.0, -1.0, 0.5], 0),
        ([2.0, -1.0, 0.5], 255),
        ([0.0, 1.0, 1.0], 51),
        ([f32::NAN, 0.25, 0.75], 0),
        ([f32::NAN, 0.25, 0.75], 1),
        ([0.5, 0.5, 0.5], 1),
    ];
    Diff::new(entry!(
        0x00b4_04c0,
        billboardleaf::cbillboard_leaf_set_color(Ptr<layout::CBillboardLeaf>, Ptr, u8)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4, 5])])
    .setup(|e, c| {
        world(e);
        e.register(BL_FTOL, ftol_double);
        e.register(BL_VEC3_SCALE_IN_PLACE, |e, a| {
            for i in 0..3 {
                let value = e.mem.f32(a[0] + 4 * i) * f32::from_bits(a[1]);
                e.mem.set_f32(a[0] + 4 * i, value);
            }
            Ret::default()
        });
        let (values, scale) = SCENARIOS[c.word(0) as usize];
        let leaf = block(e, 0x4c, &[]);
        e.mem.set_u8(leaf + 0x18, scale);
        let color = block(e, 12, &[]);
        bl_vec3(e, color, values);
        vec![leaf, color, u32::from(scale != 0)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_billboard_leaf_adjust_static_lighting() {
    Diff::new(entry!(
        0x00b4_0210,
        billboardleaf::cbillboard_leaf_adjust_static_lighting(
            Ptr<layout::CBillboardLeaf>,
            Ptr,
            Ptr,
            f32,
        )
    ))
    .tree()
    .inputs(&[
        Input::Of(&[0, 1]),
        Input::Of(&[0]),
        Input::Of(&[0]),
        Input::F32,
    ])
    .setup(|e, c| {
        world(e);
        e.register(BL_FTOL, ftol_double);
        e.register(BL_VEC3_SCALE_IN_PLACE, |e, a| {
            for i in 0..3 {
                let value = e.mem.f32(a[0] + 4 * i) * f32::from_bits(a[1]);
                e.mem.set_f32(a[0] + 4 * i, value);
            }
            Ret::default()
        });
        let leaf = block(e, 0x4c, &[]);
        e.mem.set_u32(leaf + 0x14, c.word(0));
        e.mem.set_u8(leaf + 0x18, c.word(1) as u8);
        bl_vec3(e, leaf + 4, [1.0, 2.0, 3.0]);
        let a = block(e, 12, &[]);
        bl_vec3(e, a, [1.0, 0.0, 0.0]);
        let b = block(e, 12, &[]);
        bl_vec3(e, b, [0.0, 1.0, 0.0]);
        vec![leaf, a, b, c.f32(3).to_bits()]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_billboard_leaf_assign() {
    Diff::new(entry!(
        0x00b4_02d0,
        billboardleaf::fn_00b402d0(
            Ptr<layout::CBillboardLeaf>,
            Ptr<layout::CBillboardLeaf>,
        ) -> Ptr<layout::CBillboardLeaf>
    ))
    .tree()
    .inputs(&[Input::Word, Input::Word])
    .setup(|e, c| {
        world(e);
        e.register(BL_CAMERA_ASSIGN, quiet);
        let this = block(e, 0x4c, &[]);
        let other = if c.word(0) & 1 == 0 {
            this
        } else {
            block(e, 0x4c, &[])
        };
        e.mem.set_u8(other + 0x10, c.word(1) as u8);
        e.mem.set_u32(other + 0x14, c.word(1));
        e.mem.set_u8(other + 0x18, c.word(1) as u8);
        for (i, offset) in (0x1c..0x40).step_by(4).enumerate() {
            e.mem
                .set_u32(other + offset, c.word(1).wrapping_add(i as u32));
        }
        e.mem.set_u8(other + 0x40, c.word(1) as u8);
        e.mem.set_u32(other + 0x44, c.word(1));
        e.mem.set_u32(other + 0x48, c.word(1) as i32 as u32);
        vec![this, other]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_billboard_leaf_copy() {
    Diff::new(entry!(
        0x00b4_03a0,
        billboardleaf::fn_00b403a0(Ptr<layout::CBillboardLeaf>) -> Ptr<layout::CBillboardLeaf>
    ))
    .tree()
    .inputs(&[Input::Word])
    .setup(|e, c| {
        world(e);
        e.register(OPERATOR_NEW, |e, a| ret(e.mem.alloc(a[0].max(4))));
        e.register(BL_CAMERA_CONSTRUCTOR, quiet);
        e.register(BL_CAMERA_ASSIGN, quiet);
        let leaf = block(e, 0x4c, &[]);
        e.mem.set_u32(leaf + 0x14, c.word(0));
        e.mem.set_u32(leaf + 0x44, c.word(0));
        e.mem.set_u32(leaf + 0x48, c.word(0));
        vec![leaf]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_billboard_leaf_parse() {
    // Every field, then an unknown tag (the throw).
    const TAGS: [&[u32]; 2] = [
        &[
            0x1b5e, 0x1b5f, 0x1b60, 0x1b62, 0x1b63, 0x1b64, 0x1b65, 77, 0x1b67, 0x1b68, 0x1b5d,
        ],
        &[0x1b61],
    ];
    Diff::new(entry!(
        0x00b4_05c0,
        billboardleaf::cbillboard_leaf_parse(
            Ptr<layout::CTreeFileAccess>,
        ) -> Ptr<layout::CBillboardLeaf>
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1])])
    .expect_stops(|case| case.word(0) == 1)
    .setup(|e, c| {
        tp_world(e);
        e.register(BL_CAMERA_CONSTRUCTOR, quiet);
        scripted_words(e, TP_PARSE_INT, TAGS[c.word(0) as usize]);
        e.register(BL_PARSE_WORD, |_, _| ret(0xcafe));
        scripted_floats(e, TP_PARSE_FLOAT, &[0x4248_0000]);
        let mut vector = 0;
        e.register_double(BL_PARSE_VECTOR3, move |e, a| {
            for i in 0..3 {
                e.mem.set_f32(a[1] + 4 * i, (vector * 3 + i + 1) as f32);
            }
            vector += 1;
            ret(a[1])
        });
        vec![file_access(e, &[5, 6, 7, 8, 255])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_billboard_leaf_read_byte() {
    Diff::new(entry!(
        0x00b4_0800,
        billboardleaf::fn_00b40800(Ptr<layout::CTreeFileAccess>) -> u8
    ))
    .tree()
    .inputs(&[Input::Word, Input::Of(&[0, 1, 3, 4])])
    .setup(|e, c| {
        world(e);
        let file = file_access(e, &[10, 20, 30]);
        e.mem.set_u32(file, c.word(1));
        vec![file]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_leaf_texture_constructor() {
    Diff::new(entry!(
        0x00b3_d720,
        leafinfo::fn_00b3d720(Ptr<layout::SIdvLeafTexture>) -> Ptr<layout::SIdvLeafTexture>
    ))
    .tree()
    .inputs(&[Input::Word])
    .setup(|e, _| {
        world(e);
        bl_leaf_constants(e);
        e.register(STRING_TIDY, quiet);
        vec![block(e, 0x54, &[0xdead_beef; 0x15])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_leaf_info_init_tables() {
    Diff::new(entry!(
        0x00b3_cf40,
        leafinfo::sidv_leaf_info_init_tables(Ptr<layout::SIdvLeafInfo>, i32)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4]), Input::Of(&[0, 1, 2])])
    .setup(|e, c| {
        world(e);
        bl_leaf_constants(e);
        e.register(OPERATOR_NEW, |e, a| {
            let size = a[0].clamp(4, 0x2000);
            ret(e.mem.alloc(size))
        });
        e.register(0x00aa_7830, quiet);
        let info = block(e, 0x58, &[]);
        e.mem.set_i32(info + 0x40, (c.word(0) % 3) as i32);
        e.mem.set_i32(info + 0x44, (c.word(0) / 3) as i32);
        vec![info, c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_leaf_texture_vector_resize() {
    // Grow, shrink, same size and a reversed vector (the erase path).
    Diff::new(entry!(
        0x00b3_d910,
        leafinfo::texture_vector_resize(Ptr, u32, leafinfo::LeafTextureArg)
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        world(e);
        e.register(STRING_TIDY, quiet);
        e.register(BL_TEXTURE_VECTOR_INSERT, |e, a| {
            let last = e.mem.u32(a[0] + 0x10);
            e.mem.set_u32(a[0] + 0x10, last + a[3] * 0x54);
            Ret::default()
        });
        e.register(BL_TEXTURE_ITERATOR_ADVANCE, |e, a| {
            let position = e.mem.u32(a[0] + 4);
            e.mem.set_u32(a[0] + 4, position + a[1] * 0x54);
            Ret::default()
        });
        e.register(BL_TEXTURE_VECTOR_ERASE, quiet);
        let vector = block(e, 0x18, &[]);
        let elements = heap(e, 0x54 * 8, &[]);
        e.mem.set_u32(vector, 0x7000);
        e.mem.set_u32(vector + 0x0c, elements);
        let (size, new_size) = match c.word(0) {
            0 => (1, 4),
            1 => (4, 1),
            2 => (2, 2),
            _ => (0, 0),
        };
        if c.word(0) == 3 {
            // The last pointer before the first: a negative size the unsigned compare
            // sees as huge, so the erase path runs.
            e.mem.set_u32(vector + 0x10, elements - 0x54 * 2);
        } else {
            e.mem.set_u32(vector + 0x10, elements + 0x54 * size);
        }
        e.mem.set_u32(vector + 0x14, elements + 0x54 * 8);
        let mut value = Vec::with_capacity(21);
        for i in 0..21u32 {
            value.push(0x100 + i);
        }
        let mut words = vec![vector, new_size];
        words.extend(value);
        words
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_leaf_info_parse_general() {
    Diff::new(entry!(
        0x00b3_d1b0,
        leafinfo::sidv_leaf_info_parse(Ptr<layout::SIdvLeafInfo>, Ptr)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1])])
    .expect_stops(|case| case.word(0) == 1)
    .setup(|e, c| {
        tp_world(e);
        bl_leaf_constants(e);
        let ints: &[u32] = if c.word(0) == 0 {
            &[
                0xbb8, 0xbb9, 7, 0xbba, 0xbbb, 0xbbc, 0xbbd, 0xbbe, 0xbbf, 0xbc0, 3, 0xbc1, 0xbc2,
                0x3ed,
            ]
        } else {
            &[0]
        };
        scripted_words(e, TP_PARSE_INT, ints);
        scripted_floats(
            e,
            TP_PARSE_FLOAT,
            &[1.5f32, 0.25, 9.0, 8.0, 0.75, 0.5].map(f32::to_bits),
        );
        e.register(BL_PARSE_VECTOR3, |e, a| {
            for i in 0..3 {
                e.mem.set_f32(a[1] + 4 * i, (i + 1) as f32);
            }
            ret(a[1])
        });
        vec![block(e, 0x58, &[]), file_access(e, &[0, 0, 1])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_leaf_info_parse_textures() {
    Diff::new(entry!(
        0x00b3_d1b0,
        leafinfo::sidv_leaf_info_parse(Ptr<layout::SIdvLeafInfo>, Ptr)
    ))
    .tree()
    .inputs(&[Input::Of(&[0])])
    .setup(|e, _| {
        tp_world(e);
        bl_leaf_constants(e);
        let ints = [
            0x3f1, 99, 2, // the block: a dropped value, two textures
            5, 0xfa0, 0xfa1, 0xfa2, 0xfa3, 0xfa4, 0xfa5, 0xfa6, 0xfa7, 0x3f0, // texture 0
            6, 0xfa3, 0x3f0, // texture 1
            0x3f2, 0x3ed, // the dropped end tag, the end
        ];
        scripted_words(e, TP_PARSE_INT, &ints);
        scripted_floats(e, TP_PARSE_FLOAT, &[0.125f32.to_bits(), 9.5f32.to_bits()]);
        let mut vector = 0;
        e.register_double(BL_PARSE_VECTOR3, move |e, a| {
            for i in 0..3 {
                e.mem.set_f32(a[1] + 4 * i, (vector * 3 + i + 1) as f32);
            }
            vector += 1;
            ret(a[1])
        });
        e.register(BL_TEXTURE_VECTOR_CLEAR, quiet);
        e.register_double(BL_TEXTURE_VECTOR_INSERT, |e, a| {
            let last = e.mem.u32(a[0] + 0x10);
            e.mem.set_u32(a[0] + 0x10, last + a[3] * 0x54);
            Ret::default()
        });
        e.register(BL_TEXTURE_COPY, quiet);
        let info = block(e, 0x58, &[]);
        let elements = heap(e, 0x54 * 2, &[]);
        e.mem.set_u32(info + 0x1c, elements);
        e.mem.set_u32(info + 0x20, elements);
        vec![info, file_access(e, &[1])]
    })
    .run()
    .assert_same();
}

#[test]
fn speedtree_leaf_lod_length_error() {
    Diff::new(entry!(0x00b4_29d0, leaflod::fn_00b429d0(Ptr)))
        .tree()
        .inputs(&[Input::Word])
        .expect_stops(|_| true)
        .setup(|e, _| {
            world(e);
            e.register(BL_STRING_FROM_C, quiet);
            e.register(BL_RUNTIME_ERROR_FROM_STRING, quiet);
            e.register(TP_CXX_THROW, |_, a| {
                std::panic::resume_unwind(Box::new(engine_core::cxx_exception::Thrown {
                    object: a[0],
                    throw_info: a[1],
                }))
            });
            vec![block(e, 4, &[])]
        })
        .run()
        .assert_same();
}

// ---- Newran random (robertdavies_random) ----

const R_FTOL: u32 = 0x00ec_62c0;
const R_OPERATOR_NEW: u32 = 0x0040_1000;
const R_OPERATOR_DELETE: u32 = 0x0040_1030;
const R_STRING_FROM_C: u32 = 0x0044_a4c0;
const R_RUNTIME_ERROR: u32 = 0x0044_a310;
const R_CXX_THROW: u32 = 0x00ec_7894;
const R_EXP: u32 = 0x00ec_ae30;
const R_STATE: u32 = 0x011f_9120;
const R_TABLE: u32 = 0x011f_8f20;
const R_RAW_SCALE: u32 = 0x0102_29b8;
const R_TABLE_SIZE: u32 = 0x0102_e430;
const R_SEED_SCALE: u32 = 0x010a_5990;
const R_ZERO: u32 = 0x0101_2060;
const R_HALF: u32 = 0x0101_1588;
const R_TWO: u32 = 0x0101_1590;
const R_DENSITY_CUTOFF: u32 = 0x0102_40b0;
const R_NORMAL_FACTOR: u32 = 0x010a_5a78;
const R_MINUS_ONE: u32 = 0x0101_2054;
const R_BUILD_STEP_SYMMETRIC: u32 = 0x0101_3ea4;
const R_BUILD_STEP_ONE_SIDED: u32 = 0x0102_d934;
const R_NORMAL_VTABLE: u32 = 0x010a_5a2c;
const R_NORMAL_COUNT: u32 = 0x011f_912c;
const R_NORMAL_XI: u32 = 0x011f_9128;
const R_NORMAL_SX: u32 = 0x011f_8f18;
const R_NORMAL_SFX: u32 = 0x011f_8f1c;
const R_DENSITY_DOUBLE: u32 = 0x0900_0100;
const R_DENSITY_COUNT: u32 = LOG + 0x300;
const R_THROWN_OBJECT: u32 = LOG + 0x200;

/// The Newran world: the shared one plus the generator's statics, its constants and a truncating
/// `_ftol2_sse`.
fn random_world(e: &mut Engine) {
    world(e);
    e.map(0x011f_9000, 0x1000);
    e.map(0x0102_4000, 0x1000);
    e.map(0x0102_d000, 0x1000);
    e.map(0x0102_e000, 0x1000);
    e.set_global(R_RAW_SCALE, 1.0f64 / 2147483648.0);
    e.set_global(R_TABLE_SIZE, 128.0f64);
    e.set_global(R_SEED_SCALE, 2147483648.0f64);
    e.set_global(R_ZERO, 0.0f64);
    e.set_global(R_HALF, 0.5f64);
    e.set_global(R_TWO, 2.0f64);
    e.set_global(R_DENSITY_CUTOFF, 8.0f64);
    e.set_global(R_NORMAL_FACTOR, 0.3989422804014327f64);
    e.set_global(R_MINUS_ONE, -1.0f32);
    e.set_global(R_BUILD_STEP_SYMMETRIC, 0.01f32);
    e.set_global(R_BUILD_STEP_ONE_SIDED, 0.02f32);
    e.put_vtable(0x0900_0000, &[0, 0, 0, R_DENSITY_DOUBLE]);
    e.register(R_FTOL, |_, a| ret(dbl(a, 0) as i32 as u32));
}

/// A `PosGen`-shaped object with the test vtable.
fn r_object(e: &mut Engine) -> Ptr<random::PosGen> {
    let this: Ptr<random::PosGen> = e.new_object();
    e.set(this, random::PosGen::vtable, 0x0900_0000);
    this
}

/// A ready `PosGen` with four segments [0,1,2,3,4] and the given densities at the five boundaries.
fn r_ready(e: &mut Engine, densities: [f32; 5]) -> Ptr<random::PosGen> {
    let this = r_object(e);
    let sx = e.mem.alloc(20);
    let sfx = e.mem.alloc(20);
    for i in 0..5u32 {
        e.mem.set_f32(sx + 4 * i, i as f32);
        e.mem.set_f32(sfx + 4 * i, densities[i as usize]);
    }
    e.set(this, random::PosGen::xi, 4.0);
    e.set(this, random::PosGen::sx, Ptr::new(sx));
    e.set(this, random::PosGen::sfx, Ptr::new(sfx));
    e.set(this, random::PosGen::NotReady, false);
    this
}

/// The generator state and table so the next uniform samples are the given ones: slots
/// 0, 96 and 68 answer the first three (the Park-Miller sequence from 1 picks those slots), slots
/// 6, 86 and 49 the next three.
fn r_scripted(e: &mut Engine, samples: [f32; 6]) {
    e.set_global(R_STATE, 1.0f64);
    for (slot, value) in [0, 96, 68, 6, 86, 49].into_iter().zip(samples) {
        e.mem.set_f32(R_TABLE + 4 * slot, value);
    }
}

/// A density double that answers the given values in order (the last repeated), counted in the
/// engine's memory so every case starts again.
fn r_density_values(e: &mut Engine, values: Vec<f32>) {
    e.mem.set_u32(R_DENSITY_COUNT, 0);
    e.register_double(R_DENSITY_DOUBLE, move |e, _| {
        let n = e.mem.u32(R_DENSITY_COUNT) as usize;
        e.mem.set_u32(R_DENSITY_COUNT, n as u32 + 1);
        Ret {
            st0: f64::from(values[n.min(values.len() - 1)]),
            ..Ret::default()
        }
    });
}

/// A density double that answers by the point asked about: 1 below `stop`, 0 from it on.
fn r_density_until(e: &mut Engine, stop: f32) {
    e.register_double(R_DENSITY_DOUBLE, move |_, a| Ret {
        st0: if f32::from_bits(a[1]) < stop {
            1.0
        } else {
            0.0
        },
        ..Ret::default()
    });
}

/// Doubles for the throw machinery of the `runtime_error` throws, with deterministic bytes in the
/// temporaries so the calls compare.
fn r_runtime_throw(e: &mut Engine) {
    e.register_double(R_STRING_FROM_C, |e, a| {
        for i in 0..7u32 {
            e.mem.set_u32(a[0] + 4 * i, 0x5a5a_0000 + i);
        }
        ret(a[0])
    });
    e.register_double(R_RUNTIME_ERROR, |e, a| {
        for i in 0..10u32 {
            e.mem.set_u32(a[0] + 4 * i, 0x6b6b_0000 + i);
        }
        ret(a[0])
    });
    e.register_double(R_CXX_THROW, |_, a| {
        std::panic::resume_unwind(Box::new(engine_core::cxx_exception::Thrown {
            object: R_THROWN_OBJECT,
            throw_info: a[1],
        }))
    });
}

/// The real `operator new`, handing out real blocks.
fn r_allocator(e: &mut Engine) {
    e.register(R_OPERATOR_NEW, |e, a| ret(e.mem.alloc(a[0])));
}

#[test]
fn robertdavies_random_raw() {
    // 1 is the ordinary step; 127773 makes the step negative and adds the modulus.
    Diff::new(entry!(0x00b4_3310, random::random_raw() -> f32))
        .tree()
        .inputs(&[])
        .setup(|e, _| {
            random_world(e);
            e.set_global(R_STATE, 127773.0f64);
            vec![]
        })
        .run()
        .assert_same();
}

#[test]
fn robertdavies_random_density() {
    Diff::new(entry!(0x00b4_3390, random::random_density(Ptr, u32) -> f32))
        .tree()
        .inputs(&[Input::Flag, Input::Word])
        .setup(|e, _| {
            random_world(e);
            vec![0, 0]
        })
        .run()
        .assert_same();
}

#[test]
fn robertdavies_random_next() {
    // 0 is the never-seeded state (it throws); 1 is seeded with scripted slots.
    Diff::new(entry!(0x00b4_33a0, random::random_next(Ptr) -> f32))
        .tree()
        .inputs(&[Input::Flag])
        .expect_stops(|c| c.word(0) == 0)
        .setup(|e, c| {
            random_world(e);
            r_runtime_throw(e);
            if c.word(0) == 0 {
                e.set_global(R_STATE, 0.0f64);
            } else {
                r_scripted(e, [0.5, 0.25, 0.5, 0.0, 0.0, 0.0]);
            }
            vec![0]
        })
        .run()
        .assert_same();
}

#[test]
fn robertdavies_random_index_check() {
    Diff::new(entry!(0x00b4_3480, random::fn_00b43480(u32)))
        .tree()
        .inputs(&[Input::Word])
        .setup(|e, c| {
            random_world(e);
            vec![c.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn robertdavies_random_load() {
    Diff::new(entry!(0x00b4_3490, random::random_load(Ptr)))
        .tree()
        .inputs(&[Input::Flag])
        .expect_stops(|_| true)
        .setup(|e, _| {
            random_world(e);
            r_runtime_throw(e);
            vec![0]
        })
        .run()
        .assert_same();
}

#[test]
fn robertdavies_random_set() {
    // Seeds inside (0, 1) and NaN seed; 0, 1, negative and infinite seeds throw.
    Diff::new(entry!(0x00b4_3510, random::random_set(f64)))
        .tree()
        .inputs(&[Input::F64])
        .expect_stops(|c| {
            let seed = c.f64(0);
            1.0 <= seed || 0.0 >= seed
        })
        .setup(|e, c| {
            random_world(e);
            r_runtime_throw(e);
            vec![c.words()[0], c.words()[1]]
        })
        .run()
        .assert_same();
}

#[test]
fn robertdavies_random_set_long() {
    Diff::new(entry!(0x00b4_35f0, random::random_set_long(i32)))
        .tree()
        .inputs(&[Input::Word])
        .setup(|e, c| {
            random_world(e);
            vec![c.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn robertdavies_pos_gen_construct() {
    Diff::new(entry!(
        0x00b4_3630,
        random::pos_gen_construct(Ptr<random::PosGen>) -> Ptr<random::PosGen>
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, _| {
        random_world(e);
        let this: Ptr<random::PosGen> = e.new_object();
        e.mem.set_u32(this.addr() + 4, 0x4000_0000);
        e.mem.set_u32(this.addr() + 8, 0x1111);
        e.mem.set_u32(this.addr() + 12, 0x2222);
        vec![this.addr()]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_pos_gen_mean() {
    Diff::new(entry!(
        0x00b4_3680,
        random::pos_gen_mean(Ptr<random::PosGen>, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, _| {
        random_world(e);
        let this = r_object(e);
        let result = e.mem.alloc(8);
        e.mem.set_u32(result, 0xffff_ffff);
        vec![this.addr(), result]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_pos_gen_destruct() {
    // Not ready frees nothing; ready frees both tables.
    Diff::new(entry!(
        0x00b4_36b0,
        random::pos_gen_destruct(Ptr<random::PosGen>)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        random_world(e);
        e.register(R_OPERATOR_DELETE, quiet);
        let this = r_object(e);
        e.set(this, random::PosGen::NotReady, c.word(0) == 0);
        e.set(this, random::PosGen::sx, Ptr::new(0x1000));
        e.set(this, random::PosGen::sfx, Ptr::new(0x2000));
        vec![this.addr()]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_pos_gen_build() {
    // 0 one-sided valid, 1 never reaches zero (too large), 2 stops too early (too small),
    // 3 symmetric valid.
    Diff::new(entry!(
        0x00b4_3710,
        random::pos_gen_build(Ptr<random::PosGen>, u8)
    ))
    .tree()
    .goes_by_address(&[0x0044_a730])
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .expect_stops(|c| matches!(c.word(0), 1 | 2))
    .setup(|e, c| {
        random_world(e);
        k_parse_world(e);
        r_allocator(e);
        match c.word(0) {
            0 => r_density_until(e, 1.09),
            1 => r_density_until(e, f32::INFINITY),
            2 => r_density_until(e, 0.05),
            _ => r_density_until(e, 0.549),
        }
        let this = r_object(e);
        vec![this.addr(), c.word(0).min(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_pos_gen_next() {
    // 0 accepts under the next density, 1 the density decides, 2 a NaN density accepts,
    // 3 rejects once and retries, 4 builds the tables first.
    Diff::new(entry!(
        0x00b4_3910,
        random::pos_gen_next(Ptr<random::PosGen>) -> f32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        random_world(e);
        r_allocator(e);
        let scenario = c.word(0);
        let densities = match scenario {
            1 | 2 => [1.0, 1.0, 1.0, 0.25, 0.25],
            3 => [1.0, 1.0, 1.0, 0.25, 0.25],
            _ => [1.0; 5],
        };
        if scenario == 4 {
            r_scripted(e, [0.0; 6]);
            r_density_until(e, 1.09);
            let this = r_object(e);
            e.set(this, random::PosGen::NotReady, true);
            return vec![this.addr()];
        }
        let samples = match scenario {
            3 => [0.5, 0.25, 0.5, 0.0, 0.5, 0.0],
            _ => [0.5, 0.25, 0.5, 0.0, 0.0, 0.0],
        };
        r_scripted(e, samples);
        match scenario {
            1 => r_density_values(e, vec![0.9]),
            2 => r_density_values(e, vec![f32::NAN]),
            3 => r_density_values(e, vec![0.1, 0.2]),
            _ => r_density_values(e, vec![0.0]),
        }
        let this = r_ready(e, densities);
        vec![this.addr()]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_sym_gen_next() {
    // 0 reflects a sample above one half, 1 keeps the sign, 2 a NaN density accepts,
    // 3 rejects once and restores the sign, 4 builds the symmetric tables first.
    Diff::new(entry!(
        0x00b4_39e0,
        random::sym_gen_next(Ptr<random::PosGen>) -> f32
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3, 4])])
    .setup(|e, c| {
        random_world(e);
        r_allocator(e);
        let scenario = c.word(0);
        if scenario == 4 {
            r_scripted(e, [0.0; 6]);
            r_density_until(e, 0.549);
            let this = r_object(e);
            e.set(this, random::PosGen::NotReady, true);
            return vec![this.addr()];
        }
        let samples = match scenario {
            0 => [0.75, 0.5, 0.5, 0.0, 0.0, 0.0],
            1 => [0.5, 0.5, 0.5, 0.0, 0.0, 0.0],
            2 => [0.25, 0.25, 0.5, 0.0, 0.0, 0.0],
            _ => [0.75, 0.5, 0.5, 0.0, 0.5, 0.0],
        };
        r_scripted(e, samples);
        let densities = match scenario {
            2 => [1.0, 1.0, 0.25, 0.25, 0.25],
            3 => [1.0, 1.0, 0.25, 1.0, 1.0],
            _ => [1.0; 5],
        };
        match scenario {
            2 => r_density_values(e, vec![f32::NAN]),
            3 => r_density_values(e, vec![0.1]),
            _ => r_density_values(e, vec![0.0]),
        }
        let this = r_ready(e, densities);
        vec![this.addr()]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_normal_construct() {
    // 0 builds the tables, 1 shares the ones already built.
    Diff::new(entry!(
        0x00b4_3ae0,
        random::normal_construct(Ptr<random::PosGen>) -> Ptr<random::PosGen>
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        random_world(e);
        r_allocator(e);
        e.put_vtable(R_NORMAL_VTABLE, &[0, 0, 0, R_DENSITY_DOUBLE]);
        r_density_until(e, 0.549);
        if c.word(0) != 0 {
            e.set_global(R_NORMAL_COUNT, 1u32);
            e.set_global(R_NORMAL_XI, 110.0f32);
            e.set_global(R_NORMAL_SX, 0x1111u32);
            e.set_global(R_NORMAL_SFX, 0x2222u32);
        }
        let this: Ptr<random::PosGen> = e.new_object();
        vec![this.addr()]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_normal_mean() {
    Diff::new(entry!(
        0x00b4_3bc0,
        random::normal_mean(Ptr<random::PosGen>, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, _| {
        random_world(e);
        let result = e.mem.alloc(8);
        e.mem.set_u32(result + 4, 7);
        vec![0, result]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_normal_variance() {
    Diff::new(entry!(
        0x00b4_3bf0,
        random::normal_variance(Ptr<random::PosGen>, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, _| {
        random_world(e);
        let result = e.mem.alloc(8);
        e.mem.set_u32(result + 4, 7);
        vec![0, result]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_normal_scalar_deleting_destructor() {
    // One Normal left or another still alive; bit 0 of the flags deletes or not.
    Diff::new(entry!(
        0x00b4_3c20,
        random::normal_scalar_deleting_destructor(Ptr<random::PosGen>, u32) -> Ptr<random::PosGen>
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Flag])
    .setup(|e, c| {
        random_world(e);
        e.register(R_OPERATOR_DELETE, quiet);
        e.set_global(R_NORMAL_COUNT, if c.word(0) == 0 { 1u32 } else { 2u32 });
        let this = r_object(e);
        e.set(this, random::PosGen::NotReady, false);
        e.set(this, random::PosGen::sx, Ptr::new(0x1000));
        e.set(this, random::PosGen::sfx, Ptr::new(0x2000));
        vec![this.addr(), c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_destructor_thunk() {
    Diff::new(entry!(
        0x00b4_3c50,
        random::fn_00b43c50(Ptr<random::PosGen>)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        random_world(e);
        e.register(R_OPERATOR_DELETE, quiet);
        let this = r_object(e);
        e.set(this, random::PosGen::NotReady, c.word(0) == 0);
        e.set(this, random::PosGen::sx, Ptr::new(0x1000));
        e.set(this, random::PosGen::sfx, Ptr::new(0x2000));
        vec![this.addr()]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_pos_gen_scalar_deleting_destructor() {
    Diff::new(entry!(
        0x00b4_3c70,
        random::pos_gen_scalar_deleting_destructor(Ptr<random::PosGen>, u32) -> Ptr<random::PosGen>
    ))
    .tree()
    .inputs(&[Input::Flag, Input::Flag])
    .setup(|e, c| {
        random_world(e);
        e.register(R_OPERATOR_DELETE, quiet);
        let this = r_object(e);
        e.set(this, random::PosGen::NotReady, c.word(0) == 0);
        e.set(this, random::PosGen::sx, Ptr::new(0x1000));
        e.set(this, random::PosGen::sfx, Ptr::new(0x2000));
        vec![this.addr(), c.word(1)]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_normal_destruct() {
    // The last Normal frees the shared tables; one with others left marks itself not ready.
    Diff::new(entry!(
        0x00b4_3ca0,
        random::normal_destruct(Ptr<random::PosGen>)
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        random_world(e);
        e.register(R_OPERATOR_DELETE, quiet);
        e.set_global(R_NORMAL_COUNT, if c.word(0) == 0 { 1u32 } else { 2u32 });
        let this = r_object(e);
        e.set(this, random::PosGen::NotReady, false);
        e.set(this, random::PosGen::sx, Ptr::new(0x1000));
        e.set(this, random::PosGen::sfx, Ptr::new(0x2000));
        vec![this.addr()]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_normal_density() {
    Diff::new(entry!(
        0x00b4_3ce0,
        random::normal_density(Ptr<random::PosGen>, f32) -> f32
    ))
    .tree()
    .inputs(&[Input::F32])
    .setup(|e, c| {
        random_world(e);
        e.register(R_EXP, |_, a| ret_f(dbl(a, 0).exp()));
        vec![0, c.f32(0).to_bits()]
    })
    .run()
    .assert_same();
}

#[test]
fn robertdavies_random_name() {
    Diff::new(entry!(0x00b4_3d60, random::random_name(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            random_world(e);
            vec![0]
        })
        .run()
        .assert_same();
}

#[test]
fn robertdavies_uniform_name() {
    Diff::new(entry!(0x00b4_3d70, random::uniform_name(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            random_world(e);
            vec![0]
        })
        .run()
        .assert_same();
}

#[test]
fn robertdavies_normal_name() {
    Diff::new(entry!(0x00b4_3d80, random::normal_name(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            random_world(e);
            vec![0]
        })
        .run()
        .assert_same();
}

#[test]
fn robertdavies_pos_gen_name() {
    Diff::new(entry!(0x00b4_3d90, random::pos_gen_name(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            random_world(e);
            vec![0]
        })
        .run()
        .assert_same();
}

#[test]
fn robertdavies_sym_gen_name() {
    Diff::new(entry!(0x00b4_3da0, random::sym_gen_name(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            random_world(e);
            vec![0]
        })
        .run()
        .assert_same();
}

// ---- IDV random front end (idvrandom) ----

const I_TIME64: u32 = 0x00ec_adda;
const I_SEEDED: u32 = 0x011f_8eb8;
const I_SEED_RANGE_END: u32 = 0x0107_dd24;
const I_MEAN: u32 = 0x0101_6248;
const I_VARIANCE: u32 = 0x010a_58ec;
const I_ONE: u32 = 0x0101_2070;

/// The Newran world plus the IDV front end's constants: the range `Reseed` draws its time seed
/// from.
fn idv_random_world(e: &mut Engine) {
    random_world(e);
    e.map(0x0107_d000, 0x1000);
    e.set_global(I_SEED_RANGE_END, 2147483648.0f32);
}

#[test]
fn idvrandom_constructor() {
    // Never seeded seeds from the clock; seeded draws from the generator already running.
    Diff::new(entry!(
        0x00b3_f100,
        idvrandom::cidv_random_constructor(Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, c| {
        idv_random_world(e);
        e.mem.set_u8(I_SEEDED, u8::from(c.word(0) != 0));
        e.mem.set_f32(R_TABLE, 0.5);
        e.register_double(I_TIME64, |_, _| ret(2_000_000_000));
        vec![0x1234]
    })
    .run()
    .assert_same();
}

#[test]
fn idvrandom_get_uniform() {
    // The draw from the shared generator scaled and offset by the two floats.
    Diff::new(entry!(
        0x00b3_f130,
        idvrandom::cidv_random_get_uniform(Ptr, f32, f32) -> f32
    ))
    .tree()
    .inputs(&[
        Input::Flag,
        Input::F32Swept(0x3f9d_70a4),
        Input::F32Swept(0xbf40_0000),
    ])
    .setup(|e, c| {
        idv_random_world(e);
        e.mem.set_f32(R_TABLE, 0.25);
        vec![0, bits(c, 1), bits(c, 2)]
    })
    .run()
    .assert_same();
}

#[test]
fn idvrandom_reseed() {
    // -1 seeds from the clock (seeded or not, the clock above or below the draw); any other seed
    // is the integer seed, 1 or less becoming 1.
    Diff::new(entry!(0x00b3_f160, idvrandom::cidv_random_reseed(Ptr, i32)))
        .tree()
        .inputs(&[
            Input::Flag,
            Input::Of(&[u32::MAX, 0, 1, 2, 5, 0xffff_fffe]),
            Input::Of(&[1000, 2_000_000_000]),
        ])
        .setup(|e, c| {
            idv_random_world(e);
            e.mem.set_u8(I_SEEDED, u8::from(c.word(0) != 0));
            e.mem.set_f32(R_TABLE, 0.5);
            let now = c.word(2);
            e.register_double(I_TIME64, move |_, _| ret(now));
            vec![0x1234, c.word(1)]
        })
        .run()
        .assert_same();
}

#[test]
fn idvrandom_random_mean() {
    Diff::new(entry!(0x00b3_f210, idvrandom::random_mean(Ptr, Ptr) -> Ptr))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            idv_random_world(e);
            e.set_global(I_MEAN, 0.5f32);
            let result = e.mem.alloc(8);
            e.mem.set_u32(result + 4, 9);
            vec![0, result]
        })
        .run()
        .assert_same();
}

#[test]
fn idvrandom_random_variance() {
    Diff::new(entry!(
        0x00b3_f240,
        idvrandom::random_variance(Ptr, Ptr) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Flag])
    .setup(|e, _| {
        idv_random_world(e);
        e.set_global(I_VARIANCE, f32::from_bits(0x3daa_aaab));
        let result = e.mem.alloc(8);
        e.mem.set_u32(result + 4, 9);
        vec![0, result]
    })
    .run()
    .assert_same();
}

#[test]
fn idvrandom_constant_one() {
    Diff::new(entry!(0x00b3_f270, idvrandom::fn_00b3f270(Ptr) -> u32))
        .tree()
        .inputs(&[Input::Flag])
        .setup(|e, _| {
            idv_random_world(e);
            vec![0]
        })
        .run()
        .assert_same();
}

#[test]
fn idvrandom_uniform_next() {
    Diff::new(entry!(0x00b3_f280, idvrandom::uniform_next(Ptr) -> f64))
        .tree()
        .inputs(&[Input::Word])
        .setup(|e, c| {
            idv_random_world(e);
            e.mem.set_f32(R_TABLE, 0.375);
            vec![c.word(0)]
        })
        .run()
        .assert_same();
}

#[test]
fn idvrandom_uniform_density() {
    // On [0, 1] it is 1; outside it 0; NaN stays inside.
    Diff::new(entry!(
        0x00b3_f2a0,
        idvrandom::uniform_density(Ptr, f32) -> f32
    ))
    .tree()
    .inputs(&[Input::Flag, Input::F32])
    .setup(|e, c| {
        idv_random_world(e);
        e.set_global(I_ONE, 1.0f64);
        vec![0, bits(c, 1)]
    })
    .run()
    .assert_same();
}

#[test]
fn idvrandom_scalar_deleting_destructor() {
    // Bit 0 of the flags deletes; the vtable is stored either way.
    Diff::new(entry!(
        0x00b3_f2e0,
        idvrandom::random_scalar_deleting_destructor(Ptr, u32) -> Ptr
    ))
    .tree()
    .inputs(&[Input::Of(&[0, 1, 2, 3])])
    .setup(|e, c| {
        idv_random_world(e);
        e.register(R_OPERATOR_DELETE, quiet);
        let this = e.mem.alloc(4);
        vec![this, c.word(0)]
    })
    .run()
    .assert_same();
}
