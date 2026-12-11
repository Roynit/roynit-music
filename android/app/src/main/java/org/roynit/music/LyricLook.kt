package org.roynit.music

import android.content.Context
import android.graphics.Matrix
import android.graphics.SurfaceTexture
import android.media.MediaPlayer
import android.view.Surface
import android.view.TextureView
import android.os.Handler
import android.os.Looper
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest

/**
 * The lyric effect and background the account picked, for every song or one song, shared with the PC app through
 * `/me/lyrics` (the newest change wins). Video scenes want a wide screen, so the lyrics page turns sideways for them.
 * They come from the server's shop (new ones need no app update), and a clip is downloaded only for an account that
 * bought it, into that account's own folder, so another account on the same phone never plays it.
 */
object LyricLook {
    /**
     * A video scene and where its words go, as on the PC app: [x], [y] and [width] are fractions of the clip ([x] is the
     * left edge when [left], else the middle), [size] scales the words, and [focusY] is the part of the clip's height
     * that stays in view when a wide phone crops it (0 = top, 1 = bottom).
     */
    class Scene(
        val id: String, val sha: String, val bytes: Long, val videoW: Int, val videoH: Int,
        val x: Float, val y: Float, val width: Float, val left: Boolean, val size: Float, val focusY: Float,
    ) {
        /** Where the words land on a [w]×[h] screen once the clip is cropped to fill it: left edge, middle height, width. */
        fun spotOn(w: Float, h: Float): Triple<Float, Float, Float> {
            val scale = maxOf(w / videoW.coerceAtLeast(1), h / videoH.coerceAtLeast(1))
            val shownX = w / scale / videoW.coerceAtLeast(1)
            val shownY = h / scale / videoH.coerceAtLeast(1)
            val minX = (1f - shownX) * 0.5f
            val minY = (1f - shownY) * focusY
            val px = (x - minX) / shownX * w
            val py = (y - minY) / shownY * h
            val pw = minOf(width / shownX * w, w * 0.9f)
            val margin = w * 0.04f
            val left = (if (left) px else px - pw / 2f).coerceIn(margin, maxOf(margin, w - pw - margin))
            return Triple(left, py.coerceIn(h * 0.08f, h * 0.9f), pw)
        }
    }

    sealed class Clip {
        class Ready(val file: File) : Clip()
        class Loading(val share: Float) : Clip()
        class Failed(val error: String) : Clip()
    }

    private val main = Handler(Looper.getMainLooper())
    private val loading = HashMap<String, Float>()          // file path -> share done
    private val failed = HashMap<String, Pair<String, Long>>() // file path -> error, when

    private fun account() = Account.profile.optString("id").takeIf { Account.signedIn && it.isNotEmpty() }

    const val FX = "lyric_fx"
    const val BG = "lyric_bg"
    private const val STYLES_OF = "lyric_styles_account"

    private fun v(id: String, label: String, color: Int) = Shop.Variant(id, label, color or 0xFF000000.toInt())
    private fun look(id: String, name: String, tier: String, price: Int, variants: List<Shop.Variant>, motion: String = id) =
        Shop.Item(id, if (id.startsWith("lfx_")) FX else BG, name, tier, price, motion, "", "", variants, emptyList(), null)
    private val plain = listOf(v("default", "Default", 0xD8D8DC))

