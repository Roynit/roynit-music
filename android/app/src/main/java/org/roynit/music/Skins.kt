package org.roynit.music

import android.animation.TimeAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Shader
import android.view.View
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.sin

/**
 * Skins: colour themes that recolour the whole app without changing its layout, some with a moving background.
 * The same skins as the PC app (src/skins.rs). Every screen reads its colours from [Ui], which [apply] fills in.
 *
 * The colour sets and the idea of a moving background per theme are inspired by ZYX (MIT licence,
 * github.com/henrywizzrd/zyx); the drawing here is Roy Music's own.
 */
object Skins {
    enum class Effect { NONE, SNOW, LEAVES, BUBBLES, BEANS, PETALS, METEORS, STARS, AURORA, SMOKE, COVER, CITY, RAIN }

    class Skin(val id: String, val name: String, val pop: Boolean, val chrome: Int, val panel: Int, val text: Int, val muted: Int, val accent: Int, val onAccent: Int, val light: Boolean, val effect: Effect)

    private fun s(id: String, name: String, pop: Boolean, chrome: Long, panel: Long, text: Long, muted: Long, accent: Long, onAccent: Long, light: Boolean, effect: Effect = Effect.NONE) =
        Skin(id, name, pop, (0xFF000000 or chrome).toInt(), (0xFF000000 or panel).toInt(), (0xFF000000 or text).toInt(), (0xFF000000 or muted).toInt(), (0xFF000000 or accent).toInt(), (0xFF000000 or onAccent).toInt(), light, effect)

    const val ORIGINAL = "original"

    val all = listOf(
        s(ORIGINAL, "Roy Music", false, 0x000000, 0x121212, 0xFFFFFF, 0xB3B3B3, 0x1ED760, 0x000000, false),
        s("dark", "Dark", false, 0x000000, 0x0C0C0C, 0xFFFFFF, 0xB3B3B3, 0x1DB954, 0x000000, false),
        s("light", "Light", false, 0xEDEDED, 0xF7F7F7, 0x121212, 0x555555, 0x12833A, 0xFFFFFF, true),
        s("green", "Green", false, 0x1E321E, 0x233A23, 0xEAF6E6, 0xA6C4A0, 0x7ACD57, 0x0D1F0B, false, Effect.LEAVES),
        s("ocean", "Ocean", false, 0xDDE9F7, 0xE8F1FB, 0x0C3B6E, 0x2F5A88, 0x1760B8, 0xFFFFFF, true, Effect.BUBBLES),
        s("latte", "Latte coffee", false, 0xEBE0CD, 0xF3EBDD, 0x4A3426, 0x664B38, 0x875330, 0xFFFFFF, true, Effect.BEANS),
        s("snow", "Snow", false, 0xE9F0F7, 0xF4F8FC, 0x0F2A44, 0x4A6179, 0x2A6DAE, 0xFFFFFF, true, Effect.SNOW),
        s("sakura", "Sakura", false, 0xF8E3EA, 0xFCEFF3, 0x5A2A3C, 0x7A4860, 0xB83A62, 0xFFFFFF, true, Effect.PETALS),
        s("meteor", "Meteor shower", false, 0x070B1A, 0x0D1328, 0xEEF1FF, 0x9CA7CC, 0x9DB4FF, 0x0A0F24, false, Effect.METEORS),
        s("starry", "Starry night", false, 0x0B0F2E, 0x11163A, 0xEEF0FF, 0xA3A9D6, 0xAFC0FF, 0x0B0F2E, false, Effect.STARS),
        s("aurora", "Aurora", false, 0x04101A, 0x081722, 0xE8FBF3, 0x8DB3A8, 0x5CF2B0, 0x03140D, false, Effect.AURORA),
        s("smoke", "Color smoke", false, 0x120905, 0x1E0F08, 0xFBF4EC, 0xC9B5A4, 0xE8A862, 0x1A0E06, false, Effect.SMOKE),
        s("cover", "Album colors", false, 0x101014, 0x16161B, 0xF5F5F7, 0xABABB5, 0xE0E0E6, 0x101014, false, Effect.COVER),
        s("paper", "Paper", true, 0xF1F0EA, 0xFBFAF5, 0x111111, 0x5A5A5A, 0xD4F25A, 0x111111, true),
        s("lilac", "Lilac", true, 0x9C7DEB, 0xA98BF5, 0x111111, 0x33265A, 0xD4F25A, 0x111111, true),
        s("lemon", "Lemon", true, 0xF5C72E, 0xFFD23F, 0x111111, 0x5A4A10, 0xFF7A59, 0x111111, true),
        s("bubblegum", "Bubblegum", true, 0xF58CC4, 0xFF9BD0, 0x111111, 0x5E2445, 0xFFD23F, 0x111111, true),
        s("sky", "Sky", true, 0x6CBCEF, 0x7CC8F8, 0x111111, 0x173F5C, 0xFFD23F, 0x111111, true),
        s("mint", "Mint", true, 0x5FD898, 0x6FE3A5, 0x111111, 0x174D31, 0xA98BF5, 0x111111, true),
        s("night", "Night", true, 0x101012, 0x161618, 0xF4F4F0, 0xA4A4A0, 0xD4F25A, 0x111111, false),
        s("grape", "Grape", true, 0x17102A, 0x1E1530, 0xF4F0FF, 0xB2A6D6, 0xFF9BD0, 0x111111, false),
    )

