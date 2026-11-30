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
 * Draws the official morowGram aerodynamic paper-plane badge:
 * - DEV_CIRCLE_ARROW: solid accent circle with a crisp, centered white paper plane (matching the official morowGram logo)
 * - USER_ARROW: sleek curved paper plane in accent color (for verified morowGram users)
 */
class MorowBadgeDrawable(
    val kind: MorowBadgeManager.BadgeKind
) : Drawable() {

    private val sizePx = AndroidUtilities.dp(
        if (kind == MorowBadgeManager.BadgeKind.DEV_CIRCLE_ARROW) 14f else 12f
    )

    private val circlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }

    private val planePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }

    // Direct cubic bezier curve geometry of the official aerodynamic paper plane (viewport 72x72)
    // No runtime SVG string parsing or external dependencies - fully hardware accelerated and R8-safe.
    private val planePath: Path = Path().apply {
        moveTo(6.232f, 35.046f)
        cubicTo(22.115f, 28.147f, 32.706f, 23.599f, 38.006f, 21.401f)
        cubicTo(53.136f, 15.126f, 56.28f, 14.036f, 58.329f, 14.0f)
        cubicTo(58.78f, 13.992f, 59.788f, 14.104f, 60.441f, 14.632f)
        cubicTo(60.992f, 15.078f, 61.143f, 15.68f, 61.216f, 16.103f)
        cubicTo(61.289f, 16.526f, 61.379f, 17.489f, 61.307f, 18.241f)
        cubicTo(60.487f, 26.831f, 56.939f, 47.675f, 55.134f, 57.295f)
        cubicTo(54.371f, 61.366f, 52.867f, 62.731f, 51.411f, 62.865f)
        cubicTo(48.247f, 63.155f, 45.844f, 60.78f, 42.78f, 58.777f)
        cubicTo(37.985f, 55.643f, 35.276f, 53.692f, 30.621f, 50.634f)
        cubicTo(25.242f, 47.1f, 28.729f, 45.157f, 31.795f, 41.983f)
        cubicTo(32.597f, 41.152f, 46.537f, 28.51f, 46.807f, 27.363f)
        cubicTo(46.841f, 27.22f, 46.872f, 26.685f, 46.554f, 26.403f)
        cubicTo(46.235f, 26.12f, 45.765f, 26.217f, 45.426f, 26.294f)
        cubicTo(44.945f, 26.402f, 37.284f, 31.451f, 22.444f, 41.438f)
        cubicTo(20.27f, 42.927f, 18.3f, 43.652f, 16.536f, 43.614f)
        cubicTo(14.591f, 43.572f, 10.849f, 42.518f, 8.067f, 41.616f)
        cubicTo(4.655f, 40.51f, 2.448f, 39.938f, 2.684f, 38.06f)
        cubicTo(2.807f, 37.082f, 3.99f, 36.077f, 6.232f, 35.046f)
        close()
    }

    init {
        setBounds(0, 0, sizePx, sizePx)
    }

    override fun draw(canvas: Canvas) {
        if (kind == MorowBadgeManager.BadgeKind.NONE) return
        val b = bounds
        val w = b.width().toFloat()
        val h = b.height().toFloat()
        if (w <= 0f || h <= 0f) return

        val cx = b.left + w / 2f
        val cy = b.top + h / 2f
        val r = w.coerceAtMost(h) / 2f

        val rawColor = Theme.getColor(Theme.key_chats_verifiedBackground)
        val accentColor = if (rawColor != 0) rawColor else 0xFF3D8BFF.toInt()

        if (kind == MorowBadgeManager.BadgeKind.DEV_CIRCLE_ARROW) {
            // Official developer badge: solid accent circle with ample breathing room around plane
            circlePaint.color = accentColor
            canvas.drawCircle(cx, cy, r, circlePaint)

            planePaint.color = 0xFFFFFFFF.toInt()
            val scale = (r * 0.62f) / 32f
            canvas.save()
            canvas.translate(cx, cy)
            canvas.scale(scale, scale)
            canvas.translate(-31.91f, -38.57f)
            canvas.drawPath(planePath, planePaint)
            canvas.restore()
        } else {
            // User badge: subtle, compact paper plane matching text scale
            planePaint.color = accentColor
            val scale = (r * 0.90f) / 32f
            canvas.save()
            canvas.translate(cx, cy)
            canvas.scale(scale, scale)
            canvas.translate(-31.91f, -38.57f)
            canvas.drawPath(planePath, planePaint)
            canvas.restore()
        }
    }

    override fun getIntrinsicWidth(): Int = sizePx
    override fun getIntrinsicHeight(): Int = sizePx

    override fun setAlpha(alpha: Int) {
        circlePaint.alpha = alpha
        planePaint.alpha = alpha
    }

    override fun setColorFilter(colorFilter: ColorFilter?) {
        circlePaint.colorFilter = colorFilter
        planePaint.colorFilter = colorFilter
    }

    @Deprecated("Deprecated in Java")
    override fun getOpacity(): Int = PixelFormat.TRANSLUCENT
}
