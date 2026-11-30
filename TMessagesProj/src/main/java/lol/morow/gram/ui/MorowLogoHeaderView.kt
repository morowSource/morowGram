package lol.morow.gram.ui

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.view.Gravity
import android.view.View
import android.view.animation.DecelerateInterpolator
import android.widget.FrameLayout
import android.widget.TextView
import androidx.core.graphics.PathParser
import org.telegram.messenger.AndroidUtilities
import org.telegram.messenger.AndroidUtilities.dp
import org.telegram.ui.ActionBar.Theme
import kotlin.math.cos
import kotlin.math.sin

/**
 * Interactive 3D squircle morowGram header logo (Telegram Premium + Glassmorphism style).
 * - Settings (FGPreferencesEntry): compact ~88dp, calm ambient glow, exact morow plane vector.
 * - About (AboutPreferencesEntry): hero ~116dp, multi-layer aura, orbiting sparkle stars, interactive 3D flip.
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
        val verticalPaddingTop = dp(if (enhancedEffects) 22f else 16f)
        val verticalPaddingBottom = dp(if (enhancedEffects) 18f else 12f)
        setPadding(0, verticalPaddingTop, 0, verticalPaddingBottom)

        logoView = object : View(context) {
            private val auraPaint = Paint(Paint.ANTI_ALIAS_FLAG)
            private val bodyPaint = Paint(Paint.ANTI_ALIAS_FLAG)
            private val rimPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.STROKE
            }
            private val glarePaint = Paint(Paint.ANTI_ALIAS_FLAG)
            private val starPaint = Paint(Paint.ANTI_ALIAS_FLAG)
            private val planeShadowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = 0x55001A40
            }
            private val planePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = 0xFFFFFFFF.toInt()
            }

            private val rectF = RectF()
            private val glarePath = Path()
            private val starPath = Path()
            private val rawPlanePath: Path = try {
                PathParser.createPathFromPathData(
                    "M6.232,35.046C22.115,28.147 32.706,23.599 38.006,21.401C53.136,15.126 56.28,14.036 58.329,14C58.78,13.992 59.788,14.104 60.441,14.632C60.992,15.078 61.143,15.68 61.216,16.103C61.289,16.526 61.379,17.489 61.307,18.241C60.487,26.831 56.939,47.675 55.134,57.295C54.371,61.366 52.867,62.731 51.411,62.865C48.247,63.155 45.844,60.78 42.78,58.777C37.985,55.643 35.276,53.692 30.621,50.634C25.242,47.1 28.729,45.157 31.795,41.983C32.597,41.152 46.537,28.51 46.807,27.363C46.841,27.22 46.872,26.685 46.554,26.403C46.235,26.12 45.765,26.217 45.426,26.294C44.945,26.402 37.284,31.451 22.444,41.438C20.27,42.927 18.3,43.652 16.536,43.614C14.591,43.572 10.849,42.518 8.067,41.616C4.655,40.51 2.448,39.938 2.684,38.06C2.807,37.082 3.99,36.077 6.232,35.046Z"
                )
            } catch (e: Exception) {
                Path()
            }

            override fun onDraw(canvas: Canvas) {
                val cx = width / 2f
                val cy = height / 2f

                val badgeSize = dp(if (enhancedEffects) 116f else 88f).toFloat()
                val halfSize = badgeSize / 2f
                val cornerRadius = dp(if (enhancedEffects) 34f else 26f).toFloat()

                // 1. Aura glow behind logo
                if (enhancedEffects) {
                    val auraPulse = 0.95f + 0.08f * sin(pulsePhase)
                    val auraRadius = (badgeSize * 0.78f) * auraPulse
                    auraPaint.shader = RadialGradient(
                        cx, cy, auraRadius,
                        intArrayOf(0x753D8BFF.toInt(), 0x301E6DF5.toInt(), 0x000E48B0),
                        floatArrayOf(0f, 0.55f, 1f),
                        Shader.TileMode.CLAMP
                    )
                    canvas.drawCircle(cx, cy, auraRadius, auraPaint)

                    // Orbiting stars / sparkles in About screen
                    val starAngles = floatArrayOf(
                        pulsePhase * 0.6f + 0.2f,
                        pulsePhase * 0.6f + 1.8f,
                        pulsePhase * 0.6f + 3.4f,
                        pulsePhase * 0.6f + 4.9f
                    )
                    val starDists = floatArrayOf(halfSize * 1.34f, halfSize * 1.42f, halfSize * 1.30f, halfSize * 1.38f)
                    val starScales = floatArrayOf(1.0f, 0.75f, 0.85f, 0.65f)

                    for (i in starAngles.indices) {
                        val angle = starAngles[i]
                        val sx = cx + cos(angle) * starDists[i]
                        val sy = cy + sin(angle) * starDists[i]
                        val s = dp(7.5f) * starScales[i]

                        starPath.reset()
                        starPath.moveTo(sx, sy - s)
                        starPath.quadTo(sx, sy, sx + s, sy)
                        starPath.quadTo(sx, sy, sx, sy + s)
                        starPath.quadTo(sx, sy, sx - s, sy)
                        starPath.quadTo(sx, sy, sx, sy - s)
                        starPath.close()

                        starPaint.color = 0xDDFFFFFF.toInt()
                        canvas.drawPath(starPath, starPaint)
                    }
                } else {
                    // Subtle calm glow for Settings
                    val auraRadius = badgeSize * 0.60f
                    auraPaint.shader = RadialGradient(
                        cx, cy, auraRadius,
                        intArrayOf(0x452878FF.toInt(), 0x151A6BFF.toInt(), 0x000E5BE3),
                        floatArrayOf(0f, 0.65f, 1f),
                        Shader.TileMode.CLAMP
                    )
                    canvas.drawCircle(cx, cy, auraRadius, auraPaint)
                }

                // 2. 3D Flip Transformation on touch
                canvas.save()
                val scaleX = cos(Math.toRadians(rotationAngle.toDouble())).toFloat()
                val effectiveScaleX = if (scaleX >= 0f) scaleX.coerceAtLeast(0.12f) else scaleX.coerceAtMost(-0.12f)
                canvas.scale(effectiveScaleX, 1f, cx, cy)

                rectF.set(cx - halfSize, cy - halfSize, cx + halfSize, cy + halfSize)

                // 3. Main Squircle Body Gradient
                bodyPaint.shader = LinearGradient(
                    rectF.left, rectF.top, rectF.right, rectF.bottom,
                    intArrayOf(
                        0xFF4F96FF.toInt(),
                        0xFF2878FF.toInt(),
                        0xFF0E5BE3.toInt(),
                        0xFF083FA8.toInt()
                    ),
                    floatArrayOf(0f, 0.42f, 0.85f, 1f),
                    Shader.TileMode.CLAMP
                )
                canvas.drawRoundRect(rectF, cornerRadius, cornerRadius, bodyPaint)

                // 4. Upper Glass Glare Sheen
                glarePath.reset()
                glarePath.moveTo(rectF.left, cy - halfSize * 0.45f)
                glarePath.quadTo(rectF.left, rectF.top, cx - halfSize * 0.5f, rectF.top)
                glarePath.lineTo(cx + halfSize * 0.5f, rectF.top)
                glarePath.quadTo(rectF.right, rectF.top, rectF.right, cy - halfSize * 0.45f)
                glarePath.quadTo(cx, cy - halfSize * 0.15f, rectF.left, cy - halfSize * 0.45f)
                glarePath.close()

                glarePaint.shader = LinearGradient(
                    cx, rectF.top, cx, cy,
                    intArrayOf(0x55FFFFFF.toInt(), 0x00FFFFFF),
                    null,
                    Shader.TileMode.CLAMP
                )
                canvas.drawPath(glarePath, glarePaint)

                // 5. Glass Bevel Rim (Glassmorphism stroke)
                rimPaint.strokeWidth = dp(if (enhancedEffects) 2f else 1.6f).toFloat()
                rimPaint.shader = LinearGradient(
                    rectF.left, rectF.top, rectF.right, rectF.bottom,
                    intArrayOf(
                        0xCCFFFFFF.toInt(),
                        0x33FFFFFF.toInt(),
                        0x181A6BFF.toInt(),
                        0x66FFFFFF.toInt()
                    ),
                    floatArrayOf(0f, 0.40f, 0.70f, 1f),
                    Shader.TileMode.CLAMP
                )
                canvas.drawRoundRect(rectF, cornerRadius, cornerRadius, rimPaint)

                // 6. morowGram Plane (Crisp vector, centered with drop shadow)
                val planeScale = (badgeSize / 72f) * (if (enhancedEffects) 0.54f else 0.51f)
                canvas.save()
                // Center alignment: shift to cx, cy, scale, and adjust centroid (-31.9, -38.6)
                canvas.translate(cx, cy)
                canvas.scale(planeScale, planeScale)
                canvas.translate(-31.9f, -38.6f)

                // Subtle shadow behind plane
                canvas.save()
                canvas.translate(0f, dp(2f).toFloat())
                canvas.drawPath(rawPlanePath, planeShadowPaint)
                canvas.restore()

                // Foreground crisp plane
                canvas.drawPath(rawPlanePath, planePaint)
                canvas.restore()

                canvas.restore() // End 3D transform
            }
        }

        // Tap animation: 3D flip with smooth deceleration
        logoView.setOnClickListener {
            ValueAnimator.ofFloat(rotationAngle, rotationAngle + 360f).apply {
                duration = if (enhancedEffects) 900L else 700L
                interpolator = DecelerateInterpolator()
                addUpdateListener {
                    rotationAngle = it.animatedValue as Float
                    logoView.invalidate()
                }
                start()
            }
        }

        val logoContainerSize = dp(if (enhancedEffects) 160f else 116f)
        addView(logoView, LayoutParams(logoContainerSize, logoContainerSize, Gravity.CENTER_HORIZONTAL or Gravity.TOP))

        val titleView = TextView(context).apply {
            text = "morowGram"
            textSize = if (enhancedEffects) 24f else 21f
            typeface = AndroidUtilities.bold()
            setTextColor(Theme.getColor(Theme.key_windowBackgroundWhiteBlackText))
            gravity = Gravity.CENTER
        }
        val titleTopMargin = logoContainerSize + dp(if (enhancedEffects) 4f else 2f)
        addView(titleView, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT, Gravity.CENTER_HORIZONTAL or Gravity.TOP).apply {
            topMargin = titleTopMargin
        })

        val subView = TextView(context).apply {
            text = subtitleText
            textSize = if (enhancedEffects) 13.5f else 13f
            setTextColor(Theme.getColor(Theme.key_windowBackgroundWhiteGrayText))
            gravity = Gravity.CENTER
        }
        val subTopMargin = titleTopMargin + dp(if (enhancedEffects) 28f else 26f)
        addView(subView, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT, Gravity.CENTER_HORIZONTAL or Gravity.TOP).apply {
            topMargin = subTopMargin
        })

        pulseAnimator = ValueAnimator.ofFloat(0f, (Math.PI * 2).toFloat()).apply {
            duration = 3600L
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
