//! morowGram native core (`libmorow_core.so`).
//!
//! Modules:
//! - [`text_engine`] URL/markdown/html processing, tracker stripping, anti-phishing.
//! - [`crypto`] PBKDF2 + ChaCha20-Poly1305 sealing.
//! - [`search_db`] encrypted full-text store (anti-delete, edit history, hidden chats, backups).
//! - [`gfx_blur`] box/Kawase blur, bilinear resize, waveform.
//! - [`tile_cache`] SHA-256 verification + LRU tile/plugin cache.
//! - [`speed_booster`] parallel chunked transfer engine.
//! - [`net_core`] DNS codec, DoH/DoT transports, caching resolver.

pub mod adblock;
pub mod backup;
pub mod crypto;
pub mod geo;
pub mod gfx_blur;
pub mod net_core;
pub mod proxy;
pub mod regdate;
pub mod search_db;
pub mod speed_booster;
pub mod subscription;
pub mod text_engine;
pub mod tile_cache;

pub const CORE_NAME: &str = "morow_core";
pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Human-readable build/feature summary, surfaced by the Rust diagnostics screen.
pub fn info_json() -> String {
    let features = [
        ("net", cfg!(feature = "net")),
        ("jni", cfg!(feature = "jni-bridge")),
    ];
    let mods = [
        "text_engine",
        "crypto",
        "search_db",
        "gfx_blur",
        "tile_cache",
        "speed_booster",
        "net_core",
        "proxy",
        "subscription",
        "regdate",
        "backup",
        "adblock",
        "geo",
    ];
    let feat_json = features
        .iter()
        .map(|(n, on)| format!("\"{n}\":{on}"))
        .collect::<Vec<_>>()
        .join(",");
    let mods_json = mods
        .iter()
        .map(|m| format!("\"{m}\""))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"name\":\"{CORE_NAME}\",\"version\":\"{CORE_VERSION}\",\"modules\":[{mods_json}],\"features\":{{{feat_json}}}}}"
    )
}