    fun find(id: String) = all.firstOrNull { it.id == id } ?: all[0]

    var current: Skin = all[0]
        private set
    var effects = true
        private set
    /** A moving background shows behind the pages (overlays such as the chat and menus stay solid). */
    var seeThrough = false
        private set

    private fun prefs(context: Context) = context.applicationContext.getSharedPreferences("roy_skin", Context.MODE_PRIVATE)

    /** Reads the saved skin and fills in [Ui]. Call before any view is built. */
    fun load(context: Context) {
        val p = prefs(context)
        I18n.load(context, p.getString("lang", "").orEmpty())
        apply(find(p.getString("skin", ORIGINAL) ?: ORIGINAL), p.getBoolean("effects", true))
    }

    /** Saves a new choice. Screens pick it up when they are built again (the activity is recreated). */
    fun choose(context: Context, id: String, effects: Boolean) {
        prefs(context).edit().putString("skin", id).putBoolean("effects", effects).putLong("at", System.currentTimeMillis() / 1000).apply()
        apply(find(id), effects)
        SkinSync.later(context)
    }

    /** The language picked in the menu; empty follows the phone. It travels with the skin, under the same time. */
    fun chooseLanguage(context: Context, lang: String) {
        prefs(context).edit().putString("lang", lang).putLong("at", System.currentTimeMillis() / 1000).apply()
        I18n.load(context, lang)
        SkinSync.later(context)
    }

    fun language(context: Context) = prefs(context).getString("lang", "").orEmpty()

    /** Set by the main screen: a skin picked on another device arrived, so the screens are built again. */
    var changed: (() -> Unit)? = null

    fun savedAt(context: Context) = prefs(context).getLong("at", 0)

    /** Takes a choice made on another device, without marking it as a new local change. */
    fun adopt(context: Context, id: String, effects: Boolean, at: Long, lang: String?) {
        val language = lang ?: language(context)
        I18n.load(context, language)
        prefs(context).edit().putString("lang", language).putString("skin", id).putBoolean("effects", effects).putLong("at", at).apply()
        apply(find(id), effects)
    }

    private fun apply(skin: Skin, effects: Boolean) {
        current = skin
        this.effects = effects
        seeThrough = effects && skin.effect != Effect.NONE
        Ui.LIGHT = skin.light
        Ui.TEXT = skin.text
        Ui.MUTED = skin.muted
        Ui.GREEN = skin.accent
        Ui.ON_ACCENT = skin.onAccent
        Ui.CHROME = shade(0x00)
        Ui.BG = shade(0x12)
        Ui.SURFACE = shade(0x1E)
        Ui.RAISED = shade(0x2A)
    }

    private fun mix(a: Int, b: Int, t: Float): Int {
        val k = t.coerceIn(0f, 1f)
        fun ch(shift: Int) = (((a shr shift) and 0xFF) + (((b shr shift) and 0xFF) - ((a shr shift) and 0xFF)) * k).toInt().coerceIn(0, 255)
        return (0xFF shl 24) or (ch(16) shl 16) or (ch(8) shl 8) or ch(0)
    }

    /** A grey of the original dark design moved onto the current skin: 0x00 the edge, 0x12 a page, 0xFF the text. */
    fun shade(level: Int): Int {
        val s = current
        val color = if (level <= 0x12) mix(s.chrome, s.panel, level / 18f) else mix(s.panel, s.text, (level - 0x12) / (255f - 18f))
        return color
    }

    /** A see-through layer of the text colour: hover and press highlights, hairlines, soft fills. */
    fun overlay(alpha: Int): Int = (alpha.coerceIn(0, 255) shl 24) or (current.text and 0xFFFFFF)
}

/**
 * The moving background of the current skin, drawn behind every screen. The lyric backgrounds from the shop are the
 * same drawings in their own colours (City and Rain are only for lyrics), darkened by [veil] so the words read.
 */
