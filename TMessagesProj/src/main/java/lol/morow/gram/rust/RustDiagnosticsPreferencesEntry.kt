package lol.morow.gram.rust

import android.view.View
import com.th3nekit.finegram.preferences.BaseCGPreferencesEntry
import com.th3nekit.finegram.preferences.helpers.SettingsHelper
import org.json.JSONObject
import org.telegram.messenger.R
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

    override fun getTitle(): CharSequence = "Диагностика Rust"

    override fun fillItems(items: ArrayList<UItem>, adapter: UniversalAdapter) {
        val json = JSONObject(MorowRustBridge.nativeDiagnosticsJson())
        val version = json.optString("version", "unknown")
        val abi = json.optString("abi", "unknown")
        val workers = json.optInt("tokio_workers", 0)
        val subsystems = json.optJSONArray("subsystems")
        val subsList = buildString {
            if (subsystems != null) {
                for (i in 0 until subsystems.length()) {
                    if (i > 0) append(", ")
                    append(subsystems.getString(i))
                }
            }
        }

        items.add(UItem.asHeader("libmorow_core.so"))
        items.add(SettingsHelper.asTextDetail(statusRow, 0, "Статус ядра", "Loaded (v$version)"))
        items.add(SettingsHelper.asTextDetail(abiRow, 0, "Архитектура", abi))
        items.add(SettingsHelper.asTextDetail(runtimeRow, 0, "Tokio / Rayon", "$workers worker threads"))
        items.add(SettingsHelper.asTextDetail(subsystemsRow, 0, "Подсистемы (6)", subsList))
    }

    override fun onClick(item: UItem, view: View, position: Int, x: Float, y: Float) {
        // Read-only diagnostics
    }
}
