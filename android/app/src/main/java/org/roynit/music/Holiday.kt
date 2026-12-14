package org.roynit.music

import android.content.Context
import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.drawable.Drawable
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.Handler
import android.os.Looper
import android.view.View
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import kotlin.math.abs
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * The event looks the admin switches on for everyone, the same switch the PC app follows: "christmas" (snow,
 * lights, a Santa hat, snowmen) or "tet" for the Lunar New Year (blossoms, lanterns, lucky money envelopes).
 */
object Holiday {
    private const val ADDRESS = "https://roynit.dangz.org/api/dang/event"
    private val KNOWN = setOf("christmas", "tet")

    /** Set from the saved look when the activity is built; the drawables read it. */
    var tet = false

    fun event(context: Context): String {
        val prefs = context.getSharedPreferences("holiday", 0)
        // Older builds saved only whether Christmas was on.
        return prefs.getString("event", null) ?: if (prefs.getBoolean("on", false)) "christmas" else ""
    }
    fun on(context: Context) = event(context).isNotEmpty()
    fun save(context: Context, event: String) = context.getSharedPreferences("holiday", 0).edit().putString("event", event).apply()

    /** Asks the server, and answers on the main thread. A failed request says nothing. */
    fun ask(answer: (String) -> Unit) {
        Thread {
            val event = runCatching {
                val http = URL(ADDRESS).openConnection() as HttpURLConnection
                http.connectTimeout = 8000
                http.readTimeout = 8000
                http.inputStream.bufferedReader().use { JSONObject(it.readText()).optString("event").takeIf { e -> e in KNOWN } ?: "" }
            }.getOrNull() ?: return@Thread
            Handler(Looper.getMainLooper()).post { answer(event) }
        }.start()
    }
}

private const val PEACH = 0xFFFFAAC6.toInt()
private const val APRICOT = 0xFFFFCC3C.toInt()
private const val RED = 0xFFCE2228.toInt()
private const val GOLD = 0xFFFFC854.toInt()

private fun blossom(i: Int) = if (rnd(i, 9) < 0.5f) PEACH else APRICOT

/** A five-petal blossom: pink peach (đào) or yellow apricot (mai); [alpha] fades it. */
private fun Canvas.flower(x: Float, y: Float, size: Float, color: Int, turn: Float, paint: Paint, alpha: Float = 1f) {
    val a = (alpha.coerceIn(0f, 1f) * 255).toInt() shl 24
    paint.color = a or (color and 0xFFFFFF)
    for (k in 0 until 5) {
        val angle = turn + k * 1.2566f
        drawCircle(x + kotlin.math.cos(angle) * size * 0.55f, y + sin(angle) * size * 0.55f, size * 0.48f, paint)
    }
    paint.color = a or (if (color == APRICOT) 0xD6781E else 0xFFECA0)
    drawCircle(x, y, size * 0.3f, paint)
}

/** A red envelope (lì xì) standing on (x, y); [u] is one unit in pixels. */
private fun Canvas.envelope(x: Float, y: Float, u: Float, paint: Paint, alpha: Float = 1f) {
    val a = (alpha.coerceIn(0f, 1f) * 255).toInt() shl 24
    paint.style = Paint.Style.FILL
    paint.color = a or (RED and 0xFFFFFF)
    drawRoundRect(x - 7 * u, y - 20 * u, x + 7 * u, y, 2 * u, 2 * u, paint)
    paint.color = a or 0xB01820
    drawPath(Path().apply { moveTo(x - 7 * u, y - 20 * u); lineTo(x + 7 * u, y - 20 * u); lineTo(x, y - 13 * u); close() }, paint)
    paint.color = a or (GOLD and 0xFFFFFF)
    drawCircle(x, y - 9 * u, 3.2f * u, paint)
    paint.color = a or (RED and 0xFFFFFF)
    drawCircle(x, y - 9 * u, 1.5f * u, paint)
}

private fun rnd(i: Int, salt: Int): Float {
    var x = i * -0x61c88647 xor salt * -0x7a143595
    x = x xor (x ushr 15)
    x *= 0x2C1B3C6D
    x = x xor (x ushr 13)
    return Math.floorMod(x, 10_000) / 10_000f
}

/** How deep the snow settles at point [i] of [n]: lumpy, and thinning to nothing at both ends. */
private fun settled(i: Int, n: Int, depth: Float, seed: Float = 0f): Float {
    val taper = (minOf(i, n - 1 - i) / 3f).coerceAtMost(1f)
    return depth * (0.62f + 0.24f * sin(i * 0.47f + seed) + 0.14f * sin(i * 0.19f + 2f + seed * 3f)) * taper
}

