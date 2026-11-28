package lol.morow.gram.preferences

import android.content.Context
import android.view.View
import com.th3nekit.finegram.preferences.BaseCGPreferencesEntry
import lol.morow.gram.badges.MorowBadgeManager
import lol.morow.gram.config.MorowConfig
import org.telegram.messenger.R
import org.telegram.ui.Components.BulletinFactory
import org.telegram.ui.Components.UItem
import org.telegram.ui.Components.UniversalAdapter
import java.util.ArrayList

class MorowFeaturesPreferencesEntry : BaseCGPreferencesEntry() {

    override fun getTitle(): CharSequence = "morowGram Features & Badges"

    override fun fillItems(items: ArrayList<UItem>, adapter: UniversalAdapter) {
        items.add(UItem.asHeader("Morow Badges"))
        items.add(
            UItem.asCheck(1, "Показывать значки morow")
                .setChecked(MorowConfig.showMorowBadges)
        )
        items.add(
            UItem.asCheck(2, "Скрыть мой значок (убрать из био)")
                .setChecked(MorowConfig.hideMyMorowBadge)
        )
        items.add(
            UItem.asShadow(
                "Значок morow добавляет 3 невидимых символа в ваше публичное био. " +
                    "Если длина био близка к лимиту, оно не будет перезаписано."
            )
        )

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

        items.add(UItem.asHeader("Privacy & Security"))
        items.add(
            UItem.asCheck(7, "Очищать UTM-метки при копировании ссылок")
                .setChecked(MorowConfig.stripUtmOnCopy)
        )
        items.add(
            UItem.asCheck(8, "Защита от фишинговых ссылок")
                .setChecked(MorowConfig.phishingLinkGuard)
        )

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
    }

    override fun onClick(item: UItem, view: View, position: Int, x: Float, y: Float) {
        when (item.id) {
            1 -> {
                MorowConfig.showMorowBadges = !MorowConfig.showMorowBadges
                listView?.adapter?.update(true)
            }
            2 -> {
                MorowConfig.hideMyMorowBadge = !MorowConfig.hideMyMorowBadge
                MorowBadgeManager.syncOwnBioTagIfNeeded(currentAccount) {
                    BulletinFactory.of(this).createSimpleBulletin(
                        R.raw.info,
                        "Био слишком длинное: не удалось добавить тег morow"
                    ).show()
                }
                listView?.adapter?.update(true)
            }
            3 -> {
                MorowConfig.bottomDockEnabled = !MorowConfig.bottomDockEnabled
                listView?.adapter?.update(true)
            }
            4 -> {
                MorowConfig.rustBlurHeader = !MorowConfig.rustBlurHeader
                listView?.adapter?.update(true)
            }
            5 -> {
                MorowConfig.hideKeyboardOnChatScroll = !MorowConfig.hideKeyboardOnChatScroll
                listView?.adapter?.update(true)
            }
            6 -> {
                MorowConfig.formatTimeWithSeconds = !MorowConfig.formatTimeWithSeconds
                listView?.adapter?.update(true)
            }
            7 -> {
                MorowConfig.stripUtmOnCopy = !MorowConfig.stripUtmOnCopy
                listView?.adapter?.update(true)
            }
            8 -> {
                MorowConfig.phishingLinkGuard = !MorowConfig.phishingLinkGuard
                listView?.adapter?.update(true)
            }
            9 -> {
                MorowConfig.confirmCallAction = !MorowConfig.confirmCallAction
                listView?.adapter?.update(true)
            }
            10 -> {
                MorowConfig.confirmStickerSend = !MorowConfig.confirmStickerSend
                listView?.adapter?.update(true)
            }
            11 -> {
                MorowConfig.unlimitedRecentStickers = !MorowConfig.unlimitedRecentStickers
                listView?.adapter?.update(true)
            }
        }
    }
}