    /** The looks this app draws itself, as in the PC app's lyric_fx.rs. An effect's `anim` is the motion that draws it. */
    private val builtIn = listOf(
        look("lfx_classic", tr("Classic"), "free", 0, plain),
        look("lfx_glitch", "Glitch", "epic", 900, listOf(v("white", "White", 0xF4F4F4), v("ice", "Ice", 0xBFEFFF), v("rose", "Rose", 0xFFC6DA))),
        look("lfx_rise", "Rise", "rare", 600, listOf(v("white", "White", 0xF7F7F2), v("gold", "Gold", 0xFFD98A), v("mint", "Mint", 0xA8F0CF))),
        look("lfx_glow", "Neon glow", "rare", 700, listOf(v("violet", "Violet", 0xC9A2FF), v("cyan", "Cyan", 0x7FE8FF), v("pink", "Pink", 0xFF8FCB))),
        look("lbg_none", "Plain", "free", 0, plain),
        look("lbg_cover", "Album art", "free", 0, plain),
        look("lbg_picture", "Your picture", "free", 0, plain),
        look("lbg_city", "Night city", "epic", 1000, listOf(v("mono", "Mono", 0x8A8D94), v("blue", "Blue hour", 0x6F8FBF), v("amber", "Amber", 0xD9A35F))),
        look("lbg_rain", "Rain", "rare", 700, listOf(v("blue", "Blue", 0x7FA6D9), v("gray", "Gray", 0x9EA3AB))),
        look("lbg_stars", "Starry night", "common", 500, listOf(v("default", "Night", 0xAFC0FF))),
        look("lbg_meteors", "Meteor shower", "rare", 600, listOf(v("default", "Night", 0x9DB4FF))),
        look("lbg_aurora", "Aurora", "epic", 800, listOf(v("default", "Green", 0x5CF2B0))),
        look("lbg_snow", "Snowfall", "common", 500, listOf(v("default", "Snow", 0xDDE9F7))),
        look("lbg_petals", "Sakura", "rare", 600, listOf(v("default", "Pink", 0xF4A6C0))),
        look("lbg_smoke", "Color smoke", "rare", 700, listOf(v("default", "Amber", 0xE8A862))),
    )

    private fun saved(context: Context, key: String) =
        runCatching { JSONObject(prefs(context).getString(key, "{}")!!) }.getOrDefault(JSONObject())
    private fun list(context: Context, key: String): List<JSONObject> =
        runCatching { JSONArray(prefs(context).getString(key, "[]")!!).let { a -> (0 until a.length()).map(a::getJSONObject) } }.getOrDefault(emptyList())

    /** Every look of [kind] ([FX] or [BG]): the ones built in, then the server's own effects or video scenes. */
    fun items(context: Context, kind: String): List<Shop.Item> {
        val prices = saved(context, "lyric_prices")
        val own = builtIn.filter { it.kind == kind }.onEach { it.price = prices.optInt(it.id, it.price) }
        val more = if (kind == BG) list(context, "scenes").map { o ->
            look(o.optString("id"), o.optString("name"), o.optString("tier"), o.optInt("price"), listOf(v("default", tr("Moving picture"), 0xE8B070)))
        } else list(context, "lyric_effects").mapNotNull { o ->
            val motion = when (o.optString("motion")) { "glitch" -> "lfx_glitch"; "rise" -> "lfx_rise"; "glow" -> "lfx_glow"; else -> return@mapNotNull null }
            val colors = o.optJSONArray("variants") ?: return@mapNotNull null
            val variants = (0 until colors.length()).mapNotNull { i ->
                val a = colors.optJSONArray(i)
                a?.optString(2)?.removePrefix("#")?.toIntOrNull(16)?.let { v(a.optString(0), a.optString(1), it) }
            }
            if (variants.isEmpty()) null else look(o.optString("id"), o.optString("name"), o.optString("tier"), o.optInt("price"), variants, motion)
        }
        return own + more
    }

    /** The saved looks of the account signed in (or of this phone when nobody is); never another account's. */
    private fun styles(context: Context): JSONObject {
        val of = prefs(context).getString(STYLES_OF, null)
        return if (of != null && of != account().orEmpty()) JSONObject() else saved(context, "lyric_styles")
    }

    /** The id the PC app knows this song by. */
    private fun keyOf(song: Song) = when {
        song.key.isNotEmpty() -> song.key
        song.id.startsWith("sp:") -> "spotify:" + song.id.removePrefix("sp:")
        song.id.startsWith("sc:") -> "soundcloud:" + song.id.removePrefix("sc:")
        song.platform == "youtube" -> "youtube:${song.id}"
        else -> "ytmusic:${song.id}"
    }

    private fun own(styles: JSONObject, song: Song?) = song?.let { styles.optJSONObject("songs")?.optJSONObject(keyOf(it)) }
    private fun short(kind: String) = if (kind == FX) "fx" else "bg"

