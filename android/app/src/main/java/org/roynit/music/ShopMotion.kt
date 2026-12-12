package org.roynit.music

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.drawable.Drawable
import android.os.SystemClock
import android.provider.Settings
import android.view.View
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

/**
 * What moves on the profile, drawn by code like the desktop app (src/shop_motion.rs): frames are a hairline of light
 * round a card, and nameplates play a small scene over their picture. Sizes are in dp, so [d] is the screen density.
 */
object ShopMotion {
    private const val TAU = (2 * PI).toFloat()
    private const val QUARTER = (PI / 2).toFloat()
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val path = Path()
    private val pt = FloatArray(2)
    private val box = RectF()

    /** True when the person turned animations off in the system settings: pictures then hold still. */
    fun reduced(c: Context) = Settings.Global.getFloat(c.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f

    fun now() = SystemClock.uptimeMillis() / 1000f

    private fun alpha(color: Int, a: Float) = (color and 0xFFFFFF) or ((Color.alpha(color) * a.coerceIn(0f, 1f)).toInt() shl 24)
    private fun lift(color: Int, by: Float): Int {
        fun m(v: Int) = (v + (255 - v) * by).toInt()
        return Color.rgb(m(Color.red(color)), m(Color.green(color)), m(Color.blue(color)))
    }
    private fun blend(a: Int, b: Int, t: Float): Int {
        val k = t.coerceIn(0f, 1f)
        fun m(x: Int, y: Int) = (x + (y - x) * k).toInt()
        return Color.rgb(m(Color.red(a), Color.red(b)), m(Color.green(a), Color.green(b)), m(Color.blue(a), Color.blue(b)))
    }
    private fun shifted(color: Int, turn: Float): Int {
        val hsv = FloatArray(3)
        Color.colorToHSV(color, hsv)
        hsv[0] = (hsv[0] + turn * 360f).mod(360f)
        return Color.HSVToColor(hsv)
    }

    private fun stroke(width: Float, color: Int, cap: Paint.Cap = Paint.Cap.BUTT) = paint.apply { reset(); isAntiAlias = true; style = Paint.Style.STROKE; strokeWidth = width; this.color = color; strokeCap = cap }
    private fun fill(color: Int) = paint.apply { reset(); isAntiAlias = true; style = Paint.Style.FILL; this.color = color }

    /** A rectangle outline whose stroke stays inside the rectangle. */
    private fun inside(c: Canvas, r: RectF, radius: Float, width: Float, color: Int) {
        box.set(r.left + width / 2, r.top + width / 2, r.right - width / 2, r.bottom - width / 2)
        val rad = max(radius - width / 2, 0f)
        c.drawRoundRect(box, rad, rad, stroke(width, color))
    }

    private class Rand(text: String) {
        private var s = text.fold(0x9E3779B97F4A7C15uL.toLong()) { h, ch -> (h xor ch.code.toLong()) * 0x100000001B3L }
        fun next(): Float {
            s = s xor (s shl 13); s = s xor (s ushr 7); s = s xor (s shl 17)
            return (s ushr 40).toFloat() / (1L shl 24).toFloat()
        }
    }

    /** The point `d0` (0 to 1, clockwise from the top left) of the way round a rounded rectangle, left in [pt]. */
    private fun along(r: RectF, rad: Float, d0: Float) {
        val w = max(r.width() - 2 * rad, 0f)
        val h = max(r.height() - 2 * rad, 0f)
        val arc = QUARTER * rad
        var s = (d0 - floor(d0)) * (2 * (w + h) + 4 * arc)
        fun corner(cx: Float, cy: Float, from: Float, k: Float) { val a = from + k / max(rad, 0.01f); pt[0] = cx + rad * cos(a); pt[1] = cy + rad * sin(a) }
        if (s < w) { pt[0] = r.left + rad + s; pt[1] = r.top; return }
        s -= w
        if (s < arc) return corner(r.right - rad, r.top + rad, -QUARTER, s)
        s -= arc
        if (s < h) { pt[0] = r.right; pt[1] = r.top + rad + s; return }
        s -= h
        if (s < arc) return corner(r.right - rad, r.bottom - rad, 0f, s)
        s -= arc
        if (s < w) { pt[0] = r.right - rad - s; pt[1] = r.bottom; return }
        s -= w
        if (s < arc) return corner(r.left + rad, r.bottom - rad, QUARTER, s)
        s -= arc
        if (s < h) { pt[0] = r.left; pt[1] = r.bottom - rad - s; return }
        s -= h
        corner(r.left + rad, r.top + rad, 2 * QUARTER, s)
    }

    private fun length(r: RectF, rad: Float) = 2 * (max(r.width() - 2 * rad, 0f) + max(r.height() - 2 * rad, 0f)) + TAU * rad

    /** A four-pointed glint. */
    private fun sparkle(c: Canvas, x: Float, y: Float, size: Float, color: Int) {
        path.rewind()
        for (i in 0 until 8) {
            val a = i * TAU / 8
            val reach = if (i % 2 == 0) size else size * 0.26f
            if (i == 0) path.moveTo(x + cos(a) * reach, y + sin(a) * reach) else path.lineTo(x + cos(a) * reach, y + sin(a) * reach)
        }
        path.close()
        c.drawPath(path, fill(color))
    }

    private fun glow(c: Canvas, r: RectF, radius: Float, color: Int, depth: Float, strength: Float, d: Float) {
        for (k in 1..5) inside(c, r, radius, d * (1f + depth * k / 5), alpha(color, strength / 5))
    }

    private fun ringStroke(c: Canvas, r: RectF, radius: Float, width: Float, d: Float, tint: (Float) -> Int) {
        val n = (length(r, radius) / (3 * d)).coerceIn(24f, 260f).toInt()
        paint.reset()
        along(r, radius, 0f)
        var lx = pt[0]
        var ly = pt[1]
        for (i in 1..n) {
            val t = i / n.toFloat()
            along(r, radius, t)
            c.drawLine(lx, ly, pt[0], pt[1], stroke(width, tint(t - 0.5f / n), Paint.Cap.ROUND))
            lx = pt[0]; ly = pt[1]
        }
    }

    private fun comet(c: Canvas, r: RectF, radius: Float, head: Float, color: Int, size: Float, d: Float) {
        val step = 5 * d / length(r, radius)
        for (n in 0 until 16) {
            val fade = 1f - n / 16f
            along(r, radius, head - n * step)
            c.drawCircle(pt[0], pt[1], size * (0.35f + 0.65f * fade), fill(alpha(color, fade * fade)))
        }
    }

    private fun arc(c: Canvas, cx: Float, cy: Float, radius: Float, from: Float, span: Float, width: Float, color: Int) {
        box.set(cx - radius, cy - radius, cx + radius, cy + radius)
        c.drawArc(box, Math.toDegrees(from.toDouble()).toFloat(), Math.toDegrees(span.toDouble()).toFloat(), false, stroke(width, color))
    }

    /** A frame round a card of the shape [rect] (corner radius [radius] px), in the style of its family and the colour worn. */
    fun frame(c: Canvas, rect: RectF, stem: String, color: Int, radius: Float, d: Float, t: Float) {
        val edge = RectF(rect.left + d, rect.top + d, rect.right - d, rect.bottom - d)
        fun shrink(r: RectF, by: Float) = RectF(r.left + by, r.top + by, r.right - by, r.bottom - by)
        val breathe = 0.5f + 0.5f * sin(t * 1.7f)
        val corners = listOf(edge.left to edge.top, edge.right to edge.top, edge.right to edge.bottom, edge.left to edge.bottom)
        when (stem) {
            "pixel" -> {
                val e = shrink(edge, 0.5f * d)
                inside(c, e, 0f, 3 * d, color)
                inside(c, shrink(e, 3 * d), 0f, d, alpha(color, 0.45f))
                for ((x, y) in listOf(e.left to e.top, e.right to e.top, e.left to e.bottom, e.right to e.bottom)) {
                    val tx = if (x < e.centerX()) 1 else -1
                    val ty = if (y < e.centerY()) 1 else -1
                    val cx = x + tx * 4 * d
                    val cy = y + ty * 4 * d
                    c.drawRect(cx - 3.5f * d, cy - 3.5f * d, cx + 3.5f * d, cy + 3.5f * d, fill(lift(color, 0.55f)))
                }
                // one lit pixel hopping round in whole steps, like a loading light
                val lane = shrink(e, 1.5f * d)
                along(lane, 0f, floor(t * 16) * 6 * d / length(lane, 0f))
                c.drawRect(pt[0] - 2.5f * d, pt[1] - 2.5f * d, pt[0] + 2.5f * d, pt[1] + 2.5f * d, fill(Color.WHITE))
            }
            "gold" -> {
                glow(c, edge, radius, color, 5f, 0.28f + 0.12f * breathe, d)
                val dark = blend(color, Color.BLACK, 0.4f)
                val bright = lift(color, 0.65f)
                ringStroke(c, shrink(edge, d), radius, 2.5f * d, d) { x -> blend(dark, bright, 0.5f + 0.5f * sin(TAU * (x * 3 - t * 0.12f))) }
                inside(c, shrink(edge, 5 * d), max(radius - 3 * d, 0f), d, alpha(color, 0.45f))
                corners.forEachIndexed { i, (x, y) ->
                    listOf(10f, 15f, 20f).forEachIndexed { k, reach -> arc(c, x, y, reach * d, i * QUARTER, QUARTER, d, alpha(color, 0.7f - k * 0.18f)) }
                }
                along(edge, radius, (t * 0.16f).mod(1f))
                sparkle(c, pt[0], pt[1], (6 + 2 * sin(t * 5)) * d, alpha(Color.WHITE, 0.9f))
            }
            "ice" -> {
                glow(c, edge, radius, color, 7f, 0.22f + 0.2f * breathe, d)
                ringStroke(c, shrink(edge, 0.75f * d), radius, 1.8f * d, d) { x -> blend(color, Color.WHITE, 0.45f + 0.4f * sin(TAU * (x * 2 + t * 0.1f))) }
                corners.forEachIndexed { i, (x, y) ->
                    val tw = 0.5f + 0.5f * sin(t * 2.2f + i * 1.7f)
                    val tx = if (x < edge.centerX()) 1 else -1
                    val ty = if (y < edge.centerY()) 1 else -1
                    sparkle(c, x + tx * 7 * d, y + ty * 7 * d, (6 + 5 * tw) * d, alpha(lift(color, 0.8f), 0.45f + 0.55f * tw))
                }
                val rng = Rand("ice")
                repeat(5) {
                    val at = rng.next()
                    val speed = 0.04f + rng.next() * 0.05f
                    val tw = 0.5f + 0.5f * sin(t * 3 + at * TAU)
                    along(edge, radius, at + t * speed)
                    sparkle(c, pt[0], pt[1], (2.5f * tw + 1) * d, alpha(Color.WHITE, tw))
                }
            }
            else -> {
                // neon: a tube of light with two sparks racing round it
                glow(c, edge, radius, color, 6f, 0.4f + 0.25f * breathe, d)
                val other = shifted(color, 0.14f)
                ringStroke(c, shrink(edge, d), radius, 2.4f * d, d) { x -> blend(color, other, 0.5f + 0.5f * sin(TAU * (x - t * 0.08f))) }
                inside(c, shrink(edge, 3 * d), radius, d, alpha(lift(color, 0.6f), 0.45f))
                val lane = shrink(edge, d)
                comet(c, lane, radius, t * 0.13f, lift(color, 0.7f), 2.6f * d, d)
                comet(c, lane, radius, t * 0.13f + 0.5f, lift(color, 0.45f), 2.2f * d, d)
            }
        }
    }

    private fun streak(c: Canvas, x: Float, y: Float, long: Float, thick: Float, color: Int) {
        val p = paint.apply { reset(); isAntiAlias = true }
        p.shader = LinearGradient(x, 0f, x + long, 0f, intArrayOf(alpha(color, 0f), color, alpha(color, 0f)), null, Shader.TileMode.CLAMP)
        c.drawRect(x, y - thick / 2, x + long, y + thick / 2, p)
    }

    private fun petal(c: Canvas, x: Float, y: Float, size: Float, turn: Float, color: Int) {
        path.rewind()
        for (i in 0 until 10) {
            val a = i * TAU / 10
            val px = cos(a) * size
            val py = sin(a) * size * 0.55f
            val X = x + px * cos(turn) - py * sin(turn)
            val Y = y + px * sin(turn) + py * cos(turn)
            if (i == 0) path.moveTo(X, Y) else path.lineTo(X, Y)
        }
        path.close()
        c.drawPath(path, fill(color))
    }

    /** The scene of a nameplate over its picture, then the scrim for the name and the sliding shine. [cover] is the picture's source rectangle. */
    fun plate(c: Canvas, rect: RectF, bitmap: Bitmap, cover: Rect, stem: String, color: Int, radius: Float, d: Float, t: Float) {
        val w = rect.width()
        val h = rect.height()
        fun x(f: Float) = rect.left + f * w
        fun y(f: Float) = rect.top + f * h
        val rng = Rand(stem)
        val rounded = Path().apply { addRoundRect(rect, radius, radius, Path.Direction.CW) }
        val save = c.save()
        c.clipPath(rounded)
        c.save()
        c.clipRect(rect.left + radius, rect.top, rect.right - radius, rect.bottom) // nothing moves into the rounded corners
        when (stem) {
            "starfield" -> {
                repeat(18) {
                    val (px, py, size, phase, speed) = listOf(rng.next(), rng.next(), rng.next(), rng.next(), rng.next())
                    val tw = 0.5f + 0.5f * sin(t * (1.2f + speed * 2.4f) + phase * TAU)
                    sparkle(c, x(0.04f + px * 0.92f), y(0.1f + py * 0.8f), (1.5f + size * 3.5f) * (0.4f + 0.6f * tw) * d, alpha(lift(color, 0.75f), 0.2f + 0.8f * tw))
                }
                val k = (t % 9f) / 1.1f
                if (k < 1f) {
                    val hx = x(0.92f - k * 0.55f)
                    val hy = y(0.06f + k * 0.6f)
                    for (n in 0 until 10) {
                        val fade = 1f - n / 10f
                        c.drawCircle(hx + n * 4.5f * d, hy - n * 3f * d, (1.8f * fade + 0.4f) * d, fill(alpha(Color.WHITE, fade * (1f - k * 0.6f))))
                    }
                }
            }
            "sakura" -> repeat(9) {
                val (px, speed, phase, size, spin) = listOf(rng.next(), rng.next(), rng.next(), rng.next(), rng.next())
                val progress = (phase + t * 0.045f * (0.7f + speed)).mod(1f)
                val sway = sin(t * (0.8f + speed) + phase * TAU) * 0.025f
                petal(c, x((0.35f + px * 0.65f - progress * 0.18f + sway).mod(1f)), y(-0.1f + progress * 1.2f), h * (0.07f + size * 0.06f), t * (0.6f + spin * 1.6f) + phase * TAU, alpha(Color.rgb(255, 226, 238), 0.85f * sin(progress * PI.toFloat())))
            }
            "circuit" -> for (i in 0 until 6) {
                val start = 0.42f + rng.next() * 0.12f
                val speed = 0.07f + rng.next() * 0.12f
                val phase = rng.next()
                val fy = 0.1f + 0.8f * (i + rng.next() * 0.6f) / 6
                val hx = x(start + (phase + t * speed).mod(1f) * (0.98f - start))
                val hy = y(fy)
                streak(c, hx - 34 * d, hy, 34 * d, 2 * d, lift(color, 0.5f))
                c.drawCircle(hx, hy, 5 * d, fill(alpha(color, 0.22f)))
                c.drawCircle(hx, hy, 2 * d, fill(Color.WHITE))
            }
            "soundwave" -> {
                // The bars of the picture breathe: each strip of that part is drawn a little taller, in turn.
                val (from, to, strips) = Triple(0.4f, 0.97f, 56)
                val bmp = Paint(Paint.FILTER_BITMAP_FLAG)
                val src = Rect()
                val dst = RectF()
                for (i in 0 until strips) {
                    val a = i / strips.toFloat()
                    val b = (i + 1) / strips.toFloat()
                    val ease = sqrtOf(sin((a + b) / 2 * PI.toFloat()))
                    val beat = 0.5f + 0.5f * sin(t * 3.2f + i * 0.7f + sin(i * 0.23f) * 2f)
                    val half = h / 2 * (1f + ease * (0.06f + 0.3f * beat))
                    val fa = from + (to - from) * a
                    val fb = from + (to - from) * b
                    src.set((cover.left + fa * cover.width()).toInt(), cover.top, (cover.left + fb * cover.width()).toInt().coerceAtLeast((cover.left + fa * cover.width()).toInt() + 1), cover.bottom)
                    dst.set(x(fa), rect.centerY() - half, x(fb) + 0.5f, rect.centerY() + half)
                    c.drawBitmap(bitmap, src, dst, bmp)
                }
            }
            "grooves" -> {
                val cx = x(0.855f)
                val cy = y(0.5f)
                arc(c, cx, cy, h * 0.36f, t * 2.4f, 1.2f, 2 * d, alpha(Color.WHITE, 0.55f))
                arc(c, cx, cy, h * 0.36f, t * 2.4f + PI.toFloat(), 0.5f, 1.5f * d, alpha(Color.WHITE, 0.25f))
                c.drawCircle(cx + cos(t * 2.4f) * h * 0.2f, cy + sin(t * 2.4f) * h * 0.2f, 2 * d, fill(alpha(Color.WHITE, 0.7f)))
            }
            "sunset" -> {
                val sx = x(0.75f)
                val sy = y(0.54f)
                val swell = 0.6f + 0.4f * sin(t * 1.1f)
                for (k in 1..5) c.drawCircle(sx, sy, h * 0.43f * (1f + 0.1f * k * swell), fill(alpha(color, 0.045f)))
                streak(c, x(-0.2f + (t * 0.22f).mod(1f) * 1.3f), y(0.8f), w * 0.3f, 2 * d, alpha(Color.rgb(255, 214, 150), 0.7f))
            }
        }
        c.restore()
        // A dark left-to-right veil so the name stays readable.
        c.drawRect(rect, paint.apply {
            reset(); isAntiAlias = true
            shader = LinearGradient(rect.left, 0f, rect.right, 0f, intArrayOf(Color.argb(219, 0, 0, 0), Color.argb(158, 0, 0, 0), 0), floatArrayOf(0f, 0.5f, 0.92f), Shader.TileMode.CLAMP)
        })
        shine(c, rect, t)
        c.restoreToCount(save)
    }

    private fun sqrtOf(v: Float) = kotlin.math.sqrt(v.coerceAtLeast(0f))

    /** A soft band of light sliding across a plate every few seconds. */
    private fun shine(c: Canvas, rect: RectF, t: Float) {
        val phase = (t % 6.5f) / 1.4f
        if (phase > 1f) return
        val eased = phase * phase * (3 - 2 * phase)
        val band = rect.height() * 1.1f
        val lean = rect.height() * 0.7f
        val x = -band - lean + eased * (rect.width() + 2 * band + lean)
        val m = Matrix().apply { setSkew(-lean / rect.height(), 0f); postTranslate(x + lean, 0f) }
        val shader = LinearGradient(0f, 0f, band, 0f, intArrayOf(0, Color.argb(43, 255, 255, 255), 0), null, Shader.TileMode.CLAMP).apply { setLocalMatrix(m) }
        c.save()
        c.clipRect(rect)
        c.translate(rect.left, rect.top)
        c.drawRect(-lean, 0f, rect.width() + lean + band, rect.height(), paint.apply { reset(); isAntiAlias = true; this.shader = shader })
        c.restore()
    }
}

/** A nameplate: the picture centre-cropped to the row, with its own scene on top. Animates only while something is drawing it. */
class PlateDrawable(private val context: Context, private val bitmap: Bitmap, private val stem: String, private val color: Int, private val radius: Float) : Drawable() {
    private val d = context.resources.displayMetrics.density
    private val rect = RectF()
    private val cover = Rect()
    private val still = ShopMotion.reduced(context)
    private val image = RoundDrawable(bitmap, radius)
    private val tick = Runnable { invalidateSelf() }

