package org.roynit.music

import android.animation.TimeAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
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
        return ((x and 0x7FFFFFFF) % 10_000) / 10_000f
    }

    private fun alpha(color: Int, a: Float) = (color and 0xFFFFFF) or ((a.coerceIn(0f, 1f) * 255).toInt() shl 24)

    /** Where falling (or rising) thing [i] is now, and its turn. */
    private fun fall(i: Int, speed: Float, rise: Boolean = false): Triple<Float, Float, Float> {
        val h = height + 120f
        val d = resources.displayMetrics.density
        val v = speed * d * (0.6f + rnd(i, 1) * 0.8f)
        var y = (rnd(i, 2) * h + t * v) % h - 60f
        if (rise) y = height - y
        val sway = sin(t * (0.5f + rnd(i, 3)) + rnd(i, 4) * 6.28f) * (8f + rnd(i, 5) * 16f) * d
        return Triple(rnd(i, 6) * width + sway, y, t * (0.4f + rnd(i, 7)) * (if (rnd(i, 8) < 0.5f) -57f else 57f))
    }

    private fun oval(c: Canvas, x: Float, y: Float, rx: Float, ry: Float, deg: Float, color: Int) {
        paint.style = Paint.Style.FILL
        paint.shader = null
        paint.color = color
        c.save()
        c.rotate(deg, x, y)
        c.drawOval(x - rx, y - ry, x + rx, y + ry, paint)
        c.restore()
    }

    private fun stars(c: Canvas, count: Int, drift: Float, color: Int) {
        paint.style = Paint.Style.FILL
        paint.shader = null
        val d = resources.displayMetrics.density
        for (i in 0 until count) {
            val x = ((rnd(i, 1) + t * drift * (0.3f + rnd(i, 5))) % 1f) * width
            val y = rnd(i, 2) * height
            val tw = 0.35f + 0.65f * (sin(t * (0.6f + rnd(i, 3) * 1.6f) + rnd(i, 4) * 6.28f) * 0.5f + 0.5f)
            paint.color = alpha(color, tw)
            c.drawCircle(x, y, (if (rnd(i, 6) < 0.08f) 1.6f else 0.6f + rnd(i, 7) * 0.7f) * d, paint)
        }
    }

    override fun onDraw(c: Canvas) {
        val d = resources.displayMetrics.density
        val w = width.toFloat()
        val h = height.toFloat()
        when (effect) {
            Skins.Effect.NONE -> {}
            Skins.Effect.COVER -> {
                paint.style = Paint.Style.FILL
                paint.shader = LinearGradient(0f, 0f, 0f, h, intArrayOf(coverTint, alpha(coverTint, 0.45f), Skins.current.chrome), floatArrayOf(0f, 0.45f, 1f), Shader.TileMode.CLAMP)
                c.drawRect(0f, 0f, w, h, paint)
                paint.shader = null
            }
            Skins.Effect.SNOW -> for (i in 0 until 70) {
                val (x, y, _) = fall(i, 30f)
                paint.shader = null; paint.style = Paint.Style.FILL
                paint.color = alpha(0xFFFFFFFF.toInt(), 0.6f + rnd(i, 10) * 0.35f)
                val r = (1.4f + rnd(i, 9) * 2.4f) * d
                c.drawCircle(x, y, r, paint)
                paint.style = Paint.Style.STROKE; paint.strokeWidth = 0.8f * d; paint.color = alpha(0xFF8FB6DA.toInt(), 0.45f)
                c.drawCircle(x, y, r, paint)
            }
            Skins.Effect.LEAVES -> {
                val greens = intArrayOf(0xFF7ACD57.toInt(), 0xFF4F9E3A.toInt(), 0xFFA8D86A.toInt())
                for (i in 0 until 26) {
                    val (x, y, deg) = fall(i, 26f)
                    val r = (6f + rnd(i, 9) * 6f) * d
                    oval(c, x, y, r, r * 0.45f, deg, alpha(greens[i % 3], 0.75f))
                }
            }
            Skins.Effect.BUBBLES -> {
                paint.shader = null; paint.style = Paint.Style.STROKE; paint.strokeWidth = 1.2f * d
                for (i in 0 until 30) {
                    val (x, y, _) = fall(i, 24f, rise = true)
                    paint.color = alpha(0xFF4C8FD6.toInt(), 0.55f)
                    c.drawCircle(x, y, (2f + rnd(i, 9) * 5f) * d, paint)
                }
                val colors = intArrayOf(0xFFFF9A3C.toInt(), 0xFF3EB8E8.toInt(), 0xFFF2C94C.toInt())
                for (i in 0 until 4) {
                    val left = rnd(i, 12) < 0.5f
                    val span = w + 120 * d
                    var x = (rnd(i, 13) * span + t * (28f + rnd(i, 11) * 26f) * d) % span - 60 * d
                    if (left) x = w - x
                    val y = h * (0.15f + rnd(i, 14) * 0.75f) + sin(t * 1.3f + i) * 5 * d
                    val dir = if (left) -1f else 1f
                    val color = alpha(colors[i % 3], 0.85f)
                    oval(c, x, y, 10 * d, 5.5f * d, 0f, color)
                    val wag = sin(t * 8 + i) * 2 * d
                    path.reset()
                    path.moveTo(x - dir * 9 * d, y)
                    path.lineTo(x - dir * 17 * d, y - 6 * d + wag)
                    path.lineTo(x - dir * 17 * d, y + 6 * d + wag)
                    path.close()
                    paint.style = Paint.Style.FILL; paint.color = color
                    c.drawPath(path, paint)
                    paint.color = 0xFF202030.toInt()
                    c.drawCircle(x + dir * 5 * d, y - 1.5f * d, 1.2f * d, paint)
                }
            }
            Skins.Effect.BEANS -> for (i in 0 until 20) {
                val (x, y, deg) = fall(i, 28f)
                val r = (6f + rnd(i, 9) * 4f) * d
                oval(c, x, y, r, r * 0.68f, deg, alpha(0xFF8A5530.toInt(), 0.8f))
                paint.style = Paint.Style.STROKE; paint.strokeWidth = 1.3f * d; paint.color = alpha(0xFF4A2B16.toInt(), 0.8f)
                c.save(); c.rotate(deg, x, y); c.drawLine(x - r * 0.75f, y, x + r * 0.75f, y, paint); c.restore()
            }
            Skins.Effect.PETALS -> {
                val pinks = intArrayOf(0xFFF7B3C9.toInt(), 0xFFF28FAF.toInt(), 0xFFFBD0DC.toInt())
                for (i in 0 until 34) {
                    val (x, y, deg) = fall(i, 30f)
                    val r = (5f + rnd(i, 9) * 4f) * d
                    oval(c, x, y, r, r * 0.62f, deg, alpha(pinks[i % 3], 0.85f))
                }
            }
            Skins.Effect.METEORS -> {
                stars(c, 130, 0f, 0xFFFFFFFF.toInt())
                for (i in 0 until 2) {
                    val cycle = 4.5f + rnd(i, 1) * 3f
                    val phase = (t + rnd(i, 2) * cycle) % cycle
                    if (phase > 1.1f) continue
                    val k = ((t + rnd(i, 2) * cycle) / cycle).toInt()
                    val sx = rnd(k * 3 + i, 3) * w
                    val sy = rnd(k * 3 + i, 4) * h * 0.5f
                    val hx = sx - phase * 320 * d
                    val hy = sy + phase * 180 * d
                    paint.style = Paint.Style.STROKE; paint.strokeWidth = 1.6f * d; paint.strokeCap = Paint.Cap.ROUND
                    paint.shader = LinearGradient(hx, hy, hx + 90 * d, hy - 50 * d, alpha(0xFFFFFFFF.toInt(), 1f - phase / 1.1f), 0, Shader.TileMode.CLAMP)
                    c.drawLine(hx, hy, hx + 90 * d, hy - 50 * d, paint)
                    paint.shader = null
                }
            }
            Skins.Effect.STARS -> {
                paint.style = Paint.Style.FILL
                paint.shader = RadialGradient(w * 0.8f, h * 0.15f, w * 0.6f, alpha(0xFF3A3F9A.toInt(), 0.35f), 0, Shader.TileMode.CLAMP)
                c.drawRect(0f, 0f, w, h, paint)
                paint.shader = null
                stars(c, 200, 0.004f, 0xFFEEF0FF.toInt())
            }
            Skins.Effect.AURORA -> {
                stars(c, 90, 0f, 0xFFFFFFFF.toInt())
                ribbon(c, 0.40f, h * 0.30f, t, 0f, 0xFF5CF2B0.toInt())
                ribbon(c, 0.48f, h * 0.24f, t * 0.8f, 1.7f, 0xFF3FC8D8.toInt())
                ribbon(c, 0.34f, h * 0.18f, t * 1.1f, 3.4f, 0xFF9B7BF0.toInt())
            }
            Skins.Effect.SMOKE -> {
                paint.style = Paint.Style.FILL
                val colors = intArrayOf(accent, 0xFFB05A2A.toInt(), 0xFF6A3014.toInt())
                for (i in 0 until 6) {
                    val x = w * (0.5f + 0.42f * sin(t * (0.05f + rnd(i, 1) * 0.05f) + rnd(i, 2) * 6.28f))
                    val y = h * (0.5f + 0.4f * cos(t * (0.04f + rnd(i, 3) * 0.05f) + rnd(i, 4) * 6.28f))
                    val r = max(w, h) * (0.3f + rnd(i, 5) * 0.2f)
                    paint.shader = RadialGradient(x, y, r, alpha(colors[i % 3], 0.32f), 0, Shader.TileMode.CLAMP)
                    c.drawCircle(x, y, r, paint)
                }
                paint.shader = null
            }
            Skins.Effect.CITY -> city(c, w, h, d)
            Skins.Effect.RAIN -> rain(c, w, h, d)
        }
        if (veil > 0f) c.drawColor(alpha(0, 0.28f * veil))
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

    /** A wavy curtain of light: bright along a soft lower edge, fading upward. */
    private fun ribbon(c: Canvas, base: Float, band: Float, time: Float, phase: Float, color: Int) {
        val w = width.toFloat()
        val h = height.toFloat()
        paint.style = Paint.Style.FILL
        val steps = 32
        for (i in 0 until steps) {
            val u = i / steps.toFloat()
            val x = u * w
            val wave = sin(u * 5.1f + time * 0.35f + phase) * 0.5f + sin(u * 2.3f - time * 0.21f + phase * 2) * 0.5f
            val y = h * base + wave * h * 0.05f
            val fade = (0.45f + 0.55f * (sin(u * 7 + time * 0.6f + phase) * 0.5f + 0.5f)) * sin(u * PI.toFloat())
            paint.shader = LinearGradient(0f, y - band, 0f, y + band * 0.12f, intArrayOf(0, alpha(color, 0.8f * fade), 0), floatArrayOf(0f, 0.89f, 1f), Shader.TileMode.CLAMP)
            c.drawRect(x, y - band, x + w / steps + 1, y + band * 0.12f, paint)
        }
        paint.shader = null
    }
}
