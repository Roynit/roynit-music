package org.roynit.music

import android.content.Context
import android.os.Handler
import android.os.Looper
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Keeps the library in step with the Roy account's cloud library, which the PC app shares. It works like the PC
 * app: a download only adds what is missing, an upload replaces the cloud copy with this phone's (plus the
 * songs from other services that only the PC can play, which are carried over untouched).
 */
object Sync {
    private val main = Handler(Looper.getMainLooper())
    private var revision = 0
    private var cloud: JSONObject? = null
    private var store: File? = null
    private var running = false
    private var warned = false

    /** Set by the screen on show, to tell the listener when the server turns the library down. */
    var refused: ((String) -> Unit)? = null
    private var again = false
    private val push = Runnable { run() }
    private var prefs: android.content.SharedPreferences? = null
    private var context: android.content.Context? = null

    /** Whether the library keeps itself in step by itself; on unless the listener turned it off. */
    // shortcut: always on, there is no switch any more; add one back only if listeners ask to stop syncing.
    private const val auto = true

    private val watch = object : Runnable {
        override fun run() {
            if (auto) now()
            main.postDelayed(this, 90_000)
        }
    }

    /** While the app is on screen, look for changes from other devices every minute and a half. */
    fun watching(on: Boolean) {
        main.removeCallbacks(watch)
        if (on) main.postDelayed(watch, 90_000)
    }

    /** A short note for the Friends/Account screen. */
    var status = ""
        private set

    fun load(context: Context) {
        if (store != null) return
        val f = File(context.applicationContext.filesDir, "cloud.json")
        store = f
        prefs = context.applicationContext.getSharedPreferences("roy_sync", Context.MODE_PRIVATE)
        this.context = context.applicationContext
        runCatching {
            val saved = JSONObject(f.readText())
            revision = saved.optInt("revision")
            cloud = saved.optJSONObject("snapshot")
        }
    }

    /** After a change on the phone: upload once things have been quiet for a few seconds. */
    fun later() {
        if (!Account.signedIn || !auto) return
        main.removeCallbacks(push)
        main.postDelayed(push, 4_000)
    }

    private var lastRun = 0L

    /** Coming back to the app: pick up what other devices changed, at most once a minute. */
    fun resume() {
        if (auto && System.currentTimeMillis() - lastRun > 60_000) now()
    }

    /** Download what is new, then upload. Safe to call any time. */
    fun now() {
        if (!Account.signedIn) return
        lastRun = System.currentTimeMillis()
        main.removeCallbacks(push)
        run(pullFirst = true)
    }

    /** The library on this phone belongs to one account; a different account starts from its own cloud library. */
    private fun claim() {
        val id = Account.profile.optString("id")
        if (id.isEmpty()) return
        val owner = prefs?.getString("owner", "").orEmpty()
        if (owner.isNotEmpty() && owner != id) {
            Library.reset()
            cloud = null
            revision = 0
            save()
        }
        if (owner != id) prefs?.edit()?.putString("owner", id)?.apply()
    }

    private fun run(pullFirst: Boolean = false) {
        claim()
        if (running) {
            again = true
            return
        }
        running = true
        status = tr("Syncing...")
        val first = pullFirst
        Thread {
            var note: String? = if (first) pull() else null
            if (note == null) {
                var failure = upload()
                if (failure != null && failure.contains("changed")) {
                    // Someone else uploaded in between: take theirs, then try once more.
                    pull()
                    failure = upload()
                }
                note = failure
            }
            main.post {
                running = false
                status = note ?: tr("Library synced")
                // A library the server turns down stops syncing altogether, so say it once rather than only on the
                // account page. Being offline is not worth a word.
                if (note != null && !warned && note != tr("Could not reach the server")) {
                    warned = true
                    refused?.invoke(tr("Your library could not be synced:") + " " + note)
                }
                if (again) {
                    again = false
                    later()
                }
            }
        }.start()
    }

    /** Downloads the cloud library and merges it in. Returns an error text, or null. */
    private fun pull(): String? {
        val reply = Account.call("GET", "/music")
        if (reply.has("error")) return reply.getString("error")
        revision = reply.optInt("revision")
        val snapshot = reply.optJSONObject("snapshot")
        if (snapshot != null) {
            // An empty library here means it was lost, not emptied: measured against the last synced copy it would
            // look like everything had been deleted, and that would then be uploaded over the cloud library.
            val base = cloud.takeUnless { libraryEmpty() }
            cloud = snapshot
            main.post {
                Library.mergeCloud(snapshot, base)
                val p = snapshot.optJSONObject("prefs")
                val c = context
                if (p != null && c != null && p.optLong("at") > Skins.savedAt(c) && p.optString("skin").isNotEmpty()) {
                    Skins.adopt(c, p.optString("skin"), p.optBoolean("effects", true), p.optLong("at"), if (p.has("lang")) p.optString("lang") else null)
                    Skins.changed?.invoke()
                }
            }
            save()
        }
        return null
    }

    private fun upload(): String? {
        val box = arrayOfNulls<JSONObject>(1)
        val latch = java.util.concurrent.CountDownLatch(1)
        main.post {
            box[0] = snapshot()
            latch.countDown()
        }
        latch.await()
        val mine = box[0] ?: return tr("Could not read the library")
        // Never replace a cloud library that has songs with an empty one; an empty phone only ever downloads.
        // shortcut: unliking the very last song and playlist is not sent up (it comes back); add an explicit "cleared" mark if anyone minds.
        if (mine.optJSONArray("favorites")?.length() == 0 && mine.optJSONObject("playlists")?.length() == 0 && hasMusic(cloud)) return null
        val reply = Account.call("PUT", "/music", JSONObject().put("revision", revision).put("snapshot", mine))
        if (reply.has("error")) return reply.getString("error")
        revision = reply.optInt("revision")
        cloud = mine
        save()
        return null
    }

