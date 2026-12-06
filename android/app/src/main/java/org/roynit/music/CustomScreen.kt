package org.roynit.music

import android.app.Activity
import android.app.Dialog
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.Window
import android.widget.GridLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Switch

/** Settings → Custom: every skin as a small preview to tap, and the moving background switch. */
object CustomScreen {
    const val PICK_LYRIC_PICTURE = 31

    fun show(activity: Activity) {
        val dialog = Dialog(activity, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val c = activity
        val column = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(c.dp(16), c.dp(40), c.dp(16), c.dp(32))
        }
        column.addView(LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(c.icon(R.drawable.ic_arrow_back, Ui.TEXT, 44, 10).apply { setOnClickListener { dialog.dismiss() } })
            addView(c.label(24f, Ui.TEXT, bold = true).apply { text = "Custom"; setPadding(c.dp(8), 0, 0, 0) })
        })
        column.addView(c.label(14f, Ui.MUTED, lines = 3).apply {
            text = "Change how Roy Music looks. Only the colours change; everything stays where it is."
            setPadding(c.dp(4), c.dp(8), c.dp(4), c.dp(12))
        })
        val effects = Switch(c).apply {
            text = "Moving background"
            textSize = 16f
            setTextColor(Ui.TEXT)
            isChecked = Skins.effects
            setPadding(c.dp(4), c.dp(8), c.dp(4), c.dp(8))
        }
        fun pick(id: String) {
            if (id == Skins.current.id && effects.isChecked == Skins.effects) return
            Skins.choose(c, id, effects.isChecked)
            dialog.dismiss()
            // Every screen is built again in the new colours.
            c.recreate()
        }
        effects.setOnCheckedChangeListener { _, _ -> pick(Skins.current.id) }
        for ((title, pop) in listOf("Classic" to false, "Pop" to true)) {
            column.addView(c.label(18f, Ui.TEXT, bold = true).apply { text = title; setPadding(c.dp(4), c.dp(14), 0, c.dp(8)) })
            val grid = GridLayout(c).apply { columnCount = 3 }
            val side = (c.resources.displayMetrics.widthPixels - c.dp(32) - c.dp(24)) / 3
            for (skin in Skins.all.filter { it.pop == pop }) {
                grid.addView(Tile(c, skin, skin.id == Skins.current.id).apply { setOnClickListener { pick(skin.id) } },
                    GridLayout.LayoutParams().apply { width = side; height = (side * 0.95f).toInt(); setMargins(c.dp(4), c.dp(4), c.dp(4), c.dp(4)) })
            }
            column.addView(grid)
        }
        column.addView(effects, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(16) })
        // The picture behind the lyrics when the look is "Your picture" (chosen, with the words' place, on the PC app).
        column.addView(c.label(18f, Ui.TEXT, bold = true).apply { text = "Lyrics picture"; setPadding(c.dp(4), c.dp(18), 0, c.dp(4)) })
        val has = LyricLook.pictureFile(c).length() > 0
        column.addView(c.label(14f, Ui.MUTED, lines = 3).apply {
            text = "Shown behind the lyrics when your lyrics background is \"Your picture\". The words go where you put them on the PC app."
            setPadding(c.dp(4), 0, c.dp(4), c.dp(8))
        })
        column.addView(c.label(15f, Ui.TEXT, bold = true).apply {
            text = if (has) "Change picture" else "Choose picture"
            gravity = Gravity.CENTER
            setPadding(c.dp(18), c.dp(10), c.dp(18), c.dp(10))
            background = roundRect(Skins.overlay(0x22), c.dp(20))
            setOnClickListener {
                dialog.dismiss()
                @Suppress("DEPRECATION")
                activity.startActivityForResult(android.content.Intent(android.content.Intent.ACTION_GET_CONTENT).setType("image/*"), PICK_LYRIC_PICTURE)
            }
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        val scroll = ScrollView(c).apply {
            setBackgroundColor(Skins.current.panel)
            addView(column)
        }
        dialog.setContentView(scroll)
        dialog.show()
    }

    /** One skin as a tiny screen: its background, a card, a bar and an accent dot, with the name underneath. */
    private class Tile(context: Context, private val skin: Skins.Skin, private val chosen: Boolean) : View(context) {
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        private val d = context.resources.displayMetrics.density

        init {
            contentDescription = skin.name
            background = pressable()
        }

        override fun onDraw(c: Canvas) {
            val w = width.toFloat()
            val cardH = height - 24 * d
            val card = RectF(2 * d, 2 * d, w - 2 * d, cardH)
            paint.style = Paint.Style.FILL
            paint.color = skin.chrome
            c.drawRoundRect(card, 14 * d, 14 * d, paint)
            paint.color = skin.panel
            c.drawRoundRect(RectF(card.left + 9 * d, card.top + 9 * d, card.right - 9 * d, card.bottom - 9 * d), 9 * d, 9 * d, paint)
            paint.color = (skin.text and 0xFFFFFF) or (0x33 shl 24)
            c.drawRoundRect(RectF(card.left + 16 * d, card.bottom - 26 * d, card.left + w * 0.55f, card.bottom - 16 * d), 5 * d, 5 * d, paint)
            paint.color = skin.accent
            c.drawCircle(card.right - 22 * d, card.top + 22 * d, 8 * d, paint)
            if (skin.effect != Skins.Effect.NONE) {
                paint.color = (skin.text and 0xFFFFFF) or (0x88 shl 24)
                for (i in 0 until 5) c.drawCircle(card.left + (18 + (i * 37 % 50)) * d, card.top + (18 + (i * 23 % 26)) * d, 1.4f * d, paint)
            }
            paint.style = Paint.Style.STROKE
            paint.strokeWidth = (if (chosen) 2.5f else 1f) * d
            paint.color = if (chosen) Ui.TEXT else Skins.overlay(0x30)
            c.drawRoundRect(card, 14 * d, 14 * d, paint)
            paint.style = Paint.Style.FILL
            paint.color = if (chosen) Ui.TEXT else Ui.MUTED
            paint.textSize = 12.5f * d
            paint.textAlign = Paint.Align.CENTER
            c.drawText(skin.name, w / 2, height - 6 * d, paint)
        }
    }
}
