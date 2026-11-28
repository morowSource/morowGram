pub mod gfx_blur;
pub mod net_core;
pub mod search_db;
pub mod speed_booster;
pub mod text_engine;
pub mod tile_cache_verify;

use jni::objects::{JByteArray, JByteBuffer, JClass, JString};
use jni::sys::{jboolean, jint, jstring, JNI_TRUE};
use jni::JNIEnv;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
struct DiagnosticsInfo {
    version: &'static str,
    abi: &'static str,
    tokio_workers: usize,
    subsystems: [&'static str; 6],
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeInit(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    let _ = net_core::runtime_worker_count();
    JNI_TRUE
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeDiagnosticsJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let info = DiagnosticsInfo {
        version: env!("CARGO_PKG_VERSION"),
        abi: std::env::consts::ARCH,
        tokio_workers: net_core::runtime_worker_count(),
        subsystems: [
            "net_core",
            "speed_booster",
            "text_engine",
            "search_db",
            "gfx_blur",
            "tile_cache_verify",
        ],
    };
    let json = serde_json::to_string(&info).unwrap_or_else(|_| "{}".to_string());
    env.new_string(json).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeCleanUrl(
    mut env: JNIEnv,
    _class: JClass,
    url: JString,
) -> jstring {
    let raw: String = env.get_string(&url).map(|s| s.into()).unwrap_or_default();
    let cleaned = text_engine::clean_tracking_url(&raw);
    env.new_string(cleaned).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeInspectLinkJson(
    mut env: JNIEnv,
    _class: JClass,
    url: JString,
    display_text: JString,
) -> jstring {
    let raw: String = env.get_string(&url).map(|s| s.into()).unwrap_or_default();
    let disp: Option<String> = if display_text.is_null() {
        None
    } else {
        env.get_string(&display_text).ok().map(|s| s.into())
    };
    let report = text_engine::inspect_link(&raw, disp.as_deref());
    let json = serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_string());
    env.new_string(json).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeSha256File(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
) -> jstring {
    let p: String = env.get_string(&path).map(|s| s.into()).unwrap_or_default();
    let hash = tile_cache_verify::sha256_file(Path::new(&p)).unwrap_or_default();
    env.new_string(hash).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeBlurRgbaDirect(
    env: JNIEnv,
    _class: JClass,
    buffer: JByteBuffer,
    width: jint,
    height: jint,
    radius: jint,
) {
    if width <= 0 || height <= 0 || radius <= 0 {
        return;
    }
    if let Ok(ptr) = env.get_direct_buffer_address(&buffer) {
        if let Ok(cap) = env.get_direct_buffer_capacity(&buffer) {
            let slice = unsafe { std::slice::from_raw_parts_mut(ptr, cap) };
            gfx_blur::blur_rgba8888(slice, width as usize, height as usize, radius as usize);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativePackBackup<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    key: JByteArray<'local>,
    nonce: JByteArray<'local>,
    payload: JByteArray<'local>,
) -> JByteArray<'local> {
    let k = env.convert_byte_array(&key).unwrap_or_default();
    let n = env.convert_byte_array(&nonce).unwrap_or_default();
    let p = env.convert_byte_array(&payload).unwrap_or_default();
    match search_db::pack_morowbackup(&k, &n, &p) {
        Ok(out) => env.byte_array_from_slice(&out).unwrap_or_else(|_| JByteArray::default()),
        Err(_) => JByteArray::default(),
    }
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeUnpackBackup<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    key: JByteArray<'local>,
    backup: JByteArray<'local>,
) -> JByteArray<'local> {
    let k = env.convert_byte_array(&key).unwrap_or_default();
    let b = env.convert_byte_array(&backup).unwrap_or_default();
    match search_db::unpack_morowbackup(&k, &b) {
        Ok(out) => env.byte_array_from_slice(&out).unwrap_or_else(|_| JByteArray::default()),
        Err(_) => JByteArray::default(),
    }
}
