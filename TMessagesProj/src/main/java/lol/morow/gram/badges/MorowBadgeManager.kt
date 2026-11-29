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

    const val MOROW_BIO_TAG = "\u200B"
    private val DEV_USERNAMES = setOf("meeedow", "meedow", "morowgram")
    private val bioTagCache = ConcurrentHashMap<Long, Boolean>()

    enum class BadgeKind {
        NONE,
        USER_ARROW,
        DEV_CIRCLE_ARROW
    }

    private fun collectUsernames(obj: TLObject?): List<String> {
        val result = mutableListOf<String>()
        when (obj) {
            is TLRPC.User -> {
                obj.username?.let { result.add(it) }
                obj.usernames?.forEach { it.username?.let { u -> result.add(u) } }
            }
            is TLRPC.Chat -> {
                obj.username?.let { result.add(it) }
                obj.usernames?.forEach { it.username?.let { u -> result.add(u) } }
            }
        }
        return result
    }

    @JvmStatic
    fun getBadgeClickMessage(obj: TLObject?): String? {
        val allUsernames = collectUsernames(obj).map { it.trim().trimStart('@').lowercase() }
        for (u in allUsernames) {
            if (u == "morowgram") {
                return "Это официальный канал morowGram"
            }
            if (u == "meeedow" || u == "meedow") {
                return "Создатель morowGram"
            }
        }
        return null
    }

    @JvmStatic
    fun getBadgeKind(obj: TLObject?): BadgeKind {
        if (obj == null || !MorowConfig.showMorowBadges) return BadgeKind.NONE
        val allUsernames = collectUsernames(obj).map { it.trim().trimStart('@').lowercase() }
        for (u in allUsernames) {
            if (DEV_USERNAMES.contains(u)) {
                return BadgeKind.DEV_CIRCLE_ARROW
            }
        }
        val primaryUsername = allUsernames.firstOrNull().orEmpty()
        val lastName = (obj as? TLRPC.User)?.last_name.orEmpty()
        return classifyBadge(primaryUsername, lastName, MorowConfig.showMorowBadges)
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
        val normalized = username.trim().trimStart('@').lowercase()
        if (DEV_USERNAMES.contains(normalized)) return 2
        if (lastName.contains(MOROW_BIO_TAG)) return 1
        return 0
    }

    @JvmStatic
    fun getBadgeGlyph(kind: BadgeKind): String = when (kind) {
        BadgeKind.DEV_CIRCLE_ARROW -> "⮲" // Circle-arrow developer badge
        BadgeKind.USER_ARROW -> "➔"      // Arrow user badge
        BadgeKind.NONE -> ""
    }

    @JvmStatic
    fun decorateName(obj: TLObject?, name: CharSequence?): CharSequence? {
        if (name == null || obj == null) return name
        val kind = getBadgeKind(obj)
        if (kind == BadgeKind.NONE) return name
        val ssb = android.text.SpannableStringBuilder(name)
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
        val currentLast = user.last_name ?: ""
        val maxLen = 64
        val hideMyBadge = MorowConfig.hideMyMorowBadge

        val updated = syncLastNameTag(currentLast, hideMyBadge, maxLen)
        if (updated != null) {
            updateLastName(account, updated)
            return
        }

        if (!hideMyBadge && !currentLast.contains(MOROW_BIO_TAG)) {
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
        if (hideMyBadge) {
            if (!lastName.contains(MOROW_BIO_TAG)) return null
            return lastName.replace(MOROW_BIO_TAG, "")
        }
        if (lastName.contains(MOROW_BIO_TAG)) return null
        if (maxLen <= 0 || lastName.codePointCount(0, lastName.length) >= maxLen) return null
        return lastName + MOROW_BIO_TAG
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
