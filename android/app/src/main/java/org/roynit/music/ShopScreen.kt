package org.roynit.music

import android.app.Activity
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import org.json.JSONObject
import java.util.Locale

/** The coin the shop is paid in, painted like the desktop one. */
class OrbView(context: Context) : View(context) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)

    override fun onDraw(canvas: Canvas) {
        val r = minOf(width, height) / 2f - 0.5f
        val x = width / 2f
        val y = height / 2f
        canvas.drawCircle(x, y, r, p.apply { style = Paint.Style.FILL; color = 0xFFFFB13B.toInt() })
        canvas.drawCircle(x - r * 0.18f, y - r * 0.2f, r * 0.62f, p.apply { color = 0xFFFFD67E.toInt() })
        canvas.drawCircle(x, y, r, p.apply { style = Paint.Style.STROKE; strokeWidth = resources.displayMetrics.density; color = 0xFFC47A14.toInt() })
        canvas.drawCircle(x - r * 0.38f, y - r * 0.4f, r * 0.17f, p.apply { style = Paint.Style.FILL; color = 0xD2FFFFFF.toInt() })
    }
}

/** A circle that fills clockwise from the top as the quest progresses; a check mark once it is done. */
class QuestRing(context: Context, private val fraction: Float, private val done: Boolean, private val color: Int) : View(context) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND }
    private val box = RectF()

    override fun onDraw(canvas: Canvas) {
        val d = resources.displayMetrics.density
        val stroke = 5 * d
        val r = minOf(width, height) / 2f - stroke / 2
        box.set(width / 2f - r, height / 2f - r, width / 2f + r, height / 2f + r)
        p.strokeWidth = stroke
        p.color = Skins.overlay(22)
        canvas.drawOval(box, p)
        p.color = color
        if (fraction > 0f) canvas.drawArc(box, -90f, minOf(fraction, 0.9999f) * 360f, false, p)
        val x = width / 2f
        val y = height / 2f
        if (done) {
            p.strokeWidth = 2.8f * d
            canvas.drawPath(android.graphics.Path().apply { moveTo(x - 6 * d, y); lineTo(x - 1.5f * d, y + 5 * d); lineTo(x + 6.5f * d, y - 5 * d) }, p)
        } else {
            p.style = Paint.Style.FILL
            p.textAlign = Paint.Align.CENTER
            p.textSize = 12 * resources.displayMetrics.scaledDensity
            p.color = Ui.MUTED
            canvas.drawText("${(fraction * 100).toInt()}%", x, y + p.textSize * 0.35f, p)
            p.style = Paint.Style.STROKE
        }
    }
}

/**
 * The Orbs shop and the daily quests. Quests are counted by the server from what you listen to; the shop sells
 * avatar decorations, nameplates, profile frames, profile effects and lyric looks, each in a few colours.
 */
class ShopScreen(private val c: Context, private val onChange: () -> Unit, private val back: () -> Unit, private val openProfile: () -> Unit) {
    private var tab = "quests"
    private var quests: JSONObject? = null
    private var loading = false
    private val chosen = HashMap<String, Int>() // item id -> variant index
    private var nameShop: NameStyle.Shop? = null // art borders are sold by the Dang Worker

    private val tabs = listOf("quests" to tr("Quests"), "decoration" to tr("Avatar"), "nameplate" to tr("Nameplates"), "frame" to tr("Frames"), "namestyle" to tr("Name style"), "effect" to tr("Effects"), LyricLook.FX to tr("Lyric effects"), LyricLook.BG to tr("Lyric backgrounds"))

    private enum class Kind { Primary, Quiet, Off }

    /** The server sends quest titles in English; only their numbers vary. */
    private fun questTitle(title: String) = Regex("\\d+").let { n -> tr(n.replace(title, "{}"), *n.findAll(title).map { it.value }.toList().toTypedArray()) }

    private fun grouped(n: Int) = String.format(Locale.US, "%,d", n)

