package org.roynit.music

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.text.TextPaint
import android.view.View

/**
 * The lyric effects bought in the shop (Glitch, Rise, Neon glow), drawn like the PC's fullscreen lyrics: only the line
 * being sung, centred, each word whole as it is sung. Glitch is timed on the song like the PC's: most words land with a
 * short jolt, and the line collapses into bright bars in the five frames before the next line.
 */
class LyricStage(context: Context) : View(context) {
    class Word(val time: Double, val text: String)

    private var fx = ""
    private var ink = Color.WHITE
    private var words: List<Word> = emptyList()
    private var now = 0.0
    private val paint = TextPaint(Paint.ANTI_ALIAS_FLAG)
    private var next: Double? = null    // when the next line starts; a glitch line has collapsed by then
    private var anchorY = -1f   // where the middle of the words goes, as a share of the screen's height; <0 = this view's middle
    private var sizeScale = 1f
    private val pictures = HashMap<String, Bitmap>()    // rows drawn once for the glitch, by their text
    private var picturesFor = 0f to 0    // the text size and colour they were drawn with
    private val blit = Paint(Paint.FILTER_BITMAP_FLAG)

    /** Sets the effect ("lfx_glitch" ...) and its colour. */
    fun look(id: String, color: Int) {
        fx = id
        ink = color
        paint.typeface = when (id) {
            "lfx_glitch", "lfx_rise" -> Typeface.create(Typeface.SERIF, Typeface.BOLD)
            else -> Typeface.DEFAULT_BOLD
        }
        invalidate()
    }

    /** Puts the words where a background wants them ([y] a share of the screen's height, <0 for the middle) at [size]. */
    fun place(y: Float, size: Float) {
        if (y == anchorY && size == sizeScale) return
        anchorY = y
        sizeScale = size
        invalidate()
    }

    /** The words of the line being sung, when the next line starts and the song's position, in seconds; called every frame. */
    fun show(line: List<Word>, next: Double?, position: Double) {
        words = line
        this.next = next
        now = position
        invalidate()
    }

    private class Placed(val text: String, val time: Double, var x: Float, var y: Float, val w: Float)

    /** The words wrapped like a paragraph, each row centred, the block's middle where the background wants it. */
    private fun lay(shown: List<Word>): List<List<Placed>> {
        if (shown.isEmpty()) return emptyList()
        val space = paint.measureText(" ")
        val room = width - dp(32f)
        val rows = ArrayList<ArrayList<Placed>>().apply { add(ArrayList()) }
        var used = 0f
        for (word in shown) {
            val w = paint.measureText(word.text)
            if (rows.last().isNotEmpty() && used + space + w > room) { rows.add(ArrayList()); used = 0f }
            used += if (rows.last().isEmpty()) w else space + w
            rows.last().add(Placed(word.text, word.time, 0f, 0f, w))
        }
        val lineHeight = paint.textSize * 1.35f
        val half = lineHeight * rows.size / 2f
        val middle = if (anchorY < 0f) height * 0.5f else {
            val at = IntArray(2).also { getLocationOnScreen(it) }[1]
            (anchorY * rootView.height - at).coerceIn(half, maxOf(half, height - half))
        }
        var y = middle - half - paint.ascent() * 0.5f
        for (row in rows) {
            var x = (width - (row.sumOf { it.w.toDouble() }.toFloat() + space * (row.size - 1))) / 2f
            for (p in row) { p.x = x; p.y = y; x += p.w + space }
            y += lineHeight
        }
        return rows
    }

    override fun onDraw(canvas: Canvas) {
        val size = if (fx == "lfx_glitch") (minOf(width, height) * 0.07f).coerceIn(dp(20f), dp(30f)) else (minOf(width, height) * 0.075f).coerceIn(dp(22f), dp(34f))
        paint.textSize = size * sizeScale
        if (fx == "lfx_glitch") return glitch(canvas)
        val placed = lay(words).flatten()
        when (fx) {
            "lfx_rise" -> for (p in placed) {
                val a = smooth(((now - p.time) / 0.38).toFloat())
                if (a > 0f) text(canvas, p, p.x, p.y + (1f - a) * size * 0.45f, ink, a)
            }
            else -> for ((i, p) in placed.withIndex()) {
                // Neon: the line waits faint; sung words glow, the halo breathing slowly.
                if (now < p.time) { text(canvas, p, p.x, p.y, ink, 0.32f); continue }
                val flash = 1f - smooth(((now - p.time) / 0.5).toFloat())
                val breathe = 0.75f + 0.25f * kotlin.math.sin(now * 2.2 + i * 0.7).toFloat()
                paint.setShadowLayer(dp(6f + 6f * flash), 0f, 0f, withAlpha(ink, (0.9f * breathe).coerceAtMost(1f)))
                paint.color = mix(Color.WHITE, ink, 0.35f)
                canvas.drawText(p.text, p.x, p.y, paint)
                paint.clearShadowLayer()
            }
        }
    }

