package org.roynit.music

import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/** "Dang's" shelf: songs the admin account hosts for everyone. They play straight from our own link, with the lyrics typed in by the admin. */
object Dang {
    private const val BASE = "https://roynit.dangz.org/api/dang"
    private val idPattern = Regex("^dang:[0-9a-f]{16}$")

    @Volatile var songs: List<Song> = emptyList()
        private set
    private val lyrics = HashMap<String, String>()

    fun isShelf(id: String) = idPattern.matches(id)

    /** The address a shelf song plays from; never anything but our own host. */
    fun audioUrl(id: String) = "$BASE/audio/${id.removePrefix("dang:")}"

    /** Asks the server for the shelf. Call off the main thread; false when it could not be read. */
    fun fetch(): Boolean = runCatching {
        val http = URL("$BASE/tracks").openConnection() as HttpURLConnection
        http.connectTimeout = 10_000
        http.readTimeout = 20_000
        val reply = JSONObject(http.inputStream.bufferedReader().use { it.readText() })
        val list = reply.optJSONArray("tracks") ?: JSONArray()
        val found = ArrayList<Song>()
        val words = HashMap<String, String>()
        for (i in 0 until list.length()) {
            val t = list.getJSONObject(i)
            val id = "dang:" + t.optString("id")
            if (!isShelf(id)) continue
            found += Song(id, t.optString("title"), t.optString("artist"), t.optString("cover").takeIf { it.startsWith("https://") },
                t.optDouble("duration", 0.0).toLong(), album = t.optString("album"), platform = "dang")
            words[id] = t.optString("lyrics")
        }
        synchronized(lyrics) { lyrics.clear(); lyrics.putAll(words) }
        songs = found
        true
    }.getOrDefault(false)

    /** The lyrics reply the player expects ({"lines":[{"time","text"}],"text"}), or null when this is not a shelf song or has none. */
    fun lyricsReply(id: String): JSONObject? {
        val text = synchronized(lyrics) { lyrics[id] }?.takeIf { it.isNotBlank() } ?: return null
        val stamp = Regex("^\\[(\\d+):(\\d+(?:\\.\\d+)?)](.*)$")
        val lines = JSONArray()
        for (raw in text.lines()) {
            val m = stamp.find(raw.trim()) ?: continue
            lines.put(JSONObject().put("time", m.groupValues[1].toDouble() * 60 + m.groupValues[2].toDouble()).put("text", m.groupValues[3].trim()))
        }
        return JSONObject().put("lines", lines).put("text", text)
    }
}
