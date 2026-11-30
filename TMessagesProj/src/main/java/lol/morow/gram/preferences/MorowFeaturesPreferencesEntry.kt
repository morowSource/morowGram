package lol.morow.gram.preferences

import android.content.Context
import android.view.View
import com.th3nekit.finegram.preferences.BaseCGPreferencesEntry
import lol.morow.gram.badges.MorowBadgeManager
import lol.morow.gram.config.MorowConfig
import org.telegram.messenger.UserConfig
import org.telegram.messenger.R
import org.telegram.ui.Components.BulletinFactory
import org.telegram.ui.Components.UItem
import org.telegram.ui.Components.UniversalAdapter
import java.util.ArrayList

class MorowFeaturesPreferencesEntry : BaseCGPreferencesEntry() {

    override fun getTitle(): CharSequence = "morowGram Features & Badges"

    override fun fillItems(items: ArrayList<UItem>, adapter: UniversalAdapter) {
        val currentUserId = UserConfig.getInstance(currentAccount).clientUserId
        val isOfficial = lol.morow.gram.rust.MorowRustBridge.isOfficialId(currentUserId)

        items.add(UItem.asHeader("Morow Badges"))
        items.add(
            UItem.asCheck(1, "Показывать значки morow")
                .setChecked(MorowConfig.showMorowBadges)
        )
        if (isOfficial) {
            items.add(
                UItem.asCheck(12, "Принудительный символ бейджа")
                    .setChecked(MorowConfig.forceUserBadgeSymbol)
            )
            items.add(
                UItem.asShadow(
                    "Для аккаунтов команды и партнеров morowGram: заменяет бейдж разработчика на стандартный символ самолётика пользователя."
                )
            )
        } else {
            items.add(
                UItem.asCheck(2, "Скрыть мой значок (убрать из фамилии)")
                    .setChecked(MorowConfig.hideMyMorowBadge)
            )
            items.add(
                UItem.asShadow(
                    "Значок morow добавляет видимый символ 🅜 в вашу фамилию. В клиенте morowGram он отображается как фирменный самолётик."
                )
            )
        }

        items.add(UItem.asHeader("Interface & Navigation"))
        items.add(
            UItem.asCheck(3, "Нижний док (Bottom Dock)")
                .setChecked(MorowConfig.bottomDockEnabled)
        )
        items.add(
            UItem.asCheck(4, "Rust-размытие заголовков")
                .setChecked(MorowConfig.rustBlurHeader)
        )
        items.add(
            UItem.asCheck(5, "Скрывать клавиатуру при скролле чата")
                .setChecked(MorowConfig.hideKeyboardOnChatScroll)
        )
        items.add(
            UItem.asCheck(6, "Показывать секунды во времени сообщений")
                .setChecked(MorowConfig.formatTimeWithSeconds)
        )
        items.add(UItem.asShadow(null))

        items.add(UItem.asHeader("Privacy & Security"))
        items.add(
            UItem.asCheck(7, "Очищать UTM-метки при копировании ссылок")
                .setChecked(MorowConfig.stripUtmOnCopy)
        )
        items.add(
            UItem.asCheck(8, "Защита от фишинговых ссылок")
                .setChecked(MorowConfig.phishingLinkGuard)
        )
        items.add(UItem.asShadow(null))

        items.add(UItem.asHeader("Confirmations & Media"))
        items.add(
            UItem.asCheck(9, "Подтверждать звонок перед началом")
                .setChecked(MorowConfig.confirmCallAction)
        )
        items.add(
            UItem.asCheck(10, "Подтверждать отправку стикера")
                .setChecked(MorowConfig.confirmStickerSend)
        )
        items.add(
            UItem.asCheck(11, "Безлимитные недавние стикеры")
                .setChecked(MorowConfig.unlimitedRecentStickers)
        )
        items.add(UItem.asShadow(null))

        items.add(UItem.asHeader("Diagnostics"))
        items.add(
            UItem.asButton(13, R.drawable.msg_settings, "Диагностика Rust", if (lol.morow.gram.rust.MorowRustBridge.isNativeLoaded) "Активно" else "Fallback")
        )
        items.add(UItem.asShadow(null))
    }

    override fun onClick(item: UItem, view: View, position: Int, x: Float, y: Float) {
        when (item.id) {
            1 -> {
                MorowConfig.showMorowBadges = !MorowConfig.showMorowBadges
                updateRows(true)
            }
            2 -> {
                MorowConfig.hideMyMorowBadge = !MorowConfig.hideMyMorowBadge
                MorowBadgeManager.syncOwnBioTagIfNeeded(currentAccount) {
                    BulletinFactory.of(this).createSimpleBulletin(
                        R.raw.info,
                        "Фамилия слишком длинная: не удалось добавить тег morow"
                    ).show()
                }
                updateRows(true)
            }
            12 -> {
                MorowConfig.forceUserBadgeSymbol = !MorowConfig.forceUserBadgeSymbol
                updateRows(true)
            }
            3 -> {
                MorowConfig.bottomDockEnabled = !MorowConfig.bottomDockEnabled
                updateRows(true)
            }
            4 -> {
                MorowConfig.rustBlurHeader = !MorowConfig.rustBlurHeader
                updateRows(true)
            }
            5 -> {
                MorowConfig.hideKeyboardOnChatScroll = !MorowConfig.hideKeyboardOnChatScroll
                updateRows(true)
            }
            6 -> {
                MorowConfig.formatTimeWithSeconds = !MorowConfig.formatTimeWithSeconds
                updateRows(true)
            }
            7 -> {
                MorowConfig.stripUtmOnCopy = !MorowConfig.stripUtmOnCopy
                updateRows(true)
            }
            8 -> {
                MorowConfig.phishingLinkGuard = !MorowConfig.phishingLinkGuard
                updateRows(true)
            }
            9 -> {
                MorowConfig.confirmCallAction = !MorowConfig.confirmCallAction
                updateRows(true)
            }
            10 -> {
                MorowConfig.confirmStickerSend = !MorowConfig.confirmStickerSend
                updateRows(true)
            }
            11 -> {
                MorowConfig.unlimitedRecentStickers = !MorowConfig.unlimitedRecentStickers
                updateRows(true)
            }
            13 -> {
                presentFragment(lol.morow.gram.rust.RustDiagnosticsPreferencesEntry())
            }
        }
    }
}
