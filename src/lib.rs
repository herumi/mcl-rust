//! mcl_rust is a Rust binding of [mcl](https://github.com/herumi/mcl),
//! a portable and fast pairing-based cryptography library.
//!
//! It provides the optimal ate pairing `e: G1 x G2 -> GT` over BN curves and
//! BLS12 curves, where
//! - [`Fp`] : a finite field of prime order `p`, over which the elliptic curve `E` is defined.
//! - [`Fr`] : a finite field of prime order `r`.
//! - [`G1`] : the cyclic subgroup of `E(Fp)` of order `r`.
//! - [`G2`] : the cyclic subgroup of `E'(Fp^2)` of order `r`, where `E'` is a
//!   twist of `E`.
//! - [`GT`] : the cyclic subgroup of `Fp12` of order `r`.
//!
//! `G1` and `G2` are treated as additive groups and `GT` is treated as a multiplicative group.
//!
//! Call [`init`] once before using any other function.
//!
//! # Main operations
//! Most of the operations are methods of the types.
//! - Multi-scalar multiplication (MSM): [`G1::mul_vec`], [`G2::mul_vec`], and the multi-threaded [`G1::mul_vec_mt`], [`G2::mul_vec_mt`]
//! - Scalar multiplication: [`G1::mul`], [`G2::mul`], and [`GT::pow`] for `GT`
//! - Pairing: [`pairing`], or [`miller_loop`] and [`final_exp`] to compute a product of pairings
//! - Hashing to a group: [`G1::set_hash_of`], [`G2::set_hash_of`]
//! - Serialization: `serialize` and `deserialize` of each type, such as [`G1::serialize`] and [`G1::deserialize`]
//! - Ethereum compatible mode of BLS12-381: [`set_eth_mode`]
//!
//! # Example
//! ```
//! use mcl_rust::*;
//! assert!(init(CurveType::BLS12_381));
//! let mut p = G1::zero();
//! let mut q = G2::zero();
//! p.set_hash_of(b"abc");
//! q.set_hash_of(b"abc");
//! let mut e = GT::zero();
//! pairing(&mut e, &p, &q);
//! assert!(!e.is_zero());
//! ```
#![no_std]

extern crate alloc;
// wasm builds fp.cpp standalone, so there is no C++ runtime to link.
#[cfg(not(target_arch = "wasm32"))]
extern crate link_cplusplus;

// On wasm32-unknown-unknown there is no libc. compiler-builtins supplies
// mem*/strlen, but malloc/free/strcmp are not provided, so route mcl's only
// heap users (large mulVec, alloc-then-free within one call) to the Rust
// global allocator. wasm32-wasi gets these from wasi-libc instead.
#[cfg(all(target_arch = "wasm32", not(target_os = "wasi")))]
mod wasm_libc {
    use alloc::alloc::{alloc, dealloc, Layout};

    const ALIGN: usize = 16;
    const HEADER: usize = 16; // keep 16-byte payload alignment

    #[no_mangle]
    pub unsafe extern "C" fn malloc(size: usize) -> *mut u8 {
        let total = size + HEADER;
        let layout = Layout::from_size_align(total, ALIGN).unwrap();
        let p = alloc(layout);
        if p.is_null() {
            return p;
        }
        *(p as *mut usize) = size;
        p.add(HEADER)
    }

    #[no_mangle]
    pub unsafe extern "C" fn free(ptr: *mut u8) {
        if ptr.is_null() {
            return;
        }
        let base = ptr.sub(HEADER);
        let size = *(base as *const usize);
        let layout = Layout::from_size_align(size + HEADER, ALIGN).unwrap();
        dealloc(base, layout);
    }

    #[no_mangle]
    pub unsafe extern "C" fn strcmp(a: *const u8, b: *const u8) -> i32 {
        let mut i = 0isize;
        loop {
            let ca = *a.offset(i);
            let cb = *b.offset(i);
            if ca != cb {
                return ca as i32 - cb as i32;
            }
            if ca == 0 {
                return 0;
            }
            i += 1;
        }
    }
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
fn fill_random(buf: &mut [u8]) {
    getrandom::getrandom(buf).expect("getrandom failed");
}

// wasm32-unknown-unknown has no entropy source, so import one from the host
// (the JS glue backs `env.mclRustFillRandom` with crypto.getRandomValues).
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
extern "C" {
    fn mclRustFillRandom(buf: *mut u8, len: usize);
}
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn fill_random(buf: &mut [u8]) {
    unsafe { mclRustFillRandom(buf.as_mut_ptr(), buf.len()) }
}

#[allow(non_snake_case)]
extern "C" {
    fn mclBn_init(curve: i32, compiledTimeVar: i32) -> i32;
    fn mclBn_getCurveType() -> i32;
    fn mclBn_setETHserialization(enable: i32);
    fn mclBn_setMapToMode(mode: i32) -> i32;
}

const MCLBN_FP_UNIT_SIZE: usize = 6;
const MCLBN_FR_UNIT_SIZE: usize = 4;
const MCLBN_COMPILED_TIME_VAR: i32 = MCLBN_FR_UNIT_SIZE as i32 * 10 + MCLBN_FP_UNIT_SIZE as i32;

// mcl/curve_type.h
const MCL_MAP_TO_MODE_ORIGINAL: i32 = 0;
const MCL_MAP_TO_MODE_HASH_TO_CURVE: i32 = 5;

// `init` is called by the user, so nothing is checked before the calls of the C API.
macro_rules! ensure_init {
    () => {};
}

/// Initializes the mcl library for `curve` and returns `true` on success.
/// Call this function before calling any other function.
/// This function is not thread-safe.
pub fn init(curve: CurveType) -> bool {
    unsafe { mclBn_init(curve as i32, MCLBN_COMPILED_TIME_VAR) == 0 }
}

/// Selects the Ethereum compatible mode (the serialization and the hash-to-curve) of BLS12-381.
/// Returns `false` and does nothing for the other curves.
/// Call this function after [`init`], which resets the mode. This function is not thread-safe.
///
/// See [api.md](https://github.com/herumi/mcl/blob/master/api.md#what-parameters-of-configuration-are-for-ethereum) of mcl.
pub fn set_eth_mode(enable: bool) -> bool {
    let mode = if enable {
        MCL_MAP_TO_MODE_HASH_TO_CURVE
    } else {
        MCL_MAP_TO_MODE_ORIGINAL
    };
    unsafe {
        if mclBn_getCurveType() != CurveType::BLS12_381 as i32 || mclBn_setMapToMode(mode) != 0 {
            return false;
        }
        mclBn_setETHserialization(enable as i32);
    }
    true
}

// the declarations of the C API, the types and the functions shared with the
// crates which link their own mcl
include!("api.rs");
