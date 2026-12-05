package lol.morow.gram.rust;

import android.util.Log;

/**
 * Java entry point into the native {@code libmorow_core.so} engine.
 *
 * <p>The library is loaded eagerly in the static initializer. Loading is fail-fast: callers that
 * depend on native behavior must go through {@link #requireLoaded()}, which throws if the library
 * is missing. There is no silent Java fallback — a broken .so is a build error, not a degraded mode.
 */
public final class MorowRustBridge {
    private static final String TAG = "MorowRust";

    private static final boolean loaded;
    private static final Throwable loadError;

    static {
        boolean ok = false;
        Throwable err = null;
        try {
            System.loadLibrary("morow_core");
            ok = true;
        } catch (Throwable t) {
            err = t;
            Log.e(TAG, "libmorow_core.so failed to load", t);
        }
        loaded = ok;
        loadError = err;
    }

    private MorowRustBridge() {
    }

    public static boolean isLoaded() {
        return loaded;
    }

    public static Throwable getLoadError() {
        return loadError;
    }

    /** Throws if the native engine is unavailable. Called from app startup to fail fast. */
    public static void requireLoaded() {
        if (!loaded) {
            throw new IllegalStateException("libmorow_core.so is not loaded", loadError);
        }
    }

    // ---- text engine ----

    public static String cleanUrl(String url) {
        requireLoaded();
        return nativeCleanUrl(url);
    }

    /** Returns a JSON object describing the URL's risk (dangerous extension, punycode, score...). */
    public static String analyzeUrl(String url) {
        requireLoaded();
        return nativeAnalyzeUrl(url);
    }

    public static String stripMarkdown(String text) {
        requireLoaded();
        return nativeStripMarkdown(text);
    }

    public static String htmlToText(String html) {
        requireLoaded();
        return nativeHtmlToText(html);
    }

    /** Strips zero-width/bidi characters and runaway combining marks (zalgo) from text. */
    public static String sanitizeText(String text) {
        requireLoaded();
        return nativeSanitizeText(text);
    }

    // ---- crypto ----

    public static byte[] encrypt(byte[] plaintext, byte[] key32) {
        requireLoaded();
        return nativeEncrypt(plaintext, key32);
    }

    public static byte[] decrypt(byte[] blob, byte[] key32) {
        requireLoaded();
        return nativeDecrypt(blob, key32);
    }

    // ---- integrity ----

    public static String sha256Hex(byte[] data) {
        requireLoaded();
        return nativeSha256Hex(data);
    }

    // ---- graphics ----

    /** In-place 3-pass box blur of an RGBA8888 buffer; returns a new buffer. */
    public static byte[] blur(byte[] rgba, int width, int height, int radius) {
        requireLoaded();
        return nativeBlur(rgba, width, height, radius);
    }

    public static byte[] resize(byte[] rgba, int sw, int sh, int dw, int dh) {
        requireLoaded();
        return nativeResize(rgba, sw, sh, dw, dh);
    }

    /** Peak waveform of little-endian PCM16 into {@code buckets} normalized bytes (0..255). */
    public static byte[] waveform(byte[] pcmLe16, int buckets) {
        requireLoaded();
        return nativeWaveform(pcmLe16, buckets);
    }

    // ---- proxy & subscriptions ----

    /** Parses a proxy URI into a normalized JSON config, or null if malformed. */
    public static String parseProxy(String uri) {
        requireLoaded();
        return nativeParseProxy(uri);
    }

    /** Decodes a (plain or base64) subscription body into a JSON array of proxy URIs. */
    public static String decodeSubscription(String payload) {
        requireLoaded();
        return nativeDecodeSubscription(payload);
    }

    // ---- telemetry / ad blocking ----

    /** True if the built-in blocklist covers this host/path (telemetry, analytics, promos). */
    public static boolean isBlocked(String host, String path) {
        requireLoaded();
        return nativeIsBlocked(host, path == null ? "" : path);
    }

    // ---- maps / geo ----

    /** Great-circle distance in meters between two WGS84 coordinates. */
    public static double geoDistance(double lat1, double lon1, double lat2, double lon2) {
        requireLoaded();
        return nativeGeoDistance(lat1, lon1, lat2, lon2);
    }

    /** Decodes a Google encoded polyline into a JSON array of {@code [lat,lon]} pairs. */
    public static String geoDecodePolyline(String encoded) {
        requireLoaded();
        return nativeGeoDecodePolyline(encoded);
    }

    /** OSM raster tile URL containing the given coordinate at {@code zoom} (0..22), or null. */
    public static String geoTileUrl(double lat, double lon, int zoom) {
        requireLoaded();
        return nativeGeoTileUrl(lat, lon, zoom);
    }

    // ---- account tools ----

    /** Approximate registration date for a numeric user ID as JSON ({unix, confidence}), or null. */
    public static String estimateRegDate(long userId) {
        requireLoaded();
        return nativeEstimateRegDate(userId);
    }

    // ---- encrypted backups ----

    /** Seals a JSON payload into a password-protected {@code .morowbackup} blob. */
    public static byte[] backupExport(byte[] json, byte[] password) {
        requireLoaded();
        return nativeBackupExport(json, password);
    }

    /** Opens a {@code .morowbackup} blob, returning the JSON payload, or null on failure. */
    public static String backupImport(byte[] blob, byte[] password) {
        requireLoaded();
        return nativeBackupImport(blob, password);
    }

    // ---- diagnostics ----

    public static String version() {
        requireLoaded();
        return nativeVersion();
    }

    /** JSON summary of compiled modules and features for the Rust diagnostics screen. */
    public static String infoJson() {
        requireLoaded();
        return nativeInfo();
    }

    private static native String nativeVersion();

    private static native String nativeInfo();

    private static native String nativeSha256Hex(byte[] data);

    private static native String nativeCleanUrl(String url);

    private static native String nativeAnalyzeUrl(String url);

    private static native String nativeStripMarkdown(String text);

    private static native String nativeHtmlToText(String html);

    private static native String nativeSanitizeText(String text);

    private static native byte[] nativeEncrypt(byte[] plaintext, byte[] key32);

    private static native byte[] nativeDecrypt(byte[] blob, byte[] key32);

    private static native byte[] nativeBlur(byte[] rgba, int width, int height, int radius);

    private static native byte[] nativeResize(byte[] rgba, int sw, int sh, int dw, int dh);

    private static native byte[] nativeWaveform(byte[] pcmLe16, int buckets);

    private static native String nativeParseProxy(String uri);

    private static native String nativeDecodeSubscription(String payload);

    private static native String nativeEstimateRegDate(long userId);

    private static native byte[] nativeBackupExport(byte[] json, byte[] password);

    private static native String nativeBackupImport(byte[] blob, byte[] password);

    private static native boolean nativeIsBlocked(String host, String path);

    private static native double nativeGeoDistance(double lat1, double lon1, double lat2, double lon2);

    private static native String nativeGeoDecodePolyline(String encoded);

    private static native String nativeGeoTileUrl(double lat, double lon, int zoom);
}
