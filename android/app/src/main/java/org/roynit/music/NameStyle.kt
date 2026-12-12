package org.roynit.music

import android.animation.ValueAnimator
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Shader
import android.graphics.Typeface
import android.os.Handler
import android.os.Looper
import android.view.View
import android.view.animation.LinearInterpolator
import android.widget.TextView
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.util.WeakHashMap

/** How a name looks: a font, an effect and a colour, picked by each person and kept by the Dang Worker (same choices as the PC app). */
object NameStyle {
    private const val BASE = "https://roynit.dangz.org/api/dang"
    data class Look(val font: String = "default", val effect: String = "solid", val color: Int? = null, val frame: String = "") {
        val plain get() = font == "default" && effect == "solid" && color == null && frame.isEmpty()
    }
    val FONTS = listOf("default" to "Default", "eightbit" to "8 bit", "arcade" to "Arcade", "pixel" to "Pixel", "medieval" to "Medieval", "gothic" to "Gothic", "cherry" to "Cherry", "rounded" to "Rounded", "script" to "Script", "marker" to "Marker", "bungee" to "Bungee", "creepster" to "Creepy", "orbitron" to "Sci-fi", "bangers" to "Comic", "lobster" to "Retro", "caveat" to "Handwriting", "cinzel" to "Roman", "serif" to "Serif", "mono" to "Mono", "signature" to "Signature", "impact" to "Impact", "ink" to "Ink", "condensed" to "Condensed", "light" to "Light")
    val EFFECTS = listOf("solid" to "Solid", "gradient" to "Gradient", "neon" to "Neon", "animated" to "Toon", "pop" to "Pop", "gummy" to "Gummy", "prism" to "Prism")
    val SWATCHES = listOf(0xFF7C4DFF, 0xFF25D366, 0xFF1D9BF0, 0xFFC026D3, 0xFFE11D48, 0xFFFF5722, 0xFFE0B100).map { it.toInt() }

    private val none = Look()
    private val known = HashMap<String, Pair<Look, Long>>()
    private val waiting = HashMap<String, MutableList<() -> Unit>>()
    private var busy = false
    private val main = Handler(Looper.getMainLooper())
    private const val REFRESH = 600_000L

    private fun parse(v: JSONObject): Look {
        val font = v.optString("font").takeIf { f -> FONTS.any { it.first == f } } ?: "default"
        val effect = v.optString("effect").takeIf { e -> EFFECTS.any { it.first == e } } ?: "solid"
        val color = runCatching { Color.parseColor(v.optString("color")) }.getOrNull()
        return Look(font, effect, color, v.optString("frame"))
    }

    /** Remember what this person just saved, so the screen shows it before the next refresh. */
    fun remember(id: String, look: Look) = synchronized(this) { known[id] = look to System.currentTimeMillis() }

    /** Fetches [id]'s style when it is not known yet or is stale, and calls [then] on the main thread once it has arrived. */
    fun need(id: String, then: () -> Unit) {
        val entry = synchronized(this) { known[id] }
        if (entry != null && System.currentTimeMillis() - entry.second < REFRESH) return
        synchronized(this) { waiting.getOrPut(id) { ArrayList() }.add(then) }
        kick()
    }

    fun lookOf(id: String?): Look? = id?.let { synchronized(this) { known[it]?.first } }

    /** What the shop says about name styles: prices, what I own, my Orbs. */
    class Shop(val prices: Map<String, Int>, val owned: Set<String>, val orbs: Int, val admin: Boolean) {
        /** What is still to pay for an item: 0 when free, already bought, or I am the admin. */
        fun cost(key: String): Int = if (admin || key in owned) 0 else prices[key] ?: 0
    }

    private fun open(path: String, method: String): HttpURLConnection = (URL("$BASE$path").openConnection() as HttpURLConnection).apply {
        requestMethod = method
        connectTimeout = 10_000
        readTimeout = 15_000
        setRequestProperty("Content-Type", "application/json")
        Account.bearer?.let { setRequestProperty("Authorization", "Bearer $it") }
    }

    /** Call off the main thread; null when the shop could not be reached. */
    fun loadShop(): Shop? = runCatching {
        val http = open("/names/shop", "GET")
        if (http.responseCode !in 200..299) return null
        val v = JSONObject(http.inputStream.bufferedReader().readText())
        val items = v.getJSONArray("items")
        val owned = v.getJSONArray("owned")
        Shop(
            (0 until items.length()).associate { i -> items.getJSONObject(i).let { "${it.getString("kind")}:${it.getString("id")}" to it.getInt("price") } },
            (0 until owned.length()).map { owned.getString(it) }.toSet(),
            v.optInt("orbs", 0), v.optBoolean("admin"),
        )
    }.getOrNull()