    /** Whether [song] has a look of its own. */
    fun hasOwn(context: Context, song: Song) = own(styles(context), song) != null

    /** The pick of [kind] as "item:variant": [song]'s own first, then the one for every song (also with no [song]). */
    fun pick(context: Context, song: Song?, kind: String): String {
        val styles = styles(context)
        return own(styles, song)?.optString(short(kind))?.takeIf { it.isNotEmpty() }
            ?: styles.optString(short(kind)).ifEmpty { if (kind == FX) "lfx_classic:default" else "lbg_none:default" }
    }

    /** Uses the look [value] ("item:variant") for [song], or for every song when it is null. False when not saved. */
    fun choose(context: Context, song: Song?, kind: String, value: String) = save(context) { target(it, song).put(short(kind), value) }

    /** [song] goes back to the look of every song. */
    fun forget(context: Context, song: Song) = save(context) { it.optJSONObject("songs")?.remove(keyOf(song)) }

    /** Where the words go on "Your picture": the middle of their height (a share of the screen) and their size. */
    fun spot(context: Context, song: Song?): Pair<Float, Float> {
        val styles = styles(context)
        val spot = own(styles, song)?.optJSONObject("spot") ?: styles.optJSONObject("spot") ?: JSONObject()
        return spot.optDouble("y", 0.46).toFloat() to spot.optDouble("size", 1.0).toFloat()
    }

    /** Moves the words on "Your picture"; the side and width set on the PC stay. */
    fun place(context: Context, song: Song?, y: Float, size: Float) = save(context) { styles ->
        val old = own(styles, song)?.optJSONObject("spot") ?: styles.optJSONObject("spot") ?: JSONObject().put("x", 0.5).put("width", 0.76).put("left", false)
        target(styles, song).put("spot", JSONObject(old.toString()).put("y", y.toDouble()).put("size", size.toDouble()))
    }

    /** The part of [styles] a change goes to, made if needed. */
    private fun target(styles: JSONObject, song: Song?): JSONObject {
        if (song == null) return styles
        val songs = styles.optJSONObject("songs") ?: JSONObject().also { styles.put("songs", it) }
        return songs.optJSONObject(keyOf(song)) ?: JSONObject().also { songs.put(keyOf(song), it) }
    }

    private fun save(context: Context, edit: (JSONObject) -> Unit): Boolean {
        val who = account()
        // Saving before this account's looks arrived would replace all of them with this one change.
        if (who != null && prefs(context).getString(STYLES_OF, null) != who) {
            android.widget.Toast.makeText(context, tr("Your lyrics styles are still loading. Try again in a moment."), android.widget.Toast.LENGTH_LONG).show()
            sync(context) {}
            return false
        }
        val styles = styles(context)
        edit(styles)
        styles.put("at", maxOf(System.currentTimeMillis() / 1000, styles.optLong("at") + 1))
        prefs(context).edit().putString("lyric_styles", styles.toString()).putString(STYLES_OF, who.orEmpty()).apply()
        if (who != null) push(styles)
        return true
    }

    /** Sends the looks to the account. When that fails, the next [sync] sees they are newer and sends them again. */
    private fun push(styles: JSONObject) {
        val body = JSONObject(styles.toString())
        Thread { Account.call("PUT", "/me/lyrics", body) }.start()
    }

    /** Whether the look "item:variant" can be used: a free one, or one the signed-in account bought. */
    fun owns(context: Context, look: String): Boolean {
        val id = look.substringBefore(':')
        if (builtIn.any { it.id == id && it.tier == "free" }) return true
        val who = account() ?: return false
        val owned = saved(context, "scene_owned")
        // Apps up to 0.2.7 kept the item's id alone.
        return owned.optString("account") == who && owned.optJSONArray("ids")?.let { a -> (0 until a.length()).any { a.optString(it) == look || a.optString(it) == id } } == true
    }