private val snow = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xEBECF3FF.toInt() }

/** A bank of snow whose surface is [top] minus each height, from [left] across [width]. */
private fun Canvas.bank(left: Float, top: Float, width: Float, heights: FloatArray, lip: Float) {
    val n = heights.size
    val path = Path()
    val step = width / (n - 1)
    path.moveTo(left, top)
    for (i in 0 until n) path.lineTo(left + i * step, top - heights[i])
    for (i in n - 1 downTo 0) path.lineTo(left + i * step, top + if (heights[i] > lip) lip * (0.8f + 0.7f * sin(i * 0.9f)) else 0f)
    path.close()
    drawPath(path, snow)
}

/** A Santa hat whose brim is centred on (x, y); [s] is one unit in pixels. */
private fun Canvas.hat(x: Float, y: Float, s: Float, angle: Float) {
    val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    save()
    translate(x, y)
    rotate(angle)
    paint.color = 0xFFD6342E.toInt()
    drawPath(Path().apply { moveTo(-9 * s, 0f); lineTo(-4 * s, -11 * s); lineTo(3 * s, -14 * s); lineTo(12 * s, -8 * s); lineTo(8 * s, -7 * s); lineTo(9 * s, 0f); close() }, paint)
    paint.color = 0xFFF4F8FF.toInt()
    drawRoundRect(-11 * s, -2 * s, 11 * s, 2.5f * s, 2 * s, 2 * s, paint)
    drawCircle(12.5f * s, -6.5f * s, 3.2f * s, paint)
    restore()
}

/** Snow along the top edge of a card, drawn as its foreground. */
class SnowCap(private val density: Float) : Drawable() {
    // Each card gets its own lumps, so a column of them does not look stamped.
    private val seed = (++made % 17) * 1.7f

    private companion object { var made = 0 }

    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)

    override fun draw(canvas: Canvas) {
        val inset = 2 * density
        val width = bounds.width() - 2 * inset
        if (width <= 0) return
        if (Holiday.tet) {
            // A few fallen blossoms scattered along the top edge, different on every card.
            val salt = (seed * 100).toInt()
            var x = bounds.left + inset + 6 * density
            var i = 0
            while (x < bounds.right - 6 * density) {
                if (rnd(i, salt) < 0.22f) canvas.flower(x, bounds.top + (2 + rnd(i, salt + 1) * 3) * density, (2.2f + rnd(i, salt + 2) * 2.4f) * density, blossom(i + salt), rnd(i, 8) * 6, paint)
                x += 9 * density
                i++
            }
            return
        }
        val n = (width / (5 * density)).toInt() + 2
        canvas.bank(bounds.left + inset, bounds.top + 4 * density, width, FloatArray(n) { settled(it, n, 4.5f * density, seed) }, 1.5f * density)
    }

    override fun setAlpha(alpha: Int) = Unit
    override fun setColorFilter(filter: ColorFilter?) = Unit

    @Deprecated("Deprecated in Java")
    override fun getOpacity() = PixelFormat.TRANSLUCENT
}

/** A hat at a fixed spot of the view it is drawn over. */
class HatOn(private val x: Float, private val y: Float, private val unit: Float) : Drawable() {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)

    override fun draw(canvas: Canvas) {
        if (!Holiday.tet) return canvas.hat(bounds.left + x, bounds.top + y, unit, 32f)
        // For Tết, a little cluster of apricot and peach blossoms where the hat would sit.
        val (cx, cy) = bounds.left + x to bounds.top + y
        canvas.flower(cx - 4 * unit, cy - 3 * unit, 6 * unit, APRICOT, 0.3f, paint)
        canvas.flower(cx + 6 * unit, cy - 8 * unit, 4.6f * unit, PEACH, 1.1f, paint)
        canvas.flower(cx + 9 * unit, cy + 1 * unit, 3.6f * unit, APRICOT, 2f, paint)
    }
    override fun setAlpha(alpha: Int) = Unit
    override fun setColorFilter(filter: ColorFilter?) = Unit

    @Deprecated("Deprecated in Java")
    override fun getOpacity() = PixelFormat.TRANSLUCENT
}

/** Three hard jolts within a second and a half are a shake; one bump is not. */
class Shake {
    private val jolts = ArrayList<Long>()

    /** [force] is the pull on the phone in g; returns true when this jolt completes a shake. */
    fun jolt(force: Float, nowMs: Long): Boolean {
        if (force < 2f || jolts.lastOrNull()?.let { nowMs - it < 150 } == true) return false
        jolts.removeAll { nowMs - it > 1500 }
        jolts.add(nowMs)
        if (jolts.size < 3) return false
        jolts.clear()
        return true
    }
}

