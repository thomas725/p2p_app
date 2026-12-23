//! Minimal raw FFI for Zoxcore/TokTok c-toxcore.
//!
//! Only the small surface needed for the current spike is declared here.
//! This will be replaced/expanded as the Tox adapter matures.

#![allow(non_camel_case_types, dead_code)]

use core::ffi::c_void;

pub const TOX_PUBLIC_KEY_SIZE: usize = 32;
pub const TOX_NOSPAM_SIZE: usize = 4;
pub const TOX_ADDRESS_SIZE: usize = TOX_PUBLIC_KEY_SIZE + TOX_NOSPAM_SIZE + 2;

pub const TOX_MESSAGE_TYPE_NORMAL: i32 = 0;
pub const TOX_MESSAGE_TYPE_ACTION: i32 = 1;
pub const TOX_MESSAGE_TYPE_HIGH_LEVEL_ACK: i32 = 2;
pub const TOX_CONNECTION_NONE: i32 = 0;
pub const TOX_SAVEDATA_TYPE_TOX_SAVE: i32 = 1;
pub const TOX_HASH_LENGTH: usize = 32;
pub const TOX_FILE_KIND_DATA: u32 = 0;
pub const TOX_FILE_KIND_FTV2: u32 = 16;
pub const TOX_FILE_CONTROL_RESUME: i32 = 0;
pub const TOX_FILE_CONTROL_CANCEL: i32 = 2;

#[repr(C)]
pub struct Tox {
    _private: [u8; 0],
}

#[repr(C)]
pub struct Tox_Options {
    _private: [u8; 0],
}

pub type Tox_Err_New = i32;
pub type Tox_Err_Friend_Add = i32;
pub type Tox_Err_Friend_Send_Message = i32;
pub type Tox_Err_Friend_Query = i32;
pub type Tox_Err_Friend_Get_Public_Key = i32;
pub type Tox_Err_Friend_By_Public_Key = i32;
pub type Tox_Err_Bootstrap = i32;
pub type Tox_Err_Get_Port = i32;
pub type Tox_Err_Options_New = i32;
pub type Tox_Savedata_Type = i32;
pub type Tox_Connection = i32;
pub type Tox_Message_Type = i32;
pub type Tox_File_Control = i32;
pub type Tox_Err_File_Send = i32;
pub type Tox_Err_File_Control = i32;
pub type Tox_Err_File_Send_Chunk = i32;

pub type tox_file_recv_cb = unsafe extern "C" fn(
    tox: *mut Tox,
    friend_number: u32,
    file_number: u32,
    kind: u32,
    file_size: u64,
    filename: *const u8,
    filename_length: usize,
    user_data: *mut c_void,
);
pub type tox_file_recv_chunk_cb = unsafe extern "C" fn(
    tox: *mut Tox,
    friend_number: u32,
    file_number: u32,
    position: u64,
    data: *const u8,
    length: usize,
    user_data: *mut c_void,
);
pub type tox_file_chunk_request_cb = unsafe extern "C" fn(
    tox: *mut Tox,
    friend_number: u32,
    file_number: u32,
    position: u64,
    length: usize,
    user_data: *mut c_void,
);

pub type tox_friend_request_cb = unsafe extern "C" fn(
    tox: *mut Tox,
    public_key: *const u8,
    message: *const u8,
    length: usize,
    user_data: *mut c_void,
);
pub type tox_friend_message_cb = unsafe extern "C" fn(
    tox: *mut Tox,
    friend_number: u32,
    type_: Tox_Message_Type,
    message: *const u8,
    length: usize,
    user_data: *mut c_void,
);

unsafe extern "C" {
    pub fn tox_options_new(error: *mut Tox_Err_Options_New) -> *mut Tox_Options;
    pub fn tox_options_free(options: *mut Tox_Options);
    pub fn tox_options_default(options: *mut Tox_Options);
    pub fn tox_options_set_savedata_type(options: *mut Tox_Options, type_: Tox_Savedata_Type);
    pub fn tox_options_set_savedata_data(options: *mut Tox_Options, data: *const u8, length: usize);
    pub fn tox_get_savedata_size(tox: *const Tox) -> usize;
    pub fn tox_get_savedata(tox: *const Tox, savedata: *mut u8);

    pub fn tox_new(options: *const Tox_Options, error: *mut Tox_Err_New) -> *mut Tox;
    pub fn tox_kill(tox: *mut Tox);
    pub fn tox_iteration_interval(tox: *const Tox) -> u32;
    pub fn tox_iterate(tox: *mut Tox, user_data: *mut c_void);
    pub fn tox_self_get_address(tox: *const Tox, address: *mut u8);
    pub fn tox_self_get_public_key(tox: *const Tox, public_key: *mut u8);
    pub fn tox_self_get_udp_port(tox: *const Tox, error: *mut Tox_Err_Get_Port) -> u16;
    pub fn tox_self_get_connection_status(tox: *const Tox) -> Tox_Connection;
    pub fn tox_messagev3_get_new_message_id(msg_id: *mut u8) -> bool;
    pub fn tox_bootstrap(
        tox: *mut Tox,
        host: *const core::ffi::c_char,
        port: u16,
        public_key: *const u8,
        error: *mut Tox_Err_Bootstrap,
    ) -> bool;
    pub fn tox_friend_add_norequest(
        tox: *mut Tox,
        public_key: *const u8,
        error: *mut Tox_Err_Friend_Add,
    ) -> u32;
    pub fn tox_friend_by_public_key(
        tox: *const Tox,
        public_key: *const u8,
        error: *mut Tox_Err_Friend_By_Public_Key,
    ) -> u32;
    pub fn tox_friend_send_message(
        tox: *mut Tox,
        friend_number: u32,
        type_: Tox_Message_Type,
        message: *const u8,
        length: usize,
        error: *mut Tox_Err_Friend_Send_Message,
    ) -> u32;
    pub fn tox_friend_get_connection_status(
        tox: *const Tox,
        friend_number: u32,
        error: *mut Tox_Err_Friend_Query,
    ) -> Tox_Connection;
    pub fn tox_friend_get_public_key(
        tox: *const Tox,
        friend_number: u32,
        public_key: *mut u8,
        error: *mut Tox_Err_Friend_Get_Public_Key,
    ) -> bool;
    pub fn tox_callback_friend_request(tox: *mut Tox, callback: tox_friend_request_cb);
    pub fn tox_callback_friend_message(tox: *mut Tox, callback: tox_friend_message_cb);
    pub fn tox_file_send(
        tox: *mut Tox,
        friend_number: u32,
        kind: u32,
        file_size: u64,
        file_id: *const u8,
        filename: *const u8,
        filename_length: usize,
        error: *mut Tox_Err_File_Send,
    ) -> u32;
    pub fn tox_file_send_chunk(
        tox: *mut Tox,
        friend_number: u32,
        file_number: u32,
        position: u64,
        data: *const u8,
        length: usize,
        error: *mut Tox_Err_File_Send_Chunk,
    ) -> bool;
    pub fn tox_file_control(
        tox: *mut Tox,
        friend_number: u32,
        file_number: u32,
        control: Tox_File_Control,
        error: *mut Tox_Err_File_Control,
    ) -> bool;
    pub fn tox_callback_file_recv(tox: *mut Tox, callback: tox_file_recv_cb);
    pub fn tox_callback_file_recv_chunk(tox: *mut Tox, callback: tox_file_recv_chunk_cb);
    pub fn tox_callback_file_chunk_request(tox: *mut Tox, callback: tox_file_chunk_request_cb);
}
