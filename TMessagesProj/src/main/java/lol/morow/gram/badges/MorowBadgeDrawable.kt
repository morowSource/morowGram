package lol.morow.gram.badges

import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.drawable.Drawable
import org.telegram.messenger.AndroidUtilities
import org.telegram.ui.ActionBar.Theme

/**
 * Draws the morowGram arrow badge:
 * - DEV_CIRCLE_ARROW: arrow inside a circle (for @meedow and @morowgram)
 * - USER_ARROW: smaller clean arrow without circle (for morowGram users)
 */
class MorowBadgeDrawable(
    private val kind: MorowBadgeManager.BadgeKind
) : Drawable() {

    private val sizePx = AndroidUtilities.dp(
        if (kind == MorowBadgeManager.BadgeKind.DEV_CIRCLE_ARROW) 15f else 12f
    )

    private val circlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = AndroidUtilities.dpf2(1.4f)
    }

    private val arrowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        strokeWidth = AndroidUtilities.dpf2(
            if (kind == MorowBadgeManager.BadgeKind.DEV_CIRCLE_ARROW) 1.5f else 1.6f
        )
    }

    private val arrowPath = Path()

    init {
        setBounds(0, 0, sizePx, sizePx)
    }

    override fun draw(canvas: Canvas) {
        if (kind == MorowBadgeManager.BadgeKind.NONE) return
        val b = bounds
        val cx = b.exactCenterX()
        val cy = b.exactCenterY()
        val r = (b.width().coerceAtMost(b.height()) / 2f) - AndroidUtilities.dpf2(1f)

        val color = Theme.getColor(Theme.key_chats_verifiedBackground)
        circlePaint.color = color
        arrowPaint.color = color

        if (kind == MorowBadgeManager.BadgeKind.DEV_CIRCLE_ARROW) {
            canvas.drawCircle(cx, cy, r, circlePaint)
        }

        // Draw crisp right-pointing arrow (→)
        val halfW = r * (if (kind == MorowBadgeManager.BadgeKind.DEV_CIRCLE_ARROW) 0.52f else 0.72f)
        val head = halfW * 0.65f
        arrowPath.reset()
        arrowPath.moveTo(cx - halfW, cy)
        arrowPath.lineTo(cx + halfW, cy)
        arrowPath.moveTo(cx + halfW - head, cy - head)
        arrowPath.lineTo(cx + halfW, cy)
        arrowPath.lineTo(cx + halfW - head, cy + head)
        canvas.drawPath(arrowPath, arrowPaint)
    }

    override fun getIntrinsicWidth(): Int = sizePx
    override fun getIntrinsicHeight(): Int = sizePx
    override fun setAlpha(alpha: Int) {
        circlePaint.alpha = alpha
        arrowPaint.alpha = alpha
    }
    override fun setColorFilter(colorFilter: ColorFilter?) {
        circlePaint.colorFilter = colorFilter
        arrowPaint.colorFilter = colorFilter
    }
    @Deprecated("Deprecated in Java")
    override fun getOpacity(): Int = PixelFormat.TRANSLUCENT
}
