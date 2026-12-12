package org.roynit.music

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import org.json.JSONObject
import kotlin.math.roundToInt

/** Art frames round a profile page: hand-made pictures (scripts/frame_art.py) with a see-through window, the same as the PC app. */
object Frames {
    /** [l], [t], [r], [b] are the window's edges as fractions of the picture. */
    class Meta(val id: String, val name: String, val l: Float, val t: Float, val r: Float, val b: Float, val aspect: Float)

    private var index: Map<String, Meta>? = null
    private var shown: Pair<String, Bitmap>? = null
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)

    private fun load(ctx: Context): Map<String, Meta> = index ?: runCatching {
        val j = JSONObject(ctx.assets.open("frames/index.json").bufferedReader().use { it.readText() })
        j.keys().asSequence().associateWith { id ->
            val m = j.getJSONObject(id)
            val h = m.getJSONArray("hole")
            Meta(id, m.getString("name"), h.getDouble(0).toFloat(), h.getDouble(1).toFloat(), h.getDouble(2).toFloat(), h.getDouble(3).toFloat(), m.getDouble("aspect").toFloat())
        }
    }.getOrDefault(emptyMap()).also { index = it }

    fun all(ctx: Context): List<Meta> = load(ctx).values.toList()
    fun meta(ctx: Context, id: String): Meta? = load(ctx)[id]

    // Shared profile viewport. Only the source coordinates depend on the artwork.
    fun profileInsets(width: Int): IntArray {
        val edge = (width * .045f).roundToInt()
        return intArrayOf(edge, (width * .195f).roundToInt(), edge, (width * .11f).roundToInt())
    }

    fun drawProfile(ctx: Context, canvas: Canvas, id: String, width: Int, height: Int) {
        val m = meta(ctx, id) ?: return
        val bmp = bitmap(ctx, id) ?: return
        val pad = profileInsets(width)
        val x = intArrayOf(0, pad[0], width - pad[2], width)
        val y = intArrayOf(0, pad[1], height - pad[3], height)
        val sx = intArrayOf(0, (bmp.width*m.l).roundToInt(), (bmp.width*m.r).roundToInt(), bmp.width)
        val sy = intArrayOf((bmp.height*cut(ctx,id)).roundToInt(), (bmp.height*m.t).roundToInt(), (bmp.height*m.b).roundToInt(), bmp.height)
        for (j in 0..2) for (i in 0..2) {
            val src = Rect(sx[i], sy[j], sx[i+1], sy[j+1])
            val dst = Rect(x[i], y[j], x[i+1], y[j+1])
            if (!src.isEmpty && !dst.isEmpty) canvas.drawBitmap(bmp, src, dst, paint)
        }
    }

    /** The room the art takes round its window, in px, for a frame [outer] px wide: left, top, right, bottom. */
    fun margins(ctx: Context, id: String, outer: Int): IntArray? {
        val m = meta(ctx, id) ?: return null
        val high = outer / m.aspect
        // The empty top of the picture is left out (see [draw]), so the art starts at the top edge.
        return intArrayOf((m.l * outer).toInt(), ((m.t - cut(ctx, id)) * high).toInt(), ((1 - m.r) * outer).toInt(), ((1 - m.b) * high).toInt())
    }

    private val cuts = HashMap<String, Float>()

    /** How much of the picture's top (a fraction of its height) is empty above its first real shape, so a page can start there. A row counts once 6% of it is drawn, which skips the small sparkles. */
    fun cut(ctx: Context, id: String): Float = cuts.getOrPut(id) {
        val m = meta(ctx, id) ?: return 0f
        val bmp = bitmap(ctx, id) ?: return 0f
        val columns = (0 until bmp.width step 4).toList()
        val rows = (m.t * bmp.height).toInt()
        val first = (0 until rows).firstOrNull { y -> columns.count { x -> (bmp.getPixel(x, y) ushr 24) > 100 } * 100 >= columns.size * 6 } ?: 0
        first.toFloat() / bmp.height
    }

    private fun bitmap(ctx: Context, id: String): Bitmap? {
        shown?.let { if (it.first == id) return it.second }
        for (ext in listOf("webp", "png")) {
            val decoded = runCatching { ctx.assets.open("frames/$id.$ext").use { BitmapFactory.decodeStream(it) } }.getOrNull()
            if (decoded != null) {
                shown = id to decoded
                return decoded
            }
        }
        return null
    }

    /**
     * Fills [outer] with the frame: the top and the bottom of the art keep their proportions, the sides stretch between them.
     * [cut] leaves out that much of the picture's empty top, so the art starts at the top edge. With [bands] only the top of the art is drawn.
     */
    fun draw(ctx: Context, canvas: Canvas, id: String, outer: RectF, bands: Boolean = false, cut: Float = 0f) {
        val m = meta(ctx, id) ?: return
        val bmp = bitmap(ctx, id) ?: return
        val high = outer.width() / m.aspect
        val top = m.t * high
        val bottom = (1 - m.b) * high
        val h = bmp.height
        fun slice(from: Float, to: Float, y0: Float, y1: Float) =
            canvas.drawBitmap(bmp, Rect(0, (from * h).toInt(), bmp.width, (to * h).toInt()), RectF(outer.left, y0, outer.right, y1), paint)
        val topEnd = outer.top + top - cut * high
        slice(cut, m.t, outer.top, topEnd)
        if (!bands) slice(m.t, m.b, topEnd, outer.bottom - bottom)
        if (!bands) slice(m.b, 1f, outer.bottom - bottom, outer.bottom)
    }
}