/**
 * Falling snow, a string of lights along the top, and the snow bank on the mini player ([bar]). It takes no
 * touches; the activity tells it where the finger is so the bank can be swept. Shaking the phone makes the
 * snow come down faster and drops a snowman or two to stroll along the mini player.
 */
class HolidayView(context: Context, private val bar: () -> View?, private val lit: () -> Boolean) : View(context) {
    private class Puff(var x: Float, var y: Float, var vx: Float, var vy: Float, var life: Float)
    private class Snowman(var x: Float, var y: Float, var vy: Float, var way: Float, var age: Float, var landed: Boolean)

    private companion object {
        /** However hard the phone is shaken. */
        const val MOST_SNOWMEN = 3
    }

    private val d = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private var heights = FloatArray(0)
    private val puffs = ArrayList<Puff>()
    private var last = 0L
    private var finger: Pair<Float, Float>? = null
    private val here = IntArray(2)
    private val there = IntArray(2)
    private val snowmen = ArrayList<Snowman>()
    /** Where the flakes have got to; it runs faster than the clock during a storm. */
    private var fall = 0f
    private var storm = 0f
    private val shake = Shake()
    private val sensors = context.getSystemService(Context.SENSOR_SERVICE) as SensorManager
    private val listener = object : SensorEventListener {
        override fun onSensorChanged(event: SensorEvent) {
            val (x, y, z) = event.values
            if (shake.jolt(sqrt(x * x + y * y + z * z) / SensorManager.GRAVITY_EARTH, System.currentTimeMillis())) storm()
        }

        override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit
    }