    /** A word with a soft shadow, so it reads over any background. */
    private fun text(canvas: Canvas, p: Placed, x: Float, y: Float, color: Int, a: Float) {
        paint.setShadowLayer(dp(5f), 0f, dp(1.5f), withAlpha(Color.BLACK, 0.6f * a))
        paint.color = withAlpha(color, a)
        canvas.drawText(p.text, x, y, paint)
        paint.clearShadowLayer()
    }

    /** One frame of Glitch; the same steps and numbers as the PC's paint_glitch_stage, measured off the reference clip. */
    private fun glitch(canvas: Canvas) {
        val frame = (now / FRAME).toInt()
        next?.let { next ->
            if (now >= next) return
            if (now >= next - EXIT) return collapse(canvas, lay(words), ((now - (next - EXIT)) / EXIT).toFloat(), frame)
        }
        val rows = lay(words.filter { now >= it.time })
        // The jolt runs from two frames before a word to one after; a line's first word has none, and one in five lands clean.
        val hit = words.drop(1).firstOrNull { now >= it.time - 2 * FRAME && now < it.time + FRAME }
        if (hit != null && rows.isNotEmpty()) {
            val with = lay(words.filter { it.time <= hit.time })
            val opensRow = with.size > 1 && with.last().size == 1
            val jolted = if (opensRow) 0 else with.lastIndex
            if (opensRow || rnd((hit.time * 1000).toInt(), 3) < 0.8f) {
                rows.forEachIndexed { i, row ->
                    if (i != jolted) row.forEach { text(canvas, it, it.x, it.y, ink, 1f) }
                    else if (opensRow) stretch(canvas, row)
                    else smear(canvas, row, 0.9f, 0.6f, frame, i * 31)
                }
                return
            }
        }
        for (row in rows) for (p in row) text(canvas, p, p.x, p.y, ink, 1f)
    }

    /** The middle of a row's letters. */
    private fun middle(row: List<Placed>) = row[0].y - paint.textSize * 0.3f

    /**
     * The row as a picture, moved by [dx], [dy]. The glitch draws a row dozens of times a frame at a size that keeps
     * changing, and letters drawn as text would be made anew for every size, which drops frames.
     */
    private fun copy(canvas: Canvas, row: List<Placed>, dx: Float, dy: Float, a: Float) {
        if (picturesFor != paint.textSize to ink || pictures.size > 12) { pictures.clear(); picturesFor = paint.textSize to ink }
        val line = row.joinToString(" ") { it.text }
        val metrics = paint.fontMetrics
        val edge = 4f
        val picture = pictures.getOrPut(line) {
            Bitmap.createBitmap((paint.measureText(line) + edge * 2).toInt() + 1, (metrics.bottom - metrics.top + edge * 2).toInt() + 1, Bitmap.Config.ARGB_8888).also {
                paint.color = ink
                Canvas(it).drawText(line, edge, edge - metrics.top, paint)
            }
        }
        blit.alpha = (255 * a).toInt()
        canvas.drawBitmap(picture, row[0].x + dx - edge, row[0].y + dy + metrics.top - edge, blit)
    }

    /** The row pulled tall, with faint copies above and below adding up into upright streaks. */
    private fun stretch(canvas: Canvas, row: List<Placed>) {
        canvas.save()
        canvas.scale(1f, 1.3f, 0f, middle(row))
        for (j in 1..4) for (way in intArrayOf(-1, 1)) copy(canvas, row, 0f, way * j * paint.textSize * 0.025f, 0.18f)
        copy(canvas, row, 0f, 0f, 1f)
        canvas.restore()
    }

    /** The row pressed to [sy] and cut into pieces, word by word in four strips: some smear sideways, the rest slip a little. */
    private fun smear(canvas: Canvas, row: List<Placed>, sy: Float, smears: Float, seed: Int, salt: Int) {
        val size = paint.textSize
        val top = row[0].y + paint.ascent()
        val strip = (paint.descent() - paint.ascent()) / 4f
        canvas.save()
        canvas.scale(1f, sy, 0f, middle(row))
        for (b in 0 until 4) for ((c, word) in row.withIndex()) {
            val newest = c == row.lastIndex
            canvas.save()
            canvas.clipRect(
                if (c == 0) -size * 3f else word.x - size * 0.12f, top + strip * b,
                if (newest) width + size * 3f else row[c + 1].x - size * 0.12f, top + strip * (b + 1),
            )
            val cell = salt + b * 17 + c
            val roll = rnd(seed, cell)
            if (roll < smears * (if (newest) 0.35f else 1.3f)) {
                val length = size * (0.9f + 0.8f * rnd(seed, cell + 13))
                for (j in 0 until 16) copy(canvas, row, length * (j / 15f - 0.6f), 0f, 0.3f)
            } else copy(canvas, row, (roll - 0.78f) * size * 0.3f, 0f, 1f)
            canvas.restore()
        }
        canvas.restore()
    }

