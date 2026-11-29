package lol.morow.gram.rust

import android.os.Build
import android.view.View
import com.th3nekit.finegram.preferences.BaseCGPreferencesEntry
import com.th3nekit.finegram.preferences.helpers.SettingsHelper
import org.json.JSONObject
import org.telegram.messenger.AndroidUtilities
import org.telegram.messenger.LocaleController
import org.telegram.messenger.R
import org.telegram.ui.Components.BulletinFactory
import org.telegram.ui.Components.UItem
import org.telegram.ui.Components.UniversalAdapter
import java.util.ArrayList

/**
 * Rust NDK Diagnostics screen inside morowGram Settings.
 */
class RustDiagnosticsPreferencesEntry : BaseCGPreferencesEntry() {

    private val statusRow = 1
    private val abiRow = 2
    private val runtimeRow = 3
    private val subsystemsRow = 4
    private val copyRow = 5

    private var lastReportText: String = ""

    override fun getTitle(): CharSequence = "Диагностика Rust"

    override fun fillItems(items: ArrayList<UItem>, adapter: UniversalAdapter) {
        val rawJson = if (MorowRustBridge.isNativeLoaded) {
            try {
                MorowRustBridge.nativeDiagnosticsJson()
            } catch (_: UnsatisfiedLinkError) {
                null
            }
        } else {
            null
        }

        val json = rawJson?.let {
            try {
                JSONObject(it)
            } catch (_: Exception) {
                null
            }
        }

        val statusValue: String
        val abi: String
        val runtimeValue: String
        val subsystemCount: Int
        val subsList: String

        if (json != null) {
            val version = json.optString("version", "unknown")
            statusValue = "Loaded (v$version)"
            abi = json.optString("abi", "unknown")
            val workers = json.optInt("tokio_workers", 0)
            runtimeValue = "$workers worker threads"
            val subsystems = json.optJSONArray("subsystems")
            subsystemCount = subsystems?.length() ?: 0
            subsList = buildString {
                if (subsystems != null) {
                    for (i in 0 until subsystems.length()) {
                        if (i > 0) append(", ")
                        append(subsystems.getString(i))
                    }
                }
            }.ifEmpty { "none" }
        } else {
            statusValue = "Fallback (Pure Kotlin)"
            abi = Build.SUPPORTED_ABIS.firstOrNull() ?: "unknown"
            runtimeValue = "JVM fallback"
            subsystemCount = 0
            subsList = "N/A"
        }

        lastReportText = buildString {
            appendLine("morowGram Rust Core Diagnostics")
            appendLine("Status: $statusValue")
            appendLine("ABI: $abi")
            appendLine("Tokio / Rayon: $runtimeValue")
            appendLine("Subsystems ($subsystemCount): $subsList")
        }

        items.add(UItem.asHeader("libmorow_core.so"))
        items.add(SettingsHelper.asTextDetail(statusRow, 0, "Статус ядра", statusValue))
        items.add(SettingsHelper.asTextDetail(abiRow, 0, "Архитектура", abi))
        items.add(SettingsHelper.asTextDetail(runtimeRow, 0, "Tokio / Rayon", runtimeValue))
        items.add(SettingsHelper.asTextDetail(subsystemsRow, 0, "Подсистемы ($subsystemCount)", subsList))
        items.add(UItem.asShadow(null))
        items.add(UItem.asButton(copyRow, R.drawable.msg_copy, "Копировать отчёт диагностики"))
    }

    override fun onClick(item: UItem, view: View, position: Int, x: Float, y: Float) {
        if (item.id == copyRow && lastReportText.isNotEmpty()) {
            val sanitized = MorowRustBridge.sanitizeLogBlock(lastReportText, 50)
            if (AndroidUtilities.addToClipboard(sanitized)) {
                BulletinFactory.of(this).createCopyBulletin(LocaleController.getString(R.string.TextCopied)).show()
            }
        }
    }
}
