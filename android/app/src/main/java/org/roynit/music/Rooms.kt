package org.roynit.music

import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import androidx.media3.common.Player
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

/**
 * Groups and their voice channels, the same ones as on the PC app. A voice channel is a listening room: the first one in
 * (the host) picks the music, and everyone in it hears it in step. The room is shared as a clock (the server time the song
 * would have been at 0:00, or where it was paused), so each device works out where to be by itself.
 *
 * One account is in one room on one device: joining from the PC moves the place there, and this phone steps out and goes
 * back to what it was playing before.
 */
object Rooms {
    private val main = Handler(Looper.getMainLooper())
    private var device = ""

    /** The groups as `GET /groups` gives them. */
    var groups = JSONArray()
        private set
    var loaded = false
        private set

    /** The voice channel this phone is in, its name and its group's name. */
    var channel: String? = null
        private set
    var channelName = ""
        private set
    var groupName = ""
        private set

    /** The room as the server last described it. */
    var room: JSONObject? = null
        private set
    val inRoom get() = channel != null

    /** Called on the main thread whenever the groups or the room change. */
    val listeners = LinkedHashSet<() -> Unit>()

    /** Shows a group's page, or with null the voice channel this phone is in (set by the main screen). */
    var show: ((String?) -> Unit)? = null

    /** Something to tell the user once (moved to another device, an error). */
    var say: ((String) -> Unit)? = null

    private var poller = 0
    private var offset = 0L // server clock minus this phone's clock, in ms

    // What was playing before joining, given back on leaving.
    private class Saved(val songs: List<Song>, val index: Int, val position: Long, val playing: Boolean, val repeat: Int)
    private var saved: Saved? = null

    fun init(context: Context) {
        if (device.isNotEmpty()) return
        val prefs = context.applicationContext.getSharedPreferences("roy_rooms", Context.MODE_PRIVATE)
        device = prefs.getString("device", null) ?: ("phone-" + UUID.randomUUID().toString().replace("-", "")).also { prefs.edit().putString("device", it).apply() }
    }

    private fun changed() = listeners.toList().forEach { it() }

    private fun failed(reply: JSONObject): Boolean {
        val error = reply.optString("error")
        if (error.isNotEmpty()) say?.invoke(error)
        return error.isNotEmpty()
    }

    // ---- groups ----

    private fun take(reply: JSONObject) {
        reply.optJSONArray("groups")?.let { groups = it; loaded = true; Snapshot.write("groups", it) }
    }

    /** The groups seen last time, shown until the first answer arrives. */
    fun restore() {
        if (!loaded) Snapshot.array("groups")?.let { groups = it }
    }

    fun load(done: (() -> Unit)? = null) {
        if (!Account.signedIn) return
        Thread {
            val reply = Account.call("GET", "/groups")
            main.post { if (!reply.has("error")) take(reply); changed(); done?.invoke() }
        }.start()
    }

    fun group(id: String): JSONObject? = (0 until groups.length()).map { groups.getJSONObject(it) }.firstOrNull { it.optString("id") == id }

    /** Runs a group request and takes the new list it answers with; [done] gets the reply when it worked. */
    fun change(method: String, path: String, body: JSONObject? = null, done: ((JSONObject) -> Unit)? = null) {
        Thread {
            val reply = Account.call(method, path, body)
            main.post {
                if (!failed(reply)) { take(reply); done?.invoke(reply) }
                changed()
            }
        }.start()
    }

    // ---- the room ----

    fun join(channelId: String, name: String, group: String) {
        if (channel == channelId) return
        if (channel != null) stepOut(false)
        val c = Playback.controller
        if (saved == null && c != null) {
            saved = Saved((0 until c.mediaItemCount).map { c.getMediaItemAt(it).toSong() }, c.currentMediaItemIndex.coerceAtLeast(0), c.currentPosition, c.playWhenReady, c.repeatMode)
            c.repeatMode = Player.REPEAT_MODE_OFF
            c.pause()
        }
        channel = channelId
        channelName = name
        groupName = group
        room = null
        loadedTrack = ""
        endedFor = ""
        fillFor = ""
        fill = emptyList()
        localPause = false
        changed()
        val gen = ++poller
        Thread {
            val first = Account.call("POST", "/voice/$channelId/join?device=$device")
            if (first.has("error")) {
                main.post { if (gen == poller) { failed(first); stepOut(true) } }
                return@Thread
            }
            main.post { if (gen == poller) apply(first) }
            var version = first.optInt("version")
            var misses = 0
            while (gen == poller) {
                val reply = Account.call("GET", "/voice/$channelId?device=$device&version=$version")
                if (gen != poller) break
                if (reply.has("error")) {
                    // The channel or the group is gone, or the network is down for a while.
                    if (++misses >= 3 || reply.optString("error").contains("gone")) { main.post { if (gen == poller) { failed(reply); stepOut(true) } }; break }
                    Thread.sleep(2_000)
                    continue
                }
                misses = 0
                version = reply.optInt("version")
                main.post { if (gen == poller) apply(reply) }
                if (!reply.optBoolean("present")) break
            }
        }.start()
        main.removeCallbacks(tick)
        main.post(tick)
    }

