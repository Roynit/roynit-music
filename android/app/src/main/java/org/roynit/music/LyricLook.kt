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
 * The lyric background the account picked on the PC app (synced through `/me/lyrics`). Only the video scenes are
 * drawn here; they want a wide screen, so the lyrics page turns sideways for them. The scenes come from the server's
 * shop (new ones need no app update), and a clip is downloaded only for an account that bought it, into that
 * account's own folder, so another account on the same phone never plays it.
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

    /** This song's pick of [kind] ("fx" or "bg"): its own first, then the usual one, as "item:variant". */
    private fun pick(context: Context, song: Song?, kind: String): String {
        val styles = runCatching { JSONObject(prefs(context).getString("lyric_styles", "{}")!!) }.getOrNull() ?: return ""
        val own = song?.key?.takeIf { it.isNotEmpty() }?.let { styles.optJSONObject("songs")?.optJSONObject(it)?.optString(kind) }
        return own?.takeIf { it.isNotEmpty() } ?: styles.optString(kind)
    }

    /** Whether the signed-in account bought [id]; another account on this phone never shares it. */
    private fun owns(context: Context, id: String): Boolean {
        val who = account() ?: return false
        val owned = runCatching { JSONObject(prefs(context).getString("scene_owned", "{}")!!) }.getOrNull() ?: return false
        return owned.optString("account") == who && owned.optJSONArray("ids")?.let { a -> (0 until a.length()).any { a.optString(it) == id } } == true
    }

    /**
     * The lyric effect this song shows (the motion that draws it and its colour), or null for the usual lyrics list.
     * Effects the server lists name one of the motions this app draws, so new ones need no app update.
     */
    fun effect(context: Context, song: Song?): Pair<String, Int>? {
        val pick = pick(context, song, "fx")
        val id = pick.substringBefore(':')
        if (!owns(context, id)) return null
        LyricStage.COLORS[pick]?.let { return id to (it or 0xFF000000.toInt()) }
        val list = runCatching { JSONArray(prefs(context).getString("lyric_effects", "[]")!!) }.getOrNull() ?: return null
        val o = (0 until list.length()).map { list.getJSONObject(it) }.firstOrNull { it.optString("id") == id } ?: return null
        val motion = when (o.optString("motion")) { "glitch" -> "lfx_glitch"; "rise" -> "lfx_rise"; "glow" -> "lfx_glow"; else -> return null }
        val variants = o.optJSONArray("variants") ?: return null
        val variant = pick.substringAfter(':')
        val hex = (0 until variants.length()).mapNotNull { variants.optJSONArray(it) }.firstOrNull { it.optString(0) == variant }?.optString(2) ?: return null
        val color = hex.removePrefix("#").toIntOrNull(16) ?: return null
        return motion to (color or 0xFF000000.toInt())
    }

    /** The scene this song shows (its own pick first, then the usual one), or null for the plain page. */
    fun scene(context: Context, song: Song?): Scene? {
        val prefs = prefs(context)
        val id = pick(context, song, "bg").substringBefore(':')
        if (!id.startsWith("lbg_vid_") || !owns(context, id)) return null
        val list = runCatching { JSONArray(prefs.getString("scenes", "[]")!!) }.getOrNull() ?: return null
        val o = (0 until list.length()).map { list.getJSONObject(it) }.firstOrNull { it.optString("id") == id } ?: return null
        val spot = o.optJSONObject("spot") ?: JSONObject()
        return Scene(
            id, o.optString("sha256"), o.optLong("bytes"), o.optInt("width", 16), o.optInt("height", 9),
            spot.optDouble("x", 0.05).toFloat(), spot.optDouble("y", 0.5).toFloat(), spot.optDouble("width", 0.45).toFloat(),
            spot.optBoolean("left", true), spot.optDouble("size", 1.0).toFloat(), o.optDouble("focus_y", 0.5).toFloat(),
        )
    }

    /**
     * The listener's own picture behind the lyrics, when the look is "Your picture" and one was chosen on this phone
     * (Settings → Custom): the file, and where the middle of the words goes (a share of the height) at what size.
     * The place comes from the account, the song's own first; the picture stays on each device.
     */
    class Picture(val file: File, val y: Float, val size: Float)

    fun picture(context: Context, song: Song?): Picture? {
        if (pick(context, song, "bg").substringBefore(':') != "lbg_picture") return null
        val file = pictureFile(context).takeIf { it.length() > 0 } ?: return null
        val styles = runCatching { JSONObject(prefs(context).getString("lyric_styles", "{}")!!) }.getOrNull() ?: JSONObject()
        val own = song?.key?.takeIf { it.isNotEmpty() }?.let { styles.optJSONObject("songs")?.optJSONObject(it)?.optJSONObject("spot") }
        val spot = own ?: styles.optJSONObject("spot")
        return Picture(file, spot?.optDouble("y", 0.46)?.toFloat() ?: 0.46f, spot?.optDouble("size", 1.0)?.toFloat() ?: 1f)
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
        val who = account() ?: return Clip.Failed("Sign in first")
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
            if (error == null && (part.length() != scene.bytes || sha256(part) != scene.sha)) error = "The download was damaged; trying again soon"
            if (error == null && !part.renameTo(file)) error = "Could not save the background"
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
        Thread {
            val prefs = prefs(context)
            val edit = prefs.edit()
            var differs = false
            fun keep(key: String, value: String) { if (value != prefs.getString(key, null)) { edit.putString(key, value); differs = true } }
            Account.call("GET", "/me/lyrics").optJSONObject("styles")?.let { keep("lyric_styles", it.toString()) }
            val shop = Account.call("GET", "/shop")
            val who = account()
            if (!shop.has("error") && who != null) {
                val items = shop.optJSONArray("items") ?: JSONArray()
                val scenes = JSONArray().apply { for (i in 0 until items.length()) items.getJSONObject(i).optJSONObject("scene")?.let { put(it) } }
                keep("scenes", scenes.toString())
                val effects = JSONArray().apply { for (i in 0 until items.length()) items.getJSONObject(i).optJSONObject("effect")?.let { put(it) } }
                keep("lyric_effects", effects.toString())
                val list = shop.optJSONArray("owned") ?: JSONArray()
                val ids = JSONArray().apply { for (i in 0 until list.length()) list.getJSONObject(i).optString("item").takeIf { it.startsWith("lbg_vid_") || it.startsWith("lfx_") }?.let { put(it) } }
                keep("scene_owned", JSONObject().put("account", who).put("ids", ids).toString())
            }
            if (differs) { edit.apply(); main.post(changed) }
        }.start()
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