    /** Buys one item; the server's status code (200 = bought, 402 = not enough Orbs), or -1 when unreachable. Call off the main thread. */
    fun buy(kind: String, id: String): Int = runCatching {
        val http = open("/names/buy", "POST")
        http.doOutput = true
        http.outputStream.use { it.write(JSONObject().put("kind", kind).put("id", id).toString().toByteArray()) }
        http.responseCode
    }.getOrDefault(-1)

    /** Saves my own choice; false when the server refused it. Call off the main thread. */
    fun save(look: Look): Boolean = runCatching {
        val http = URL("$BASE/names/me").openConnection() as HttpURLConnection
        http.requestMethod = "PUT"
        http.connectTimeout = 10_000
        http.readTimeout = 15_000
        http.doOutput = true
        http.setRequestProperty("Content-Type", "application/json")
        http.setRequestProperty("Authorization", "Bearer " + (Account.bearer ?: return false))
        val color = look.color?.let { "#%06x".format(it and 0xFFFFFF) } ?: ""
        http.outputStream.use { it.write(JSONObject().put("font", look.font).put("effect", look.effect).put("color", color).put("frame", look.frame).toString().toByteArray()) }
        http.responseCode in 200..299
    }.getOrDefault(false)

    /** Sets [tv] to [name] (with the badge for verified accounts) and gives it its owner's style, fetching it first when not known. */
    fun bind(tv: TextView, id: String?, name: String, sp: Float) {
        tv.text = Verified.named(tv.context, id, name, sp)
        tv.tag = id
        reset(tv)
        if (id.isNullOrEmpty()) return
        val entry = synchronized(this) { known[id] }
        if (entry != null) {
            apply(tv, entry.first)
            if (System.currentTimeMillis() - entry.second < REFRESH) return
        }
        synchronized(this) { waiting.getOrPut(id) { ArrayList() }.add { if (tv.tag == id) bind(tv, id, name, sp) } }
        kick()
    }

    private fun kick() {
        synchronized(this) { if (busy) return; busy = true }
        Thread {
            while (true) {
                Thread.sleep(150)
                val ids = synchronized(this) { waiting.keys.take(60).also { if (it.isEmpty()) { busy = false; return@Thread } } }
                val reply = runCatching {
                    val http = URL("$BASE/names?ids=" + ids.joinToString(",")).openConnection() as HttpURLConnection
                    http.connectTimeout = 8_000
                    http.readTimeout = 10_000
                    JSONObject(http.inputStream.bufferedReader().use { it.readText() }).optJSONObject("styles") ?: JSONObject()
                }.getOrNull()
                val now = System.currentTimeMillis()
                val done = ArrayList<() -> Unit>()
                synchronized(this) {
                    for (id in ids) {
                        // A failed read is tried again in a minute rather than in ten.
                        known[id] = (reply?.optJSONObject(id)?.let(::parse) ?: none) to (if (reply == null) now - REFRESH + 60_000 else now)
                        done += waiting.remove(id).orEmpty()
                    }
                }
                // Done callbacks bind again; a name already known and fresh stops there.
                done.forEach { main.post(it) }
            }
        }.start()
    }

    private class Original(val typeface: Typeface?, val color: Int)
    private val originals = WeakHashMap<TextView, Original>()
    private val animators = WeakHashMap<TextView, ValueAnimator>()

    private fun reset(tv: TextView) {
        animators.remove(tv)?.cancel()
        val o = originals.getOrPut(tv) { Original(tv.typeface, tv.currentTextColor) }
        tv.paint.shader = null
        tv.setShadowLayer(0f, 0f, 0f, 0)
        tv.typeface = o.typeface
        tv.setTextColor(o.color)
    }

    /** The font for a choice: bundled (res/font), or one of Android's own families for the Windows-style ones; the view's own for "default". */
    private fun typeface(tv: TextView, font: String, from: Typeface?): Typeface? {
        val res = when (font) {
            "eightbit" -> R.font.name_eightbit; "arcade" -> R.font.name_arcade; "pixel" -> R.font.name_pixel
            "medieval" -> R.font.name_medieval; "gothic" -> R.font.name_gothic; "cherry" -> R.font.name_cherry
            "rounded" -> R.font.name_rounded; "script" -> R.font.name_script; "marker" -> R.font.name_marker
            "bungee" -> R.font.name_bungee; "creepster" -> R.font.name_creepster; "orbitron" -> R.font.name_orbitron
            "bangers" -> R.font.name_bangers; "lobster" -> R.font.name_lobster; "caveat" -> R.font.name_caveat
            "cinzel" -> R.font.name_cinzel
            else -> null
        }
        if (res != null) return runCatching { tv.resources.getFont(res) }.getOrDefault(from)
        val style = if (from?.isBold == true) Typeface.BOLD else Typeface.NORMAL
        val family = when (font) {
            "serif" -> "serif"; "mono" -> "monospace"; "signature" -> "cursive"; "impact" -> "sans-serif-black"
            "ink" -> "casual"; "condensed" -> "sans-serif-condensed"; "light" -> "sans-serif-light"
            else -> return from
        }
        return Typeface.create(family, style)
    }