    fun leave() {
        val ch = channel ?: return
        Thread { Account.call("POST", "/voice/$ch/leave?device=$device") }.start()
        stepOut(true)
    }

    /** Out of the room here (the server is told by [leave]); the music from before comes back when [restore]. */
    private fun stepOut(restore: Boolean) {
        poller++
        channel = null
        room = null
        main.removeCallbacks(tick)
        if (restore) restorePlayback()
        load()
        changed()
    }

    private fun restorePlayback() {
        val s = saved ?: return
        saved = null
        val c = Playback.controller ?: return
        c.repeatMode = s.repeat
        if (s.songs.isEmpty()) { c.clearMediaItems(); return }
        c.setMediaItems(s.songs.map(Song::toItem), s.index.coerceIn(0, s.songs.size - 1), s.position)
        c.prepare()
        if (s.playing) c.play() else c.pause()
    }

    private fun apply(reply: JSONObject) {
        offset = reply.optLong("now_ms") - System.currentTimeMillis()
        if (!reply.optBoolean("present")) {
            if (!reply.isNull("replaced")) {
                say?.invoke(tr("You joined a voice channel on another device, so this phone left it."))
                stepOut(true)
            } else {
                // Dropped for being quiet too long (no network for a while): take the place back.
                val ch = channel ?: return
                channel = null
                join(ch, channelName, groupName)
            }
            return
        }
        room = reply
        changed()
        sync()
    }

    val isHost get() = room?.let { it.optString("host") == Account.profile.optString("id") } == true

    /** Where the room's song is now, in ms. */
    fun position(): Long {
        val r = room ?: return 0
        val at = if (r.isNull("paused_at_ms")) System.currentTimeMillis() + offset else r.optLong("paused_at_ms")
        return (at - r.optLong("started_ms")).coerceAtLeast(0)
    }

    // ---- host controls and requests ----

    /** A song as the room shares it, or null for songs only this app can play (Spotify, SoundCloud). */
    fun trackOf(song: Song): JSONObject? {
        if (song.id.startsWith("sp:") || song.id.startsWith("sc:")) return null
        return JSONObject().put("id", "ytmusic:" + song.id).put("title", song.title).put("artist", song.artist)
            .put("cover", song.cover ?: "").put("duration", song.seconds.toDouble()).put("source", "https://music.youtube.com/watch?v=" + song.id)
    }

    fun songOf(track: JSONObject): Song? {
        val id = Uri.parse(track.optString("source")).getQueryParameter("v") ?: return null
        return Song(id, track.optString("title"), track.optString("artist"), track.str("cover").ifEmpty { null }, track.optDouble("duration", 0.0).toLong(), platform = "ytmusic")
    }

    private fun tracksOf(songs: List<Song>) = JSONArray().apply { songs.mapNotNull(::trackOf).forEach { put(it) } }

    fun control(action: String, songs: List<Song> = emptyList(), extra: JSONObject = JSONObject()) {
        val ch = channel ?: return
        if (songs.isNotEmpty() && songs.none { trackOf(it) != null }) { say?.invoke(tr("Only YouTube Music songs can be played in a voice channel.")); return }
        val body = extra.put("action", action).put("tracks", tracksOf(songs))
        Thread {
            val reply = Account.call("POST", "/voice/$ch/control?device=$device", body)
            main.post { if (channel == ch && !failed(reply)) apply(reply) }
        }.start()
    }

    fun request(song: Song) {
        val ch = channel ?: return
        val track = trackOf(song) ?: run { say?.invoke(tr("Only YouTube Music songs can be played in a voice channel.")); return }
        Thread {
            val reply = Account.call("POST", "/voice/$ch/requests?device=$device", JSONObject().put("track", track))
            main.post { if (channel == ch && !failed(reply)) { say?.invoke(tr("Asked the host to play {}", song.title)); apply(reply) } }
        }.start()
    }

