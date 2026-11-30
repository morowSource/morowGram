pub mod backup_codec;
pub mod badge_engine;
pub mod blurhash_neon;
pub mod color_engine;
pub mod diag_sanitizer;
pub mod dialog_preloader;
pub mod fast_markdown;
pub mod gift_physics;
pub mod gfx_blur;
pub mod media_cache;
pub mod morow_db;
pub mod net_booster;
pub mod net_core;
pub mod plugin_validator;
pub mod search_db;
pub mod settings_index;
pub mod speed_booster;
pub mod text_engine;
pub mod text_format;
pub mod tile_cache_verify;
pub mod url_guard;

use jni::objects::{JByteArray, JByteBuffer, JClass, JFloatArray, JString, ReleaseMode};
use jni::sys::{jboolean, jfloat, jint, jlong, jintArray, jsize, jstring, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use once_cell::sync::Lazy;
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;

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

fn read_jstring(env: &mut JNIEnv, s: &JString) -> String {
    if s.is_null() {
        return String::new();
    }
    env.get_string(s).map(Into::into).unwrap_or_default()
}

fn to_jstring(env: &JNIEnv, value: &str) -> jstring {
    env.new_string(value)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeStripTrackingParams(
    mut env: JNIEnv,
    _class: JClass,
    url: JString,
) -> jstring {
    let raw = read_jstring(&mut env, &url);
    let cleaned = url_guard::strip_tracking_params(&raw);
    to_jstring(&env, &cleaned)
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeCheckPhishingRisk(
    mut env: JNIEnv,
    _class: JClass,
    url: JString,
) -> jint {
    let raw = read_jstring(&mut env, &url);
    url_guard::check_phishing_risk(&raw) as jint
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeClassifyBadge(
    mut env: JNIEnv,
    _class: JClass,
    username: JString,
    last_name: JString,
    show_badges: jboolean,
) -> jint {
    let uname = read_jstring(&mut env, &username);
    let lname = read_jstring(&mut env, &last_name);
    badge_engine::classify_badge(&uname, &lname, show_badges != 0) as jint
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeClassifyBadgeById(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
    last_name: JString,
    show_badges: jboolean,
    force_user_badge: jboolean,
) -> jint {
    let lname = read_jstring(&mut env, &last_name);
    badge_engine::classify_badge_by_id(id as i64, &lname, show_badges != 0, force_user_badge != 0) as jint
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeSyncLastNameTag(
    mut env: JNIEnv,
    _class: JClass,
    last_name: JString,
    hide_my_badge: jboolean,
    max_len: jint,
) -> jstring {
    let lname = read_jstring(&mut env, &last_name);
    let limit = max_len.max(0) as usize;
    match badge_engine::sync_last_name_tag(&lname, hide_my_badge != 0, limit) {
        Some(updated) => to_jstring(&env, &updated),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeEncodeBackupEnvelope(
    mut env: JNIEnv,
    _class: JClass,
    payload_json: JString,
    app_version: JString,
) -> jstring {
    let payload = read_jstring(&mut env, &payload_json);
    let version = read_jstring(&mut env, &app_version);
    let envelope = backup_codec::encode_backup_envelope(&payload, &version);
    to_jstring(&env, &envelope)
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeVerifyBackupEnvelope(
    mut env: JNIEnv,
    _class: JClass,
    envelope_json: JString,
) -> jstring {
    let envelope = read_jstring(&mut env, &envelope_json);
    match backup_codec::verify_backup_envelope(&envelope) {
        Ok(payload) => to_jstring(&env, &payload),
        Err(_) => to_jstring(&env, ""),
    }
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeSanitizeZeroWidthForCopy(
    mut env: JNIEnv,
    _class: JClass,
    input: JString,
) -> jstring {
    let raw = read_jstring(&mut env, &input);
    let sanitized = text_format::sanitize_zero_width_for_copy(&raw);
    to_jstring(&env, &sanitized)
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeSanitizeLogBlock(
    mut env: JNIEnv,
    _class: JClass,
    log: JString,
    max_lines: jint,
) -> jstring {
    let raw = read_jstring(&mut env, &log);
    let limit = max_lines.max(0) as usize;
    let sanitized = diag_sanitizer::sanitize_log_block(&raw, limit);
    to_jstring(&env, &sanitized)
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeBlendArgb(
    _env: JNIEnv,
    _class: JClass,
    c1: jint,
    c2: jint,
    ratio: jfloat,
) -> jint {
    color_engine::blend_argb(c1 as u32, c2 as u32, ratio) as jint
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeOptimalChunkSize(
    _env: JNIEnv,
    _class: JClass,
    kind: jint,
    rtt_ms: jint,
) -> jint {
    let conn_kind = match kind {
        0 => net_booster::ConnectionKind::Wifi,
        1 => net_booster::ConnectionKind::Cellular4G,
        2 => net_booster::ConnectionKind::Cellular3G,
        _ => net_booster::ConnectionKind::Slow,
    };
    let rtt = rtt_ms.max(0) as u32;
    net_booster::optimal_chunk_size_bytes(conn_kind, rtt) as jint
}

static MOROW_DB: Lazy<Mutex<Option<morow_db::MorowDb>>> = Lazy::new(|| Mutex::new(None));

#[cfg(any(target_os = "android", test))]
fn parse_android_package_from_cmdline(raw: &[u8]) -> Option<String> {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let proc_name = std::str::from_utf8(&raw[..end]).ok()?.trim();
    let pkg = proc_name.split(':').next()?.trim();
    if pkg.is_empty()
        || !pkg.contains('.')
        || !pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
    {
        return None;
    }
    Some(pkg.to_string())
}

#[cfg(target_os = "android")]
fn detect_android_package() -> Option<String> {
    let raw = std::fs::read("/proc/self/cmdline").ok()?;
    parse_android_package_from_cmdline(&raw)
}

fn open_default_morow_db() -> Result<morow_db::MorowDb, String> {
    if let Some(path) = std::env::var_os("MOROW_DB_PATH") {
        let p = path.to_string_lossy();
        if !p.trim().is_empty() {
            return morow_db::MorowDb::open(&p);
        }
    }

    #[cfg(target_os = "android")]
    {
        let pkg = detect_android_package().unwrap_or_else(|| "lol.morow.gram".to_string());
        let primary = format!("/data/data/{}/files/morow_kv.db", pkg);
        if let Ok(db) = morow_db::MorowDb::open(&primary) {
            return Ok(db);
        }
        let secondary = format!("/data/user/0/{}/files/morow_kv.db", pkg);
        morow_db::MorowDb::open(&secondary)
    }

    #[cfg(not(target_os = "android"))]
    {
        let path = std::env::temp_dir().join("morowgram_kv.db");
        morow_db::MorowDb::open(&path.to_string_lossy())
    }
}

fn with_morow_db<F, R>(f: F) -> Option<R>
where
    F: FnOnce(&mut morow_db::MorowDb) -> R,
{
    let mut guard = MOROW_DB.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        match open_default_morow_db() {
            Ok(db) => *guard = Some(db),
            Err(_) => return None,
        }
    }
    guard.as_mut().map(f)
}

fn flatten_markdown_spans(input: &str) -> Vec<jint> {
    let spans = fast_markdown::parse_markdown_spans(input);
    let mut flat = Vec::with_capacity(spans.len() * 3);
    for span in spans {
        flat.push(span.kind as jint);
        flat.push(span.start as jint);
        flat.push(span.end as jint);
    }
    flat
}

fn with_byte_array_mut<F>(env: &mut JNIEnv, array: &JByteArray, f: F)
where
    F: FnOnce(&mut [u8]),
{
    if array.is_null() {
        return;
    }
    // SAFETY: `AutoElements` holds a valid `jbyte` buffer from JNI for its lifetime;
    // `u8` and `i8` have identical size and alignment, and `ReleaseMode::CopyBack`
    // writes any in-place modifications back to the JVM array on drop.
    if let Ok(mut elements) = unsafe { env.get_array_elements(array, ReleaseMode::CopyBack) } {
        let slice_i8: &mut [i8] = &mut elements;
        let len = slice_i8.len();
        if len > 0 {
            let slice = unsafe {
                std::slice::from_raw_parts_mut(slice_i8.as_mut_ptr() as *mut u8, len)
            };
            f(slice);
        }
    }
}

fn with_float_array_mut<F>(env: &mut JNIEnv, array: &JFloatArray, f: F)
where
    F: FnOnce(&mut [f32]),
{
    if array.is_null() {
        return;
    }
    if let Ok(mut elements) = unsafe { env.get_array_elements(array, ReleaseMode::CopyBack) } {
        let slice_f32: &mut [f32] = &mut elements;
        let len = slice_f32.len();
        if len > 0 {
            f(slice_f32);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeParseMarkdownSpans(
    mut env: JNIEnv,
    _class: JClass,
    input: JString,
) -> jintArray {
    let raw = read_jstring(&mut env, &input);
    let flat = flatten_markdown_spans(&raw);
    let Ok(len) = jsize::try_from(flat.len()) else {
        return std::ptr::null_mut();
    };
    let Ok(arr) = env.new_int_array(len) else {
        return std::ptr::null_mut();
    };
    if !flat.is_empty() && env.set_int_array_region(&arr, 0, &flat).is_err() {
        return std::ptr::null_mut();
    }
    arr.into_raw()
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeStripMarkdown(
    mut env: JNIEnv,
    _class: JClass,
    input: JString,
) -> jstring {
    let raw = read_jstring(&mut env, &input);
    let (plain, _) = fast_markdown::strip_markdown_markers(&raw);
    to_jstring(&env, &plain)
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeDbSet(
    mut env: JNIEnv,
    _class: JClass,
    key: JString,
    value: JString,
) -> jboolean {
    if key.is_null() || value.is_null() {
        return JNI_FALSE;
    }
    let Ok(k) = env.get_string(&key).map(String::from) else {
        return JNI_FALSE;
    };
    let Ok(v) = env.get_string(&value).map(String::from) else {
        return JNI_FALSE;
    };
    let ok = with_morow_db(|db| db.set_str(&k, &v).is_ok()).unwrap_or(false);
    if ok { JNI_TRUE } else { JNI_FALSE }
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeDbGet(
    mut env: JNIEnv,
    _class: JClass,
    key: JString,
) -> jstring {
    if key.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(k) = env.get_string(&key).map(String::from) else {
        return std::ptr::null_mut();
    };
    match with_morow_db(|db| db.get_str(&k)).flatten() {
        Some(val) => to_jstring(&env, &val),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeDbDelete(
    mut env: JNIEnv,
    _class: JClass,
    key: JString,
) -> jboolean {
    if key.is_null() {
        return JNI_FALSE;
    }
    let Ok(k) = env.get_string(&key).map(String::from) else {
        return JNI_FALSE;
    };
    let ok = with_morow_db(|db| db.delete(&k).is_ok()).unwrap_or(false);
    if ok { JNI_TRUE } else { JNI_FALSE }
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeFastBoxBlur(
    mut env: JNIEnv,
    _class: JClass,
    pixels: JByteArray,
    width: jint,
    height: jint,
    radius: jint,
) {
    if width <= 0 || height <= 0 || radius <= 0 {
        return;
    }
    with_byte_array_mut(&mut env, &pixels, |slice| {
        blurhash_neon::fast_box_blur_rgba(slice, width as usize, height as usize, radius as usize);
    });
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeFastDesaturate(
    mut env: JNIEnv,
    _class: JClass,
    pixels: JByteArray,
    amount: jfloat,
) {
    if amount.is_nan() || amount <= 0.0 {
        return;
    }
    with_byte_array_mut(&mut env, &pixels, |slice| {
        blurhash_neon::fast_desaturate_rgba(slice, amount);
    });
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeFastPremultiply(
    mut env: JNIEnv,
    _class: JClass,
    pixels: JByteArray,
) {
    with_byte_array_mut(&mut env, &pixels, |slice| {
        blurhash_neon::fast_premultiply_alpha(slice);
    });
}

#[no_mangle]
pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeSimulateGifts(
    mut env: JNIEnv,
    _class: JClass,
    time_ms: jlong,
    dt_sec: jfloat,
    center_x: jfloat,
    center_y: jfloat,
    avatar_w: jfloat,
    avatar_h: jfloat,
    expand_progress: jfloat,
    collapse_progress: jfloat,
    pressed_index: jint,
    count: jint,
    out_array: JFloatArray,
) -> jint {
    if count <= 0 {
        return 0;
    }
    let mut simulated = 0;
    with_float_array_mut(&mut env, &out_array, |slice| {
        simulated = gift_physics::simulate_gift_batch(
            time_ms,
            dt_sec,
            center_x,
            center_y,
            avatar_w,
            avatar_h,
            expand_progress,
            collapse_progress,
            pressed_index,
            count as usize,
            slice,
        );
    });
    simulated as jint
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flatten_markdown_spans() {
        assert!(flatten_markdown_spans("plain text").is_empty());

        let flat = flatten_markdown_spans("**bold** and `code`");
        assert_eq!(
            flat,
            vec![
                fast_markdown::ENTITY_BOLD as jint,
                2,
                6,
                fast_markdown::ENTITY_CODE as jint,
                14,
                18,
            ]
        );
    }

    #[test]
    fn test_parse_android_package_from_cmdline() {
        assert_eq!(
            parse_android_package_from_cmdline(b"lol.morow.gram\0extra"),
            Some("lol.morow.gram".to_string())
        );
        assert_eq!(
            parse_android_package_from_cmdline(b"lol.morow.gram:push\0"),
            Some("lol.morow.gram".to_string())
        );
        assert_eq!(parse_android_package_from_cmdline(b"\0"), None);
        assert_eq!(parse_android_package_from_cmdline(b"invalidpkg\0"), None);
        assert_eq!(parse_android_package_from_cmdline(b"lol.morow/bad\0"), None);
    }

    #[test]
    fn test_morow_db_singleton_helper_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "morow_jni_singleton_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db_file = dir.join("test_kv.db");

        {
            let mut guard = MOROW_DB.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(morow_db::MorowDb::open(&db_file.to_string_lossy()).unwrap());
        }

        assert_eq!(
            with_morow_db(|db| db.set_str("k1", "v1").is_ok()),
            Some(true)
        );
        assert_eq!(
            with_morow_db(|db| db.get_str("k1")).flatten(),
            Some("v1".to_string())
        );
        assert_eq!(
            with_morow_db(|db| db.delete("k1").is_ok()),
            Some(true)
        );
        assert_eq!(with_morow_db(|db| db.get_str("k1")).flatten(), None);

        {
            let mut guard = MOROW_DB.lock().unwrap_or_else(|e| e.into_inner());
            *guard = None;
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
