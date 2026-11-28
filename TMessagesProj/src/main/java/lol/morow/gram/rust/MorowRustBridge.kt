package lol.morow.gram.rust

import androidx.annotation.Keep
import java.nio.ByteBuffer

/**
 * Fail-fast JNI / zero-copy ByteBuffer bridge to libmorow_core.so.
 * Never falls back silently to a Java stub on missing native library.
 */
@Keep
object MorowRustBridge {

    init {
        System.loadLibrary("morow_core")
        check(nativeInit()) { "libmorow_core.so nativeInit() failed" }
    }

    @JvmStatic
    external fun nativeInit(): Boolean

    @JvmStatic
    external fun nativeDiagnosticsJson(): String

    @JvmStatic
    external fun nativeCleanUrl(url: String): String

    @JvmStatic
    external fun nativeInspectLinkJson(url: String, displayText: String?): String

    @JvmStatic
    external fun nativeSha256File(path: String): String

    @JvmStatic
    external fun nativeBlurRgbaDirect(buffer: ByteBuffer, width: Int, height: Int, radius: Int)

    @JvmStatic
    external fun nativePackBackup(key: ByteArray, nonce: ByteArray, payload: ByteArray): ByteArray

    @JvmStatic
    external fun nativeUnpackBackup(key: ByteArray, backup: ByteArray): ByteArray
}