class SkinBackdrop(
    context: Context, private val effect: Skins.Effect = Skins.current.effect, chrome: Int = Skins.current.chrome,
    private val accent: Int = Skins.current.accent, private val veil: Float = 0f,
) : View(context) {
    companion object {
        /** The main colour of the cover playing now, for the "Album colors" skin. */
        var coverTint = 0xFF2A2A40.toInt()
    }

    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val path = Path()
    private val sceneChrome = chrome
    // Scratch meshes shared by every effect (largest: 241 columns, four rows).
    private val vertices = FloatArray(241 * 4 * 2)
    private val colors = IntArray(241 * 4)
    private val indices = ShortArray(240 * 3 * 6)
    private var vertexCount = 0
    private var indexCount = 0
    private var fallX = 0f
    private var fallY = 0f
    private var fallSpin = 0f
    private val greens = intArrayOf(0x7ACD57, 0x4F9E3A, 0xA8D86A)
    private val pinks = intArrayOf(0xC66289, 0xB94E79, 0xD9759B)
    private val fishColors = intArrayOf(0xFF9A3C, 0x3EB8E8, 0xF2C94C)
    private val leaf = floatArrayOf(-1f, 0f, -0.5f, -0.48f, 0.2f, -0.55f, 1f, 0f, 0.5f, 0.48f, -0.2f, 0.55f)
    private val petal = floatArrayOf(-1f, 0f, -0.6f, -0.48f, 0.05f, -0.66f, 0.7f, -0.45f, 1f, -0.17f, 0.65f, 0f, 1f, 0.17f, 0.7f, 0.45f, 0.05f, 0.66f, -0.6f, 0.48f)
    private var coverShader: LinearGradient? = null
    private var coverKey = 0
    private var coverChrome = 0
    private var coverHeight = 0
    private val seen = android.graphics.Rect()
    private var t = 0f
    private val clock = TimeAnimator().apply {
        var last = 0L
        setTimeListener { _, total, _ ->
            // About 30 frames a second is smooth for slow drifting things and light on the battery.
            if (total - last >= 33) {
                last = total
                t = total / 1000f
                if (getGlobalVisibleRect(seen)) invalidate()
            }
        }
    }

    init {
        setBackgroundColor(chrome)
        // Hardware Canvas gained vertex meshes in Android 10.
        if (android.os.Build.VERSION.SDK_INT < 29 && effect != Skins.Effect.NONE &&
            effect != Skins.Effect.COVER && effect != Skins.Effect.CITY && effect != Skins.Effect.RAIN) {
            setLayerType(LAYER_TYPE_SOFTWARE, null)
        }
        isClickable = false
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        if (effect != Skins.Effect.NONE && effect != Skins.Effect.COVER) clock.start()
    }

    override fun onDetachedFromWindow() {
        clock.cancel()
        super.onDetachedFromWindow()
    }

    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        if (visibility == VISIBLE && isAttachedToWindow && effect != Skins.Effect.NONE && effect != Skins.Effect.COVER) clock.start() else clock.pause()
    }

    private fun rnd(i: Int, k: Int): Float {
        var x = i * -0x61c88647 xor k * -0x7a143595
        x = x xor (x ushr 15)
        x *= 0x2C1B3C6D
        x = x xor (x ushr 12)
        return ((x.toLong() and 0xFFFFFFFFL) % 10_000) / 10_000f
    }

    private fun alpha(color: Int, a: Float) = (color and 0xFFFFFF) or ((a.coerceIn(0f, 1f) * 255).toInt() shl 24)

    private val dp: Float get() = resources.displayMetrics.density
    private val tau = (PI * 2).toFloat()

    private fun count(pc: Int): Int = (pc * (width / dp * (height / dp) / (1280f * 800f)).coerceIn(0.25f, 1f)).toInt().coerceAtLeast(1)

    private fun fall(i: Int, speed: Float, rise: Boolean = false) {
        val depth = (i % 3 + 1) / 3f
        val span = height + 160f * dp
        var y = (rnd(i, 2) * span + t * speed * (0.2f + depth * 0.8f) * dp) % span - 80f * dp
        if (rise) y = height - y
        fallX = rnd(i, 6) * width + (sin(t * (0.5f + rnd(i, 3)) + rnd(i, 4) * tau) * (12f + rnd(i, 5) * 22f) + sin(t * 0.17f + rnd(i, 4) * tau) * 25f) * depth * dp
        fallY = y
        fallSpin = t * (0.12f + rnd(i, 7) * 0.3f) * if (rnd(i, 8) < 0.5f) -1f else 1f
    }

    private fun vertex(x: Float, y: Float, color: Int) {
        vertices[vertexCount * 2] = x
        vertices[vertexCount * 2 + 1] = y
        colors[vertexCount++] = color
    }

    private fun triangle(a: Int, b: Int, c: Int) {
        indices[indexCount++] = a.toShort()
        indices[indexCount++] = b.toShort()
        indices[indexCount++] = c.toShort()
    }

    private fun mesh(c: Canvas) {
        paint.shader = null
        paint.style = Paint.Style.FILL
        paint.color = Color.WHITE
        c.drawVertices(Canvas.VertexMode.TRIANGLES, vertexCount * 2, vertices, 0, null, 0, colors, 0, indices, 0, indexCount, paint)
        vertexCount = 0
        indexCount = 0
    }

    private fun glow(c: Canvas, x: Float, y: Float, radius: Float, color: Int) {
        vertex(x, y, color)
        for (ring in 1..4) {
            val r = ring / 4f
            val f = 1f - r * r
            val ink = alpha(color, Color.alpha(color) / 255f * f * f * f)
            for (i in 0 until 24) {
                val a = i / 24f * tau
                vertex(x + cos(a) * radius * r, y + sin(a) * radius * r, ink)
            }
        }
        for (i in 0 until 24) {
            triangle(0, 1 + i, 1 + (i + 1) % 24)
            for (ring in 0 until 3) {
                val a = 1 + ring * 24 + i
                val b = 1 + ring * 24 + (i + 1) % 24
                triangle(a, b, a + 24)
                triangle(b, b + 24, a + 24)
            }
        }
        mesh(c)
    }

    private fun oval(c: Canvas, x: Float, y: Float, rx: Float, ry: Float, spin: Float, color: Int) {
        path.reset()
        val s = sin(spin)
        val co = cos(spin)
        for (i in 0 until 14) {
            val a = i / 14f * tau
            val px = cos(a) * rx
            val py = sin(a) * ry
            val xx = x + px * co - py * s
            val yy = y + px * s + py * co
            if (i == 0) path.moveTo(xx, yy) else path.lineTo(xx, yy)
        }
        path.close()
        paint.shader = null
        paint.style = Paint.Style.FILL
        paint.color = color
        c.drawPath(path, paint)
    }

    private fun line(c: Canvas, x: Float, y: Float, xx: Float, yy: Float, width: Float, color: Int) {
        paint.shader = null
        paint.style = Paint.Style.STROKE
        paint.strokeCap = Paint.Cap.BUTT
        paint.strokeWidth = width
        paint.color = color
        c.drawLine(x, y, xx, yy, paint)
    }

    private fun botanical(c: Canvas, x: Float, y: Float, size: Float, spin: Float, color: Int, isPetal: Boolean) {
        val contour = if (isPetal) petal else leaf
        val flip = 0.16f + 0.84f * abs(cos(spin * 1.7f))
        c.save()
        c.translate(x, y)
        c.rotate(spin * 180f / PI.toFloat())
        vertex(0f, 0f, color)
        for (j in contour.indices step 2) {
            val shade = if (contour[j + 1] < 0f) 0.65f else 1f
            vertex(contour[j] * size, contour[j + 1] * flip * size, alpha(color, Color.alpha(color) / 255f * shade))
        }
        val n = contour.size / 2
        for (i in 0 until n) triangle(0, i + 1, (i + 1) % n + 1)
        mesh(c)
        if (!isPetal) {
            val ink = alpha(0x193C14, 0.5f)
            line(c, -0.9f * size, 0f, 0.9f * size, 0f, size * 0.06f, ink)
            for (i in -1..1) for (side in -1..1 step 2) {
                val xx = i * 0.4f
                line(c, xx * size, 0f, (xx + 0.2f) * size, side * 0.35f * flip * size, size * 0.06f, ink)
            }
        }
        c.restore()
    }

    private fun stars(c: Canvas, pcCount: Int, drift: Float, color: Int) {
        for (i in 0 until count(pcCount)) {
            val x = ((rnd(i, 1) + t * drift * (0.3f + rnd(i, 5))) % 1f) * width
            val y = rnd(i, 2) * height
            val tw = 0.35f + 0.65f * (sin(t * (0.6f + rnd(i, 3) * 1.6f) + rnd(i, 4) * tau) * 0.5f + 0.5f)
            val z = rnd(i, 6)
            val depth = z * z * z
            val size = (0.75f + depth * 1.25f) * dp
            if (depth > 0.12f) glow(c, x, y, size * 5f, alpha(color, tw * 0.4f))
            if (i % 55 == 0) {
                val r = (5f + rnd(i, 8) * 3f) * dp
                line(c, x - r, y, x + r, y, 0.9f * dp, alpha(color, 0.55f + tw * 0.4f))
                line(c, x, y - r, x, y + r, 0.9f * dp, alpha(color, 0.55f + tw * 0.4f))
            }
            paint.style = Paint.Style.FILL
            paint.color = alpha(color, 0.4f + tw * (0.25f + depth * 0.35f))
            c.drawCircle(x, y, size, paint)
        }
    }

    private fun meteors(c: Canvas, rare: Boolean) {
        for (i in 0 until (if (rare) 1 else 5)) {
            val cycle = if (rare) 23f else 4f + rnd(i, 15) * 3f
            val clock = t + rnd(i, 16) * cycle
            val phase = clock.mod(cycle)
            val seed = kotlin.math.floor(clock / cycle).toInt() * 17 + i
            val big = !rare && seed % 7 == 0
            val life = if (big) 2.4f else 1.5f
            if (rare && phase > life) continue
            val opacity = if (rare) (phase / 0.18f).coerceAtMost(1f) * ((life - phase) / 0.5f).coerceAtMost(1f) else 1f
            val slope = 0.38f + rnd(seed, 12) * 0.4f
            val dx = -1f / kotlin.math.sqrt(1f + slope * slope)
            val dy = -dx * slope
            val speed = (180f + rnd(seed, 10) * 210f) * dp
            val x = if (rare) (0.25f + rnd(seed, 13) * 0.85f) * width + dx * phase * speed else (0.12f + 0.74f * (rnd(i, 13) - t / cycle).mod(1f)) * width
            val y = if (rare) rnd(seed, 14) * height * 0.55f + dy * phase * speed else (0.12f + 0.76f * (rnd(i, 14) + t / cycle * 0.47f).mod(1f)) * height
            val length = (120f + rnd(i, 11) * 200f) * dp
            for (layer in 0..1) {
                val breadth = (if (layer == 0) 9f else 2f) * dp
                val strength = if (layer == 0) 0.22f else 0.9f
                for (j in 0..12) {
                    val u = j / 12f
                    val xx = x - dx * length * u
                    val yy = y - dy * length * u
                    val r = breadth * (1f - u)
                    val ink = alpha(0xBED6FF, opacity * strength * (1f - u) * (1f - u))
                    vertex(xx + dy * r, yy - dx * r, ink)
                    vertex(xx - dy * r, yy + dx * r, ink)
                    if (j < 12) {
                        val b = j * 2
                        triangle(b, b + 1, b + 2)
                        triangle(b + 1, b + 3, b + 2)
                    }
                }
                mesh(c)
            }
            glow(c, x, y, (if (big) 22f else 16f) * dp, alpha(0xA4C7FF, opacity * 0.5f))
            paint.color = alpha(Color.WHITE, opacity * 0.9f)
            c.drawCircle(x, y, (if (big) 3.2f else 2.4f) * dp, paint)
        }
    }

    override fun onDraw(c: Canvas) {
        val d = dp
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f || !t.isFinite()) return
        paint.shader = null
        paint.style = Paint.Style.FILL
        when (effect) {
            Skins.Effect.NONE -> {}
            Skins.Effect.COVER -> {
                if (coverShader == null || coverKey != coverTint || coverChrome != Skins.current.chrome || coverHeight != height) {
                    coverKey = coverTint
                    coverChrome = Skins.current.chrome
                    coverHeight = height
                    coverShader = LinearGradient(0f, 0f, 0f, h, intArrayOf(coverTint, alpha(coverTint, 0.45f), coverChrome), floatArrayOf(0f, 0.45f, 1f), Shader.TileMode.CLAMP)
                }
                paint.color = Color.WHITE
                paint.shader = coverShader
                c.drawRect(0f, 0f, w, h, paint)
                paint.shader = null
            }
            Skins.Effect.SNOW -> for (layer in 0..2) {
                val total = when (layer) { 0 -> 60; 1 -> 40; else -> 20 }
                for (j in 0 until count(total)) {
                    val i = j * 3 + layer
                    fall(i, 27f)
                    val depth = (layer + 1) / 3f
                    val r = when (layer) { 0 -> 1.5f + rnd(i, 9); 1 -> 3f + rnd(i, 9) * 2f; else -> 7f + rnd(i, 9) * 6f } * d
                    glow(c, fallX, fallY, r * 1.6f, alpha(0x6D8DB8, 0.4f + depth * 0.3f))
                    glow(c, fallX, fallY, r, alpha(Color.WHITE, 0.4f + depth * 0.25f))
                    if (layer == 2) for (arm in 0 until 6) {
                        val a = fallSpin + arm / 6f * tau
                        val dx = cos(a) * r
                        val dy = sin(a) * r
                        val ink = alpha(0x6D8DB8, 0.95f)
                        line(c, fallX, fallY, fallX + dx, fallY + dy, 1.4f * d, ink)
                        for (side in -1..1 step 2) line(c, fallX + dx * 0.6f, fallY + dy * 0.6f, fallX + dx * 0.37f - dy * side * 0.22f, fallY + dy * 0.37f + dx * side * 0.22f, 1.4f * d, ink)
                    }
                }
            }
            Skins.Effect.LEAVES, Skins.Effect.PETALS -> {
                val isPetal = effect == Skins.Effect.PETALS
                for (i in 0 until count(if (isPetal) 55 else 35)) {
                    fall(i, if (isPetal) 32f else 28f)
                    val depth = (i % 3 + 1) / 3f
                    val size = (if (isPetal) 6f + rnd(i, 9) * 8f else 8f + rnd(i, 9) * 10f) * d
                    val color = (if (isPetal) pinks else greens)[i % 3]
                    botanical(c, fallX, fallY, size, fallSpin, alpha(color, if (isPetal) 0.6f + depth * 0.25f else 0.55f + depth * 0.3f), isPetal)
                    if (isPetal && i % 13 == 0) {
                        for (j in 0 until 5) {
                            val a = fallSpin + j * tau / 5f
                            botanical(c, fallX + cos(a) * size * 0.5f, fallY + sin(a) * size * 0.5f, size * 0.48f, a, alpha(color, 0.85f), true)
                        }
                        paint.style = Paint.Style.FILL
                        paint.color = alpha(0xF0BA5A, 0.9f)
                        c.drawCircle(fallX, fallY, 2f * d, paint)
                    }
                }
            }
            Skins.Effect.BUBBLES -> ocean(c, w, h, d)
            Skins.Effect.BEANS -> coffee(c, w, h, d)
            Skins.Effect.METEORS -> {
                stars(c, 160, 0f, Color.WHITE)
                meteors(c, false)
            }
            Skins.Effect.STARS -> {
                glow(c, w * 0.8f, h * 0.15f, w * 0.35f, alpha(0x3A3F9A, 0.35f))
                for (i in 0 until 18) {
                    val u = i / 17f
                    glow(c, u * w, (0.8f - u * 0.65f + sin(u * 10f + t * 0.015f) * 0.03f) * h, h * (0.12f + rnd(i, 41) * 0.08f), alpha(0x746AC1, 0.13f))
                }
                meteors(c, true)
                stars(c, 330, 0.001f, 0xEEF0FF)
            }
            Skins.Effect.AURORA -> {
                stars(c, 110, 0f, Color.WHITE)
                ribbon(c, 0.42f, h * 0.55f, t, 0f, 0x5CF2B0, true)
                ribbon(c, 0.5f, h * 0.45f, t * 0.8f, 1.7f, 0x3FC8D8, true)
                ribbon(c, 0.36f, h * 0.38f, t * 1.1f, 3.4f, 0x9B7BF0, true)
            }
            Skins.Effect.SMOKE -> smoke(c, w, h, d)
            Skins.Effect.CITY -> city(c, w, h, d)
            Skins.Effect.RAIN -> rain(c, w, h, d)
        }
        if (veil > 0f) c.drawColor(alpha(0, 0.28f * veil))
    }

    private fun strokePath(c: Canvas, width: Float, color: Int) {
        paint.shader = null
        paint.style = Paint.Style.STROKE
        paint.strokeCap = Paint.Cap.ROUND
        paint.strokeJoin = Paint.Join.ROUND
        paint.strokeWidth = width
        paint.color = color
        c.drawPath(path, paint)
    }

    private fun coffee(c: Canvas, w: Float, h: Float, d: Float) {
        for (col in 0 until 5) {
            path.reset()
            for (j in 0..64) {
                val u = j / 64f
                val x = (0.08f + col * 0.22f + sin(u * 9f - t * 0.65f + col) * 0.035f) * w
                val y = (1.08f - u * 1.2f) * h
                if (j == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            strokePath(c, 20f * d, alpha(accent, 0.035f))
            strokePath(c, 8f * d, alpha(accent, 0.09f))
            strokePath(c, 2.5f * d, alpha(accent, 0.22f))
        }
        for (i in 0 until count(26)) {
            fall(i, 13f, true)
            val size = (6f + rnd(i, 9) * 6f) * d
            oval(c, fallX, fallY, size, size * 0.68f, fallSpin, alpha(0x8A5530, 0.55f + (i % 3 + 1) / 3f * 0.25f))
            val dx = cos(fallSpin) * size * 0.75f
            val dy = sin(fallSpin) * size * 0.75f
            val nx = -sin(fallSpin) * size * 0.17f
            val ny = cos(fallSpin) * size * 0.17f
            path.reset()
            for (j in 0..11) {
                val u = j / 11f
                val x = fallX + dx * (u * 2f - 1f) + nx * sin(u * tau)
                val y = fallY + dy * (u * 2f - 1f) + ny * sin(u * tau)
                if (j == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            strokePath(c, d, alpha(sceneChrome, 0.7f))
        }
    }

    private fun ocean(c: Canvas, w: Float, h: Float, d: Float) {
        for (i in 0 until 5) {
            val x = w * (0.1f + i * 0.2f)
            val sway = sin(t * 0.18f + i) * 45f * d
            vertex(x, 0f, alpha(Color.WHITE, 0.24f))
            vertex(x - 100f * d + sway, h, 0)
            vertex(x + 180f * d + sway, h, 0)
            triangle(0, 1, 2)
            mesh(c)
        }
        for (layer in 0 until 3) ribbon(c, 0.7f + layer * 0.14f, h * 0.14f, t * 0.5f, layer * 1.7f, 0x338FB8, false)
        for (i in 0 until count(40)) {
            fall(i, 26f, true)
            val depth = (i % 3 + 1) / 3f
            val r = (3f + rnd(i, 9) * 13f) * depth * d
            glow(c, fallX, fallY, r, alpha(0x2A7DB1, 0.16f))
            paint.style = Paint.Style.STROKE
            paint.strokeWidth = 0.8f * d
            paint.color = alpha(0x226EA1, 0.35f + depth * 0.4f)
            c.drawCircle(fallX, fallY, r, paint)
            path.reset()
            for (j in 0..8) {
                val a = 3.55f + j * 0.12f
                val x = fallX + cos(a) * r * 0.83f
                val y = fallY + sin(a) * r * 0.83f
                if (j == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            strokePath(c, d, alpha(Color.WHITE, 0.65f))
        }
        for (i in 0 until count(5)) {
            val left = rnd(i, 12) < 0.5f
            val span = w + 120f * d
            var x = (rnd(i, 13) * span + t * (30f + rnd(i, 11) * 30f) * d) % span - 60f * d
            if (left) x = w - x
            val y = h * (0.15f + rnd(i, 14) * 0.75f) + sin(t * 1.3f + i) * 6f * d
            val dir = if (left) -1f else 1f
            val ink = alpha(fishColors[i % 3], 0.85f)
            oval(c, x, y, 22f * d, 12f * d, 0f, ink)
            val wag = sin(t * 8f + i) * 2f
            vertex(x - dir * 20f * d, y, ink)
            vertex(x - dir * 36f * d, y + (-12f + wag) * d, ink)
            vertex(x - dir * 36f * d, y + (12f + wag) * d, ink)
            triangle(0, 1, 2)
            mesh(c)
            paint.color = 0xFF202030.toInt()
            c.drawCircle(x + dir * 12f * d, y - 3f * d, 1.3f * d, paint)
        }
    }

    private fun smoke(c: Canvas, w: Float, h: Float, d: Float) {
        for (layer in 0..2) for (j in 0 until count(9)) {
            val i = layer * 19 + j
            val depth = (layer + 1) / 3f
            val u = (rnd(i, 2) + t * (0.006f + depth * 0.009f)).mod(1f)
            val x = (rnd(i, 3) + sin(t * 0.045f + i) * 0.12f) * w
            val y = (1.3f - u * 1.6f) * h
            val color = when (layer) { 0 -> accent; 1 -> 0xAD543D; else -> 0x7C5C99 }
            val fade = sin(u * PI.toFloat()).let { it * it }
            path.reset()
            for (n in 0 until 32) {
                val v = n / 31f
                val xx = x + sin(v * 9f + t * 0.3f + i) * (20f + v * 45f) * d
                val yy = y + (v - 0.5f) * 220f * d
                if (n == 0) path.moveTo(xx, yy) else path.lineTo(xx, yy)
            }
            strokePath(c, 9f * d, alpha(color, 0.08f * fade))
            glow(c, x, y, (120f + depth * 120f + u * 70f) * d, alpha(color, (0.112f + depth * 0.112f) * fade))
        }
    }

    private fun mix(a: Int, b: Int, k: Float) = Color.rgb(
        (Color.red(a) + (Color.red(b) - Color.red(a)) * k).toInt(),
        (Color.green(a) + (Color.green(b) - Color.green(a)) * k).toInt(),
        (Color.blue(a) + (Color.blue(b) - Color.blue(a)) * k).toInt(),
    )

    /** A night street: three rows of buildings passing slowly, lit windows, street lights and film grain (as on the PC). */
    private fun city(c: Canvas, w: Float, h: Float, d: Float) {
        paint.style = Paint.Style.FILL
        paint.shader = LinearGradient(0f, 0f, 0f, h, mix(0x1E2025, accent, 0.14f), mix(0x3A3C42, accent, 0.1f), Shader.TileMode.CLAMP)
        c.drawRect(0f, 0f, w, h, paint)
        paint.shader = null
        val lit = mix(0xECE4D0, accent, 0.4f)
        // An upright phone is narrow: the buildings must not become thin poles.
        val wide = max(w, h * 0.55f)
        for (layer in 0 until 3) {
            val speed = wide * (0.003f + layer * 0.0035f)
            val span = wide * 1.7f
            var at = 0f
            for (i in 0 until 8 + layer * 2) {
                val seed = layer * 97 + i
                val bw = wide * (0.09f + rnd(seed, 1) * 0.11f) * (1f + layer * 0.25f)
                val bh = h * (0.3f + rnd(seed, 2) * 0.32f) * (0.85f + layer * 0.22f)
                val left = (at - t * speed).mod(span) - wide * 0.35f
                at += bw * (0.78f + rnd(seed, 3) * 0.32f)
                if (left + bw < 0f || left > w) continue
                val top = h - bh
                val grey = intArrayOf(44, 31, 19)[layer] + (rnd(seed, 4) * 10).toInt()
                paint.color = mix(Color.rgb(grey, grey, grey), accent, 0.05f)
                c.drawRect(left, top, left + bw, h, paint)
                // One face and the roof edge catch the street light.
                paint.color = 0x05FFFFFF
                c.drawRect(left, top, left + bw * 0.18f, h, paint)
                paint.color = 0x16FFFFFF
                c.drawRect(left, top, left + bw, top + 1.5f * d, paint)
                val cols = (bw / ((9 + layer * 4) * d)).toInt().coerceIn(4, 18)
                val rows = (bh / ((12 + layer * 5) * d)).toInt().coerceIn(6, 40)
                val cw = bw / cols
                val ch = bh / rows
                for (r in 1 until rows) for (col in 0 until cols) {
                    val k = seed * 1000 + r * 31 + col
                    if (rnd(k, 5) > 0.075f + layer * 0.03f) continue
                    val flicker = if (rnd(k, 6) < 0.06f) 0.5f + 0.5f * abs(sin(t * (0.3f + rnd(k, 7)) + rnd(k, 8) * 6f)) else 1f
                    val a = (0.16f + layer * 0.14f + rnd(k, 9) * 0.25f) * flicker
                    val x = left + (col + 0.34f) * cw
                    val y = top + (r + 0.3f) * ch
                    val ww = max(cw * 0.32f, 1.5f * d)
                    val wh = max(ch * 0.4f, 2f * d)
                    paint.color = alpha(lit, a * 0.18f)
                    c.drawRect(x - 1.5f * d, y - 1.5f * d, x + ww + 1.5f * d, y + wh + 1.5f * d, paint)
                    paint.color = alpha(lit, a)
                    c.drawRect(x, y, x + ww, y + wh, paint)
                }
            }
        }
        for (i in 0 until 5) {
            val x = (rnd(i, 21) * 1.4f * w - t * w * 0.012f).mod(w * 1.4f) - w * 0.2f
            val y = h - h * (0.04f + rnd(i, 22) * 0.05f)
            paint.color = alpha(0xFFECC8, 0.08f); c.drawCircle(x, y, wide * 0.016f, paint)
            paint.color = alpha(0xFFECC8, 0.18f); c.drawCircle(x, y, wide * 0.007f, paint)
            paint.color = alpha(0xFFECC8, 0.95f); c.drawCircle(x, y, 1.8f * d, paint)
        }
        val frame = (t * 24).toInt()
        for (i in 0 until 160) {
            val x = rnd(frame * 7 + i, 31) * w
            val y = rnd(frame * 13 + i, 32) * h
            paint.color = alpha(0xFFFFFF, rnd(i, frame) * 0.09f)
            c.drawRect(x, y, x + d, y + d, paint)
        }
    }

    /** Rain on a window at night, blurry lights behind it (as on the PC). */
    private fun rain(c: Canvas, w: Float, h: Float, d: Float) {
        paint.shader = null
        paint.style = Paint.Style.FILL
        c.drawColor(mix(0x0C0E13, accent, 0.1f))
        for (i in 0 until 18) {
            paint.color = alpha(if (rnd(i, 3) < 0.5f) accent else 0xE6BE8C, 0.08f + 0.04f * abs(sin(t * 0.3f + i)))
            c.drawCircle(rnd(i, 1) * w, h * (0.45f + rnd(i, 2) * 0.5f), h * (0.03f + rnd(i, 4) * 0.05f), paint)
        }
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = d
        for (i in 0 until 170) {
            val y = (rnd(i, 6) * h * 1.2f + t * h * (1.1f + rnd(i, 5) * 0.9f)) % (h * 1.2f) - h * 0.1f
            val x = rnd(i, 7) * (w + h * 0.1f) - y * 0.08f
            val len = (14f + rnd(i, 8) * 26f) * d
            paint.color = alpha(accent, 0.18f + rnd(i, 9) * 0.22f)
            c.drawLine(x, y, x - len * 0.08f, y + len, paint)
        }
        for (i in 0 until 36) {
            val x = rnd(i, 13) * w
            val y = (t * (0.02f + rnd(i, 11) * 0.05f) + rnd(i, 12)) % 1f * h
            val r = (1.5f + rnd(i, 14) * 3f) * d
            paint.style = Paint.Style.FILL; paint.color = alpha(accent, 0.16f); c.drawCircle(x, y, r, paint)
            paint.style = Paint.Style.STROKE; paint.color = 0x28FFFFFF; c.drawCircle(x, y, r, paint)
        }
    }

    /** Continuous PC mesh: aurora has striped rays; water stays smooth. */
    private fun ribbon(c: Canvas, base: Float, band: Float, time: Float, phase: Float, color: Int, striped: Boolean) {
        val w = width.toFloat()
        val h = height.toFloat()
        val upper = Color.rgb((Color.red(color) + 100) / 2, (Color.green(color) + 110) / 2, (Color.blue(color) + 235) / 2)
        for (i in 0..240) {
            val u = i / 240f
            val x = u * w
            val wave = sin(u * 5.1f + time * 0.12f + phase) * 0.5f + sin(u * 2.3f - time * 0.07f + phase * 2f) * 0.5f
            val y = h * base + (wave * 0.06f + sin(u * 31f + phase + time * 0.08f) * 0.012f) * h
            val ray = abs(sin(u * 173f + sin(u * 29f + time * 0.4f) * 3f + time * 0.7f + phase))
            val rays = if (striped) 0.38f + 0.62f * ray * ray * ray else 0.7f
            val fade = rays * (0.75f + 0.25f * (sin(u * 7f + time * 0.6f + phase) * 0.5f + 0.5f)) * sin(u * PI.toFloat())
            vertex(x, y + band * 0.12f, 0)
            vertex(x, y, alpha(color, 0.44f * fade))
            vertex(x, y - band * 0.4f, alpha(upper, 0.22f * fade))
            vertex(x, y - band * (0.75f + 0.25f * rays), 0)
        }
        for (i in 0 until 240) for (row in 0 until 3) {
            val a = i * 4 + row
            triangle(a, a + 1, a + 4)
            triangle(a + 1, a + 5, a + 4)
        }
        mesh(c)
    }
}
