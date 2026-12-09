package org.roynit.music

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

/** The last friends and groups answers, kept on the phone so the Friends tab can draw at once and refresh behind. */
object Snapshot {
    private var prefs: android.content.SharedPreferences? = null

    fun init(context: Context) {
        if (prefs == null) prefs = context.applicationContext.getSharedPreferences("roy_snapshot", Context.MODE_PRIVATE)
    }

    // Kept per account, so a different sign-in never shows someone else's list.
    private fun key(name: String) = name + ":" + Account.profile.optString("id")

    fun write(name: String, value: Any) {
        if (Account.profile.optString("id").isEmpty()) return
        prefs?.edit()?.putString(key(name), value.toString())?.apply()
    }

    fun object_(name: String): JSONObject? = runCatching { JSONObject(prefs?.getString(key(name), null) ?: return null) }.getOrNull()

    fun array(name: String): JSONArray? = runCatching { JSONArray(prefs?.getString(key(name), null) ?: return null) }.getOrNull()
}
