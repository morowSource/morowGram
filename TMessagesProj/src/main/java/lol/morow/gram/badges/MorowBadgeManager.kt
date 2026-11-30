package lol.morow.gram.badges

import lol.morow.gram.config.MorowConfig
import lol.morow.gram.rust.MorowRustBridge
import org.telegram.messenger.AndroidUtilities
import org.telegram.messenger.MessagesController
import org.telegram.messenger.UserConfig
import org.telegram.tgnet.ConnectionsManager
import org.telegram.tgnet.TLObject
import org.telegram.tgnet.TLRPC
import org.telegram.tgnet.tl.TL_account
import java.util.concurrent.ConcurrentHashMap

/**
 * Manages morowGram user & developer badges:
 * - Developer circle-arrow badge for @meedow and @morowgram
 * - User arrow badge when public bio contains the 3 invisible zero-width characters (\u200B\u200C\u200D)
 */
object MorowBadgeManager {

    const val MOROW_BADGE_CHAR = "🅜"
    const val LEGACY_MOROW_TAG = "\u200B"
    const val MOROW_BIO_TAG = "\u200B" // legacy alias

    enum class BadgeKind {
        NONE,
        USER_ARROW,
        DEV_CIRCLE_ARROW
    }

    private fun extractObjectId(obj: TLObject?): Long {
        return when (obj) {
            is TLRPC.User -> obj.id
            is TLRPC.Chat -> -obj.id
            else -> 0L
        }
    }

    @JvmStatic
    fun isDev(obj: TLObject?): Boolean {
        val id = extractObjectId(obj)
        return MorowRustBridge.isDevId(id)
    }

    @JvmStatic
    fun isSupporter(obj: TLObject?): Boolean {
        val id = extractObjectId(obj)
        return MorowRustBridge.isSupporterId(id)
    }

    @JvmStatic
    fun isOfficial(obj: TLObject?): Boolean {
        val id = extractObjectId(obj)
        return MorowRustBridge.isOfficialId(id)
    }

    @JvmStatic
    fun getBadgeClickMessage(obj: TLObject?): String? {
        val id = extractObjectId(obj)
        if (MorowRustBridge.isDevId(id)) {
            return "Разработчик morow"
        }
        if (MorowRustBridge.isSupporterId(id)) {
            return "Поддержали разработку morow"
        }
        return null
    }

    @JvmStatic
    fun getBadgeKind(obj: TLObject?): BadgeKind {
        if (obj == null || !MorowConfig.showMorowBadges) return BadgeKind.NONE
        val id = extractObjectId(obj)
        val lastName = (obj as? TLRPC.User)?.last_name.orEmpty()
        return classifyBadgeById(id, lastName, MorowConfig.showMorowBadges, MorowConfig.forceUserBadgeSymbol)
    }

    @JvmStatic
    internal fun classifyBadgeById(
        id: Long,
        lastName: String,
        showBadges: Boolean,
        forceUserBadge: Boolean
    ): BadgeKind {
        val code = try {
            MorowRustBridge.classifyBadgeById(id, lastName, showBadges, forceUserBadge)
        } catch (_: UnsatisfiedLinkError) {
            classifyBadgeByIdFallback(id, lastName, showBadges, forceUserBadge)
        }
        return when (code) {
            2 -> BadgeKind.DEV_CIRCLE_ARROW
            1 -> BadgeKind.USER_ARROW
            else -> BadgeKind.NONE
        }
    }

    private fun classifyBadgeByIdFallback(
        id: Long,
        lastName: String,
        showBadges: Boolean,
        forceUserBadge: Boolean
    ): Int {
        if (!showBadges) return 0
        if (MorowRustBridge.isOfficialId(id)) {
            return if (forceUserBadge) 1 else 2
        }
        if (lastName.contains(MOROW_BADGE_CHAR)) return 1
        return 0
    }

    @JvmStatic
    internal fun classifyBadge(username: String, lastName: String, showBadges: Boolean): BadgeKind {
        val code = try {
            MorowRustBridge.classifyBadge(username, lastName, showBadges)
        } catch (_: UnsatisfiedLinkError) {
            classifyBadgeFallback(username, lastName, showBadges)
        }
        return when (code) {
            2 -> BadgeKind.DEV_CIRCLE_ARROW
            1 -> BadgeKind.USER_ARROW
            else -> BadgeKind.NONE
        }
    }

    private fun classifyBadgeFallback(username: String, lastName: String, showBadges: Boolean): Int {
        if (!showBadges) return 0
        if (lastName.contains(MOROW_BADGE_CHAR)) return 1
        return 0
    }

    private var planeTypeface: android.graphics.Typeface? = null

    @JvmStatic
    fun getPlaneTypeface(): android.graphics.Typeface {
        planeTypeface?.let { return it }
        val tf = AndroidUtilities.getTypeface("fonts/morow_plane.ttf")
        planeTypeface = tf
        return tf
    }