    /**
     * The lyric effect this song shows (the motion that draws it and its colour), or null for the usual lyrics list.
     * Effects the server lists name one of the motions this app draws, so new ones need no app update.
     */
    fun effect(context: Context, song: Song?): Pair<String, Int>? {
        val pick = pick(context, song, FX)
        if (pick.startsWith("lfx_classic:") || !owns(context, pick)) return null
        val item = items(context, FX).firstOrNull { it.id == pick.substringBefore(':') } ?: return null
        val variant = item.variants.firstOrNull { it.id == pick.substringAfter(':') } ?: return null
        return item.anim to variant.color
    }

    /** The background this song shows, as "item:variant"; the plain one when the pick was not bought. */
    fun background(context: Context, song: Song?) = pick(context, song, BG).takeIf { owns(context, it) } ?: "lbg_none:default"

    /** A background this app draws itself (city, rain, stars ...), moving; null for the others. */
    fun drawn(context: Context, look: String): SkinBackdrop? {
        val item = builtIn.firstOrNull { it.id == look.substringBefore(':') } ?: return null
        val tone = (item.variants.firstOrNull { it.id == look.substringAfter(':') } ?: item.variants[0]).color
        fun scene(effect: Skins.Effect, chrome: Int, veil: Float = 0.45f) = SkinBackdrop(context, effect, chrome or 0xFF000000.toInt(), tone, veil)
        return when (item.id) {
            "lbg_city" -> scene(Skins.Effect.CITY, 0x1E2025, 0.7f)
            "lbg_rain" -> scene(Skins.Effect.RAIN, 0x0C0E13, 0.6f)
            "lbg_stars" -> scene(Skins.Effect.STARS, 0x0B0F2E)
            "lbg_meteors" -> scene(Skins.Effect.METEORS, 0x070B1A)
            "lbg_aurora" -> scene(Skins.Effect.AURORA, 0x04101A)
            "lbg_snow" -> scene(Skins.Effect.SNOW, 0x0D1626)
            "lbg_petals" -> scene(Skins.Effect.PETALS, 0x1E0E18)
            "lbg_smoke" -> scene(Skins.Effect.SMOKE, 0x120905)
            else -> null
        }
    }

    /** The still of a video scene, for its preview; kept on the phone after the first time. */
    fun poster(view: android.widget.ImageView, id: String) {
        val context = view.context.applicationContext
        val sha = list(context, "scenes").firstOrNull { it.optString("id") == id }?.optString("sha256").orEmpty()
        val file = File(context.cacheDir, "poster-$id-${sha.take(12)}.jpg")
        Thread {
            if (file.length() == 0L) {
                val part = File.createTempFile("poster", ".part", context.cacheDir)
                if (Account.download("/scenes/$id/poster", part) {} != null || !part.renameTo(file)) part.delete()
            }
            val bitmap = decode(file, 400)
            if (bitmap != null) main.post { view.setImageBitmap(bitmap) }
        }.start()
    }

    /** A picture file, no larger than needed for [px] across; null when it cannot be read. */
    fun decode(file: File, px: Int): android.graphics.Bitmap? {
        val bounds = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
        android.graphics.BitmapFactory.decodeFile(file.path, bounds)
        var sample = 1
        while (minOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= px) sample *= 2
        return android.graphics.BitmapFactory.decodeFile(file.path, android.graphics.BitmapFactory.Options().apply { inSampleSize = sample })
    }

    /** The scene this song shows (its own pick first, then the usual one), or null for the plain page. */
    fun scene(context: Context, song: Song?): Scene? {
        val id = background(context, song).substringBefore(':')
        if (!id.startsWith("lbg_vid_")) return null
        val o = list(context, "scenes").firstOrNull { it.optString("id") == id } ?: return null
        val spot = o.optJSONObject("spot") ?: JSONObject()
        return Scene(
            id, o.optString("sha256"), o.optLong("bytes"), o.optInt("width", 16), o.optInt("height", 9),
            spot.optDouble("x", 0.05).toFloat(), spot.optDouble("y", 0.5).toFloat(), spot.optDouble("width", 0.45).toFloat(),
            spot.optBoolean("left", true), spot.optDouble("size", 1.0).toFloat(), o.optDouble("focus_y", 0.5).toFloat(),
        )
    }

