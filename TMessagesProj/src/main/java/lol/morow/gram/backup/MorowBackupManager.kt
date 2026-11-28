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
        val nonce = ByteArray(12).also { SecureRandom().nextBytes(it) }
        val packed = MorowRustBridge.nativePackBackup(
            deriveKey32(),
            nonce,
            json.toString().toByteArray(Charsets.UTF_8)
        )
        if (packed.isEmpty()) return false
        targetFile.writeBytes(packed)
        return true
    }

    fun importBackup(file: File): Boolean {
        val bytes = file.readBytes()
        val jsonBytes = if (bytes.size >= 5 && bytes[0] == 'M'.code.toByte() && bytes[1] == 'R'.code.toByte()) {
            MorowRustBridge.nativeUnpackBackup(deriveKey32(), bytes)
        } else {
            // Plain JSON import (e.g., exteraGram backup)
            bytes
        }
        if (jsonBytes.isEmpty()) return false
        val json = JSONObject(String(jsonBytes, Charsets.UTF_8))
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
