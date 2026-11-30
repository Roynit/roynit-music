package org.roynit.music

import android.app.Application

/** Runs before any screen: the chosen skin has to be in place before the first view is built. */
class RoyApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Skins.load(this)
    }
}
