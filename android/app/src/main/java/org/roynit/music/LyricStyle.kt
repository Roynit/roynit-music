package org.roynit.music

import android.animation.TimeAnimator
import android.app.Activity
import android.app.Dialog
import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Rect
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.Window
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.Toast
import org.json.JSONObject

/**
 * The Lyrics style sheet, like the PC app's: how the words appear and what is behind them, for one song or every song.
 * A look that is not bought yet shows its price and can be bought right here.
 */
object LyricStyle {
    const val PICK_PICTURE = 31
    private const val WRAP = ViewGroup.LayoutParams.WRAP_CONTENT
    private const val FULL = ViewGroup.LayoutParams.MATCH_PARENT

    /** [changed] runs after every new choice, [place] while the words are moved on the picture, [closed] at the end. */
    fun show(activity: Activity, song: Song?, changed: () -> Unit = {}, place: (Float, Float) -> Unit = { _, _ -> }, closed: () -> Unit = {}) {
        val c = activity
        val dialog = Dialog(c)
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE)
        var one = song
        val refresh = ArrayList<() -> Unit>()
        fun redraw() = refresh.forEach { it() }
        // The app's own notice is drawn under this sheet, so a system one is used.
        fun tell(text: String) = Toast.makeText(c, text, Toast.LENGTH_LONG).show()
        fun done(saved: Boolean) { if (saved) { redraw(); changed() } }
        fun pill(text: String, run: () -> Unit) = c.label(14f, Ui.TEXT, bold = true).apply {
            this.text = text
            gravity = Gravity.CENTER
            background = roundRect(Skins.overlay(0x22), c.dp(20))
            setPadding(c.dp(16), c.dp(11), c.dp(16), c.dp(11))
            setOnClickListener { run() }
        }
        fun pickPicture() {
            dialog.dismiss()
            @Suppress("DEPRECATION")
            c.startActivityForResult(Intent(Intent.ACTION_GET_CONTENT).setType("image/*"), PICK_PICTURE)
        }