    fun load() {
        if (loading) return
        loading = true
        Thread {
            val shop = Account.call("GET", "/shop")
            val daily = Account.call("GET", "/quests")
            val names = NameStyle.loadShop()
            (c as Activity).runOnUiThread {
                loading = false
                nameShop = names ?: nameShop
                if (!shop.has("error")) { Shop.apply(shop); LyricLook.take(c, shop) }
                quests = daily.takeIf { !it.has("error") }
                onChange()
            }
        }.start()
    }

    private fun act(path: String, body: JSONObject, done: (JSONObject) -> Unit = {}) {
        Thread {
            val reply = Account.call("POST", path, body)
            (c as Activity).runOnUiThread {
                if (reply.has("error")) c.say(reply.optString("error")) else { done(reply); onChange() }
            }
        }.start()
    }

    private fun orb(sizeDp: Int) = OrbView(c).apply { layoutParams = LinearLayout.LayoutParams(c.dp(sizeDp), c.dp(sizeDp)) }

    /** The amount of Orbs with the coin in front of it, in a soft chip. */
    private fun chip(text: String, sp: Float, orbDp: Int, fill: Int, heightDp: Int) = LinearLayout(c).apply {
        gravity = Gravity.CENTER_VERTICAL
        background = roundRect(fill, c.dp(heightDp / 2))
        minimumHeight = c.dp(heightDp)
        setPadding(c.dp(10), 0, c.dp(14), 0)
        addView(orb(orbDp))
        addView(c.label(sp, Ui.TEXT, bold = true).apply { this.text = text; setPadding(c.dp(8), 0, 0, 0) })
    }

    /** A pill button of the shop's own: filled, soft, or inert. At least 44 dp tall. */
    private fun pill(text: String, kind: Kind, withOrb: Boolean = false, run: () -> Unit = {}) = LinearLayout(c).apply {
        gravity = Gravity.CENTER
        val ink = when (kind) { Kind.Primary -> Ui.CHROME; Kind.Quiet -> Ui.TEXT; Kind.Off -> Ui.MUTED }
        background = roundRect(when (kind) { Kind.Primary -> Ui.TEXT; Kind.Quiet -> Skins.overlay(36); Kind.Off -> Skins.overlay(20) }, c.dp(22))
        minimumHeight = c.dp(44)
        setPadding(c.dp(12), c.dp(6), c.dp(12), c.dp(6))
        if (withOrb) addView(orb(18).also { (it.layoutParams as LinearLayout.LayoutParams).marginEnd = c.dp(8) })
        addView(c.label(14f, ink, bold = true, lines = 2).apply { this.text = text; gravity = Gravity.CENTER })
        if (kind != Kind.Off) { foreground = pressable(); setOnClickListener { run() } }
    }