    /**
     * The listener's own picture behind the lyrics, when the look is "Your picture" and one was chosen on this phone
     * (in Lyrics style): the file, and where the middle of the words goes (a share of the height) at what size.
     * The place comes from the account, the song's own first; the picture stays on each device.
     */
    class Picture(val file: File, val y: Float, val size: Float)

    fun picture(context: Context, song: Song?): Picture? {
        if (!pick(context, song, BG).startsWith("lbg_picture:")) return null
        val file = pictureFile(context).takeIf { it.length() > 0 } ?: return null
        val (y, size) = spot(context, song)
        return Picture(file, y, size)
    }

    fun pictureFile(context: Context) = File(context.filesDir, "lyric_picture")

    /** Keeps a copy of the chosen picture on this phone; false when it could not be read. */
    fun savePicture(context: Context, uri: android.net.Uri): Boolean = runCatching {
        val part = File(context.filesDir, "lyric_picture.part")
        context.contentResolver.openInputStream(uri)!!.use { input -> part.outputStream().use { input.copyTo(it) } }
        // Only a picture is kept.
        val bounds = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
        android.graphics.BitmapFactory.decodeFile(part.path, bounds)
        if (bounds.outWidth <= 0) { part.delete(); return@runCatching false }
        part.renameTo(pictureFile(context)) || run { part.copyTo(pictureFile(context), true); part.delete() }
    }.getOrDefault(false)

    /** The scene's clip on this phone, downloading it first if needed; [changed] runs on the main thread as it goes. */
    fun clip(context: Context, scene: Scene, changed: () -> Unit): Clip {
        val who = account() ?: return Clip.Failed(tr("Sign in first"))
        val dir = File(context.filesDir, "scenes/$who").apply { mkdirs() }
        val file = File(dir, "${scene.id}-${scene.sha.take(12)}.mp4")
        if (file.length() == scene.bytes && scene.bytes > 0) return Clip.Ready(file)
        val key = file.path
        loading[key]?.let { return Clip.Loading(it) }
        failed[key]?.let { (error, at) -> if (System.currentTimeMillis() - at < 20_000) return Clip.Failed(error) }
        failed.remove(key)
        loading[key] = 0f
        Thread {
            val part = File(dir, file.name + ".part")
            var last = 0
            var error = Account.download("/scenes/${scene.id}/video", part) { got ->
                val pct = (got * 100 / scene.bytes.coerceAtLeast(1)).toInt()
                if (pct >= last + 5) { last = pct; main.post { loading[key] = pct / 100f; changed() } }
            }
            if (error == null && (part.length() != scene.bytes || sha256(part) != scene.sha)) error = tr("The download was damaged; trying again soon")
            if (error == null && !part.renameTo(file)) error = tr("Could not save the background")
            if (error != null) part.delete()
            main.post {
                loading.remove(key)
                if (error != null) failed[key] = error to System.currentTimeMillis()
                changed()
            }
        }.start()
        return Clip.Loading(0f)
    }

