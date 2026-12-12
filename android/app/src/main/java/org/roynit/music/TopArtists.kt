package org.roynit.music

import android.os.Handler
import android.os.Looper
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/** The artists a person plays most: yours go to the Dang Worker, a friend's are read back for their profile. */
object TopArtists {
    private const val BASE = "https://roynit.dangz.org/api/dang"
    private const val REFRESH = 600_000L
    private val known = HashMap<String, Pair<List<Pair<String, Int>>, Long>>()
    private val asked = HashSet<String>()
    private val main = Handler(Looper.getMainLooper())
    private var sent: List<Pair<String, Int>>? = null
    private var lastTry = 0L

    fun of(id: String): List<Pair<String, Int>> = synchronized(this) { known[id]?.first }.orEmpty()

    /** Fetches [id]'s list when it is not known yet or is stale; [then] runs on the main thread once it has arrived. */
    fun need(id: String, then: () -> Unit) {
        synchronized(this) {
            val entry = known[id]
            if ((entry != null && System.currentTimeMillis() - entry.second < REFRESH) || !asked.add(id)) return
        }
        Thread {
            val list = runCatching {
                val http = URL("$BASE/artists?id=$id").openConnection() as HttpURLConnection
                http.connectTimeout = 10_000
                http.readTimeout = 15_000
                if (http.responseCode !in 200..299) return@runCatching null
                val rows = JSONObject(http.inputStream.bufferedReader().readText()).optJSONArray("artists") ?: JSONArray()
                (0 until rows.length()).map { rows.getJSONObject(it) }.map { it.optString("name") to it.optInt("count") }.filter { it.first.isNotEmpty() }
            }.getOrNull()
            synchronized(this) {
                asked.remove(id)
                // Keep what we had if the server could not be reached, and ask again in a minute.
                known[id] = (list ?: known[id]?.first.orEmpty()) to (System.currentTimeMillis() - if (list == null) REFRESH - 60_000L else 0L)
            }
            main.post(then)
        }.start()
    }

    /** The artists played most in the last 250 plays, most played first. */
    fun mine(take: Int = 6): List<Pair<String, Int>> {
        val counts = HashMap<String, Int>()
        Library.history.take(250).forEach { if (it.artist.isNotBlank()) counts.merge(it.artist.trim(), 1, Int::plus) }
        return counts.entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key }).take(take).map { it.key to it.value }
    }

    /** Sends my list when it has changed, at most once a minute. Cheap to call often. */
    fun publish() {
        val token = Account.bearer ?: return
        val list = mine()
        synchronized(this) {
            if (list.isEmpty() || list == sent || System.currentTimeMillis() - lastTry < 60_000L) return
            lastTry = System.currentTimeMillis()
            sent = list
        }
        Thread {
            val ok = runCatching {
                val http = URL("$BASE/artists/me").openConnection() as HttpURLConnection
                http.requestMethod = "PUT"
                http.connectTimeout = 10_000
                http.readTimeout = 15_000
                http.doOutput = true
                http.setRequestProperty("Content-Type", "application/json")
                http.setRequestProperty("Authorization", "Bearer $token")
                val rows = JSONArray().also { a -> list.forEach { a.put(JSONObject().put("name", it.first).put("count", it.second)) } }
                http.outputStream.use { it.write(JSONObject().put("artists", rows).toString().toByteArray()) }
                http.responseCode in 200..299
            }.getOrDefault(false)
            if (!ok) synchronized(this) { sent = null }
        }.start()
    }
}
