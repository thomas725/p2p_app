//! Minimal raw FFI for Zoxcore/TokTok c-toxcore.
//!
//! Only the small surface needed for the current spike is declared here.
//! This will be replaced/expanded as the Tox adapter matures.

#![allow(non_camel_case_types, dead_code)]

use core::ffi::c_void;

pub const TOX_PUBLIC_KEY_SIZE: usize = 32;
pub const TOX_NOSPAM_SIZE: usize = 4;
pub const TOX_ADDRESS_SIZE: usize = TOX_PUBLIC_KEY_SIZE + TOX_NOSPAM_SIZE + 2;

#[repr(C)]
pub struct Tox {
    _private: [u8; 0],
}

#[repr(C)]
pub struct Tox_Options {
    _private: [u8; 0],
}

pub type Tox_Err_New = i32;

unsafe extern "C" {
    pub fn tox_new(options: *const Tox_Options, error: *mut Tox_Err_New) -> *mut Tox;
    pub fn tox_kill(tox: *mut Tox);
    pub fn tox_iteration_interval(tox: *const Tox) -> u32;
    pub fn tox_iterate(tox: *mut Tox, user_data: *mut c_void);
    pub fn tox_self_get_address(tox: *const Tox, address: *mut u8);
}
