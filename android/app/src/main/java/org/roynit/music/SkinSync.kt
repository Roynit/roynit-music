package org.roynit.music

import android.content.Context

/** The chosen skin travels with the account library, so every device signed in to the account looks the same. */
object SkinSync {
    fun later(context: Context) = Sync.later()
}
