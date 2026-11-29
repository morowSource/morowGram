package lol.morow.gram.badges

import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.drawable.Drawable
import androidx.core.graphics.ColorUtils
import androidx.core.graphics.PathParser
import org.telegram.messenger.AndroidUtilities
import org.telegram.ui.ActionBar.Theme

/**
 * Draws the morowGram aerodynamic curved paper-plane badge:
 * - DEV_CIRCLE_ARROW: curved paper plane inside an accent circle (for @meeedow and @morowgram)
 * - USER_ARROW: sleek curved paper plane (for verified morowGram users)
 */
class MorowBadgeDrawable(
    val kind: MorowBadgeManager.BadgeKind
) : Drawable() {

    private val sizePx = AndroidUtilities.dp(
        if (kind == MorowBadgeManager.BadgeKind.DEV_CIRCLE_ARROW) 16f else 13f
    )

    private val circlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = AndroidUtilities.dpf2(1.25f)
    }

    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }

    private val foldPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }

    private val bodyPath: Path = try {
        PathParser.createPathFromPathData(
            "M6.232,35.046C22.115,28.147 32.706,23.599 38.006,21.401" +
            "C53.136,15.126 56.28,14.036 58.329,14" +
            "C58.78,13.992 59.788,14.104 60.441,14.632" +
            "C60.992,15.078 61.143,15.68 61.216,16.103" +
            "C61.289,16.526 61.379,17.489 61.307,18.241" +
            "C60.487,26.831 56.939,47.675 55.134,57.295" +
            "C54.371,61.366 52.867,62.731 51.411,62.865" +
            "C48.247,63.155 45.844,60.78 42.78,58.777" +
            "C37.985,55.643 35.276,53.692 30.621,50.634" +
            "C25.242,47.1 28.729,45.157 31.795,41.983" +
            "C32.597,41.152 46.537,28.51 46.807,27.363" +
            "C46.841,27.22 46.872,26.685 46.554,26.403" +
            "C46.235,26.12 45.765,26.217 45.426,26.294" +
            "C44.945,26.402 37.284,31.451 22.444,41.438" +
            "C20.27,42.927 18.3,43.652 16.536,43.614" +
            "C14.591,43.572 10.849,42.518 8.067,41.616" +
            "C4.655,40.51 2.448,39.938 2.684,38.06" +
            "C2.807,37.082 3.99,36.077 6.232,35.046Z"
        )
    } catch (_: Throwable) {
        Path().apply {
            moveTo(6f, 35f); lineTo(58f, 14f); lineTo(55f, 57f); lineTo(30f, 50f); close()
        }
    }

    private val foldPath: Path = Path().apply {
        moveTo(30.621f, 50.634f)
        lineTo(42.78f, 58.777f)
        lineTo(38.2f, 43.8f)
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
        val r = (w.coerceAtMost(h) / 2f) - AndroidUtilities.dpf2(0.5f)

        val rawColor = Theme.getColor(Theme.key_chats_verifiedBackground)
        val color = if (rawColor != 0) rawColor else 0xFF3D8BFF.toInt()

        circlePaint.color = color
        fillPaint.color = color
        foldPaint.color = ColorUtils.blendARGB(color, 0xFFFFFFFF.toInt(), 0.38f)

        if (kind == MorowBadgeManager.BadgeKind.DEV_CIRCLE_ARROW) {
            canvas.drawCircle(cx, cy, r, circlePaint)
        }

        // Viewport of SVG is 72x72. Plane bounding box center is roughly (33.5, 38.0)
        val scale = (if (kind == MorowBadgeManager.BadgeKind.DEV_CIRCLE_ARROW) r * 1.12f else r * 1.58f) / 32f

        canvas.save()
        canvas.translate(cx, cy)
        canvas.scale(scale, scale)
        canvas.translate(-33.5f, -38.0f)

        canvas.drawPath(bodyPath, fillPaint)
        canvas.drawPath(foldPath, foldPaint)

        canvas.restore()
    }

    override fun getIntrinsicWidth(): Int = sizePx
    override fun getIntrinsicHeight(): Int = sizePx
    override fun setAlpha(alpha: Int) {
        circlePaint.alpha = alpha
        fillPaint.alpha = alpha
        foldPaint.alpha = alpha
    }
    override fun setColorFilter(colorFilter: ColorFilter?) {
        circlePaint.colorFilter = colorFilter
        fillPaint.colorFilter = colorFilter
        foldPaint.colorFilter = colorFilter
    }
    @Deprecated("Deprecated in Java")
    override fun getOpacity(): Int = PixelFormat.TRANSLUCENT
}
