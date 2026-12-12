package org.roynit.music

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import org.json.JSONObject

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

    /** The room the art takes round the content, in px, for a frame [outer] px wide: left, top, right, bottom. */
    fun margins(ctx: Context, id: String, outer: Int): IntArray? {
        val m = meta(ctx, id) ?: return null
        val high = outer / m.aspect
        return intArrayOf((m.l * outer).toInt(), (m.t * high).toInt(), ((1 - m.r) * outer).toInt(), ((1 - m.b) * high).toInt())
    }

    private fun bitmap(ctx: Context, id: String): Bitmap? {
        shown?.let { if (it.first == id) return it.second }
        return runCatching { ctx.assets.open("frames/$id.webp").use { BitmapFactory.decodeStream(it) } }.getOrNull()?.also { shown = id to it }
    }

    /** Fills [outer] with the frame: the top and the bottom of the art keep their proportions, the sides stretch between them. */
    fun draw(ctx: Context, canvas: Canvas, id: String, outer: RectF) {
        val m = meta(ctx, id) ?: return
        val bmp = bitmap(ctx, id) ?: return
        val high = outer.width() / m.aspect
        val top = m.t * high
        val bottom = (1 - m.b) * high
        val h = bmp.height
        fun slice(from: Float, to: Float, y0: Float, y1: Float) =
            canvas.drawBitmap(bmp, Rect(0, (from * h).toInt(), bmp.width, (to * h).toInt()), RectF(outer.left, y0, outer.right, y1), paint)
        slice(0f, m.t, outer.top, outer.top + top)
        slice(m.t, m.b, outer.top + top, outer.bottom - bottom)
        slice(m.b, 1f, outer.bottom - bottom, outer.bottom)
    }
}
