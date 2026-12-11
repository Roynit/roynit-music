package org.roynit.music

import android.app.Activity
import android.graphics.Color
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.Toast

/**
 * The menu that slides in from the left when you tap your picture, like Spotify's: your profile, listening stats,
 * what you played lately, updates, and settings. Moving it is a translation only, so it costs the CPU nothing.
 */
class DrawerView(private val activity: Activity, private val go: (Int) -> Unit, private val recents: () -> Unit, private val shop: () -> Unit) : FrameLayout(activity) {
    private val scrim = View(activity).apply { setBackgroundColor(0xAA000000.toInt()); alpha = 0f; setOnClickListener { close() } }
    private val panel = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        setBackgroundColor(Ui.SURFACE)
        isClickable = true
        setPadding(activity.dp(12), activity.dp(16), activity.dp(12), activity.dp(16))
    }
    private val width = (activity.resources.displayMetrics.widthPixels * 0.85f).toInt()
    val isOpen get() = visibility == View.VISIBLE

    init {
        visibility = View.GONE
        addView(scrim, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        addView(panel, LayoutParams(width, ViewGroup.LayoutParams.MATCH_PARENT))
    }

    private fun row(icon: Int, text: String, run: () -> Unit) = LinearLayout(activity).apply {
        gravity = Gravity.CENTER_VERTICAL
        setPadding(activity.dp(8), activity.dp(16), activity.dp(8), activity.dp(16))
        background = pressable()
        addView(ImageView(activity).apply { setImageResource(icon); setColorFilter(Ui.TEXT) }, LinearLayout.LayoutParams(activity.dp(26), activity.dp(26)))
        addView(activity.label(17f, Ui.TEXT).apply { this.text = text; setPadding(activity.dp(18), 0, 0, 0) })
        setOnClickListener { close(); run() }
    }

    private fun build() {
        panel.removeAllViews()
        val avatar = ImageView(activity).apply {
            scaleType = ImageView.ScaleType.CENTER_CROP
            background = roundRect(Ui.GREEN, activity.dp(28))
            clipRounded(activity.dp(28))
        }
        val signed = Account.signedIn
        val mine = Account.profile.optString("avatar_url")
        if (signed && mine.isNotEmpty() && mine != "null") Images.load(avatar, mine, activity.dp(56))
        val name = if (signed) Account.name.ifEmpty { tr("You") } else tr("Not signed in")
        panel.addView(LinearLayout(activity).apply {
            gravity = Gravity.CENTER_VERTICAL
            background = roundRect(Ui.RAISED, activity.dp(12))
            setPadding(activity.dp(12), activity.dp(12), activity.dp(12), activity.dp(12))
            addView(avatar, LinearLayout.LayoutParams(activity.dp(56), activity.dp(56)))
            addView(LinearLayout(activity).apply {
                orientation = LinearLayout.VERTICAL
                addView(activity.label(19f, Ui.TEXT, bold = true).apply { text = name })
                addView(activity.label(14f, Ui.MUTED).apply { text = if (signed) tr("View profile") else tr("Sign in") })
            }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = activity.dp(14) })
            setOnClickListener { close(); go(3) }
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = activity.dp(8) })
        panel.addView(row(R.drawable.ic_add, tr("Add account")) { go(3) })
        panel.addView(row(R.drawable.ic_grid, tr("Orbs shop and quests")) { shop() })
        panel.addView(row(R.drawable.ic_stats, tr("Listening stats")) { stats() })
        panel.addView(row(R.drawable.ic_recent, tr("Recents")) { recents() })
        panel.addView(row(R.drawable.ic_palette, tr("Custom")) { CustomScreen.show(activity) })
        panel.addView(row(R.drawable.ic_globe, tr("Language")) { languages() })
        panel.addView(row(R.drawable.ic_megaphone, tr("What's new")) { updates() })
        panel.addView(row(R.drawable.ic_settings, tr("Settings and privacy")) { go(3) })
    }

    private fun languages() {
        val chosen = Skins.language(activity)
        Sheet.show(activity, tr("Language"), "", null, (listOf("" to tr("Follow the phone")) + I18n.LANGUAGES).map { (code, name) ->
            Sheet.Option(name, color = if (code == chosen) Ui.GREEN else Ui.TEXT) { Skins.chooseLanguage(activity, code); activity.recreate() }
        } + if (I18n.code in setOf("en", "vi")) emptyList() else listOf(Sheet.Option(tr("Report a wrong translation"), R.drawable.ic_edit) {
            val page = "https://github.com/Roynit/roynit-music/issues/new?title=Wrong%20translation%20-%20" + I18n.code
            runCatching { activity.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(page))) }
        }))
    }

    fun open() {
        build()
        visibility = View.VISIBLE
        panel.translationX = -width.toFloat()
        panel.animate().translationX(0f).setDuration(220).withLayer().start()
        scrim.animate().alpha(1f).setDuration(220).withLayer().start()
    }

    fun close() {
        if (!isOpen) return
        scrim.animate().alpha(0f).setDuration(160).withLayer().start()
        panel.animate().translationX(-width.toFloat()).setDuration(180).withLayer().withEndAction { visibility = View.GONE }.start()
    }

    /** Plays, hours and favourites worked out from the plays this phone knows (the same list the PC app syncs). */
    private fun stats() {
        val events = Library.events
        val seconds = events.sumOf { it.song.seconds }
        val artist = events.groupingBy { it.song.artist.substringBefore(",").trim() }.eachCount().filterKeys { it.isNotEmpty() }.maxByOrNull { it.value }
        val song = events.groupingBy { it.song.id }.eachCount().maxByOrNull { it.value }?.let { top -> events.first { it.song.id == top.key }.song to top.value }
        val rows = ArrayList<Sheet.Option>()
        rows += Sheet.Option(tr("{} plays, about {}h {}m listened", events.size, seconds / 3600, seconds / 60 % 60)) {}
        rows += Sheet.Option(tr("{} liked songs, {} playlists", Library.favorites.size, Library.playlists.size)) {}
        if (artist != null) rows += Sheet.Option(tr("Top artist: {} ({} plays)", artist.key, artist.value)) {}
        if (song != null) rows += Sheet.Option(tr("Top song: {} ({} plays)", song.first.title, song.second)) {}
        if (events.isEmpty()) rows += Sheet.Option(tr("Play a few songs and your stats appear here.")) {}
        Sheet.show(activity, tr("Listening stats"), tr("From what you have played"), null, rows)
    }

    private fun updates() {
        activity.say(tr("Checking for updates..."))
        Thread {
            val current = activity.packageManager.getPackageInfo(activity.packageName, 0).versionName.orEmpty()
            val release = Updater.check(current)
            activity.runOnUiThread {
                if (release == null) {
                    activity.say(tr("You have the latest version ({}).", current))
                } else {
                    Sheet.show(activity, tr("Update {} is out", release.version), tr("You have {}", current), null, listOf(Sheet.Option(tr("Download and install"), R.drawable.ic_download) {
                        activity.say(tr("Downloading..."))
                        Thread {
                            val problem = Updater.install(activity, release)
                            if (problem != null) activity.runOnUiThread { activity.say(problem) }
                        }.start()
                    }))
                }
            }
        }.start()
    }
}
