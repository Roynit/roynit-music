package org.roynit.music

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.drawable.Drawable
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.ReplacementSpan

/** Accounts with the verified badge next to their name, by account id (the same list as the PC app). */
object Verified {
    private val ids = setOf("9aca9c93-df43-4f74-b0b9-93e864af78c6")
    fun has(id: String?) = id != null && id in ids

    /** [name], followed by the blue badge when [id] is verified. [sp] is the text size the name is shown at. */
    fun named(c: Context, id: String?, name: String, sp: Float): CharSequence {
        if (!has(id)) return name
        val badge = c.getDrawable(R.drawable.ic_verified)?.mutate() ?: return name
        return SpannableStringBuilder("$name ​").apply { setSpan(Badge(badge, sp * c.resources.displayMetrics.scaledDensity), length - 1, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE) }
    }

    /** A square badge as tall as the text, drawn in the middle of the line. */
    private class Badge(private val icon: Drawable, private val size: Float) : ReplacementSpan() {
        // The picture has a margin for the glow around the badge (32 units wide, badge 24), so it is drawn bigger than the room it takes.
        private val badge get() = size * 0.95f
        private val side get() = (badge * 32f / 24f).toInt()
        override fun getSize(paint: Paint, text: CharSequence?, start: Int, end: Int, fm: Paint.FontMetricsInt?) = (badge + size * 0.12f).toInt()
        override fun draw(canvas: Canvas, text: CharSequence?, start: Int, end: Int, x: Float, top: Int, y: Int, bottom: Int, paint: Paint) {
            val mid = (top + bottom) / 2f
            icon.setBounds(0, 0, side, side)
            canvas.save()
            canvas.translate(x + size * 0.12f - (side - badge) / 2f, mid - side / 2f)
            icon.draw(canvas)
            canvas.restore()
        }
    }
}