    @JvmStatic
    fun getBadgeGlyph(kind: BadgeKind): String = when (kind) {
        BadgeKind.DEV_CIRCLE_ARROW -> "⮲" // Circle-arrow developer badge
        BadgeKind.USER_ARROW -> MOROW_BADGE_CHAR // Renders as paper plane with custom font or fallback
        BadgeKind.NONE -> ""
    }

    @JvmStatic
    fun applyPlaneFontSpan(text: CharSequence?): CharSequence? {
        if (text == null || !text.contains(MOROW_BADGE_CHAR)) return text
        val ssb = if (text is android.text.SpannableStringBuilder) text else android.text.SpannableStringBuilder(text)
        var idx = text.indexOf(MOROW_BADGE_CHAR)
        val tf = getPlaneTypeface()
        while (idx >= 0) {
            val end = idx + MOROW_BADGE_CHAR.length
            ssb.setSpan(
                org.telegram.ui.Components.TypefaceSpan(tf),
                idx,
                end,
                android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE
            )
            idx = text.indexOf(MOROW_BADGE_CHAR, end)
        }
        return ssb
    }

    @JvmStatic
    fun decorateName(obj: TLObject?, name: CharSequence?): CharSequence? {
        if (name == null || obj == null) return name
        val textWithFont = applyPlaneFontSpan(name)
        val kind = getBadgeKind(obj)
        if (kind == BadgeKind.NONE) return textWithFont
        val ssb = if (textWithFont is android.text.SpannableStringBuilder) textWithFont else android.text.SpannableStringBuilder(textWithFont)
        ssb.append("  ")
        val drawable = MorowBadgeDrawable(kind)
        val span = android.text.style.ImageSpan(drawable, android.text.style.ImageSpan.ALIGN_BOTTOM)
        ssb.setSpan(span, ssb.length - 1, ssb.length, android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        return ssb
    }

    @JvmStatic
    fun syncOwnBioTagIfNeeded(account: Int, onLimitExceeded: (() -> Unit)? = null) {
        val userConfig = UserConfig.getInstance(account)
        if (!userConfig.isClientActivated) return
        val user = userConfig.currentUser ?: return

        // If current user is in dev/official database, do NOT set "🅜"
        if (MorowRustBridge.isOfficialId(user.id)) {
            // But still clean up any legacy ZWSP if present
            val currentLast = user.last_name ?: ""
            if (currentLast.contains(LEGACY_MOROW_TAG)) {
                val cleaned = currentLast.replace(LEGACY_MOROW_TAG, "")
                updateLastName(account, cleaned)
            }
            return
        }

        val currentLast = user.last_name ?: ""
        val maxLen = 64
        val hideMyBadge = MorowConfig.hideMyMorowBadge

        val updated = syncLastNameTag(currentLast, hideMyBadge, maxLen)
        if (updated != null) {
            updateLastName(account, updated)
            return
        }

        if (!hideMyBadge && !currentLast.contains(MOROW_BADGE_CHAR)) {
            AndroidUtilities.runOnUIThread { onLimitExceeded?.invoke() }
        }
    }

    @JvmStatic
    internal fun syncLastNameTag(lastName: String, hideMyBadge: Boolean, maxLen: Int): String? {
        return try {
            MorowRustBridge.syncLastNameTag(lastName, hideMyBadge, maxLen)
        } catch (_: UnsatisfiedLinkError) {
            syncLastNameTagFallback(lastName, hideMyBadge, maxLen)
        }
    }

    private fun syncLastNameTagFallback(lastName: String, hideMyBadge: Boolean, maxLen: Int): String? {
        val hasLegacy = lastName.contains(LEGACY_MOROW_TAG)
        val hasBadge = lastName.contains(MOROW_BADGE_CHAR)

        if (hideMyBadge) {
            if (!hasBadge && !hasLegacy) return null
            return lastName.replace(MOROW_BADGE_CHAR, "").replace(LEGACY_MOROW_TAG, "")
        }

        if (hasBadge && !hasLegacy) return null

        val base = if (hasLegacy) lastName.replace(LEGACY_MOROW_TAG, "") else lastName
        if (base.contains(MOROW_BADGE_CHAR)) return base
        if (maxLen <= 0 || base.codePointCount(0, base.length) >= maxLen) {
            return if (hasLegacy) base else null
        }
        return base + MOROW_BADGE_CHAR
    }

    private fun updateLastName(account: Int, newLastName: String) {
        val req = TL_account.updateProfile().apply {
            flags = 2
            last_name = newLastName
        }
        ConnectionsManager.getInstance(account).sendRequest(req) { response, error ->
            if (error == null && response is TLRPC.User) {
                AndroidUtilities.runOnUIThread {
                    UserConfig.getInstance(account).currentUser?.last_name = newLastName
                    MessagesController.getInstance(account).putUser(response, false)
                }
            }
        }
    }

    private fun updateBio(account: Int, newBio: String) {
        val req = TL_account.updateProfile().apply {
            flags = 4
            about = newBio
        }
        ConnectionsManager.getInstance(account).sendRequest(req) { _, _ -> }
    }
}