    private val matchWrap get() = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)

    fun draw(body: LinearLayout) {
        val top = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(c.icon(R.drawable.ic_down, Ui.TEXT, 44, 11).apply { rotation = 90f; setOnClickListener { back() } })
            addView(LinearLayout(c).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(c.dp(6), 0, c.dp(8), 0)
                addView(c.label(28f, Ui.TEXT, bold = true).apply { text = tr("Shop") })
            }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(chip(grouped(Shop.orbs), 17f, 20, Skins.overlay(36), 40))
        }
        body.addView(top, matchWrap)
        val chips = LinearLayout(c).apply {
            tabs.forEach { (key, label) ->
                addView(c.label(14f, if (tab == key) Ui.CHROME else Ui.MUTED, bold = true).apply {
                    text = label
                    gravity = Gravity.CENTER
                    minimumHeight = c.dp(44)
                    background = roundRect(if (tab == key) Ui.TEXT else Skins.overlay(26), c.dp(22))
                    setPadding(c.dp(18), 0, c.dp(18), 0)
                    setOnClickListener { tab = key; onChange() }
                }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, c.dp(44)).apply { marginEnd = c.dp(8) })
            }
        }
        body.addView(HorizontalScrollView(c).apply {
            isHorizontalScrollBarEnabled = false
            addView(chips)
            // The page is built again on every tap: keep the open tab in view.
            post { chips.getChildAt(tabs.indexOfFirst { it.first == tab })?.let { scrollTo(it.left - (width - it.width) / 2, 0) } }
        }, matchWrap.apply { topMargin = c.dp(12); bottomMargin = c.dp(6) })
        when (tab) { "quests" -> drawQuests(body); "namestyle" -> drawNames(body); else -> drawItems(body, tab) }
        body.addView(View(c), LinearLayout.LayoutParams(1, c.dp(40)))
    }

    private fun drawQuests(body: LinearLayout) {
        val q = quests
        if (q == null) {
            body.addView(c.label(14f, Ui.MUTED).apply { text = if (loading) tr("Loading your quests…") else tr("Could not load your quests. Pull back and try again."); setPadding(0, c.dp(20), 0, 0) })
            return
        }
        val list = q.optJSONArray("quests") ?: return
        val all = (0 until list.length()).map { list.getJSONObject(it) }
        val daily = all.filter { it.optString("tier") != "weekly" }
        val weekly = all.filter { it.optString("tier") == "weekly" }
        val day = q.optLong("resets_in")
        val week = q.optLong("week_resets_in")
        section(body, tr("Daily quests"), tr("New quests in {}h {}m", day / 3600, day / 60 % 60), daily, 12)
        if (weekly.isNotEmpty()) section(body, tr("Weekly quests"), tr("New quests in {}d {}h", week / 86400, week / 3600 % 24), weekly, 26)
    }

    private fun section(body: LinearLayout, title: String, resets: String, quests: List<JSONObject>, gap: Int) {
        val claimed = quests.count { it.optBoolean("claimed") }
        body.addView(LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, c.dp(gap), 0, 0)
            addView(c.label(20f, Ui.TEXT, bold = true).apply { text = title }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(c.label(12f, Ui.MUTED).apply { text = resets })
        }, matchWrap)
        body.addView(c.label(12f, Ui.MUTED, lines = 2).apply {
            text = tr("{} of {} claimed. Listen with Roy Music to make progress.", claimed, quests.size)
            ellipsize = null
            setPadding(0, c.dp(4), 0, c.dp(4))
        })
        quests.forEach { questCard(body, it) }
    }

    private fun questCard(body: LinearLayout, quest: JSONObject) {
        val tier = quest.optString("tier")
        val accent = when (tier) { "easy" -> Ui.GREEN; "medium" -> 0xFFFFB84D.toInt(); "weekly" -> 0xFFA78BFA.toInt(); else -> 0xFFFF6B6B.toInt() }
        val progress = quest.optInt("progress")
        val target = quest.optInt("target").coerceAtLeast(1)
        val reward = quest.optInt("orbs")
        val done = quest.optBoolean("done")
        val claimed = quest.optBoolean("claimed")
        val fraction = (progress.toFloat() / target).coerceIn(0f, 1f)
        val color = if (claimed) Ui.MUTED else accent
        val bar = LinearLayout(c).apply {
            background = roundRect(Skins.overlay(36), c.dp(3))
            if (fraction > 0f) addView(View(c).apply { background = roundRect(color, c.dp(3)) }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, fraction))
            addView(View(c), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f - fraction))
        }
        val card = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            background = roundRect(Skins.overlay(if (claimed) 14 else 24), c.dp(16)).also { if (done && !claimed) it.setStroke(c.dp(1), (accent and 0xFFFFFF) or 0xB3000000.toInt()) }
            setPadding(c.dp(14), c.dp(14), c.dp(14), c.dp(14))
            addView(LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                addView(QuestRing(c, fraction, done, color), LinearLayout.LayoutParams(c.dp(48), c.dp(48)))
                addView(LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(c.label(16f, if (claimed) Ui.MUTED else Ui.TEXT, bold = true, lines = 2).apply { text = questTitle(quest.optString("title")) })
                    addView(LinearLayout(c).apply {
                        gravity = Gravity.CENTER_VERTICAL
                        addView(c.label(12f, color, bold = true).apply { text = tr(tier).uppercase() })
                        addView(c.label(12f, Ui.MUTED).apply { text = "$progress / $target"; setPadding(c.dp(8), 0, 0, 0) })
                    }, matchWrap.apply { topMargin = c.dp(4) })
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = c.dp(12); marginEnd = c.dp(8) })
                addView(LinearLayout(c).apply {
                    gravity = Gravity.CENTER_VERTICAL
                    addView(orb(16).also { (it.layoutParams as LinearLayout.LayoutParams).marginEnd = c.dp(5) })
                    addView(c.label(15f, Ui.TEXT, bold = true).apply { text = "+$reward" })
                })
            }, matchWrap)
            addView(bar, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, c.dp(5)).apply { topMargin = c.dp(12) })
            addView(
                when {
                    claimed -> pill(tr("Claimed"), Kind.Off)
                    done -> pill(tr("Claim"), Kind.Primary) { act("/quests/claim", JSONObject().put("id", quest.optString("id"))) { r -> quests = r; Shop.orbs = r.optInt("orbs", Shop.orbs); c.say(tr("Orbs added")) } }
                    else -> pill(tr("Keep listening"), Kind.Off)
                },
                matchWrap.apply { topMargin = c.dp(12) },
            )
        }
        body.addView(card, matchWrap.apply { topMargin = c.dp(10) })
    }

    /** A small picture of an art border round a profile page, drawn the way the profile draws it. */
    private fun artPreview(id: String, widthDp: Int, heightDp: Int) = object : View(c) {
        override fun onDraw(canvas: Canvas) {
            val p = Frames.profileInsets(width)
            val card = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Ui.BG }
            canvas.drawRoundRect(RectF(p[0].toFloat(), p[1].toFloat(), (width - p[2]).toFloat(), (height - p[3]).toFloat()), c.dp(6).toFloat(), c.dp(6).toFloat(), card)
            Frames.drawProfile(context, canvas, id, width, height)
        }
    }.apply { layoutParams = FrameLayout.LayoutParams(c.dp(widthDp), c.dp(heightDp), Gravity.CENTER) }

    private fun wearArt(id: String) = saveLook((NameStyle.lookOf(Account.profile.optString("id")) ?: NameStyle.Look()).copy(frame = id))

    private fun saveLook(look: NameStyle.Look) {
        val myId = Account.profile.optString("id")
        Thread {
            val ok = NameStyle.save(look)
            (c as Activity).runOnUiThread { if (ok) { NameStyle.remember(myId, look); onChange() } else c.say(tr("Could not save the name style.")) }
        }.start()
    }

    /** One font, effect or the free colour of Name style, shown on my own name. */
    private fun nameCard(kind: String, key: String, label: String, look: NameStyle.Look): View {
        val shop = nameShop
        val k = "$kind:$key"
        val price = shop?.prices?.get(k) ?: 0
        val owns = shop != null && (shop.admin || price == 0 || k in shop.owned)
        val wearing = when (kind) { "font" -> look.font == key; "effect" -> look.effect == key; else -> false }
        val orbs = shop?.orbs ?: Shop.orbs
        fun buy() = (c as Activity).ask(tr("Buy {}?", label), tr("{} for {} Orbs. You have {}.", label, price, orbs), ok = tr("Buy")) {
            Thread {
                val code = NameStyle.buy(kind, key)
                (c as Activity).runOnUiThread {
                    if (code == 200) { c.say(tr("{} is yours", label)); load() } else c.say(if (code == 402) tr("Not enough Orbs.") else tr("Could not buy it."))
                }
            }.start()
        }
        val action = when {
            shop == null -> pill("…", Kind.Off)
            kind == "color" -> when {
                owns -> pill(tr("Owned"), Kind.Off)
                price > orbs -> pill(grouped(price), Kind.Off, withOrb = true)
                else -> pill(grouped(price), Kind.Primary, withOrb = true) { buy() }
            }
            wearing -> pill(tr("Wearing"), Kind.Quiet) { saveLook(if (kind == "font") look.copy(font = "default") else look.copy(effect = "solid")) }
            owns -> pill(tr("Wear"), Kind.Primary) { saveLook(if (kind == "font") look.copy(font = key) else look.copy(effect = key)) }
            price > orbs -> pill(grouped(price), Kind.Off, withOrb = true)
            else -> pill(grouped(price), Kind.Primary, withOrb = true) { buy() }
        }
        val shown = when (kind) { "font" -> look.copy(font = key); "effect" -> look.copy(effect = key); else -> look.copy(color = 0xFFE11D48.toInt()) }
        val sample = c.label(20f, Ui.TEXT, bold = true).apply { text = Account.name.ifEmpty { tr("Your name") }; gravity = Gravity.CENTER; setPadding(c.dp(8), 0, c.dp(8), 0) }
        NameStyle.apply(sample, shown)
        val stage = FrameLayout(c).apply {
            background = roundRect(0xFF15151B.toInt(), c.dp(12))
            addView(sample, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER))
        }
        return LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            background = roundRect(Skins.overlay(24), c.dp(16))
            setPadding(c.dp(10), c.dp(10), c.dp(10), c.dp(10))
            addView(stage, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, c.dp(72)))
            addView(c.label(15f, Ui.TEXT, bold = true).apply { text = label; setPadding(c.dp(2), c.dp(10), 0, c.dp(8)) })
            addView(action, matchWrap)
        }
    }

    private fun drawNames(body: LinearLayout) {
        val myId = Account.profile.optString("id")
        if (myId.isNotEmpty()) NameStyle.need(myId) { onChange() }
        val look = NameStyle.lookOf(myId) ?: NameStyle.Look()
        fun section(title: String, kind: String, items: List<Pair<String, String>>) {
            body.addView(c.label(13f, Ui.MUTED, bold = true).apply { text = title; setPadding(0, c.dp(18), 0, 0) })
            items.chunked(2).forEach { pair ->
                val row = LinearLayout(c).apply { clipChildren = false }
                body.addView(row, matchWrap.apply { topMargin = c.dp(10) })
                pair.forEachIndexed { i, (key, label) ->
                    row.addView(nameCard(kind, key, label, look), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { if (i == 0) marginEnd = c.dp(6) else marginStart = c.dp(6) })
                }
                if (pair.size == 1) row.addView(View(c), LinearLayout.LayoutParams(0, 1, 1f).apply { marginStart = c.dp(6) })
            }
        }
        section(tr("Font"), "font", NameStyle.FONTS.map { it.first to tr(it.second) })
        section(tr("Effect"), "effect", NameStyle.EFFECTS.map { it.first to tr(it.second) })
        section(tr("Colour"), "color", listOf("custom" to tr("Any colour")))
    }

    /** One art border: its picture, price and Buy / Wear. Owning is kept by the Dang Worker, the same Orbs pay for it. */
    private fun artCard(f: Frames.Meta): View {
        val shop = nameShop
        val key = "frame:${f.id}"
        val price = shop?.prices?.get(key) ?: 0
        val owns = shop != null && (shop.admin || price == 0 || key in shop.owned)
        val wearing = NameStyle.lookOf(Account.profile.optString("id"))?.frame == f.id
        val orbs = shop?.orbs ?: Shop.orbs
        val action = when {
            shop == null -> pill("…", Kind.Off)
            wearing -> pill(tr("Wearing"), Kind.Quiet) { wearArt("") }
            owns -> pill(tr("Wear"), Kind.Primary) { wearArt(f.id) }
            price > orbs -> pill(grouped(price), Kind.Off, withOrb = true)
            else -> pill(grouped(price), Kind.Primary, withOrb = true) {
                (c as Activity).ask(tr("Buy {}?", f.name), tr("{} for {} Orbs. You have {}.", f.name, price, orbs), ok = tr("Buy")) {
                    Thread {
                        val code = NameStyle.buy("frame", f.id)
                        (c as Activity).runOnUiThread {
                            if (code == 200) { c.say(tr("{} is yours", f.name)); load() } else c.say(if (code == 402) tr("Not enough Orbs.") else tr("Could not buy it."))
                        }
                    }.start()
                }
            }
        }
        val stage = FrameLayout(c).apply {
            background = roundRect(0xFF15151B.toInt(), c.dp(12))
            addView(artPreview(f.id, 82, 148).also { it.layoutParams = FrameLayout.LayoutParams(c.dp(82), c.dp(148), Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = c.dp(6) } })
            addView(badge("SPECIAL EDITION", 0xFFFFC857.toInt()), FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.START).apply { setMargins(c.dp(8), c.dp(8), 0, 0) })
        }
        return LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            background = roundRect(Skins.overlay(24), c.dp(16))
            setPadding(c.dp(10), c.dp(10), c.dp(10), c.dp(10))
            addView(stage, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, c.dp(190)))
            addView(c.label(15f, Ui.TEXT, bold = true).apply { text = f.name; setPadding(c.dp(2), c.dp(10), 0, c.dp(8)) })
            addView(action, matchWrap)
        }
    }

    private fun drawArtFrames(body: LinearLayout) {
        val frames = Frames.all(c)
        if (frames.isEmpty()) return
        Account.profile.optString("id").takeIf { it.isNotEmpty() }?.let { NameStyle.need(it) { onChange() } }
        frames.chunked(2).forEach { pair ->
            val row = LinearLayout(c).apply { clipChildren = false }
            body.addView(row, matchWrap.apply { topMargin = c.dp(12) })
            pair.forEachIndexed { i, f ->
                row.addView(artCard(f), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { if (i == 0) marginEnd = c.dp(6) else marginStart = c.dp(6) })
            }
            if (pair.size == 1) row.addView(View(c), LinearLayout.LayoutParams(0, 1, 1f).apply { marginStart = c.dp(6) })
        }
        body.addView(c.label(13f, Ui.MUTED).apply { text = tr("Glow borders"); setPadding(0, c.dp(22), 0, 0) })
    }

    private fun drawItems(body: LinearLayout, kind: String) {
        if (kind == "frame") drawArtFrames(body)
        val lyric = kind == LyricLook.FX || kind == LyricLook.BG
        val list = if (lyric) LyricLook.items(c, kind).filter { it.tier != "free" } else Shop.items.filter { it.kind == kind }
        var row: LinearLayout? = null
        list.forEachIndexed { i, item ->
            if (i % 2 == 0) {
                row = LinearLayout(c).apply { clipChildren = false }
                body.addView(row, matchWrap.apply { topMargin = c.dp(12) })
            }
            val holder = FrameLayout(c)
            fill(holder, item)
            row!!.addView(holder, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { if (i % 2 == 0) marginEnd = c.dp(6) else marginStart = c.dp(6) })
        }
        if (list.size % 2 == 1) row!!.addView(View(c), LinearLayout.LayoutParams(0, 1, 1f).apply { marginStart = c.dp(6) })
    }

    private fun tierColor(tier: String) = when (tier) { "rare" -> 0xFF6EB6FF.toInt(); "epic" -> 0xFFC08BFF.toInt(); "winter" -> 0xFFB0E4F5.toInt(); else -> Ui.MUTED }

    /** A small tag on a shop picture. */
    private fun badge(text: String, color: Int) = c.label(12f, color, bold = true).apply {
        this.text = text
        gravity = Gravity.CENTER
        background = roundRect(0x96000000.toInt(), c.dp(10)).also { it.setStroke(c.dp(1), (color and 0xFFFFFF) or 0x80000000.toInt()) }
        setPadding(c.dp(8), c.dp(3), c.dp(8), c.dp(3))
    }

    /** One shop card. Picking a colour redraws just this card. */
    private fun fill(holder: FrameLayout, item: Shop.Item) {
        holder.removeAllViews()
        // Owning is per colour: open each card on the colour you wear, else one you own, else the first.
        fun has(i: Int) = item.id + ":" + item.variants[i].id in Shop.owned
        val backgroundLook = item.kind == LyricLook.BG
        val lyric = item.kind == LyricLook.FX || backgroundLook
        // Lyric looks are not worn on the profile: the one in use is the lyrics style of every song.
        val worn = if (lyric) LyricLook.pick(c, null, item.kind) else Shop.equipped.optString(item.kind)
        val index = chosen[item.id]
            ?: item.variants.indices.firstOrNull { worn == item.id + ":" + item.variants[it].id }
            ?: item.variants.indices.firstOrNull(::has) ?: 0
        val variant = item.variants[index]
        val key = item.id + ":" + variant.id
        val owns = key in Shop.owned
        val wearing = worn == key

        val stage = object : FrameLayout(c) {
            override fun onMeasure(w: Int, h: Int) {
                if (!backgroundLook) return super.onMeasure(w, h)
                val height = (View.MeasureSpec.getSize(w) * 9 / 16).coerceAtLeast(c.dp(48))
                super.onMeasure(w, View.MeasureSpec.makeMeasureSpec(height, View.MeasureSpec.EXACTLY))
            }
        }.apply {
            background = roundRect(0xFF15151B.toInt(), c.dp(12))
            clipChildren = false
        }
        val h = if (item.kind == "nameplate") 84 else 150
        when (item.kind) {
            "decoration" -> {
                val avatar = FrameLayout(c).apply {
                    background = roundRect(0xFF5C6EAA.toInt(), c.dp(40))
                    addView(c.label(28f, Ui.TEXT, bold = true).apply { text = "R"; gravity = Gravity.CENTER }, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
                }
                val box = JSONObject().put("decoration", key)
                stage.addView(Shop.decorate(c, avatar, 64, box).also { it.layoutParams = FrameLayout.LayoutParams(c.dp(64), c.dp(64), Gravity.CENTER) })
            }
            "nameplate" -> {
                Shop.plate(c, JSONObject().put("nameplate", key))?.let { d ->
                    stage.addView(View(c).apply { background = d }, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, c.dp(64), Gravity.CENTER).apply { setMargins(c.dp(8), 0, c.dp(8), 0) })
                    stage.addView(c.label(15f, Ui.TEXT, bold = true).apply { text = Account.name.ifEmpty { tr("Your name") } }, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER_VERTICAL or Gravity.START).apply { marginStart = c.dp(24) })
                }
            }
            "frame" -> {
                // A small card with the frame drawn round it, like the desktop preview.
                val at = FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT).apply { setMargins(c.dp(26), c.dp(36), c.dp(26), c.dp(18)) }
                stage.addView(View(c).apply { background = roundRect(0xFF26262E.toInt(), c.dp(8)) }, at)
                stage.addView(FrameOverlay(c).apply { show(item, variant, 8) }, FrameLayout.LayoutParams(at))
            }
            LyricLook.FX, LyricLook.BG -> {
                stage.clipRounded(c.dp(12))
                // Background posters use the card's actual width, not a fixed width that can overflow on phones.
                val w = if (backgroundLook) 240 else 156
                val posterWidth = if (backgroundLook) ViewGroup.LayoutParams.MATCH_PARENT else c.dp(w)
                val posterHeight = if (backgroundLook) ViewGroup.LayoutParams.MATCH_PARENT else c.dp(h)
                stage.addView(LyricStyle.preview(c, item, variant, w, h), FrameLayout.LayoutParams(posterWidth, posterHeight, Gravity.CENTER))
            }
            else -> {
                stage.addView(View(c).apply { background = roundRect(0xFF22222A.toInt(), c.dp(8)) }, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT).apply { setMargins(c.dp(8), c.dp(8), c.dp(8), c.dp(8)) })
                stage.addView(EffectView(c).apply { show(item, variant) }, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
            }
        }
        if (item.tier == "rare" || item.tier == "epic" || item.tier == "winter") stage.addView(badge(item.tier.uppercase(), tierColor(item.tier)), FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.START).apply { setMargins(c.dp(8), c.dp(8), 0, 0) })
        if (owns) stage.addView(object : View(c) {
            override fun onDraw(canvas: Canvas) {
                val d = resources.displayMetrics.density
                val p = Paint(Paint.ANTI_ALIAS_FLAG)
                canvas.drawCircle(width / 2f, height / 2f, width / 2f, p.apply { color = Ui.GREEN })
                canvas.drawPath(android.graphics.Path().apply { moveTo(width / 2f - 4 * d, height / 2f); lineTo(width / 2f - d, height / 2f + 3 * d); lineTo(width / 2f + 4.5f * d, height / 2f - 3 * d) }, p.apply { style = Paint.Style.STROKE; strokeWidth = 2 * d; color = 0xFFFFFFFF.toInt() })
            }
        }, FrameLayout.LayoutParams(c.dp(20), c.dp(20), Gravity.TOP or Gravity.END).apply { setMargins(0, c.dp(8), c.dp(8), 0) })

        // Colours: the touch cell is 44 dp tall, the dot inside it 24 dp.
        val swatches = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            item.variants.forEachIndexed { i, v ->
                addView(FrameLayout(c).apply {
                    // White ring: the colour shown; green ring: a colour you own.
                    addView(View(c).apply {
                        background = roundRect(v.color, c.dp(12)).also { if (i == index) it.setStroke(c.dp(2), Ui.TEXT) else if (has(i)) it.setStroke(c.dp(2), Ui.GREEN) }
                        contentDescription = v.label
                    }, FrameLayout.LayoutParams(c.dp(24), c.dp(24), Gravity.CENTER))
                    setOnClickListener { chosen[item.id] = i; fill(holder, item) }
                }, LinearLayout.LayoutParams(0, c.dp(44), 1f))
            }
        }
        val need = item.price - Shop.orbs
        val action = when {
            lyric && owns -> pill(if (wearing) tr("In use for every song") else tr("Use for every song"), if (wearing) Kind.Off else Kind.Primary) {
                val off = if (item.kind == LyricLook.FX) "lfx_classic:default" else "lbg_none:default"
                if (LyricLook.choose(c, null, item.kind, if (wearing) off else key)) {
                    if (!wearing) c.say(if (backgroundLook) tr("Background in use for every song") else tr("{} is on for every song", item.name))
                    onChange()
                }
            }
            wearing -> pill(tr("Wearing"), Kind.Quiet) { act("/me/equip", JSONObject().put("kind", item.kind).put("item", JSONObject.NULL)) { Shop.apply(it) } }
            owns -> pill(tr("Wear"), Kind.Primary) { act("/me/equip", JSONObject().put("kind", item.kind).put("item", item.id).put("variant", variant.id)) { Shop.apply(it); c.say(tr("{} is on", item.name)) } }
            need > 0 -> pill(grouped(item.price), Kind.Off, withOrb = true)
            else -> pill(grouped(item.price), Kind.Primary, withOrb = true) {
                LyricStyle.confirmPurchase(c as Activity, item, variant, Shop.orbs) {
                    act("/shop/buy", JSONObject().put("item", item.id).put("variant", variant.id)) {
                        Shop.apply(it); LyricLook.take(c, it)
                        c.say(if (backgroundLook) tr("Background purchased") else tr("{} is yours", item.name))
                    }
                }
            }
        }
        val card = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            background = roundRect(Skins.overlay(24), c.dp(16))
            setPadding(c.dp(10), c.dp(10), c.dp(10), c.dp(10))
            clipChildren = false
            val stageHeight = if (backgroundLook) ViewGroup.LayoutParams.WRAP_CONTENT else c.dp(h)
            addView(stage, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, stageHeight))
            if (!backgroundLook) {
                addView(c.label(15f, Ui.TEXT, bold = true).apply { text = item.name; setPadding(c.dp(2), c.dp(10), 0, 0) })
                addView(c.label(12f, Ui.MUTED, lines = 2).apply { text = variant.label + if (!owns && item.variants.indices.any(::has)) tr(" · you own another colour") else ""; setPadding(c.dp(2), c.dp(2), 0, 0) })
            }
            if (!backgroundLook || item.variants.size > 1) addView(swatches, matchWrap)
            if (backgroundLook) {
                val state = if (owns) (if (wearing) tr("In use for every song") else tr("Use for every song")) else grouped(item.price) + " Orbs"
                action.contentDescription = item.name + ", " + state
            }
            addView(action, matchWrap.apply { if (backgroundLook && item.variants.size == 1) topMargin = c.dp(8) })
        }
        holder.addView(card, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
    }
}
