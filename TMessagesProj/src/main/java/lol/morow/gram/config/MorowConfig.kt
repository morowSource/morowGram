package lol.morow.gram.config

import android.app.Activity
import android.content.SharedPreferences
import androidx.annotation.Keep
import androidx.core.content.edit
import com.th3nekit.finegram.core.configs.FinegramAppearanceConfig
import com.th3nekit.finegram.core.configs.FinegramCameraConfig
import com.th3nekit.finegram.core.configs.FinegramChatsConfig
import com.th3nekit.finegram.core.configs.FinegramCoreConfig
import com.th3nekit.finegram.core.configs.FinegramDebugConfig
import com.th3nekit.finegram.core.configs.FinegramMessagesConfig
import com.th3nekit.finegram.core.configs.FinegramPlayerConfig
import com.th3nekit.finegram.core.configs.FinegramPrivacyConfig
import org.telegram.messenger.ApplicationLoader

/**
 * Central configuration entry point for morowGram under lol.morow.gram.config.
 * Provides typed access to core, appearance, chats, messages, camera, player, privacy, and network settings.
 */
@Keep
object MorowConfig {

    private val prefs: SharedPreferences
        get() = ApplicationLoader.applicationContext.getSharedPreferences("morowconfig", Activity.MODE_PRIVATE)

    val core: FinegramCoreConfig get() = FinegramCoreConfig
    val appearance: FinegramAppearanceConfig get() = FinegramAppearanceConfig
    val chats: FinegramChatsConfig get() = FinegramChatsConfig
    val messages: FinegramMessagesConfig get() = FinegramMessagesConfig
    val camera: FinegramCameraConfig get() = FinegramCameraConfig
    val player: FinegramPlayerConfig get() = FinegramPlayerConfig
    val privacy: FinegramPrivacyConfig get() = FinegramPrivacyConfig
    val debug: FinegramDebugConfig get() = FinegramDebugConfig

    const val CUSTOM_SAVE_PATH = "morowGram"

    // Monet toggle: false by default so signature morowGram blue theme is active
    var useMonetTheme: Boolean
        get() = prefs.getBoolean("use_monet_theme", false)
        set(value) = prefs.edit { putBoolean("use_monet_theme", value) }

    // DoH / DoT settings (managed by Rust net_core)
    var dohEnabled: Boolean
        get() = prefs.getBoolean("doh_enabled", false)
        set(value) = prefs.edit { putBoolean("doh_enabled", value) }

    var dohProvider: String
        get() = prefs.getString("doh_provider", "cloudflare") ?: "cloudflare"
        set(value) = prefs.edit { putString("doh_provider", value) }

    var dohCustomUrl: String
        get() = prefs.getString("doh_custom_url", "") ?: ""
        set(value) = prefs.edit { putString("doh_custom_url", value) }

    // Proxy behavior
    var autoDisableProxyOnTrustedWifi: Boolean
        get() = prefs.getBoolean("auto_disable_proxy_trusted_wifi", false)
        set(value) = prefs.edit { putBoolean("auto_disable_proxy_trusted_wifi", value) }

    var trustedWifiSsids: String
        get() = prefs.getString("trusted_wifi_ssids", "") ?: ""
        set(value) = prefs.edit { putString("trusted_wifi_ssids", value) }

    var disableProxyOnVpn: Boolean
        get() = prefs.getBoolean("disable_proxy_on_vpn", false)
        set(value) = prefs.edit { putBoolean("disable_proxy_on_vpn", value) }

    // Behavior conflict resolution switches (Finegram vs exteraGram)
    var useExteraTabStyle: Boolean
        get() = prefs.getBoolean("use_extera_tab_style", false)
        set(value) = prefs.edit { putBoolean("use_extera_tab_style", value) }

    var useExteraDrawerNavigation: Boolean
        get() = prefs.getBoolean("use_extera_drawer_nav", false)
        set(value) = prefs.edit { putBoolean("use_extera_drawer_nav", value) }

    // Media & cache policies
    var clearExifOnSend: Boolean
        get() = prefs.getBoolean("clear_exif_on_send", true)
        set(value) = prefs.edit { putBoolean("clear_exif_on_send", value) }

    var alwaysSendInHd: Boolean
        get() = prefs.getBoolean("always_send_in_hd", false)
        set(value) = prefs.edit { putBoolean("always_send_in_hd", value) }

    var aggressiveVideoPreload: Boolean
        get() = prefs.getBoolean("aggressive_video_preload", true)
        set(value) = prefs.edit { putBoolean("aggressive_video_preload", value) }

    // Bottom dock enabled by default
    var bottomDockEnabled: Boolean
        get() = prefs.getBoolean("bottom_dock_enabled", true)
        set(value) = prefs.edit { putBoolean("bottom_dock_enabled", value) }

    // Morow Badges
    var showMorowBadges: Boolean
        get() = prefs.getBoolean("show_morow_badges", true)
        set(value) = prefs.edit { putBoolean("show_morow_badges", value) }

    var hideMyMorowBadge: Boolean
        get() = prefs.getBoolean("hide_my_morow_badge", false)
        set(value) = prefs.edit { putBoolean("hide_my_morow_badge", value) }

    var forceUserBadgeSymbol: Boolean
        get() = prefs.getBoolean("force_user_badge_symbol", false)
        set(value) = prefs.edit { putBoolean("force_user_badge_symbol", value) }

    // 10 morowGram features
    var stripUtmOnCopy: Boolean
        get() = prefs.getBoolean("strip_utm_on_copy", true)
        set(value) = prefs.edit { putBoolean("strip_utm_on_copy", value) }

    var phishingLinkGuard: Boolean
        get() = prefs.getBoolean("phishing_link_guard", true)
        set(value) = prefs.edit { putBoolean("phishing_link_guard", value) }

    var rustBlurHeader: Boolean
        get() = prefs.getBoolean("rust_blur_header", true)
        set(value) = prefs.edit { putBoolean("rust_blur_header", value) }

    var confirmCallAction: Boolean
        get() = prefs.getBoolean("confirm_call_action", false)
        set(value) = prefs.edit { putBoolean("confirm_call_action", value) }

    var confirmStickerSend: Boolean
        get() = prefs.getBoolean("confirm_sticker_send", false)
        set(value) = prefs.edit { putBoolean("confirm_sticker_send", value) }

    var hideKeyboardOnChatScroll: Boolean
        get() = prefs.getBoolean("hide_keyboard_on_scroll", true)
        set(value) = prefs.edit { putBoolean("hide_keyboard_on_scroll", value) }

    var formatTimeWithSeconds: Boolean
        get() = prefs.getBoolean("format_time_with_seconds", false)
        set(value) = prefs.edit { putBoolean("format_time_with_seconds", value) }

    var unlimitedRecentStickers: Boolean
        get() = prefs.getBoolean("unlimited_recent_stickers", true)
        set(value) = prefs.edit { putBoolean("unlimited_recent_stickers", value) }
}