    /**
     * The finished line leaving ([t] 0..1): it flattens and smears, then each row is a bright bar (the letters pressed flat,
     * many faint copies side by side, so it stays smooth) that thins, draws toward the middle and fades.
     */
    private fun collapse(canvas: Canvas, rows: List<List<Placed>>, t: Float, seed: Int) {
        if (rows.isEmpty()) return
        if (t < 0.2f) return rows.forEachIndexed { i, row -> smear(canvas, row, 0.88f, 0.35f, seed, i * 31) }
        val k = BARS.indices.first { it == BARS.size - 2 || t <= BARS[it + 1][0] }
        val f = ((t - BARS[k][0]) / (BARS[k + 1][0] - BARS[k][0])).coerceIn(0f, 1f)
        val (start, end, thick, together, fade) = FloatArray(5) { BARS[k][it + 1] + (BARS[k + 1][it + 1] - BARS[k][it + 1]) * f }
        val size = paint.textSize
        val mid = (middle(rows.first()) + middle(rows.last())) / 2f
        for (row in rows) {
            val left = row[0].x
            val wide = (row.last().x + row.last().w - left).coerceAtLeast(1f)
            val from = left + start * wide
            val to = maxOf(left + end * wide - size * 1.8f, from + 1f)
            val m = middle(row)
            for (j in 0 until 40) {
                canvas.save()
                canvas.translate(from + size * 1.8f * j / 39f, mid + (m - mid) * (1f - together) + dp(if (j % 2 == 0) 0.5f else -0.5f))
                canvas.scale((to - from) / wide, thick / 0.8f)
                copy(canvas, row, -left, -m, fade * 0.16f)
                canvas.restore()
            }
        }
    }

    private fun rnd(seed: Int, salt: Int): Float {
        var h = seed * 374761393 + salt * 668265263
        h = (h xor (h ushr 13)) * 1274126177
        return ((h xor (h ushr 16)) and 0xFFFF) / 65535f
    }

    private fun smooth(t: Float) = t.coerceIn(0f, 1f).let { it * it * (3f - 2f * it) }
    private fun withAlpha(color: Int, a: Float) = (color and 0xFFFFFF) or ((Color.alpha(color) * a.coerceIn(0f, 1f)).toInt() shl 24)
    private fun mix(from: Int, to: Int, t: Float) = Color.rgb(
        (Color.red(from) + (Color.red(to) - Color.red(from)) * t).toInt(),
        (Color.green(from) + (Color.green(to) - Color.green(from)) * t).toInt(),
        (Color.blue(from) + (Color.blue(to) - Color.blue(from)) * t).toInt(),
    )
    private fun dp(v: Float) = v * resources.displayMetrics.density

    companion object {
        private const val FRAME = 1.0 / 30   // one frame of the reference clip
        private const val EXIT = 5 * FRAME

        /** The bars of a collapsing line: t, start and end as a share of the row, thickness, how far the rows drew together, opacity. */
        private val BARS = arrayOf(
            floatArrayOf(0.2f, 0.06f, 0.96f, 0.7f, 0.15f, 1f), floatArrayOf(0.4f, 0.10f, 0.86f, 0.52f, 0.36f, 0.85f),
            floatArrayOf(0.6f, 0.11f, 0.86f, 0.48f, 0.36f, 0.8f), floatArrayOf(0.8f, 0.35f, 0.70f, 0.36f, 1f, 0.4f),
            floatArrayOf(1f, 0.35f, 0.70f, 0.34f, 1f, 0f),
        )

        /** The colour of each effect's variants, as on the PC app. */
        val COLORS = mapOf(
            "lfx_glitch:white" to 0xF4F4F4, "lfx_glitch:ice" to 0xBFEFFF, "lfx_glitch:rose" to 0xFFC6DA,
            "lfx_rise:white" to 0xF7F7F2, "lfx_rise:gold" to 0xFFD98A, "lfx_rise:mint" to 0xA8F0CF,
            "lfx_glow:violet" to 0xC9A2FF, "lfx_glow:cyan" to 0x7FE8FF, "lfx_glow:pink" to 0xFF8FCB,
        )

        /** Drops the parts in brackets (backing vocals, ad-libs), as the PC app does. */
        fun noBrackets(text: String) = text.replace(Regex("""\s*[(\[（][^)\]）]*[)\]）]"""), "").replace(Regex("""\s+"""), " ").trim()

        /** The timed words outside brackets: a word that opens one starts skipping, the one that closes it ends. */
        fun <T> outside(words: List<T>, text: (T) -> String): List<T> {
            var depth = 0
            return words.filter { w ->
                val t = text(w)
                val keep = depth == 0 && !t.trimStart().startsWith("(") && !t.trimStart().startsWith("[") && !t.trimStart().startsWith("（")
                t.forEach { ch -> if (ch in "([（") depth++ else if (ch in ")]）") depth = (depth - 1).coerceAtLeast(0) }
                keep
            }
        }
    }
}