    override fun onBoundsChange(bounds: Rect) {
        rect.set(bounds)
        image.bounds = bounds
        val scale = max(bounds.width().toFloat() / bitmap.width, bounds.height().toFloat() / bitmap.height)
        val sw = (bounds.width() / scale).toInt()
        val sh = (bounds.height() / scale).toInt()
        cover.set((bitmap.width - sw) / 2, (bitmap.height - sh) / 2, (bitmap.width + sw) / 2, (bitmap.height + sh) / 2)
    }

    override fun draw(canvas: Canvas) {
        if (rect.isEmpty) return
        image.draw(canvas)
        // A still plate shows a moment mid-scene instead of an empty one.
        ShopMotion.plate(canvas, rect, bitmap, cover, stem, color, radius, d, if (still) 3.3f else ShopMotion.now())
        if (!still) scheduleSelf(tick, SystemClock.uptimeMillis() + 33)
    }

    override fun setAlpha(alpha: Int) {}
    override fun setColorFilter(filter: android.graphics.ColorFilter?) {}
    @Deprecated("Required by Drawable")
    override fun getOpacity() = PixelFormat.TRANSLUCENT
    override fun getIntrinsicWidth() = -1
    override fun getIntrinsicHeight() = -1
}

/** A profile frame: a thin border of light round the view, drawn by code. Touches pass through. */
class FrameOverlay(context: Context) : View(context) {
    private var stem = ""
    private var color = 0
    private var radiusDp = 22
    private val rect = RectF()
    private val still = ShopMotion.reduced(context)

    private var art: String? = null

    init { isClickable = false; isFocusable = false }

    /** An art frame (see [Frames]) that fills the page instead of the shop's drawn frame; null puts the drawn one back. */
    fun art(id: String?) {
        art = id
        if (id != null) visibility = VISIBLE
        invalidate()
    }

    /** [corner] is the radius, in dp, of the card the frame goes round. */
    fun show(item: Shop.Item?, variant: Shop.Variant?, corner: Int = 22) {
        radiusDp = corner
        if (item != null && variant != null) { stem = item.stem; color = variant.color }
        visibility = if (item == null || variant == null) GONE else VISIBLE
        invalidate()
    }

    override fun onVisibilityAggregated(isVisible: Boolean) {
        super.onVisibilityAggregated(isVisible)
        if (isVisible) postInvalidateOnAnimation()
    }

    override fun onDraw(canvas: Canvas) {
        val d = resources.displayMetrics.density
        rect.set(0f, 0f, width.toFloat(), height.toFloat())
        art?.let { Frames.drawProfile(context, canvas, it, width, height); return }
        ShopMotion.frame(canvas, rect, stem, color, radiusDp * d, d, if (still) 2f else ShopMotion.now())
        if (isShown && !still) postInvalidateDelayed(33)
    }
}
