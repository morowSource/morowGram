package lol.morow.gram.badges

import lol.morow.gram.config.MorowConfig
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

    const val MOROW_BIO_TAG = "\u200B\u200C\u200D"
    private val DEV_USERNAMES = setOf("meedow", "morowgram")
    private val bioTagCache = ConcurrentHashMap<Long, Boolean>()

    enum class BadgeKind {
        NONE,
        USER_ARROW,
        DEV_CIRCLE_ARROW
    }

    @JvmStatic
    fun getBadgeKind(obj: TLObject?): BadgeKind {
        if (obj == null || !MorowConfig.showMorowBadges) return BadgeKind.NONE
        val username = when (obj) {
            is TLRPC.User -> obj.username
            is TLRPC.Chat -> obj.username
            else -> null
        }?.lowercase()

        if (username != null && DEV_USERNAMES.contains(username)) {
            return BadgeKind.DEV_CIRCLE_ARROW
        }

        if (obj is TLRPC.User) {
            val full = MessagesController.getInstance(UserConfig.selectedAccount).getUserFull(obj.id)
            val about = full?.about
            if (about != null) {
                val hasTag = about.contains(MOROW_BIO_TAG)
                bioTagCache[obj.id] = hasTag
                if (hasTag) return BadgeKind.USER_ARROW
            } else if (bioTagCache[obj.id] == true) {
                return BadgeKind.USER_ARROW
            }
        }
        return BadgeKind.NONE
    }

    @JvmStatic
    fun getBadgeGlyph(kind: BadgeKind): String = when (kind) {
        BadgeKind.DEV_CIRCLE_ARROW -> "⮲" // Circle-arrow developer badge
        BadgeKind.USER_ARROW -> "➔"      // Arrow user badge
        BadgeKind.NONE -> ""
    }

    @JvmStatic
    fun syncOwnBioTagIfNeeded(account: Int, onLimitExceeded: (() -> Unit)? = null) {
        val userConfig = UserConfig.getInstance(account)
        if (!userConfig.isClientActivated) return
        val selfId = userConfig.getClientUserId()
        val mc = MessagesController.getInstance(account)
        val full = mc.getUserFull(selfId) ?: return
        val currentBio = full.about ?: ""
        val maxLen = if (userConfig.isPremium) 140 else 70

        if (MorowConfig.hideMyMorowBadge) {
            if (currentBio.contains(MOROW_BIO_TAG)) {
                val updated = currentBio.replace(MOROW_BIO_TAG, "")
                updateBio(account, updated)
            }
            return
        }

        if (currentBio.contains(MOROW_BIO_TAG)) {
            bioTagCache[selfId] = true
            return
        }

        if (currentBio.length + MOROW_BIO_TAG.length > maxLen) {
            AndroidUtilities.runOnUIThread { onLimitExceeded?.invoke() }
            return
        }

        updateBio(account, currentBio + MOROW_BIO_TAG)
        bioTagCache[selfId] = true
    }

    private fun updateBio(account: Int, newBio: String) {
        val req = TL_account.updateProfile().apply {
            flags = 4
            about = newBio
        }
        ConnectionsManager.getInstance(account).sendRequest(req) { _, _ -> }
    }
}