    fun answer(id: Long, accept: Boolean) {
        val ch = channel ?: return
        Thread {
            val reply = Account.call("POST", "/voice/$ch/requests/$id?device=$device", JSONObject().put("accept", accept))
            main.post { if (channel == ch && !failed(reply)) apply(reply) }
        }.start()
    }

    // ---- keeping the player in step with the room ----

    private var loadedTrack = ""   // the room song the player was given
    private var ourMove = 0L       // when this code last moved the player, so the user's own moves can be told apart
    private var localPause = false // a listener (not the host) paused their own sound
    private var endedFor = ""      // the song "next" was already sent for
    private var fillFor = ""
    private var fill = emptyList<Song>()
    private val played = LinkedHashSet<String>()
    private var wanted = false     // play or pause, as this code last told the player
    private var lastPos = 0L
    private var lastTick = 0L

    private val tick = object : Runnable {
        override fun run() {
            if (channel == null) return
            sync()
            main.postDelayed(this, 500)
        }
    }

    private fun sync() {
        val r = room ?: return
        val c = Playback.controller ?: return
        val track = r.optJSONObject("track")
        val song = track?.let(::songOf)
        val now = System.currentTimeMillis()
        if (song == null) {
            if (loadedTrack.isNotEmpty() && c.isPlaying) { ourMove = now; c.pause() }
            return
        }
        val paused = !r.isNull("paused_at_ms")
        val expected = position()
        if (c.currentMediaItem?.mediaId != song.id || loadedTrack != song.id) {
            loadedTrack = song.id
            localPause = false
            played += song.id
            ourMove = now
            Playback.sourceName = groupName.ifEmpty { tr("Voice channel") } + " · " + channelName
            c.setMediaItems(listOf(song.toItem()), 0, expected)
            c.prepare()
            c.playWhenReady = !paused
            wanted = !paused
            return
        }
        val ready = c.playbackState == Player.STATE_READY
        val ours = now - ourMove < 3_000
        // A jump in the player's position that time does not explain is someone dragging the slider.
        val jumped = lastTick > 0 && kotlin.math.abs((c.currentPosition - lastPos) - (now - lastTick)) > 3_000
        lastPos = c.currentPosition
        lastTick = now
        // The listener pressed play or pause on the player itself (the notification, the full player, a headset).
        if (c.playWhenReady != wanted && !ours) {
            wanted = c.playWhenReady
            if (isHost) { control(if (c.playWhenReady) "resume" else "pause"); ourMove = now; return }
            localPause = !c.playWhenReady
        }
        // Checked whether or not the player is ready: right after a seek it is buffering.
        if (!ours) {
            if (isHost && jumped && !paused) {
                // The host dragged the slider: everyone goes there.
                control("seek", extra = JSONObject().put("position_ms", c.currentPosition))
                ourMove = now
                return
            }
        }
        if (paused && c.playWhenReady) { ourMove = now; wanted = false; c.pause() }
        if (!paused && !c.playWhenReady && !localPause) { ourMove = now; wanted = true; c.play() }
        if (ready && kotlin.math.abs(c.currentPosition - expected) > 2_500 && (now - ourMove > 1_000 || paused)) { ourMove = now; c.seekTo(expected) }
        if (isHost) hostNext(r, track, song, c, expected)
    }

    /** The host's phone moves the room on when the song ends, with songs like it ready for when the queue runs out. */
    private fun hostNext(r: JSONObject, track: JSONObject, song: Song, c: Player, expected: Long) {
        if (!r.isNull("paused_at_ms")) return
        val length = c.duration.takeIf { it > 0 } ?: (track.optDouble("duration", 0.0) * 1000).toLong()
        val queueEmpty = (r.optJSONArray("queue")?.length() ?: 0) == 0
        if (queueEmpty && length > 0 && length - expected < 40_000 && fillFor != song.id) {
            fillFor = song.id
            fill = emptyList()
            Thread {
                val found = runCatching { suggestionsOf(JSONObject(Core.radio(song.id, 20))) }.getOrDefault(emptyList())
                main.post { if (fillFor == song.id) fill = found.filter { it.id !in played }.take(10) }
            }.start()
        }
        val ended = c.playbackState == Player.STATE_ENDED || (length > 0 && expected >= length - 600)
        // With nothing queued, wait a few seconds for the suggestions rather than letting the room fall silent.
        if (ended && endedFor != song.id && (!queueEmpty || fill.isNotEmpty() || expected >= length + 8_000)) {
            endedFor = song.id
            control("next", if (queueEmpty) fill else emptyList(), JSONObject().put("current", track.optString("id")))
        }
    }
}