        val column = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; setPadding(0, 0, 0, c.dp(20)) }
        column.addView(c.label(20f, Ui.TEXT, bold = true).apply { text = tr("Lyrics style"); setPadding(c.dp(20), c.dp(4), c.dp(20), c.dp(10)) })
        if (song != null) {
            val scopes = LinearLayout(c).apply { setPadding(c.dp(20), 0, c.dp(20), 0) }
            for ((label, scope) in listOf(tr("This song") to song, tr("Every song") to null)) {
                val chip = pill(label) { one = scope; redraw() }
                refresh += {
                    val on = one == scope
                    chip.background = roundRect(if (on) Ui.TEXT else Skins.overlay(0x22), c.dp(20))
                    chip.setTextColor(if (on) Ui.CHROME else Ui.TEXT)
                }
                scopes.addView(chip, LinearLayout.LayoutParams(WRAP, WRAP).apply { marginEnd = c.dp(8) })
            }
            column.addView(scopes)
            val usual = pill(tr("Use the usual look")) { done(LyricLook.forget(c, song)) }
            val note = c.label(13f, Ui.MUTED, lines = 2).apply { setPadding(c.dp(20), c.dp(8), c.dp(20), 0) }
            refresh += {
                val own = LyricLook.hasOwn(c, song)
                usual.visibility = if (own && one != null) View.VISIBLE else View.GONE
                note.text = when {
                    one != null -> tr("Only for {}", song.title)
                    own -> tr("{} keeps its own look", song.title)
                    else -> tr("For every song without a look of its own")
                }
            }
            column.addView(note)
            column.addView(usual, LinearLayout.LayoutParams(WRAP, WRAP).apply { setMargins(c.dp(20), c.dp(10), 0, 0) })
        }

        fun tap(item: Shop.Item, variant: Shop.Variant) {
            val key = item.id + ":" + variant.id
            val use = { done(LyricLook.choose(c, one, item.kind, key)) }
            when {
                item.id == "lbg_picture" && LyricLook.pictureFile(c).length() == 0L -> { use(); pickPicture() }
                LyricLook.owns(c, key) -> use()
                !Account.signedIn -> tell(tr("Sign in to your Roy account to buy this look."))
                Shop.orbs < item.price -> tell(if (item.kind == LyricLook.BG) tr("Costs {} Orbs. You have {}.", item.price, Shop.orbs) else tr("{} costs {} Orbs. You have {}.", item.name, item.price, Shop.orbs))
                else -> confirmPurchase(c, item, variant, Shop.orbs) {
                    Thread {
                        val reply = Account.call("POST", "/shop/buy", JSONObject().put("item", item.id).put("variant", variant.id))
                        c.runOnUiThread {
                            if (reply.has("error")) tell(reply.optString("error")) else { Shop.apply(reply); LyricLook.take(c, reply); use() }
                        }
                    }.start()
                }
            }
        }

        for ((kind, title, hint) in listOf(
            Triple(LyricLook.FX, tr("Effect"), tr("How the words appear")),
            Triple(LyricLook.BG, tr("Background"), tr("Moving pictures turn the phone sideways")),
        )) {
            column.addView(c.label(16f, Ui.TEXT, bold = true).apply { text = title; setPadding(c.dp(20), c.dp(18), c.dp(20), 0) })
            column.addView(c.label(13f, Ui.MUTED).apply { text = hint; setPadding(c.dp(20), c.dp(2), c.dp(20), c.dp(8)) })
            val row = LinearLayout(c).apply { setPadding(c.dp(16), 0, c.dp(16), 0) }
            val scroll = HorizontalScrollView(c).apply { isHorizontalScrollBarEnabled = false; addView(row) }
            for (item in LyricLook.items(c, kind)) for (variant in item.variants) {
                val key = item.id + ":" + variant.id
                val name = if (item.variants.size > 1) "${item.name} · ${variant.label}" else item.name
                val box = FrameLayout(c).apply {
                    background = roundRect(0xFF17171C.toInt(), c.dp(12))
                    clipRounded(c.dp(12))
                    addView(preview(c, item, variant, 132, 88), FrameLayout.LayoutParams(FULL, FULL))
                }
                val state = c.label(12f, Ui.MUTED)
                val tile = LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    setPadding(c.dp(4), 0, c.dp(4), 0)
                    addView(box, LinearLayout.LayoutParams(c.dp(132), c.dp(88)))
                    if (kind != LyricLook.BG) {
                        addView(c.label(13f, Ui.TEXT, bold = true).apply { text = name; setPadding(c.dp(2), c.dp(6), 0, 0) }, LinearLayout.LayoutParams(c.dp(132), WRAP))
                    }
                    addView(state.apply { setPadding(c.dp(2), if (kind == LyricLook.BG) c.dp(4) else 0, 0, 0) })
                    setOnClickListener { tap(item, variant) }
                }
                refresh += {
                    val on = LyricLook.pick(c, one, kind) == key
                    box.foreground = if (on) GradientDrawable().apply { cornerRadius = c.dp(12).toFloat(); setStroke(c.dp(3), Ui.GREEN) } else null
                    state.text = when {
                        !LyricLook.owns(c, key) -> "◆ ${item.price}"
                        on -> tr("In use")
                        item.tier == "free" -> tr("Free")
                        else -> tr("Yours")
                    }
                    state.setTextColor(if (state.text == tr("In use")) Ui.GREEN else Ui.MUTED)
                    tile.contentDescription = "$name, ${state.text}"
                }
                row.addView(tile)
                if (LyricLook.pick(c, one, kind) == key) scroll.post { scroll.scrollTo((tile.left - c.dp(40)).coerceAtLeast(0), 0) }
            }
            column.addView(scroll)
            if (kind == LyricLook.FX) {
                column.addView(c.label(13f, Ui.MUTED).apply { text = tr("Long lines"); setPadding(c.dp(20), c.dp(12), c.dp(20), c.dp(4)) })
                val choices = LinearLayout(c).apply { setPadding(c.dp(20), 0, c.dp(20), 0) }
                for ((value, label) in listOf(false to "One phrase", true to "New line")) {
                    val chip = pill(tr(label)) { done(LyricLook.wrap(c, value)) }
                    refresh += {
                        chip.isSelected = LyricLook.wrap(c) == value
                        chip.setTextColor(if (chip.isSelected) Ui.GREEN else Ui.TEXT)
                        chip.contentDescription = tr("Long lines") + ": " + tr(label)
                    }
                    choices.addView(chip, LinearLayout.LayoutParams(-2, -2).apply { marginEnd = c.dp(8) })
                }
                column.addView(choices)
            }
        }

        // "Your picture": another picture, and where the words go on it (an upright phone keeps them in the middle across).
        val picture = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; setPadding(c.dp(20), c.dp(16), c.dp(20), 0) }
        picture.addView(pill(tr("Change picture")) { pickPicture() }, LinearLayout.LayoutParams(WRAP, WRAP))
        val sliders = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL }
        fun slider(label: String) = SeekBar(c).apply {
            max = 100
            progressTintList = ColorStateList.valueOf(Ui.GREEN)
            thumbTintList = ColorStateList.valueOf(Ui.GREEN)
            contentDescription = label
            sliders.addView(c.label(14f, Ui.TEXT).apply { text = label; setPadding(0, c.dp(12), 0, 0) })
            sliders.addView(this, LinearLayout.LayoutParams(FULL, c.dp(44)))
        }
        val height = slider(tr("Height of the words"))
        val size = slider(tr("Size of the words"))
        val moved = object : SeekBar.OnSeekBarChangeListener {
            fun now() = (0.1f + height.progress * 0.008f) to (0.6f + size.progress * 0.01f)
            override fun onProgressChanged(bar: SeekBar, value: Int, byUser: Boolean) { if (byUser) now().let { place(it.first, it.second) } }
            // The sheet goes faint while dragging, so the words are seen moving behind it.
            override fun onStartTrackingTouch(bar: SeekBar) { dialog.window?.decorView?.alpha = 0.3f }
            override fun onStopTrackingTouch(bar: SeekBar) { dialog.window?.decorView?.alpha = 1f; now().let { done(LyricLook.place(c, one, it.first, it.second)) } }
        }
        height.setOnSeekBarChangeListener(moved)
        size.setOnSeekBarChangeListener(moved)
        picture.addView(sliders)
        column.addView(picture)
        refresh += {
            picture.visibility = if (LyricLook.pick(c, one, LyricLook.BG).startsWith("lbg_picture:") && LyricLook.pictureFile(c).length() > 0) View.VISIBLE else View.GONE
            // Classic is a list that scrolls, so there is nothing to place.
            sliders.visibility = if (LyricLook.effect(c, one) != null) View.VISIBLE else View.GONE
            val (y, s) = LyricLook.spot(c, one)
            height.progress = ((y - 0.1f) / 0.008f + 0.5f).toInt()
            size.progress = ((s - 0.6f) / 0.01f + 0.5f).toInt()
        }
        redraw()
        LyricLook.sync(c) { if (dialog.isShowing) { redraw(); changed() } }

        dialog.setContentView(LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            background = GradientDrawable().apply {
                setColor(Skins.shade(0x28))
                cornerRadii = floatArrayOf(c.dp(16).toFloat(), c.dp(16).toFloat(), c.dp(16).toFloat(), c.dp(16).toFloat(), 0f, 0f, 0f, 0f)
            }
            setPadding(0, c.dp(8), 0, 0)
            addView(View(c).apply { background = roundRect(Skins.overlay(0x55), c.dp(2)) }, LinearLayout.LayoutParams(c.dp(36), c.dp(4)).apply { gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = c.dp(10) })
            addView(ScrollView(c).apply { isVerticalScrollBarEnabled = false; addView(column) }, LinearLayout.LayoutParams(FULL, WRAP))
        })
        dialog.setOnDismissListener { closed() }
        dialog.window?.apply {
            setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
            setGravity(Gravity.BOTTOM)
            setLayout(FULL, WRAP)
            setWindowAnimations(android.R.style.Animation_InputMethod)
            // Light, so the new look is seen behind the sheet.
            setDimAmount(0.2f)
        }
        dialog.show()
    }

    /** The chosen picture identifies a background visually. Its name is still available to TalkBack. */
    internal fun confirmPurchase(c: Activity, item: Shop.Item, variant: Shop.Variant, orbs: Int, run: () -> Unit) {
        if (item.kind != LyricLook.BG) {
            c.ask(tr("Buy {}?", item.name), tr("{} for {} Orbs. You have {}.", variant.label, item.price, orbs), ok = tr("Buy"), run = run)
            return
        }
        val art = FrameLayout(c).apply {
            background = roundRect(0xFF17171C.toInt(), c.dp(12))
            clipRounded(c.dp(12))
            addView(preview(c, item, variant, 240, 120), FrameLayout.LayoutParams(FULL, c.dp(120)))
        }
        c.ask(tr("Buy this background?"), tr("Costs {} Orbs. You have {}.", item.price, orbs), content = art, ok = tr("Buy"), run = run)
    }

    /** A small moving example of a look, [w]×[h] dp: drawn larger and scaled down, so it looks like the real page. */
    fun preview(c: Context, item: Shop.Item, variant: Shop.Variant, w: Int, h: Int): View {
        fun picture(load: (ImageView) -> Unit) = ImageView(c).apply {
            scaleType = ImageView.ScaleType.FIT_CENTER
            contentDescription = item.name
            load(this)
        }
        fun words(text: String, color: Int) = c.label(15f, color, bold = true, lines = 2).apply { this.text = text; gravity = Gravity.CENTER }
        fun scaled(view: View, k: Float) = FrameLayout(c).apply {
            view.pivotX = 0f
            view.pivotY = 0f
            view.scaleX = 1 / k
            view.scaleY = 1 / k
            addView(view, FrameLayout.LayoutParams((c.dp(w) * k).toInt(), (c.dp(h) * k).toInt()))
        }
        return when {
            item.id == "lfx_classic" -> words(tr("Every word\nyou sing"), Color.WHITE)
            item.kind == LyricLook.FX -> scaled(LyricStage(c).apply { look(item.anim, variant.color); loop(this, item.anim == LyricStage.FROST_ID) }, 1.4f)
            item.id == "lbg_picture" -> LyricLook.pictureFile(c).takeIf { it.length() > 0 }?.let { file -> picture { it.setImageBitmap(LyricLook.decode(file, c.dp(h))) } } ?: words(tr("Choose a picture"), 0xFFB3B3B3.toInt())
            item.id.startsWith("lbg_vid_") -> picture { LyricLook.poster(it, item.id) }
            else -> View(c).apply { setBackgroundColor(0xFF3A3A44.toInt()) }
        }
    }

    /** Sings one short line over and over while the view is on screen. */
    private fun loop(stage: LyricStage, frost: Boolean) {
        val sample = if (frost) listOf("Chuông", "rơi", "qua", "tuyết") else listOf("Every", "word", "you", "sing")
        val line = sample.mapIndexed { i, word -> LyricStage.Word(0.3 + i * 0.45, word) }
        val seen = Rect()
        val clock = TimeAnimator().apply {
            setTimeListener { _, total, _ -> if (stage.getGlobalVisibleRect(seen)) stage.show(line, 3.2, total % 3800 / 1000.0) }
        }
        stage.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: View) = clock.start()
            override fun onViewDetachedFromWindow(v: View) = clock.cancel()
        })
    }
}