#[cfg(feature = "jni-bridge")]
mod jni_bridge {
    use jni::objects::{JByteArray, JClass, JString};
    use jni::sys::{jbyteArray, jint, jstring};
    use jni::JNIEnv;

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeVersion(
        env: JNIEnv,
        _class: JClass,
    ) -> jstring {
        match env.new_string(crate::CORE_VERSION) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeInfo(
        env: JNIEnv,
        _class: JClass,
    ) -> jstring {
        match env.new_string(crate::info_json()) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeSha256Hex(
        env: JNIEnv,
        _class: JClass,
        data: JByteArray,
    ) -> jstring {
        let bytes = match env.convert_byte_array(data) {
            Ok(b) => b,
            Err(_) => return std::ptr::null_mut(),
        };
        let hex = crate::tile_cache::sha256_hex(&bytes);
        match env.new_string(hex) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    fn read_string(env: &mut JNIEnv, s: &JString) -> Option<String> {
        env.get_string(s).ok().map(|js| js.into())
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeCleanUrl(
        mut env: JNIEnv,
        _class: JClass,
        input: JString,
    ) -> jstring {
        let Some(url) = read_string(&mut env, &input) else {
            return std::ptr::null_mut();
        };
        let cleaned = crate::text_engine::strip_tracking_params(&url).unwrap_or(url);
        match env.new_string(cleaned) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeAnalyzeUrl(
        mut env: JNIEnv,
        _class: JClass,
        input: JString,
    ) -> jstring {
        let Some(url) = read_string(&mut env, &input) else {
            return std::ptr::null_mut();
        };
        let report = crate::text_engine::analyze_url(&url);
        let json = serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_string());
        match env.new_string(json) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    fn key32(env: &mut JNIEnv, arr: &JByteArray) -> Option<[u8; crate::crypto::KEY_LEN]> {
        let key = env.convert_byte_array(arr).ok()?;
        if key.len() != crate::crypto::KEY_LEN {
            return None;
        }
        let mut out = [0u8; crate::crypto::KEY_LEN];
        out.copy_from_slice(&key);
        Some(out)
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeEncrypt(
        mut env: JNIEnv,
        _class: JClass,
        plaintext: JByteArray,
        key: JByteArray,
    ) -> jbyteArray {
        let Some(k) = key32(&mut env, &key) else {
            return std::ptr::null_mut();
        };
        let Ok(data) = env.convert_byte_array(plaintext) else {
            return std::ptr::null_mut();
        };
        let sealed = crate::crypto::seal(&k, &data);
        match env.byte_array_from_slice(&sealed) {
            Ok(a) => a.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeDecrypt(
        mut env: JNIEnv,
        _class: JClass,
        blob: JByteArray,
        key: JByteArray,
    ) -> jbyteArray {
        let Some(k) = key32(&mut env, &key) else {
            return std::ptr::null_mut();
        };
        let Ok(data) = env.convert_byte_array(blob) else {
            return std::ptr::null_mut();
        };
        match crate::crypto::open(&k, &data) {
            Ok(plain) => match env.byte_array_from_slice(&plain) {
                Ok(a) => a.into_raw(),
                Err(_) => std::ptr::null_mut(),
            },
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeBlur(
        env: JNIEnv,
        _class: JClass,
        rgba: JByteArray,
        width: jint,
        height: jint,
        radius: jint,
    ) -> jbyteArray {
        let Ok(mut data) = env.convert_byte_array(rgba) else {
            return std::ptr::null_mut();
        };
        if width <= 0 || height <= 0 || radius < 0 {
            return std::ptr::null_mut();
        }
        let (w, h) = (width as usize, height as usize);
        if data.len() != w * h * 4 {
            return std::ptr::null_mut();
        }
        crate::gfx_blur::box_blur(&mut data, w, h, radius as usize, 3);
        match env.byte_array_from_slice(&data) {
            Ok(a) => a.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeResize(
        env: JNIEnv,
        _class: JClass,
        rgba: JByteArray,
        sw: jint,
        sh: jint,
        dw: jint,
        dh: jint,
    ) -> jbyteArray {
        let Ok(data) = env.convert_byte_array(rgba) else {
            return std::ptr::null_mut();
        };
        if sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0 {
            return std::ptr::null_mut();
        }
        let (sw, sh, dw, dh) = (sw as usize, sh as usize, dw as usize, dh as usize);
        if data.len() != sw * sh * 4 {
            return std::ptr::null_mut();
        }
        let out = crate::gfx_blur::resize_bilinear(&data, sw, sh, dw, dh);
        match env.byte_array_from_slice(&out) {
            Ok(a) => a.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeWaveform(
        env: JNIEnv,
        _class: JClass,
        pcm_le: JByteArray,
        buckets: jint,
    ) -> jbyteArray {
        let Ok(bytes) = env.convert_byte_array(pcm_le) else {
            return std::ptr::null_mut();
        };
        if buckets <= 0 {
            return std::ptr::null_mut();
        }
        let samples: Vec<i16> = bytes
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();
        let wf = crate::gfx_blur::waveform(&samples, buckets as usize);
        match env.byte_array_from_slice(&wf) {
            Ok(a) => a.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeStripMarkdown(
        mut env: JNIEnv,
        _class: JClass,
        input: JString,
    ) -> jstring {
        let Some(text) = read_string(&mut env, &input) else {
            return std::ptr::null_mut();
        };
        let out = crate::text_engine::strip_markdown(&text);
        match env.new_string(out) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeHtmlToText(
        mut env: JNIEnv,
        _class: JClass,
        input: JString,
    ) -> jstring {
        let Some(text) = read_string(&mut env, &input) else {
            return std::ptr::null_mut();
        };
        let out = crate::text_engine::html_to_text(&text);
        match env.new_string(out) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeParseProxy(
        mut env: JNIEnv,
        _class: JClass,
        input: JString,
    ) -> jstring {
        let Some(uri) = read_string(&mut env, &input) else {
            return std::ptr::null_mut();
        };
        match crate::proxy::parse(&uri) {
            Ok(cfg) => match serde_json::to_string(&cfg) {
                Ok(json) => match env.new_string(json) {
                    Ok(s) => s.into_raw(),
                    Err(_) => std::ptr::null_mut(),
                },
                Err(_) => std::ptr::null_mut(),
            },
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeDecodeSubscription(
        mut env: JNIEnv,
        _class: JClass,
        input: JString,
    ) -> jstring {
        let Some(payload) = read_string(&mut env, &input) else {
            return std::ptr::null_mut();
        };
        let uris = crate::subscription::decode(&payload);
        let json = serde_json::to_string(&uris).unwrap_or_else(|_| "[]".to_string());
        match env.new_string(json) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeEstimateRegDate(
        env: JNIEnv,
        _class: JClass,
        id: jni::sys::jlong,
    ) -> jstring {
        match crate::regdate::estimate(id as i64) {
            Some(d) => match serde_json::to_string(&d) {
                Ok(json) => match env.new_string(json) {
                    Ok(s) => s.into_raw(),
                    Err(_) => std::ptr::null_mut(),
                },
                Err(_) => std::ptr::null_mut(),
            },
            None => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeBackupExport(
        env: JNIEnv,
        _class: JClass,
        json: JByteArray,
        password: JByteArray,
    ) -> jbyteArray {
        let Ok(json_bytes) = env.convert_byte_array(json) else {
            return std::ptr::null_mut();
        };
        let Ok(password_bytes) = env.convert_byte_array(password) else {
            return std::ptr::null_mut();
        };
        let blob = crate::backup::export(&password_bytes, &json_bytes);
        match env.byte_array_from_slice(&blob) {
            Ok(a) => a.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeBackupImport(
        env: JNIEnv,
        _class: JClass,
        blob: JByteArray,
        password: JByteArray,
    ) -> jstring {
        let Ok(blob_bytes) = env.convert_byte_array(blob) else {
            return std::ptr::null_mut();
        };
        let Ok(password_bytes) = env.convert_byte_array(password) else {
            return std::ptr::null_mut();
        };
        match crate::backup::import(&password_bytes, &blob_bytes) {
            Ok(json) => {
                let text = String::from_utf8_lossy(&json).into_owned();
                match env.new_string(text) {
                    Ok(s) => s.into_raw(),
                    Err(_) => std::ptr::null_mut(),
                }
            }
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeSanitizeText(
        mut env: JNIEnv,
        _class: JClass,
        input: JString,
    ) -> jstring {
        let Some(text) = read_string(&mut env, &input) else {
            return std::ptr::null_mut();
        };
        match env.new_string(crate::text_engine::sanitize_text(&text)) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeIsBlocked(
        mut env: JNIEnv,
        _class: JClass,
        host: JString,
        path: JString,
    ) -> jni::sys::jboolean {
        let (Some(h), Some(p)) = (read_string(&mut env, &host), read_string(&mut env, &path)) else {
            return 0;
        };
        if crate::adblock::default_list().is_blocked(&h, &p) {
            1
        } else {
            0
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeGeoDistance(
        _env: JNIEnv,
        _class: JClass,
        lat1: jni::sys::jdouble,
        lon1: jni::sys::jdouble,
        lat2: jni::sys::jdouble,
        lon2: jni::sys::jdouble,
    ) -> jni::sys::jdouble {
        let a = crate::geo::LatLng::new(lat1, lon1);
        let b = crate::geo::LatLng::new(lat2, lon2);
        crate::geo::distance_m(a, b)
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeGeoDecodePolyline(
        mut env: JNIEnv,
        _class: JClass,
        encoded: JString,
    ) -> jstring {
        let Some(s) = read_string(&mut env, &encoded) else {
            return std::ptr::null_mut();
        };
        let pts: Vec<[f64; 2]> = crate::geo::decode_polyline(&s)
            .into_iter()
            .map(|p| [p.lat, p.lon])
            .collect();
        let json = serde_json::to_string(&pts).unwrap_or_else(|_| "[]".to_string());
        match env.new_string(json) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_lol_morow_gram_rust_MorowRustBridge_nativeGeoTileUrl(
        env: JNIEnv,
        _class: JClass,
        lat: jni::sys::jdouble,
        lon: jni::sys::jdouble,
        zoom: jint,
    ) -> jstring {
        if !(0..=22).contains(&zoom) {
            return std::ptr::null_mut();
        }
        let tile = crate::geo::lat_lng_to_tile(crate::geo::LatLng::new(lat, lon), zoom as u8);
        match env.new_string(crate::geo::osm_tile_url(tile)) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }
}
