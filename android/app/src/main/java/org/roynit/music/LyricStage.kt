package org.roynit.music

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Rect
import android.graphics.Shader
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.Typeface
import android.text.TextPaint
import android.view.View

/**
 * The lyric effects bought in the shop (Glitch, Rise, Neon glow), drawn like the PC's fullscreen lyrics: only the line
 * being sung, centred, each word whole as it is sung. Glitch is timed on the song like the PC's: most words land with a
 * short jolt, and in the five frames before the next line it flattens and slides apart in strips with a red and cyan edge.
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
    private var calm = false    // the phone's "remove animations": Velvet Focus fades without the moving halo, Glitch has no jolts
    private var flowLines: List<List<Word>> = emptyList()
    private var flowTimes: List<Double> = emptyList()
    private var flowWordMode = true
    private var flowTarget = Float.NaN
    private var flowFrom = 0f
    private var flowSince = 0.0
    val usesStack: Boolean get() = fx == "lfx_flow"
    val usesFrost: Boolean get() = fx == FROST_ID

    fun stack(lines: List<List<Word>>, times: List<Double>, wordMode: Boolean) {
        if (flowTimes != times) flowTarget = Float.NaN
        flowLines = lines
        flowTimes = times.toList()
        flowWordMode = wordMode
    }

    /** Sets the effect ("lfx_glitch" ...) and its colour. */
    fun look(id: String, color: Int) {
        fx = id
        ink = color
        calm = ShopMotion.reduced(context)
        paint.typeface = when (id) {
            "lfx_glitch", "lfx_rise", "lfx_focus", FROST_ID -> Typeface.create(Typeface.SERIF, Typeface.BOLD)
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

    private val frostBounds = Rect()
    private val frostDots = Paint(Paint.ANTI_ALIAS_FLAG)
    private val frostStops = FloatArray(13) { it / 12f }

    /** Put a whole shaped word on its beat; the full phrase only supplies its geometry, never future ink. */
    private fun frost(canvas: Canvas) {
        if (next?.let { now >= it } == true) return
        val layout = lay(phrase()).flatten()
        val size = paint.textSize
        for ((i, p) in layout.withIndex()) {
            if (now < p.time) continue
            val t = (now - p.time).toFloat()
            val lift = if (calm) 0f else size * 0.13f * (1f - smooth((t - 0.017f) / 0.169f))
            val y = p.y + lift
            if (!calm && t < 0.64f) frostSnow(canvas, p, y, t, i, size)
            if (!calm && t < 0.41f) {
                val fade = 1f - smooth((t - 0.13f) / 0.28f)
                paint.style = Paint.Style.STROKE
                paint.strokeWidth = (size * 0.051f).coerceIn(1f, 3.6f)
                paint.strokeJoin = Paint.Join.ROUND
                paint.color = withAlpha(0xFF7BCDF6.toInt(), 0.78f * fade)
                canvas.drawText(p.text, p.x, y, paint)
                paint.style = Paint.Style.FILL
            }
            paint.setShadowLayer((size * 0.044f).coerceAtLeast(1f), 0f, (size * 0.045f).coerceAtLeast(1f), 0xB7000000.toInt())
            if (calm || t >= 0.52f) {
                paint.color = if (calm && t < 0.52f) FROST_WHITE else FROST_PAST
            } else {
                // Interpolated cold ramp is clipped to the unblurred glyph fill by Canvas.
                val colors = IntArray(frostStops.size) { frostInk(frostStops[it], t) }
                paint.alpha = 255
                paint.shader = LinearGradient(p.x, 0f, p.x + p.w.coerceAtLeast(1f), 0f, colors, frostStops, Shader.TileMode.CLAMP)
            }
            canvas.drawText(p.text, p.x, y, paint)
            paint.shader = null
            paint.clearShadowLayer()
        }
    }

    private fun frostInk(x: Float, t: Float): Int {
        val shift = smooth((t - 0.035f) / 0.30f) * 1.35f - 0.14f
        val wake = mix(FROST_WHITE, FROST_PAST, smooth((t - 0.34f) / 0.18f))
        val front = (1f - kotlin.math.abs(shift - x) * 17f).coerceAtLeast(0f) * 0.73f * (1f - smooth((t - 0.29f) / 0.16f))
        return mix(mix(FROST_STEEL, wake, ((shift - x) * 8f).coerceIn(0f, 1f)), FROST_ICE, front)
    }

    private fun frostSnow(canvas: Canvas, p: Placed, y: Float, t: Float, index: Int, size: Float) {
        paint.getTextBounds(p.text, 0, p.text.length, frostBounds)
        val count = (p.text.length + 9).coerceAtMost(19)
        val seed = (p.time * 1000).toInt() xor (index * 93)
        fun rand(k: Int): Float {
            var z = seed * 0x9E3779B9.toInt() xor (k * 0x85EBCA6B.toInt())
            z = (z xor (z ushr 15)) * 0x2C1B3C6D
            return (z ushr 8) % 10000 / 10000f
        }
        for (j in 0 until count) {
            val age = t - (0.022f + j % 5 * 0.018f)
            if (age < 0f || age >= 0.55f) continue
            val u = age / 0.55f
            val x = rand(21 + j * 7)
            val vx = size * (0.22f + 1.42f * rand(52 + j * 7)) * if (x < 0.5f) -1f else 1f
            val bottom = j % 3 == 1
            val vy = size * if (bottom) 0.37f else -0.82f - 0.6f * rand(61 + j * 7)
            val xx = p.x + frostBounds.left + x * frostBounds.width() + vx * u * (1f - 0.49f * u)
            val yy = y + (if (bottom) frostBounds.bottom else frostBounds.top) + vy * u + size * u * u * 0.72f
            val fade = Math.pow((1f - u).toDouble(), 1.55).toFloat() * (age / 0.042f).coerceAtMost(1f) * 0.91f
            frostDots.color = withAlpha(mix(FROST_WHITE, FROST_ICE, rand(72 + j)), fade)
            val r = size * (if (j % 4 == 0) 0.099f else 0.019f + 0.022f * rand(93 + j)) * (1f - 0.36f * u)
            if (j % 4 == 0) {
                frostDots.strokeWidth = (size * 0.015f).coerceAtLeast(0.65f)
                for (arm in 0..2) {
                    val theta = arm * Math.PI / 3 + rand(j + 144) + u * 0.4
                    val dx = kotlin.math.cos(theta).toFloat() * r
                    val dy = kotlin.math.sin(theta).toFloat() * r
                    canvas.drawLine(xx - dx, yy - dy, xx + dx, yy + dy, frostDots)
                }
            } else canvas.drawCircle(xx, yy, r.coerceAtLeast(0.45f), frostDots)
        }
    }

    private class Placed(val text: String, val time: Double, var x: Float, var y: Float, val w: Float)

    /** The words wrapped like a paragraph, each row centred, the block's middle where the background wants it. */
    /** [rowCount]: how many rows to make room for, so a line set word by word keeps its top when it wraps. */
    private fun lay(shown: List<Word>, rowCount: Int = 0, phraseRows: Boolean = false): List<List<Placed>> {
        if (shown.isEmpty()) return emptyList()
        val space = paint.measureText(" ")
        val room = width - dp(32f)
        val rows = ArrayList<ArrayList<Placed>>().apply { add(ArrayList()) }
        var used = 0f
        for (word in shown) {
            val w = paint.measureText(word.text)
            if (rows.last().isNotEmpty() && (if (phraseRows) word in phraseStarts else used + space + w > room)) { rows.add(ArrayList()); used = 0f }
            used += if (rows.last().isEmpty()) w else space + w
            rows.last().add(Placed(word.text, word.time, 0f, 0f, w))
        }
        val lineHeight = paint.textSize * 1.35f
        val half = lineHeight * maxOf(rows.size, rowCount) / 2f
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

    private val phraseStarts = HashSet<Word>()

    private fun stageLay(shown: List<Word>) = lay(shown, phraseRows = LyricLook.wrap(context))

    /** Same recursive cuts as desktop, using the effect's current paint. */
    private fun phrase(): List<Word> {
        phraseStarts.clear()
        val short = fx == FROST_ID
        val wrap = !short && LyricLook.wrap(context)
        val latest = words.indexOfLast { now >= it.time }
        if (latest < 0) return emptyList()
        fun select(start: Int, end: Int): List<Word> {
            val part = words.subList(start, end)
            val n = part.size
            val chars = part.sumOf { it.text.trim().codePointCount(0, it.text.trim().length) } + (n - 1).coerceAtLeast(0)
            if (n <= 1 || ((!short || (n <= 6 && chars <= 32)) && lay(part).size <= 1)) { if (part.isNotEmpty()) phraseStarts.add(part.first()); return part }
            val cuts = (1 until n).filter { n < 4 || (it >= 2 && n - it >= 2) }
            fun gap(i: Int) = (part[i].time - part[i - 1].time).coerceAtLeast(0.0)
            val punctuation = cuts.filter { part[it - 1].text.trimEnd().lastOrNull()?.let { c -> c in ",.;:!?…" } == true }
                .minByOrNull { kotlin.math.abs(2 * it - n) }
            val pause = cuts.maxByOrNull { gap(it) }?.takeIf { i ->
                val other = (1 until n).filter { it != i }.maxOfOrNull { gap(it) } ?: 0.0
                gap(i) >= 0.15 && gap(i) >= other * 2.0
            }
            val cut = start + (punctuation ?: pause ?: cuts.minByOrNull { kotlin.math.abs(2 * it - n) }!!)
            return if (wrap) select(start, cut) + select(cut, end) else if (latest < cut) select(start, cut) else select(cut, end)
        }
        return select(0, words.size)
    }

    override fun onDraw(canvas: Canvas) {
        val size = if (fx == "lfx_glitch" || fx == "lfx_focus") (minOf(width, height) * 0.07f).coerceIn(dp(20f), dp(30f)) else (minOf(width, height) * 0.075f).coerceIn(dp(22f), dp(34f))
        paint.textSize = size * sizeScale
        if (fx == "lfx_flow") return flow(canvas)
        if (fx == "lfx_glitch") return glitch(canvas)
        if (fx == "lfx_focus") return focus(canvas)
        if (fx == FROST_ID) return frost(canvas)
        // Set like a subtitle, as glitch is: only the words sung so far, centred on them.
        val placed = stageLay(phrase().filter { now >= it.time }).flatten()
        when (fx) {
            "lfx_rise" -> for (p in placed) {
                val a = smooth(((now - p.time) / 0.38).toFloat())
                if (a > 0f) text(canvas, p, p.x, p.y + (1f - a) * size * 0.45f, ink, a)
            }
            else -> for ((i, p) in placed.withIndex()) {
                // Neon: each word glows as it is sung, the halo breathing slowly.
                val flash = 1f - smooth(((now - p.time) / 0.5).toFloat())
                val breathe = 0.75f + 0.25f * kotlin.math.sin(now * 2.2 + i * 0.7).toFloat()
                paint.setShadowLayer(dp(6f + 6f * flash), 0f, 0f, withAlpha(ink, (0.9f * breathe).coerceAtMost(1f)))
                paint.color = mix(Color.WHITE, ink, 0.35f)
                canvas.drawText(p.text, p.x, p.y, paint)
                paint.clearShadowLayer()
            }
        }
    }

    /** The same four-line stack, 0.4s glide, eight-copy blur and long-gap dots as the desktop. */
    private fun flow(canvas: Canvas) {
        // Picker tiles only supply one line; surround it with a small sample stack.
        val lines = flowLines.ifEmpty { listOf(listOf(Word(-3.0, "Feel the music")), words, listOf(Word(5.0, "Let it carry you")), listOf(Word(8.0, "Through the night"))) }
        val times = flowTimes.ifEmpty { listOf(-3.0, 0.0, 5.0, 8.0) }
        if (lines.isEmpty() || times.size != lines.size) return
        val upcoming = times.indexOfFirst { it > now }
        val gapStart = if (upcoming <= 0) 0.0 else lines[upcoming - 1].lastOrNull()?.let { it.time + 0.45 } ?: (times[upcoming - 1] + 0.45)
        val gap = upcoming >= 0 && times[upcoming] - gapStart > 5.0 && now >= gapStart
        val index = if (gap) upcoming else times.indexOfLast { it <= now }.coerceAtLeast(0)
        val size = paint.textSize
        val rows = lines.map { lay(it) }
        val heights = rows.map { maxOf(1, it.size) * size * 1.32f + size * 0.65f }
        val target = heights.take(index).sum()
        // Wall time lets the glide finish even when playback is paused.
        val clock = System.nanoTime() / 1e9
        if (flowTarget.isNaN()) { flowTarget = target; flowFrom = target; flowSince = clock - 1.0 }
        if (target != flowTarget) {
            flowFrom += (flowTarget - flowFrom) * smooth(((clock - flowSince) / 0.4).toFloat())
            flowTarget = target
            flowSince = clock
        }
        val a = if (calm) 1f else smooth(((clock - flowSince) / 0.4).toFloat())
        val offset = flowFrom + (target - flowFrom) * a
        val left = dp(16f)
        val anchor = if (anchorY < 0f) height / 3f else {
            val top = IntArray(2).also { getLocationOnScreen(it) }[1]
            anchorY * rootView.height - top - size * 0.66f
        }
        val start = (index - 1).coerceAtLeast(0)
        var y = anchor - offset + heights.take(start).sum()
        for (i in start until minOf(index + 3, lines.size)) {
            val lineHeight = heights[i]
            if (y + lineHeight >= 0f && y <= height) {
                if (gap && i == index) {
                    val progress = ((now - gapStart) / (times[i] - gapStart)).toFloat()
                    val breathe = if (calm) 1f else 1f + 0.08f * kotlin.math.sin(now * 2.2).toFloat()
                    for (k in 0..2) {
                        paint.color = withAlpha(Color.WHITE, 0.35f + 0.65f * smooth(progress * 3f - k))
                        canvas.drawCircle(left + size * (0.18f + k * 0.55f), y + size * 0.65f, size * 0.12f * breathe, paint)
                    }
                } else {
                    val emphasis = if (i == index) a else 0f
                    val distance = kotlin.math.abs(i - index)
                    val dim = 0.35f / (1f + (distance - 1).coerceAtLeast(0) * 0.22f)
                    val blur = (1f - emphasis) * size * (0.035f + minOf(distance, 4) * 0.018f)
                    var wordIndex = 0
                    for ((r, row) in rows[i].withIndex()) {
                        var x = left
                        for (p in row) {
                            val end = lines[i].getOrNull(wordIndex + 1)?.time ?: (p.time + 0.45)
                            val sung = if (flowWordMode) 0.4f + 0.6f * smooth(((now - p.time) / maxOf(0.08, end - p.time)).toFloat()) else 1f
                            val opacity = dim + (sung - dim) * emphasis
                            val baseline = y + r * size * 1.32f - paint.ascent()
                            if (blur > 0f) {
                                paint.color = withAlpha(Color.WHITE, opacity / 8f)
                                for (k in 0..7) {
                                    val angle = k * Math.PI * 2 / 8
                                    canvas.drawText(p.text, x + kotlin.math.cos(angle).toFloat() * blur, baseline + kotlin.math.sin(angle).toFloat() * blur, paint)
                                }
                            } else text(canvas, p, x, baseline, Color.WHITE, opacity)
                            x += p.w + paint.measureText(" ")
                            wordIndex++
                        }
                    }
                }
            }
            y += lineHeight
        }
        if (a < 1f) postInvalidateOnAnimation()
    }

    /** A word with a soft shadow, so it reads over any background. */
    private fun text(canvas: Canvas, p: Placed, x: Float, y: Float, color: Int, a: Float) {
        paint.setShadowLayer(dp(5f), 0f, dp(1.5f), withAlpha(Color.BLACK, 0.6f * a))
        paint.color = withAlpha(color, a)
        canvas.drawText(p.text, x, y, paint)
        paint.clearShadowLayer()
    }

    /**
     * Velvet Focus, as the PC's paint_focus_stage: set like a subtitle (only the words sung so far, centred on them), each
     * coming into focus out of a soft halo of its colour; the line blurs away just before the next one starts.
     */
    private fun focus(canvas: Canvas) {
        val out = next?.let { ((it - now) / FOCUS_OUT).toFloat().coerceIn(0f, 1f) } ?: 1f
        val size = paint.textSize
        for (p in stageLay(phrase().filter { now >= it.time }).flatten()) {
            val since = ((now - p.time) / FOCUS_IN).toFloat()
            val a = if (calm) 1f else smooth(since) * smooth(out)
            val fade = if (calm) smooth(since) * out else kotlin.math.sqrt(out)
            // Two rings of faint copies, the inner one turned half a step, so the halo reads as a blur rather than as copies.
            val r = (1f - a) * size * 0.3f + size * 0.04f
            paint.color = withAlpha(ink, 0.065f * (1f - a * 0.6f) * fade)
            for ((ring, n) in arrayOf(1f to 12, 0.5f to 8)) for (k in 0 until n) {
                val turn = (k + ring) / n * 2f * Math.PI.toFloat()
                canvas.drawText(p.text, p.x + kotlin.math.cos(turn) * r * ring, p.y + kotlin.math.sin(turn) * r * ring, paint)
            }
            paint.color = withAlpha(Color.BLACK, 0.59f * a * fade)
            canvas.drawText(p.text, p.x, p.y + dp(2f), paint)
            // The sharp letters always on top, so the blur is only ever around them.
            paint.color = withAlpha(mix(ink, Color.WHITE, 0.3f + 0.7f * a), (0.25f + 0.75f * a) * fade)
            canvas.drawText(p.text, p.x, p.y, paint)
        }
    }

    /** One frame of Glitch; the same steps and numbers as the PC's paint_glitch_stage, measured off the reference clip. */
    private fun glitch(canvas: Canvas) {
        val phrase = phrase()
        val frame = (now / FRAME).toInt()
        next?.let { next ->
            if (now >= next) return
            // Seeded by the line, so its strips keep sliding the same way through the exit.
            if (now >= next - EXIT) return collapse(canvas, stageLay(phrase.filter { now >= it.time }), ((now - (next - EXIT)) / EXIT).toFloat(), (next * 1000).toInt())
        }
        val rows = stageLay(phrase.filter { now >= it.time })
        // The jolt runs from one frame before a word to two after; a line's first word and short words have none.
        val hit = if (calm) null else words.drop(1).firstOrNull { it in phrase && now >= it.time - FRAME && now < it.time + 2 * FRAME && it.text.codePointCount(0, it.text.length) > 2 }
        if (hit != null && rows.isNotEmpty()) {
            val with = stageLay(phrase.filter { it.time <= hit.time })
            val opensRow = with.size > 1 && with.last().size == 1
            val jolted = if (opensRow) 0 else with.lastIndex
            rows.forEachIndexed { i, row ->
                if (i != jolted) row.forEach { text(canvas, it, it.x, it.y, ink, 1f) }
                else if (opensRow) stretch(canvas, row, frame, i * 31)
                else smear(canvas, row, 0.9f, 0.8f, frame, i * 31)
            }
            return
        }
        for (row in rows) for (p in row) text(canvas, p, p.x, p.y, ink, 1f)
    }

    /** The middle of a row's letters. */
    private fun middle(row: List<Placed>) = row[0].y - paint.textSize * 0.3f

    /**
     * The row as a picture, moved by [dx], [dy]. The glitch draws a row dozens of times a frame at a size that keeps
     * changing, and letters drawn as text would be made anew for every size, which drops frames.
     */
    private fun copy(canvas: Canvas, row: List<Placed>, dx: Float, dy: Float, a: Float, tint: PorterDuffColorFilter? = null) {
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
        blit.alpha = (255 * a.coerceIn(0f, 1f)).toInt()
        blit.colorFilter = tint
        canvas.drawBitmap(picture, row[0].x + dx - edge, row[0].y + dy + metrics.top - edge, blit)
    }

    /** The row with a red copy nudged right and a cyan copy nudged left under it, the usual mark of a video glitch. */
    private fun split(canvas: Canvas, row: List<Placed>, dx: Float, a: Float, d: Float) {
        copy(canvas, row, dx + d, 0f, a * 0.45f, RED)
        copy(canvas, row, dx - d, 0f, a * 0.45f, CYAN)
        copy(canvas, row, dx, 0f, a)
    }

    /** The row pulled tall with a faint trail along its height; the letters stay on top, readable. */
    private fun stretch(canvas: Canvas, row: List<Placed>, seed: Int, salt: Int) {
        canvas.save()
        canvas.translate(0f, (rnd(seed, salt + 29) - 0.5f) * paint.textSize * 0.36f)
        canvas.scale(1f, 1.5f, 0f, middle(row))
        // Keep the 1.3 trail ratio; the PC uses the same stretched offsets.
        val step = paint.textSize * 0.03f / 1.3f
        for (j in 1..3) copy(canvas, row, 0f, j * step * (if (j % 2 == 0) -1f else 1f), 0.05f)
        copy(canvas, row, paint.textSize * 0.04f, 0f, 0.35f, RED)
        copy(canvas, row, -paint.textSize * 0.04f, 0f, 0.35f, CYAN)
        copy(canvas, row, 0f, 0f, 1f)
        canvas.restore()
    }

    /**
     * The row pressed to [sy] and cut into pieces, word by word in four strips: pieces slip sideways with a red and cyan edge
     * and a faint trail, the rest slip a little. The newest word slips at 60% chance; full ink is drawn last.
     */
    private fun smear(canvas: Canvas, row: List<Placed>, sy: Float, smears: Float, seed: Int, salt: Int) {
        val size = paint.textSize
        val top = row[0].y + paint.ascent()
        val strip = (paint.descent() - paint.ascent()) / 4f
        canvas.save()
        canvas.translate(0f, (rnd(seed, salt + 29) - 0.5f) * size * 0.16f)
        canvas.scale(1f, sy, 0f, middle(row))
        // Trails first, color edges next, full ink last across every strip.
        for (pass in 0..2) for (b in 0 until 4) for ((c, word) in row.withIndex()) {
            val newest = c == row.lastIndex
            canvas.save()
            canvas.clipRect(
                if (c == 0) -size * 3f else word.x - size * 0.12f, top + strip * b,
                if (newest) width + size * 3f else row[c + 1].x - size * 0.12f, top + strip * (b + 1),
            )
            val cell = salt + b * 17 + c
            val roll = rnd(seed, cell)
            if (roll < smears * (if (newest) 0.6f else 1f)) {
                val slip = size * (0.35f + 0.45f * rnd(seed, cell + 13)) * (if (rnd(seed, cell + 7) < 0.5f) -1f else 1f)
                if (pass == 0) {
                    // Three faint trail copies stay behind the letters.
                    for (j in 1..3) copy(canvas, row, -slip * j * 0.35f, 0f, 0.05f)
                } else if (pass == 1) {
                    copy(canvas, row, slip + size * 0.05f, 0f, 0.35f, RED)
                    copy(canvas, row, slip - size * 0.05f, 0f, 0.35f, CYAN)
                } else copy(canvas, row, slip, 0f, 1f)
            } else if (pass == 2) copy(canvas, row, (roll - 0.78f) * size * 0.2f, 0f, 1f)
            canvas.restore()
        }
        canvas.restore()
    }

    /**
     * The finished line leaving ([t] 0..1), as the PC's paint_glitch_exit: each row flattens toward its middle while its
     * four strips slide apart with a widening red and cyan edge, and fades; the words stay letters to the end. Calm: a fade.
     */
    private fun collapse(canvas: Canvas, rows: List<List<Placed>>, t: Float, seed: Int) {
        val fade = 1f - t * t
        if (calm) return rows.forEach { row -> row.forEach { text(canvas, it, it.x, it.y, ink, 1f - t) } }
        val size = paint.textSize
        val strip = (paint.descent() - paint.ascent()) / 4f
        rows.forEachIndexed { r, row ->
            val top = row[0].y + paint.ascent()
            canvas.save()
            canvas.scale(1f, 1f - 0.55f * t, 0f, middle(row))
            for (b in 0 until 4) {
                canvas.save()
                canvas.clipRect(-size * 3f, top + strip * b, width + size * 3f, top + strip * (b + 1))
                split(canvas, row, (rnd(seed, r * 31 + b) - 0.5f) * size * 0.9f * t, fade, size * (0.03f + 0.1f * t))
                canvas.restore()
            }
            canvas.restore()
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
        internal const val FROST_ID = "lfx_frost_bell"
        private const val FROST_WHITE = 0xFFF0F8FF.toInt()
        private const val FROST_PAST = 0xFFE6ECF4.toInt()
        private const val FROST_STEEL = 0xFFA9CCE7.toInt()
        private const val FROST_ICE = 0xFFC0F0FE.toInt()
        private const val FOCUS_IN = 0.45   // how long a Velvet Focus word takes to come into focus
        private const val FOCUS_OUT = 0.35  // and how long its finished line takes to blur away

        private val RED = PorterDuffColorFilter(Color.rgb(255, 64, 96), PorterDuff.Mode.SRC_IN)
        private val CYAN = PorterDuffColorFilter(Color.rgb(64, 224, 255), PorterDuff.Mode.SRC_IN)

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