    private fun sha256(file: File): String {
        val md = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input -> val buf = ByteArray(64 * 1024); while (true) { val n = input.read(buf); if (n < 0) break; md.update(buf, 0, n) } }
        return md.digest().joinToString("") { "%02x".format(it) }
    }

    /** Fetches the account's looks and the shop's scenes and effects; calls [changed] on the main thread when anything differs. */
    fun sync(context: Context, changed: () -> Unit) {
        val who = account() ?: return
        Thread {
            val mine = Account.call("GET", "/me/lyrics")
            val shop = Account.call("GET", "/shop")
            main.post {
                if (account() != who) return@post
                val styles = !mine.has("error") && merge(context, who, mine.optJSONObject("styles"))
                if (!shop.has("error")) Shop.apply(shop)
                if ((!shop.has("error") && take(context, shop)) || styles) changed()
            }
        }.start()
    }

    /** The newest change wins: takes the [server]'s looks, or sends this phone's when they are newer. True when they changed here. */
    private fun merge(context: Context, who: String, server: JSONObject?): Boolean {
        val before = prefs(context).getString("lyric_styles", "{}")
        if (prefs(context).getString(STYLES_OF, null) == who) {
            val here = styles(context)
            if (here.optLong("at") > (server?.optLong("at") ?: 0)) { push(here); return false }
        }
        val text = (server ?: JSONObject()).toString()
        prefs(context).edit().putString("lyric_styles", text).putString(STYLES_OF, who).apply()
        return text != before
    }

    /** Keeps the lyric looks of a shop reply (what is sold, the prices, what this account owns). True when anything differs. */
    fun take(context: Context, shop: JSONObject): Boolean {
        val who = account() ?: return false
        val prefs = prefs(context)
        val edit = prefs.edit()
        var differs = false
        fun keep(key: String, value: String) { if (value != prefs.getString(key, null)) { edit.putString(key, value); differs = true } }
        shop.optJSONArray("items")?.let { a ->
            val items = (0 until a.length()).map(a::getJSONObject)
            keep("scenes", JSONArray(items.mapNotNull { it.optJSONObject("scene") }).toString())
            keep("lyric_effects", JSONArray(items.mapNotNull { it.optJSONObject("effect") }).toString())
            keep("lyric_prices", JSONObject().apply { items.filter { it.optString("kind").startsWith("lyric_") }.forEach { put(it.optString("id"), it.optInt("price")) } }.toString())
        }
        shop.optJSONArray("owned")?.let { a ->
            val bought = (0 until a.length()).map(a::getJSONObject).filter { it.optString("item").startsWith("lbg_") || it.optString("item").startsWith("lfx_") }
            keep("scene_owned", JSONObject().put("account", who).put("ids", JSONArray(bought.map { it.optString("item") + ":" + it.optString("variant") })).toString())
        }
        edit.apply()
        return differs
    }

    private fun prefs(context: Context) = context.getSharedPreferences("roy", Context.MODE_PRIVATE)
}

/** A silent looping clip that fills its box like a cover photo (cropped, never stretched or letterboxed). */
class SceneVideo(context: Context) : TextureView(context), TextureView.SurfaceTextureListener {
    private var player: MediaPlayer? = null
    private var source: File? = null
    private var videoW = 0
    private var videoH = 0

    init { surfaceTextureListener = this }

    private var focusY = 0.5f

    fun play(file: File, focus: Float) {
        focusY = focus
        fit()
        if (source == file && player != null) return
        source = file
        start()
    }

    fun stop() {
        source = null
        player?.release()
        player = null
    }

    private fun start() {
        player?.release()
        player = null
        val texture = surfaceTexture ?: return
        val file = source ?: return
        player = runCatching { MediaPlayer().apply {
            setDataSource(file.path)
            setSurface(Surface(texture))
            isLooping = true
            setVolume(0f, 0f)
            setOnVideoSizeChangedListener { _, w, h -> videoW = w; videoH = h; fit() }
            setOnPreparedListener { it.start() }
            prepareAsync()
        } }.getOrNull()
    }

    private fun fit() {
        if (videoW == 0 || width == 0) return
        val scale = maxOf(width.toFloat() / videoW, height.toFloat() / videoH)
        // A TextureView stretches the clip to its box; undo that, then scale up evenly around the centre.
        setTransform(Matrix().apply {
            setScale(videoW * scale / width, videoH * scale / height, width / 2f, height / 2f)
            postTranslate(0f, (videoH * scale - height) * (0.5f - focusY))
        })
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) { super.onSizeChanged(w, h, oldw, oldh); fit() }
    override fun onSurfaceTextureAvailable(surface: SurfaceTexture, width: Int, height: Int) = start()
    override fun onSurfaceTextureSizeChanged(surface: SurfaceTexture, width: Int, height: Int) = fit()
    override fun onSurfaceTextureDestroyed(surface: SurfaceTexture): Boolean { player?.release(); player = null; return true }
    override fun onSurfaceTextureUpdated(surface: SurfaceTexture) {}
}
