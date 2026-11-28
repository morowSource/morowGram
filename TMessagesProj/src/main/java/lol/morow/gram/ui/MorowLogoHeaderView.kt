package lol.morow.gram.ui

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Shader
import android.view.Gravity
import android.view.View
import android.view.animation.DecelerateInterpolator
import android.widget.FrameLayout
import android.widget.TextView
import org.telegram.messenger.AndroidUtilities
import org.telegram.messenger.AndroidUtilities.dp
import org.telegram.ui.ActionBar.Theme
import kotlin.math.cos
import kotlin.math.sin

/**
 * Interactive 3D-spinning morowGram header logo (Telegram Premium-style)
 * with enhanced particle/glow mode for About morowGram.
 */
class MorowLogoHeaderView(
    context: Context,
    private val subtitleText: String,
    private val enhancedEffects: Boolean = false
) : FrameLayout(context) {

    private var rotationAngle = 0f
    private var pulsePhase = 0f
    private val logoView: View
    private val pulseAnimator: ValueAnimator

    init {
        setPadding(0, dp(16f), 0, dp(12f))

        logoView = object : View(context) {
            private val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG)
            private val glowPaint = Paint(Paint.ANTI_ALIAS_FLAG)
            private val planePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = 0xFFFFFFFF.toInt()
            }
            private val particlePaint = Paint(Paint.ANTI_ALIAS_FLAG)
            private val planePath = Path()

            override fun onDraw(canvas: Canvas) {
                val cx = width / 2f
                val cy = height / 2f
                val r = dp(if (enhancedEffects) 42f else 36f).toFloat()

                // Ambient glow
                val glowAlpha = if (enhancedEffects) (70 + 35 * sin(pulsePhase)).toInt() else 45
                glowPaint.color = (glowAlpha shl 24) or 0x1668E3
                canvas.drawCircle(cx, cy, r * (if (enhancedEffects) 1.32f else 1.18f), glowPaint)

                // Orbiting particles in enhanced mode
                if (enhancedEffects) {
                    for (i in 0 until 8) {
                        val a = pulsePhase + i * (Math.PI.toFloat() / 4f)
                        val px = cx + cos(a) * (r * 1.24f)
                        val py = cy + sin(a) * (r * 1.24f)
                        particlePaint.color = if (i % 2 == 0) 0xAA70B5FF.toInt() else 0x882B7FFF.toInt()
                        canvas.drawCircle(px, py, dp(2.5f).toFloat(), particlePaint)
                    }
                }

                // Main blue gradient badge
                bgPaint.shader = LinearGradient(
                    cx - r, cy - r, cx + r, cy + r,
                    intArrayOf(0xFF0A6CFF.toInt(), 0xFF1668E3.toInt(), 0xFF003299.toInt()),
                    null, Shader.TileMode.CLAMP
                )
                canvas.save()
                val scaleX = cos(Math.toRadians(rotationAngle.toDouble())).toFloat()
                canvas.scale(if (scaleX >= 0f) scaleX.coerceAtLeast(0.15f) else scaleX.coerceAtMost(-0.15f), 1f, cx, cy)
                canvas.drawCircle(cx, cy, r, bgPaint)

                // Crisp morowGram paper plane
                planePath.reset()
                planePath.moveTo(cx - r * 0.42f, cy + r * 0.02f)
                planePath.lineTo(cx + r * 0.42f, cy - r * 0.34f)
                planePath.lineTo(cx + r * 0.24f, cy + r * 0.40f)
                planePath.lineTo(cx - r * 0.04f, cy + r * 0.16f)
                planePath.lineTo(cx - r * 0.20f, cy + r * 0.30f)
                planePath.lineTo(cx - r * 0.18f, cy + r * 0.08f)
                planePath.close()
                canvas.drawPath(planePath, planePaint)
                canvas.restore()
            }
        }

        logoView.setOnClickListener {
            ValueAnimator.ofFloat(rotationAngle, rotationAngle + 360f).apply {
                duration = if (enhancedEffects) 900L else 650L
                interpolator = DecelerateInterpolator()
                addUpdateListener {
                    rotationAngle = it.animatedValue as Float
                    logoView.invalidate()
                }
                start()
            }
        }

        val logoSize = dp(if (enhancedEffects) 118f else 96f)
        addView(logoView, LayoutParams(logoSize, logoSize, Gravity.CENTER_HORIZONTAL or Gravity.TOP))

        val titleView = TextView(context).apply {
            text = "morowGram"
            textSize = 22f
            typeface = AndroidUtilities.bold()
            setTextColor(Theme.getColor(Theme.key_windowBackgroundWhiteBlackText))
            gravity = Gravity.CENTER
        }
        addView(titleView, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT, Gravity.CENTER_HORIZONTAL or Gravity.TOP).apply {
            topMargin = logoSize + dp(4f)
        })

        val subView = TextView(context).apply {
            text = subtitleText
            textSize = 13f
            setTextColor(Theme.getColor(Theme.key_windowBackgroundWhiteGrayText))
            gravity = Gravity.CENTER
        }
        addView(subView, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT, Gravity.CENTER_HORIZONTAL or Gravity.TOP).apply {
            topMargin = logoSize + dp(32f)
        })

        pulseAnimator = ValueAnimator.ofFloat(0f, (Math.PI * 2).toFloat()).apply {
            duration = 3200L
            repeatCount = ValueAnimator.INFINITE
            addUpdateListener {
                pulsePhase = it.animatedValue as Float
                logoView.invalidate()
            }
            start()
        }
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        pulseAnimator.cancel()
    }
}