    private fun save() {
        val f = store ?: return
        runCatching { writeWhole(f, JSONObject().put("revision", revision).put("snapshot", cloud ?: JSONObject()).toString()) }
    }

    /** Reads the Library on the main thread, which owns it. */
    private fun libraryEmpty(): Boolean {
        val box = BooleanArray(1)
        val latch = java.util.concurrent.CountDownLatch(1)
        main.post { box[0] = Library.isEmpty; latch.countDown() }
        latch.await()
        return box[0]
    }

    private fun hasMusic(s: JSONObject?) = (s?.optJSONArray("favorites")?.length() ?: 0) > 0 || (s?.optJSONObject("playlists")?.length() ?: 0) > 0

    private fun isYoutube(t: JSONObject) = t.optString("platform").let { it == "youtube" || it == "ytmusic" }

    /** The phone's library in the cloud's format. Main thread only (it reads the Library). */
    fun snapshotNow(): JSONObject = snapshot()

    private fun snapshot(): JSONObject {
        val known = cloud
        val oldTracks = known?.optJSONObject("tracks") ?: JSONObject()
        // A song the cloud already knows under another id (PC's youtube: vs ytmusic:) keeps that id.
        val keys = HashMap<String, String>()
        for (k in oldTracks.keys()) {
            val t = oldTracks.optJSONObject(k) ?: continue
            if (!isYoutube(t)) continue
            android.net.Uri.parse(t.optString("source")).getQueryParameter("v")?.let { keys.putIfAbsent(it, k) }
        }
        fun keyOf(s: Song) = when {
            s.key.isNotEmpty() -> s.key
            s.id.startsWith("sp:") -> "spotify:" + s.id.removePrefix("sp:")
            s.platform == "youtube" -> "youtube:${s.id}"
            else -> keys[s.id] ?: "ytmusic:${s.id}"
        }

        val tracks = JSONObject()
        fun add(s: Song): String {
            val k = keyOf(s)
            if (!tracks.has(k)) {
                val platform = when {
                    k.startsWith("spotify:") -> "spotify"
                    k.startsWith("youtube:") -> "youtube"
                    else -> "ytmusic"
                }
                val source = when (platform) {
                    "spotify" -> "https://open.spotify.com/track/" + k.removePrefix("spotify:")
                    "youtube" -> "https://www.youtube.com/watch?v=${s.id}"
                    else -> "https://music.youtube.com/watch?v=${s.id}"
                }
                // The cloud library keeps only covers from a few trusted hosts, so the others are left out.
                val cover = s.cover?.takeIf { it.startsWith("https://") }
                tracks.put(k, JSONObject().put("id", k).put("title", s.title).put("artist", s.artist).put("album", s.album)
                    .put("duration", s.seconds.toDouble()).put("source", source)
                    .put("platform", platform).put("cover", cover ?: JSONObject.NULL))
            }
            return k
        }

        // Songs the phone cannot play stay as the cloud has them.
        for (k in oldTracks.keys()) oldTracks.optJSONObject(k)?.takeIf { !isYoutube(it) }?.let { tracks.put(k, it) }
        fun foreign(ids: JSONArray?): List<String> = (0 until (ids?.length() ?: 0)).map { ids!!.optString(it) }.filter { tracks.has(it) && !isYoutube(tracks.getJSONObject(it)) }

        // SoundCloud songs stay on this phone: the cloud library has no address for them it would accept.
        fun syncable(s: Song) = !s.id.startsWith("sc:")
        // Each song once: a Spotify song is both on this phone (played from YouTube) and among the cloud's songs this
        // phone cannot play, and adding it from both sides grew a list on every sync until it passed the size limit.
        val favorites = LinkedHashSet<String>()
        Library.favorites.filter(::syncable).forEach { favorites += add(it) }
        val dislikes = JSONArray()
        Library.dislikes.filter(::syncable).forEach { dislikes.put(add(it)) }
        favorites += foreign(known?.optJSONArray("favorites"))

        val playlists = JSONObject()
        val oldLists = known?.optJSONObject("playlists")
        for (p in Library.playlists) {
            val ids = LinkedHashSet<String>()
            p.songs.filter(::syncable).forEach { ids += add(it) }
            ids += foreign(oldLists?.optJSONObject(p.id)?.optJSONArray("tracks"))
            playlists.put(p.id, JSONObject().put("id", p.id).put("name", p.name).put("tracks", JSONArray(ids.toList())).put("cover", p.cover))
        }

        val history = JSONArray()
        val old = known?.optJSONArray("history")
        for (i in 0 until (old?.length() ?: 0)) {
            val e = old!!.optJSONObject(i) ?: continue
            if (tracks.has(e.optString("track_id")) && !isYoutube(tracks.getJSONObject(e.optString("track_id")))) history.put(e)
        }
        Library.events.filter { syncable(it.song) }.forEach { history.put(JSONObject().put("track_id", add(it.song)).put("started_at", it.at)) }

        // The server takes at most 3000 plays; the newest are kept.
        val recent = JSONArray()
        for (i in maxOf(0, history.length() - 3000) until history.length()) recent.put(history.get(i))
        val snapshot = JSONObject().put("tracks", tracks).put("playlists", playlists).put("favorites", JSONArray(favorites.toList())).put("dislikes", dislikes).put("history", recent)
        // The skin picked in Custom travels with the library; the newest pick wins on every device.
        context?.let { c -> Skins.savedAt(c).takeIf { it > 0 }?.let { at -> snapshot.put("prefs", JSONObject().put("skin", Skins.current.id).put("effects", Skins.effects).put("lang", Skins.language(c)).put("at", at)) } }
        return snapshot
    }
}