    private fun lighten(c: Int, by: Float): Int {
        fun mix(v: Int) = (v + (255 - v) * by).toInt()
        return Color.rgb(mix(Color.red(c)), mix(Color.green(c)), mix(Color.blue(c)))
    }

    private fun hueShift(c: Int, by: Float): Int {
        val hsv = FloatArray(3)
        Color.colorToHSV(c, hsv)
        hsv[0] = (hsv[0] + by * 360f) % 360f
        return Color.HSVToColor(hsv)
    }

    /** Applies [look] to a view already reset by [bind]; also used by the preview in the editor. */
    fun apply(tv: TextView, look: Look) {
        reset(tv)
        tv.typeface = typeface(tv, look.font, tv.typeface)
        tv.textScaleX = when (look.font) { "arcade" -> 0.85f; else -> 1f }
        val dens = tv.resources.displayMetrics.density
        val width = tv.paint.measureText(tv.text.toString()).coerceAtLeast(1f)
        fun moving(colors: IntArray, ms: Long) {
            val shader = LinearGradient(0f, 0f, width, 0f, colors, null, Shader.TileMode.MIRROR)
            tv.paint.shader = shader
            val matrix = Matrix()
            val anim = ValueAnimator.ofFloat(0f, 1f).apply {
                duration = ms; repeatCount = ValueAnimator.INFINITE; interpolator = LinearInterpolator()
                addUpdateListener { matrix.setTranslate(width * 2f * it.animatedFraction, 0f); shader.setLocalMatrix(matrix); tv.invalidate() }
            }
            animators[tv] = anim
            anim.start()
            tv.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
                override fun onViewAttachedToWindow(v: View) {}
                override fun onViewDetachedFromWindow(v: View) { anim.cancel(); v.removeOnAttachStateChangeListener(this) }
            })
        }
        val color = look.color
        val bold = Typeface.create(tv.typeface, Typeface.BOLD)
        when (look.effect) {
            "gradient" -> {
                val a = color ?: 0xFF46C8AA.toInt()
                tv.paint.shader = LinearGradient(0f, 0f, width, 0f, a, lighten(hueShift(a, 0.10f), 0.55f), Shader.TileMode.CLAMP)
            }
            "neon" -> {
                val glow = color ?: 0xFF8C5AFF.toInt()
                if (look.font == "default") tv.typeface = bold
                tv.setTextColor(lighten(glow, 0.9f))
                tv.setShadowLayer(7f * dens, 0f, 0f, glow)
            }
            "animated" -> {
                val a = color ?: 0xFFFF4696.toInt()
                if (look.font == "default") tv.typeface = bold
                tv.setShadowLayer(4f * dens, 0f, 0f, lighten(a, 0.55f))
                moving(intArrayOf(a, lighten(a, 0.3f), a), 1600)
            }
            "pop" -> {
                if (look.font == "default") tv.typeface = bold
                tv.setShadowLayer(0.01f, 2.4f * dens, 2.4f * dens, color ?: 0xFF6EE6B4.toInt())
            }
            "gummy" -> {
                if (look.font == "default") tv.typeface = bold
                val a = color?.let { lighten(it, 0.45f) } ?: 0xFFFFA8D6.toInt()
                val b = color?.let { lighten(hueShift(it, 0.12f), 0.5f) } ?: 0xFFCCAAFF.toInt()
                val c = color?.let { lighten(hueShift(it, 0.25f), 0.55f) } ?: 0xFF96D2FF.toInt()
                tv.paint.shader = LinearGradient(0f, 0f, width, 0f, intArrayOf(a, b, c), null, Shader.TileMode.CLAMP)
                tv.setShadowLayer(2.5f * dens, 0f, 0f, 0x99FFFFFF.toInt())
            }
            "prism" -> moving(IntArray(7) { Color.HSVToColor(floatArrayOf(it * 50f, 0.5f, 1f)) }, 5000)
            else -> if (color != null) tv.setTextColor(color)
        }
    }
}