    /** The accelerometer is only listened to while this screen can be seen. */
    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        sensors.unregisterListener(listener)
        if (visibility == VISIBLE) sensors.getDefaultSensor(Sensor.TYPE_ACCELEROMETER)?.let { sensors.registerListener(listener, it, SensorManager.SENSOR_DELAY_UI) }
    }

    override fun onDetachedFromWindow() {
        sensors.unregisterListener(listener)
        super.onDetachedFromWindow()
    }

    fun storm() {
        storm = 6f
        val view = bar()?.takeIf { it.isShown && it.width > 0 }
        if (view != null) {
            var wanted = (1 + (Math.random() * 2).toInt()).coerceAtMost(MOST_SNOWMEN - snowmen.size)
            while (wanted-- > 0) {
                val x = (0.1f + Math.random().toFloat() * 0.8f) * width
                snowmen.add(Snowman(x, -40 * d - Math.random().toFloat() * 120 * d, 0f, if (Math.random() < 0.5) -1f else 1f, 0f, false))
            }
        }
        invalidate()
    }

    fun touch(rawX: Float, rawY: Float) {
        getLocationInWindow(here)
        finger = rawX - here[0] to rawY - here[1]
    }

    override fun onDraw(canvas: Canvas) {
        val now = System.nanoTime()
        val dt = if (last == 0L) 0f else ((now - last) / 1e9f).coerceAtMost(0.05f)
        last = now
        val t = (now / 1_000_000 % 10_000_000) / 1000f
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0 || h <= 0) return
        storm = (storm - dt).coerceAtLeast(0f)
        // It eases in and out over the last second rather than switching.
        val rush = storm.coerceAtMost(1f)
        fall += dt * (1 + 3 * rush)
        if (Holiday.tet) {
            for (i in 0 until if (storm > 0) 48 else 22) {
                val y = (rnd(i, 1) * h + fall * (14 + rnd(i, 2) * 20) * d) % h
                val x = (rnd(i, 3) * w + sin(t * 0.6f + i) * 28 * d + w) % w
                canvas.flower(x, y, (3 + rnd(i, 4) * 3) * d, blossom(i), t * (0.6f + rnd(i, 6)) + i, paint, 0.55f + rnd(i, 5) * 0.4f)
            }
        } else for (i in 0 until if (storm > 0) 90 else 40) {
            val y = (rnd(i, 1) * h + fall * (16 + rnd(i, 2) * 26) * d) % h
            val x = (rnd(i, 3) * w + sin(t * 0.5f + i) * 16 * d + w) % w
            paint.color = ((50 + (rnd(i, 5) * 90).toInt()) shl 24) or 0xFFFFFF
            canvas.drawCircle(x, y, (0.8f + rnd(i, 4) * 1.4f) * d, paint)
        }
        if (lit()) if (Holiday.tet) lanterns(canvas, w, t) else lights(canvas, w, t)
        snowOnBar(canvas, dt)
        strollers(canvas, dt)
        val it = puffs.iterator()
        while (it.hasNext()) {
            val p = it.next()
            p.vy += 250 * d * dt
            p.x += p.vx * dt
            p.y += p.vy * dt
            p.life -= dt * 0.9f
            if (p.life <= 0) it.remove() else if (Holiday.tet) {
                canvas.flower(p.x, p.y, 2.6f * d, PEACH, p.life * 9, paint, p.life)
            } else {
                paint.color = ((p.life * 230).toInt() shl 24) or 0xFFFFFF
                canvas.drawCircle(p.x, p.y, 1.6f * d, paint)
            }
        }
        finger = null
        // Slow snow needs no more than 15 frames a second; swept-off puffs get more.
        postInvalidateDelayed(if (puffs.isEmpty() && snowmen.isEmpty() && storm == 0f) 66L else 25L)
    }

    /** Snowmen fall onto the mini player, walk back and forth for a while, then melt. */
    private fun strollers(canvas: Canvas, dt: Float) {
        if (snowmen.isEmpty()) return
        val view = bar()?.takeIf { it.isShown && it.width > 0 } ?: return
        getLocationInWindow(here)
        view.getLocationInWindow(there)
        val left = (there[0] - here[0]).toFloat() + 12 * d
        val right = left + view.width - 24 * d
        val ground = (there[1] - here[1]).toFloat() - 3 * d
        val men = snowmen.iterator()
        while (men.hasNext()) {
            val man = men.next()
            man.x = man.x.coerceIn(left, right)
            if (!man.landed) {
                man.vy += 500 * d * dt
                man.y += man.vy * dt
                if (man.y >= ground) man.landed = true
            } else {
                man.y = ground
                man.age += dt
                // Envelopes stay where they land; snowmen stroll.
                if (!Holiday.tet) man.x += man.way * 24 * d * dt
                if (man.x <= left) man.way = 1f
                if (man.x >= right) man.way = -1f
            }
            val size = if (man.age > 14f) 1 - (man.age - 14f) else 1f
            if (size <= 0) men.remove() else if (Holiday.tet) canvas.envelope(man.x, man.y, d * (1 + 0.15f * man.way), paint, size) else snowman(canvas, man, size)
        }
    }

    private fun snowman(canvas: Canvas, man: Snowman, size: Float) {
        val u = d * size
        val step = if (man.landed) sin(man.age * 11f) else 0f
        val x = man.x
        val y = man.y - abs(step) * 1.5f * u
        paint.color = 0xFF3B4668.toInt()
        canvas.drawCircle(x - 4 * u, man.y + step.coerceAtMost(0f) * 2 * u, 2.6f * u, paint)
        canvas.drawCircle(x + 4 * u, man.y - step.coerceAtLeast(0f) * 2 * u, 2.6f * u, paint)
        paint.color = 0xFFF4F8FF.toInt()
        canvas.drawCircle(x, y - 9 * u, 8.5f * u, paint)
        canvas.drawCircle(x, y - 21 * u, 6 * u, paint)
        paint.color = 0xFF161B28.toInt()
        canvas.drawRect(x - 6 * u, y - 28 * u, x + 6 * u, y - 26 * u, paint)
        canvas.drawRect(x - 4 * u, y - 35 * u, x + 4 * u, y - 27 * u, paint)
        canvas.drawCircle(x + (man.way * 2 - 2) * u, y - 22 * u, 1 * u, paint)
        canvas.drawCircle(x + (man.way * 2 + 2) * u, y - 22 * u, 1 * u, paint)
        paint.color = 0xFFD6342E.toInt()
        canvas.drawRect(x - 6.5f * u, y - 16.5f * u, x + 6.5f * u, y - 14 * u, paint)
        canvas.drawRect(x - (man.way * 6 + 1.5f) * u, y - 15 * u, x - (man.way * 6 - 1.5f) * u, y - 8 * u, paint)
        paint.color = 0xFFFF8B2B.toInt()
        paint.strokeWidth = 2 * u
        canvas.drawLine(x + man.way * 2 * u, y - 20 * u, x + man.way * 10 * u, y - 19 * u, paint)
    }

    /** Red lanterns with gold caps and tassels, swaying on a cord along the top. */
    private fun lanterns(canvas: Canvas, w: Float, t: Float) {
        // Hung just under the status bar, so the clock and icons stay readable.
        @Suppress("DEPRECATION")
        val top = (rootWindowInsets?.systemWindowInsetTop ?: 0).toFloat()
        val u = 0.6f * d
        val count = (w / (110 * d)).toInt().coerceAtLeast(1)
        val gap = w / count
        paint.strokeWidth = d
        paint.color = 0xFF965A32.toInt()
        canvas.drawLine(0f, top + u, w, top + u, paint)
        for (i in 0 until count) {
            val x = gap * (i + 0.5f)
            val swing = sin(t * 1.3f + i * 1.7f) * 2.5f * u
            val by = top + (2 * rnd(i, 2) + 11) * u
            val bx = x + swing
            paint.color = GOLD
            canvas.drawLine(x, top + u, bx, by - 9 * u, paint)
            paint.color = 0x1FCE2228
            canvas.drawCircle(bx, by, 15 * u, paint)
            paint.color = RED
            canvas.drawRoundRect(bx - 8 * u, by - 8.5f * u, bx + 8 * u, by + 8.5f * u, 7 * u, 7 * u, paint)
            paint.color = 0xFFE84038.toInt()
            canvas.drawRoundRect(bx - 2.5f * u, by - 8.5f * u, bx + 2.5f * u, by + 8.5f * u, 2 * u, 2 * u, paint)
            paint.color = GOLD
            canvas.drawRect(bx - 5 * u, by - 11 * u, bx + 5 * u, by - 8 * u, paint)
            canvas.drawRect(bx - 5 * u, by + 8 * u, bx + 5 * u, by + 11 * u, paint)
            paint.strokeWidth = 1.6f * u
            canvas.drawLine(bx, by + 11 * u, bx + swing * 0.6f, by + 17 * u, paint)
            paint.strokeWidth = d
        }
    }

    private fun lights(canvas: Canvas, w: Float, t: Float) {
        val spans = (w / (130 * d)).toInt().coerceAtLeast(1)
        val span = w / spans
        val bulbs = intArrayOf(0xFFD27A, 0x8FD67F, 0xFFB054)
        for (s in 0 until spans) {
            val left = s * span
            fun x(u: Float) = left + span * u
            fun y(u: Float) = 4 * 9 * d * u * (1 - u)
            paint.color = 0xFF46644C.toInt()
            paint.strokeWidth = d
            for (k in 0 until 10) canvas.drawLine(x(k / 10f), y(k / 10f), x((k + 1) / 10f), y((k + 1) / 10f), paint)
            for (k in 1 until 5) {
                val i = s * 4 + k
                val bx = x(k / 5f)
                val by = y(k / 5f) + 4 * d
                val color = bulbs[i % 3]
                val glow = 0.7f + 0.3f * sin(t * 1.4f + i * 1.9f)
                paint.color = ((50 * glow).toInt() shl 24) or color
                canvas.drawCircle(bx, by, 7 * d, paint)
                paint.color = ((100 * glow).toInt() shl 24) or color
                canvas.drawCircle(bx, by, 4.5f * d, paint)
                paint.color = 0xFF000000.toInt() or color
                canvas.drawCircle(bx, by, 2.4f * d, paint)
            }
        }
    }

    private fun snowOnBar(canvas: Canvas, dt: Float) {
        val view = bar()?.takeIf { it.isShown && it.width > 0 } ?: return
        getLocationInWindow(here)
        view.getLocationInWindow(there)
        val left = (there[0] - here[0]).toFloat() + 2 * d
        val top = (there[1] - here[1]).toFloat() + 1.5f * d
        val width = view.width - 4 * d
        val n = (width / (5 * d)).toInt() + 2
        val depth = 7 * d
        if (heights.size != n) heights = FloatArray(n) { settled(it, n, depth) * 0.8f }
        val step = width / (n - 1)
        for (i in 0 until n) {
            // New snow takes about half a minute to cover a swept patch.
            heights[i] += (settled(i, n, depth) - heights[i]) * (dt / 14f)
            val touch = finger ?: continue
            val x = left + i * step
            if (abs(touch.first - x) < 18 * d && abs(touch.second - top) < 28 * d && heights[i] > d) {
                if (rnd(i, touch.first.toInt()) < 0.4f && puffs.size < 160) {
                    puffs.add(Puff(x, top - heights[i], (x - touch.first) * 4, -(40 + rnd(i, 3) * 70) * d, 1f))
                }
                heights[i] *= 0.45f
            }
        }
        if (Holiday.tet) {
            // Blossoms resting on the bar; a swept spot fills in again over time.
            for (i in 0 until n) if (heights[i] > depth * 0.35f && rnd(i, 77) < 0.14f) {
                canvas.flower(left + i * step, top - rnd(i, 78) * heights[i] * 0.6f, (2.2f + rnd(i, 79) * 2.6f) * d, blossom(i), rnd(i, 8) * 6, paint)
            }
        } else canvas.bank(left, top, width, heights, 2 * d)
    }
}
