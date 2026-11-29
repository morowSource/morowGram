package lol.morow.gram.backup

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import lol.morow.gram.config.MorowConfig
import lol.morow.gram.rust.MorowRustBridge
import org.json.JSONObject
import java.io.File
import java.security.KeyStore
import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.KeyGenerator

/**
 * Encrypted .morowbackup manager backed by Rust ChaCha20-Poly1305 (search_db)
 * and Android Keystore-derived 256-bit key, plus exteraGram JSON backup import.
 */
object MorowBackupManager {

    private const val KEYSTORE_ALIAS = "morowgram_backup_key_v1"
    private const val DEFAULT_APP_VERSION = "1.0.0"

    private fun resolveAppVersion(context: Context): String {
        return try {
            val info = context.packageManager.getPackageInfo(context.packageName, 0)
            info.versionName?.takeIf { it.isNotBlank() } ?: DEFAULT_APP_VERSION
        } catch (_: Exception) {
            DEFAULT_APP_VERSION
        }
    }

    private fun deriveKey32(): ByteArray {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        if (!ks.containsAlias(KEYSTORE_ALIAS)) {
            val kg = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            kg.init(
                KeyGenParameterSpec.Builder(
                    KEYSTORE_ALIAS,
                    KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
                )
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256)
                    .build()
            )
            kg.generateKey()
        }
        val entry = ks.getKey(KEYSTORE_ALIAS, null)
        val raw = entry?.encoded ?: KEYSTORE_ALIAS.toByteArray(Charsets.UTF_8)
        return MessageDigest.getInstance("SHA-256").digest(raw)
    }

    fun exportBackup(context: Context, targetFile: File): Boolean {
        val json = JSONObject().apply {
            put("app", "morowGram")
            put("version", 1)
            put("useMonetTheme", MorowConfig.useMonetTheme)
            put("dohEnabled", MorowConfig.dohEnabled)
            put("dohProvider", MorowConfig.dohProvider)
            put("dohCustomUrl", MorowConfig.dohCustomUrl)
            put("disableProxyOnVpn", MorowConfig.disableProxyOnVpn)
            put("autoDisableProxyOnTrustedWifi", MorowConfig.autoDisableProxyOnTrustedWifi)
            put("clearExifOnSend", MorowConfig.clearExifOnSend)
            put("alwaysSendInHd", MorowConfig.alwaysSendInHd)
            put("aggressiveVideoPreload", MorowConfig.aggressiveVideoPreload)
        }
        val envelopeJson = MorowRustBridge.encodeBackupEnvelope(
            json.toString(),
            resolveAppVersion(context)
        )
        val nonce = ByteArray(12).also { SecureRandom().nextBytes(it) }
        val packed = try {
            MorowRustBridge.nativePackBackup(
                deriveKey32(),
                nonce,
                envelopeJson.toByteArray(Charsets.UTF_8)
            )
        } catch (_: UnsatisfiedLinkError) {
            return false
        }
        if (packed.isEmpty()) return false
        targetFile.writeBytes(packed)
        return true
    }

    /**
     * Unwraps a `MOROW_BAK_V2` envelope via [MorowRustBridge.verifyBackupEnvelope],
     * or returns legacy raw JSON unchanged when no envelope `magic` header is present.
     * Returns `null` if the input is malformed or envelope verification fails.
     */
    internal fun unwrapBackupPayload(rawText: String): String? {
        val trimmed = rawText.trim()
        if (trimmed.isEmpty()) return null
        val top = try {
            JSONObject(trimmed)
        } catch (_: Exception) {
            return null
        }
        if (top.has("magic")) {
            val verified = MorowRustBridge.verifyBackupEnvelope(trimmed)
            return verified.takeIf { it.isNotEmpty() }
        }
        return trimmed
    }

    fun importBackup(file: File): Boolean {
        if (!file.exists() || !file.isFile) return false
        val bytes = file.readBytes()
        val rawJsonBytes = if (bytes.size >= 5 && bytes[0] == 'M'.code.toByte() && bytes[1] == 'R'.code.toByte()) {
            try {
                MorowRustBridge.nativeUnpackBackup(deriveKey32(), bytes)
            } catch (_: UnsatisfiedLinkError) {
                return false
            }
        } else {
            // Plain JSON import (e.g., exteraGram backup or unencrypted MOROW_BAK_V2 envelope)
            bytes
        }
        if (rawJsonBytes.isEmpty()) return false
        val payloadJson = unwrapBackupPayload(String(rawJsonBytes, Charsets.UTF_8)) ?: return false
        val json = try {
            JSONObject(payloadJson)
        } catch (_: Exception) {
            return false
        }
        if (json.has("useMonetTheme")) MorowConfig.useMonetTheme = json.getBoolean("useMonetTheme")
        if (json.has("dohEnabled")) MorowConfig.dohEnabled = json.getBoolean("dohEnabled")
        if (json.has("dohProvider")) MorowConfig.dohProvider = json.getString("dohProvider")
        if (json.has("dohCustomUrl")) MorowConfig.dohCustomUrl = json.getString("dohCustomUrl")
        if (json.has("disableProxyOnVpn")) MorowConfig.disableProxyOnVpn = json.getBoolean("disableProxyOnVpn")
        if (json.has("autoDisableProxyOnTrustedWifi")) MorowConfig.autoDisableProxyOnTrustedWifi = json.getBoolean("autoDisableProxyOnTrustedWifi")
        if (json.has("clearExifOnSend")) MorowConfig.clearExifOnSend = json.getBoolean("clearExifOnSend")
        if (json.has("alwaysSendInHd")) MorowConfig.alwaysSendInHd = json.getBoolean("alwaysSendInHd")
        if (json.has("aggressiveVideoPreload")) MorowConfig.aggressiveVideoPreload = json.getBoolean("aggressiveVideoPreload")
        return true
    }
}
