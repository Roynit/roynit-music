package org.roynit.music

import android.content.Context
import android.graphics.Color
import android.graphics.drawable.ClipDrawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.LayerDrawable
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.animation.DecelerateInterpolator
import android.widget.BaseAdapter
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.ScrollView
import android.widget.TextView
import androidx.media3.common.C
import androidx.media3.common.Player
import org.json.JSONObject

/**
 * The full player, laid out like Spotify's: "Playing from" at the top, the cover edge to edge, the song and a
 * heart, a thin seek bar, big controls, and below the fold the lyrics and what is next. Everything is tinted with
 * the cover's colour. It slides up over the other screens and can be dragged back down; everything that moves is a
 * translation or a fade, which the GPU does on its own.
 */
class NowPlayingView(context: Context, private val host: SongHost, private val onClose: () -> Unit) : FrameLayout(context) {
    private val c = context
    private val cover = ImageView(c).apply {
        scaleType = ImageView.ScaleType.CENTER_CROP
        background = roundRect(Ui.RAISED, c.dp(8))
        clipRounded(c.dp(8))
        elevation = c.dp(12).toFloat()
    }
    private val title = c.label(22f, Ui.TEXT, bold = true)
    private val artist = c.label(16f, Skins.overlay(0xCC))
    private val heart = c.icon(R.drawable.ic_heart_outline, Ui.TEXT, 48, 11)
    private val dislike = c.icon(R.drawable.ic_dislike, Ui.TEXT, 48, 11)
    private val seek = Scrubber(c)
    private val elapsed = c.label(12f, Skins.overlay(0xB3))
    private val remaining = c.label(12f, Skins.overlay(0xB3))
    private val shuffle = c.icon(R.drawable.ic_shuffle, Ui.TEXT, 48, 11)
    private val prev = c.icon(R.drawable.ic_prev, Ui.TEXT, 56, 12)
    private val play = ImageView(c).apply {
        setImageResource(R.drawable.ic_play)
        setColorFilter(Ui.CHROME)
        setPadding(c.dp(16), c.dp(16), c.dp(16), c.dp(16))
        background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(Ui.TEXT) }
        isClickable = true
    }
    private val next = c.icon(R.drawable.ic_next, Ui.TEXT, 56, 12)
    private val repeat = c.icon(R.drawable.ic_repeat, Ui.TEXT, 48, 11)
    private val playingFrom = c.label(12f, Ui.TEXT, bold = true).apply { gravity = Gravity.CENTER }
    private val playingKind = c.label(10f, Skins.overlay(0xCC), bold = true)
    private val content = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL }
    private val scroll = ScrollView(c).apply { isVerticalScrollBarEnabled = false; addView(content) }
    private val lyricCard = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL }
    private val lyricPreview = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL }
    private val nextCard = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL }
    private val queueList = ListView(c).apply { divider = null; setBackgroundColor(Ui.BG) }
    private val queuePage = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(Ui.BG); visibility = View.GONE; isClickable = true }
    // Any touch on the lyrics page brings the bar and buttons back for a while.
    private val lyricsPage = object : FrameLayout(c) {
        override fun dispatchTouchEvent(ev: android.view.MotionEvent): Boolean { showControls(); return super.dispatchTouchEvent(ev) }
    }.apply { visibility = View.GONE; isClickable = true }
    private val sceneNote = c.label(13f, Ui.TEXT).apply {
        visibility = View.GONE
        setPadding(c.dp(14), c.dp(6), c.dp(14), c.dp(6))
        background = roundRect(0x99000000.toInt(), c.dp(14))
    }
    private lateinit var lyricControls: LinearLayout
    private val hideControls = Runnable {
        for (v in listOf(lyricSeek, lyricControls)) v.animate().alpha(0f).setDuration(300).withEndAction { v.visibility = View.INVISIBLE }.start()
    }
    private val sceneVideo = SceneVideo(c).apply { visibility = View.GONE }
    // The listener's own picture behind the lyrics, dimmed so the words read; decoded once per file.
    private val pictureView = android.widget.ImageView(c).apply {
        visibility = View.GONE
        scaleType = android.widget.ImageView.ScaleType.CENTER_CROP
        setColorFilter(0x8C000000.toInt(), android.graphics.PorterDuff.Mode.SRC_ATOP)
    }
    private var pictureShown = ""
    private var backdrop: SkinBackdrop? = null   // a background drawn by the app (city, rain, stars ...)
    private var backdropShown = ""
    private lateinit var lyricsColumn: LinearLayout
    private val lyricsList = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; setPadding(c.dp(24), c.dp(8), c.dp(24), c.dp(200)) }
    private val lyricsScroll = ScrollView(c).apply { isVerticalScrollBarEnabled = false; addView(lyricsList) }
    private val queueAdapter = QueueAdapter()
    private val lyricsTitle = c.label(14f, Ui.TEXT, bold = true)
    private val lyricSeek = Scrubber(c)
    private val lyricPlay = ImageView(c).apply {
        setImageResource(R.drawable.ic_play)
        setColorFilter(Ui.CHROME)
        setPadding(c.dp(12), c.dp(12), c.dp(12), c.dp(12))
        background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(Ui.TEXT) }
        isClickable = true
    }
    private val lyricsArtist = c.label(12f, Skins.overlay(0xCC))
    private var dragging = false
    private var startY = 0f
    private var shown = false
    private var tone = Skins.shade(0x3A)
    private val slop = ViewConfiguration.get(c).scaledTouchSlop

    // lyrics state
    private val lyricTimes = ArrayList<Double>()
    private val lyricTexts = ArrayList<String>()
    private var lyricsFor: String? = null
    private var lyricsReady = false
    private var activeLine = -1
    private var plainLyrics = ""

    /** Spotify shows the line being sung right under the cover, above the title. */
    private val lyricTeaser = c.label(17f, Ui.TEXT, bold = true, lines = 2).apply { visibility = View.GONE }
    private var teaserLine = -2

    // Word mode: when a provider has word timings, the words of the line being sung light up one by one.
    private class LyricWord(val time: Double, val text: String)
    private val lyricWords = ArrayList<List<LyricWord>>()
    private val prefs = c.getSharedPreferences("roy", android.content.Context.MODE_PRIVATE)
    private var wordMode = prefs.getBoolean("lyric_words", true)
    private var sungWords = -1
    private val wordChip = c.label(12f, Ui.TEXT, bold = true).apply {
        text = tr("Words")
        gravity = Gravity.CENTER
        setPadding(c.dp(8), c.dp(6), c.dp(8), c.dp(6))
    }
    private val wordTick = object : Runnable {
        override fun run() {
            if (stageOn) drawStage() else highlightWords()
            if (lyricsPage.visibility == View.VISIBLE && (stageOn || wordMode && lyricWords.any { it.isNotEmpty() })) postOnAnimation(this)
        }
    }

    // A lyric effect from the shop takes the place of the list: the line being sung alone, drawn by the effect.
    private val lyricStage = LyricStage(c).apply { visibility = View.GONE }
    private var stageOn = false

    private fun drawStage() {
        val position = (Playback.controller?.currentPosition ?: return) / 1000.0
        // From the position, not activeLine: that one is only refreshed now and then, too late for the effects' timing.
        val line = lyricTimes.indexOfLast { it <= position }
        val words = lyricWords.getOrNull(line)?.takeIf { it.isNotEmpty() }?.map { LyricStage.Word(it.time, it.text.trim()) }
            ?: lyricTexts.getOrNull(line)?.let { text ->
                // No word timings: spread the words over the line, as the PC app does.
                val parts = text.split(' ').filter { it.isNotBlank() }
                val start = lyricTimes[line]
                val span = minOf((lyricTimes.getOrNull(line + 1) ?: (start + 4)) - start, parts.size * 0.55) * 0.9
                parts.mapIndexed { i, w -> LyricStage.Word(start + span * i / parts.size.coerceAtLeast(1), w) }
            }
            ?: emptyList()
        lyricStage.show(words.filter { it.text.isNotEmpty() }, lyricTimes.getOrNull(line + 1), position)
    }

    init {
        setBackgroundColor(Ui.BG)
        visibility = GONE
        isClickable = true
        val pad = c.dp(24)

        val top = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(c.icon(R.drawable.ic_chevron_down, Ui.TEXT, 48, 11).apply { setOnClickListener { close() } })
            addView(
                LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    gravity = Gravity.CENTER
                    addView(playingKind.apply { gravity = Gravity.CENTER; letterSpacing = 0.08f })
                    addView(playingFrom.apply { setPadding(0, c.dp(2), 0, 0) })
                },
                LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
            )
            addView(c.icon(R.drawable.ic_more, Ui.TEXT, 48, 11).apply { setOnClickListener { moreMenu(it) } })
        }
        val info = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(
                LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(title)
                    addView(artist.apply { setPadding(0, c.dp(3), 0, 0); setOnClickListener { Playback.song?.let { s -> close(); host.openArtist(s.artist.substringBefore(",")) } } })
                },
                LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
            )
            addView(dislike.apply {
                setOnClickListener {
                    val song = Playback.song ?: return@setOnClickListener
                    c.say(if (Playback.dislike(song)) tr("Got it. We will not suggest this song again") else tr("Dislike removed"))
                }
            })
            addView(heart.apply { setOnClickListener { Playback.song?.let(Library::toggleFavorite) } })
        }
        seek.onScrub = { value, done ->
            elapsed.text = clock(value.toLong())
            if (done) Playback.controller?.seekTo(value.toLong())
        }
        val times = LinearLayout(c).apply {
            addView(elapsed, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(remaining)
            setPadding(c.dp(4), 0, c.dp(4), 0)
        }
        val controls = LinearLayout(c).apply {
            gravity = Gravity.CENTER
            addView(shuffle.apply { setOnClickListener { Playback.controller?.let { it.shuffleModeEnabled = !it.shuffleModeEnabled } } })
            addView(prev.apply { setOnClickListener { Playback.controller?.seekToPreviousMediaItem() } }, LinearLayout.LayoutParams(c.dp(56), c.dp(56)).apply { marginStart = c.dp(10) })
            addView(play.apply { setOnClickListener { Playback.toggle() } }, LinearLayout.LayoutParams(c.dp(68), c.dp(68)).apply { setMargins(c.dp(10), 0, c.dp(10), 0) })
            addView(next.apply { setOnClickListener { Playback.controller?.seekToNextMediaItem() } }, LinearLayout.LayoutParams(c.dp(56), c.dp(56)).apply { marginEnd = c.dp(10) })
            addView(repeat.apply { setOnClickListener { Playback.cycleRepeat() } })
        }
        // Spotify's bottom row: devices on the left, share and the queue on the right.
        val tools = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(c.icon(R.drawable.ic_devices, Skins.overlay(0xCC), 44, 11).apply { setOnClickListener { openConnect() } })
            addView(View(c), LinearLayout.LayoutParams(0, 1, 1f))
            addView(c.icon(R.drawable.ic_share, Skins.overlay(0xCC), 44, 11).apply { setOnClickListener { share() } })
            addView(c.icon(R.drawable.ic_queue, Skins.overlay(0xCC), 44, 11).apply { setOnClickListener { openQueue() } })
        }

        val player = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, 0, pad, c.dp(8))
            addView(top, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, c.dp(56)).apply { setMargins(-c.dp(12), 0, -c.dp(12), 0) })
            addView(cover, LinearLayout.LayoutParams(0, 0))
            addView(lyricTeaser, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(20) })
            addView(info, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(20) })
            addView(seek, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { setMargins(-c.dp(8), c.dp(10), -c.dp(8), 0) })
            addView(times)
            addView(controls, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(10) })
            addView(tools, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(8) })
        }
        content.addView(player)

        // Below the fold: lyrics and what plays next, as rounded cards in the cover's colour.
        lyricCard.apply {
            setPadding(c.dp(18), c.dp(16), c.dp(18), c.dp(18))
            addView(LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                addView(c.label(16f, Ui.TEXT, bold = true).apply { text = tr("Lyrics preview") }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            })
            addView(lyricPreview, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(14) })
            addView(c.label(13f, Ui.CHROME, bold = true).apply {
                text = tr("Show lyrics")
                background = roundRect(Ui.TEXT, c.dp(16))
                setPadding(c.dp(16), c.dp(8), c.dp(16), c.dp(8))
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(16) })
            setOnClickListener { openLyrics() }
        }
        content.addView(lyricCard, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { setMargins(c.dp(16), c.dp(8), c.dp(16), 0) })
        nextCard.apply {
            background = roundRect(Ui.SURFACE, c.dp(10))
            setPadding(c.dp(18), c.dp(16), c.dp(18), c.dp(16))
        }
        content.addView(nextCard, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { setMargins(c.dp(16), c.dp(14), c.dp(16), c.dp(32)) })

        addView(scroll, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        buildQueuePage()
        buildLyricsPage()
    }

    // ---- the queue page ----

    private fun buildQueuePage() {
        queueList.adapter = queueAdapter
        queueList.setOnItemClickListener { _, _, position, _ -> Playback.controller?.seekTo(position, 0) }
        val bar = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(c.dp(4), c.dp(8), c.dp(16), c.dp(8))
            addView(c.icon(R.drawable.ic_chevron_down, Ui.TEXT, 48, 11).apply { setOnClickListener { closeQueue() } })
            addView(c.label(18f, Ui.TEXT, bold = true).apply { text = tr("Queue"); gravity = Gravity.CENTER }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(View(c), LinearLayout.LayoutParams(c.dp(48), 1))
        }
        queuePage.addView(bar)
        queuePage.addView(queueList, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        addView(queuePage, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
    }

    private fun openQueue() {
        queueAdapter.notifyDataSetChanged()
        queueList.setSelection(Playback.controller?.currentMediaItemIndex ?: 0)
        queuePage.alpha = 0f
        queuePage.visibility = View.VISIBLE
        queuePage.animate().alpha(1f).setDuration(180).withLayer().start()
    }

    private fun closeQueue() {
        queuePage.animate().alpha(0f).setDuration(140).withLayer().withEndAction { queuePage.visibility = View.GONE }.start()
    }

    // ---- the lyrics page: big words on the cover's colour, the line being sung in white ----

    private fun buildLyricsPage() {
        val bar = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(c.dp(4), c.dp(8), c.dp(16), c.dp(8))
            addView(c.icon(R.drawable.ic_chevron_down, Ui.TEXT, 48, 11).apply { setOnClickListener { closeLyrics() } })
            addView(
                LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    gravity = Gravity.CENTER
                    addView(lyricsTitle.apply { gravity = Gravity.CENTER })
                    addView(lyricsArtist.apply { gravity = Gravity.CENTER })
                },
                LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
            )
            addView(wordChip.apply {
                alpha = if (wordMode) 1f else 0.5f
                background = roundRect(Skins.overlay(0x33), c.dp(14))
                setOnClickListener {
                    wordMode = !wordMode
                    prefs.edit().putBoolean("lyric_words", wordMode).apply()
                    alpha = if (wordMode) 1f else 0.5f
                    sungWords = -1
                    if (wordMode) { removeCallbacks(wordTick); post(wordTick) } else showPlainActive()
                }
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT))
            addView(c.label(12f, Ui.TEXT, bold = true).apply {
                text = tr("Style")
                contentDescription = tr("Lyrics style")
                gravity = Gravity.CENTER
                setPadding(c.dp(12), c.dp(6), c.dp(12), c.dp(6))
                background = roundRect(Skins.overlay(0x33), c.dp(14))
                setOnClickListener {
                    // A video scene turns the phone sideways, so it waits until the sheet is closed.
                    LyricStyle.show(c as android.app.Activity, Playback.song, { if (LyricLook.scene(c, Playback.song) == null) applyScene() }, lyricStage::place) { applyScene() }
                }
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginStart = c.dp(8) })
        }
        val column = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            addView(bar)
            addView(lyricsScroll, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
            addView(lyricStage, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
            // The words are never in the way of the music: a bar and the main buttons stay at the bottom.
            lyricSeek.onScrub = { value, done -> if (done) Playback.controller?.seekTo(value.toLong()) }
            addView(lyricSeek, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { setMargins(c.dp(16), 0, c.dp(16), 0) })
            addView(
                LinearLayout(c).apply {
                    lyricControls = this
                    gravity = Gravity.CENTER
                    setPadding(0, 0, 0, c.dp(12))
                    addView(c.icon(R.drawable.ic_prev, Ui.TEXT, 52, 12).apply { setOnClickListener { Playback.controller?.seekToPreviousMediaItem() } })
                    addView(lyricPlay.apply { setOnClickListener { Playback.toggle() } }, LinearLayout.LayoutParams(c.dp(56), c.dp(56)).apply { setMargins(c.dp(14), 0, c.dp(14), 0) })
                    addView(c.icon(R.drawable.ic_next, Ui.TEXT, 52, 12).apply { setOnClickListener { Playback.controller?.seekToNextMediaItem() } })
                },
            )
        }
        lyricsColumn = column
        lyricsPage.addView(sceneVideo, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        lyricsPage.addView(pictureView, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        lyricsPage.addView(column, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        lyricsPage.setOnApplyWindowInsetsListener { _, insets ->
            val cut = if (android.os.Build.VERSION.SDK_INT >= 28 && sceneVideo.visibility == View.VISIBLE) insets.displayCutout else null
            lyricsColumn.setPadding(cut?.safeInsetLeft ?: 0, 0, cut?.safeInsetRight ?: 0, 0)
            insets
        }
        lyricsPage.addView(sceneNote, LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply { topMargin = c.dp(72) })
        addView(lyricsPage, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
    }

    private fun openLyrics() {
        lyricsTitle.text = title.text
        lyricsArtist.text = artist.text
        lyricsPage.setBackgroundColor(tone)
        redrawLyricsPage()
        lyricsPage.alpha = 0f
        lyricsPage.visibility = View.VISIBLE
        applyScene()
        showControls()
        LyricLook.sync(c) { applyScene() }
        removeCallbacks(wordTick)
        post(wordTick)
        lyricsPage.animate().alpha(1f).setDuration(200).withLayer().start()
    }

    /** Shows the bar and buttons, then fades them out after 3 seconds without a touch. */
    private fun showControls() {
        removeCallbacks(hideControls)
        for (v in listOf(lyricSeek, lyricControls)) if (v.visibility != View.VISIBLE || v.alpha < 1f) {
            v.animate().cancel()
            v.visibility = View.VISIBLE
            v.animate().alpha(1f).setDuration(180).start()
        }
        if (lyricsPage.visibility == View.VISIBLE) postDelayed(hideControls, 3000)
    }

    private fun closeLyrics() {
        removeCallbacks(hideControls)
        lyricsPage.animate().alpha(0f).setDuration(150).withLayer().withEndAction { lyricsPage.visibility = View.GONE; applyScene() }.start()
    }

    /** Shows the song's lyric look. Video scenes want a wide screen: turn sideways and keep the words on their side. */
    fun applyScene() {
        val look = if (lyricsPage.visibility == View.VISIBLE) LyricLook.background(c, Playback.song) else ""
        if (look != backdropShown) {
            backdrop?.let(lyricsPage::removeView)
            backdrop = LyricLook.drawn(c, look)?.also { lyricsPage.addView(it, 0, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)) }
            backdropShown = look
        }
        val picked = if (lyricsPage.visibility == View.VISIBLE) LyricLook.scene(c, Playback.song) else null
        val clip = picked?.let { LyricLook.clip(c, it) { applyScene() } }
        // Until the clip is on the phone the page stays as usual, with a small note on how the download goes.
        sceneNote.text = when (clip) {
            is LyricLook.Clip.Loading -> tr("Downloading background… {}%", (clip.share * 100).toInt())
            is LyricLook.Clip.Failed -> clip.error
            else -> ""
        }
        sceneNote.visibility = if (sceneNote.text.isEmpty()) View.GONE else View.VISIBLE
        val file = (clip as? LyricLook.Clip.Ready)?.file
        val scene = picked?.takeIf { file != null }
        (c as? android.app.Activity)?.requestedOrientation =
            if (scene != null) android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE else android.content.pm.ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
        fullScreen(scene != null)
        val lp = lyricsColumn.layoutParams as LayoutParams
        if (scene == null) {
            sceneVideo.stop()
            sceneVideo.visibility = View.GONE
            lp.width = ViewGroup.LayoutParams.MATCH_PARENT
            lp.gravity = Gravity.NO_GRAVITY
            lp.leftMargin = 0
            lyricsColumn.background = null
            // "Your picture": the phone stays upright, so the words keep the middle across and take the height and size.
            val picture = if (lyricsPage.visibility == View.VISIBLE) LyricLook.picture(c, Playback.song) else null
            if (picture != null) {
                val key = "${picture.file.path}:${picture.file.lastModified()}"
                if (key != pictureShown) {
                    pictureView.tag = null   // a cover still on its way must not land on top
                    pictureView.setImageBitmap(LyricLook.decode(picture.file, resources.displayMetrics.widthPixels))
                    pictureShown = key
                }
                pictureView.visibility = View.VISIBLE
                lyricStage.place(picture.y, picture.size)
                lyricsPage.setBackgroundColor(Color.BLACK)
            } else if (look.startsWith("lbg_cover:") && Playback.song?.cover != null) {
                val cover = Playback.song?.cover
                if (pictureShown != "cover:$cover") Images.load(pictureView, cover, resources.displayMetrics.widthPixels)
                pictureShown = "cover:$cover"
                pictureView.visibility = View.VISIBLE
                lyricStage.place(-1f, 1f)
                lyricsPage.setBackgroundColor(Color.BLACK)
            } else {
                pictureView.visibility = View.GONE
                pictureView.tag = null
                pictureView.setImageDrawable(null)
                pictureShown = ""
                lyricStage.place(-1f, 1f)
                lyricsPage.setBackgroundColor(tone)
            }
        } else {
            pictureView.visibility = View.GONE
            sceneVideo.visibility = View.VISIBLE
            sceneVideo.play(file!!, scene.focusY)
            // The words go where the scene wants them, as on the PC app (the clip turns the phone sideways).
            val metrics = resources.displayMetrics
            val wide = maxOf(metrics.widthPixels, metrics.heightPixels).toFloat()
            val tall = minOf(metrics.widthPixels, metrics.heightPixels).toFloat()
            val (left, middle, width) = scene.spotOn(wide, tall)
            lp.width = width.toInt()
            lp.gravity = Gravity.START
            lp.leftMargin = left.toInt()
            lyricStage.place(middle / tall, scene.size)
            // A soft shade behind the words so they read over a bright scene, fading out at both sides (no hard edge).
            lyricsColumn.background = GradientDrawable(
                GradientDrawable.Orientation.LEFT_RIGHT,
                intArrayOf(0x00000000, 0x99000000.toInt(), 0x99000000.toInt(), 0x00000000),
            )
            lyricsPage.setBackgroundColor(Color.BLACK)
        }
        lyricsColumn.layoutParams = lp
        val effect = if (lyricsPage.visibility == View.VISIBLE) LyricLook.effect(c, Playback.song) else null
        stageOn = effect != null && lyricTexts.isNotEmpty()
        effect?.let { (id, color) -> lyricStage.look(id, color) }
        lyricsScroll.visibility = if (stageOn) View.GONE else View.VISIBLE
        lyricStage.visibility = if (stageOn) View.VISIBLE else View.GONE
        wordChip.visibility = if (stageOn) View.GONE else View.VISIBLE
        if (stageOn) { removeCallbacks(wordTick); post(wordTick) }
    }

    /** A scene fills the whole screen: no status or navigation bar, and the clip runs under the camera cut-out too. */
    private fun fullScreen(on: Boolean) {
        val window = (c as? android.app.Activity)?.window ?: return
        if (android.os.Build.VERSION.SDK_INT >= 28) window.attributes = window.attributes.apply {
            layoutInDisplayCutoutMode = if (on) android.view.WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES else android.view.WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_DEFAULT
        }
        if (android.os.Build.VERSION.SDK_INT >= 30) window.setDecorFitsSystemWindows(!on)
        if (android.os.Build.VERSION.SDK_INT >= 30) window.insetsController?.let {
            it.systemBarsBehavior = android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            if (on) it.hide(android.view.WindowInsets.Type.systemBars()) else it.show(android.view.WindowInsets.Type.systemBars())
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = if (on) View.SYSTEM_UI_FLAG_FULLSCREEN or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or
                View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_LAYOUT_STABLE else 0
        }
        requestApplyInsets()
    }

    private fun redrawLyricsPage() {
        lyricsList.removeAllViews()
        when {
            !lyricsReady -> lyricsList.addView(lyricLine(tr("Looking for lyrics..."), 20f, false))
            lyricTexts.isNotEmpty() -> lyricTexts.forEach { lyricsList.addView(lyricLine(it, 26f, true)) }
            else -> lyricsList.addView(lyricLine(plainLyrics.ifBlank { tr("No lyrics found for this song") }, 18f, false))
        }
        activeLine = -1
        followLyrics(Playback.controller?.currentPosition ?: 0)
    }

    private fun lyricLine(text: String, size: Float, bold: Boolean) = c.label(size, Skins.overlay(0x80), bold = bold).apply {
        this.text = text
        maxLines = Int.MAX_VALUE
        ellipsize = null
        setPadding(0, c.dp(10), 0, c.dp(10))
    }

    private fun loadLyrics() {
        val song = Playback.song ?: return
        if (lyricsFor == song.id) return
        lyricsFor = song.id
        lyricsReady = false
        lyricTimes.clear()
        lyricTexts.clear()
        lyricWords.clear()
        sungWords = -1
        plainLyrics = ""
        activeLine = -1
        if (lyricsPage.visibility == View.VISIBLE) applyScene()
        drawLyricPreview()
        updateTeaser()
        Thread {
            val reply = Dang.lyricsReply(song.id) ?: runCatching { JSONObject(Core.lyrics(song.title, song.artist, song.seconds.toDouble(), c.filesDir.path)) }.getOrDefault(JSONObject())
            val lines = reply.optJSONArray("lines")
            post {
                if (lyricsFor != song.id) return@post
                lyricTimes.clear()
                lyricTexts.clear()
                val synced = lines != null && lines.length() > 0 && lines.getJSONObject(lines.length() - 1).optDouble("time") > 0
                if (synced) {
                    for (i in 0 until lines!!.length()) {
                        val line = lines.getJSONObject(i)
                        lyricTimes += line.optDouble("time")
                        lyricTexts += LyricStage.noBrackets(line.optString("text"))
                    }
                } else {
                    plainLyrics = reply.optString("text").ifBlank {
                        if (lines == null) "" else (0 until lines.length()).joinToString("\n") { lines.getJSONObject(it).optString("text") }
                    }
                    if (plainLyrics.isBlank() && reply.optBoolean("instrumental")) plainLyrics = "Instrumental"
                }
                lyricsReady = true
                drawLyricPreview()
                updateTeaser()
                if (lyricsPage.visibility == View.VISIBLE) { redrawLyricsPage(); applyScene() }
                if (synced) fetchWords(song, lines!!)
            }
        }.start()
    }

    /** Asks for word timings in the background; the lines show up as before and light up word by word once they arrive. */
    private fun fetchWords(song: Song, lines: org.json.JSONArray) {
        Thread {
            val reply = runCatching { JSONObject(Core.lyricWords(song.title, song.artist, song.seconds.toDouble(), lines.toString())) }.getOrDefault(JSONObject())
            val merged = reply.optJSONArray("lines") ?: return@Thread
            val parsed = (0 until merged.length()).map { i ->
                val words = merged.getJSONObject(i).optJSONArray("words")
                LyricStage.outside((0 until (words?.length() ?: 0)).map { w -> words!!.getJSONObject(w).let { LyricWord(it.optDouble("time"), it.optString("text")) } }) { it.text }
            }
            post {
                if (lyricsFor != song.id || parsed.none { it.isNotEmpty() }) return@post
                lyricWords.clear()
                lyricWords.addAll(parsed)
                sungWords = -1
                removeCallbacks(wordTick)
                post(wordTick)
            }
        }.start()
    }

    private fun showPlainActive() {
        if (activeLine in 0 until lyricsList.childCount && activeLine < lyricTexts.size) (lyricsList.getChildAt(activeLine) as TextView).text = lyricTexts[activeLine]
    }

    /** Lights up the words of the line being sung that have started, leaving the rest dim. */
    /** One letter's colour. Changing it only repaints, so the sweep can run every frame without laying the text out again. */
    private class Glyph(var color: Int) : android.text.style.CharacterStyle() {
        override fun updateDrawState(paint: android.text.TextPaint) { paint.color = color }
    }
    private var glyphs = emptyArray<Glyph>()
    private var wordSpans = emptyList<Triple<Int, Int, Double>>() // start, end (in the line), time the word starts
    private val dimInk = Skins.overlay(0x66)

    private fun mix(from: Int, to: Int, t: Float): Int {
        fun ch(shift: Int) = (((from shr shift) and 0xFF) + ((((to shr shift) and 0xFF) - ((from shr shift) and 0xFF)) * t)).toInt() shl shift
        return ch(24) or ch(16) or ch(8) or ch(0)
    }

    /** Each word lights up whole as it is sung (a quick fade), never half a word bright and half dim. */
    private fun highlightWords() {
        if (!wordMode || activeLine !in 0 until lyricsList.childCount) return
        val words = lyricWords.getOrNull(activeLine)?.takeIf { it.isNotEmpty() } ?: return
        val view = lyricsList.getChildAt(activeLine) as TextView
        val line = lyricTexts[activeLine]
        if (sungWords == -1) {
            sungWords = 0
            var cursor = 0
            wordSpans = words.mapNotNull { word ->
                val text = word.text.trim()
                val at = if (text.isEmpty()) -1 else line.indexOf(text, cursor)
                if (at < 0) null else { cursor = at + text.length; Triple(at, cursor, word.time) }
            }
            glyphs = Array(line.length) { Glyph(dimInk) }
            val spannable = android.text.SpannableString(line)
            glyphs.forEachIndexed { i, g -> spannable.setSpan(g, i, i + 1, android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE) }
            view.setText(spannable, TextView.BufferType.SPANNABLE)
        }
        val position = (Playback.controller?.currentPosition ?: return) / 1000.0
        for (g in glyphs) g.color = dimInk
        for ((start, end, time) in wordSpans) {
            val a = ((position - time) / 0.18).coerceIn(0.0, 1.0).toFloat()
            val color = mix(dimInk, Ui.TEXT, a * a * (3f - 2f * a))
            for (k in start until end) glyphs[k].color = color
        }
        view.invalidate()
    }

    /** The card below the player: a few lines around the one being sung. */
    private fun drawLyricPreview() {
        lyricPreview.removeAllViews()
        // The line being sung is big and white; the ones after it fade away, like Spotify's preview.
        fun add(text: String, rank: Int) = lyricPreview.addView(c.label(if (rank == 0) 22f else 19f, intArrayOf(Ui.TEXT, Skins.overlay(0xA0), Skins.overlay(0x70))[rank.coerceAtMost(2)], bold = true, lines = 3).apply {
            this.text = text
            setPadding(0, c.dp(6), 0, c.dp(6))
        })
        when {
            !lyricsReady -> add(tr("Looking for lyrics..."), 1)
            lyricTexts.isNotEmpty() -> {
                val now = activeLine.coerceAtLeast(0)
                for (i in now until minOf(now + 3, lyricTexts.size)) add(lyricTexts[i], i - now)
            }
            else -> add(plainLyrics.lineSequence().filter { it.isNotBlank() }.take(4).joinToString("\n").ifBlank { tr("No lyrics found for this song") }, 1)
        }
    }

    /** The line under the cover follows the song, fading from one line to the next. */
    private fun updateTeaser() {
        val text = lyricTexts.getOrNull(activeLine)
        val show = text != null && text.isNotBlank()
        val before = lyricTeaser.visibility
        if (activeLine == teaserLine && (before == View.VISIBLE) == show) return
        teaserLine = activeLine
        if (!show) {
            if (before != View.GONE) { lyricTeaser.visibility = View.GONE; sizeCover(width, height) }
            return
        }
        if (before != View.VISIBLE) {
            lyricTeaser.text = text
            lyricTeaser.alpha = 0f
            lyricTeaser.visibility = View.VISIBLE
            sizeCover(width, height)
            lyricTeaser.animate().alpha(1f).setDuration(200).start()
            return
        }
        lyricTeaser.animate().alpha(0f).setDuration(90).withEndAction {
            lyricTeaser.text = lyricTexts.getOrNull(activeLine).orEmpty()
            lyricTeaser.animate().alpha(1f).setDuration(160).start()
        }.start()
    }

    private fun followLyrics(position: Long) {
        if (lyricTimes.isEmpty()) return
        val now = lyricTimes.indexOfLast { it * 1000 <= position }
        if (now == activeLine) return
        if (activeLine in 0 until lyricsList.childCount) {
            (lyricsList.getChildAt(activeLine) as TextView).setTextColor(Skins.overlay(0x80))
            showPlainActive()
        }
        activeLine = now
        sungWords = -1
        updateTeaser()
        if (now >= 0 && now < lyricsList.childCount) {
            // No scaling up: a bigger line would spill past the column and lose its last letters.
            (lyricsList.getChildAt(now) as TextView).setTextColor(Ui.TEXT)
            highlightWords()
            if (lyricsPage.visibility == View.VISIBLE) {
                // A slow, soft glide to the new line instead of a quick jump.
                val to = (lyricsList.getChildAt(now).top - lyricsScroll.height / 3).coerceAtLeast(0)
                android.animation.ObjectAnimator.ofInt(lyricsScroll, "scrollY", lyricsScroll.scrollY, to).apply {
                    duration = 600
                    interpolator = android.view.animation.DecelerateInterpolator(1.6f)
                }.start()
            }
        }
        drawLyricPreview()
    }

    // ---- where the music plays ----

    /** Like Spotify's Connect sheet: this phone and what is playing, then the ways to send the sound somewhere else. */
    private fun openConnect() {
        val activity = c as android.app.Activity
        val song = Playback.song
        val card = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            background = roundRect(Skins.shade(0x33), c.dp(12))
            setPadding(c.dp(16), c.dp(14), c.dp(16), c.dp(14))
            addView(LinearLayout(c).apply {
                orientation = LinearLayout.VERTICAL
                addView(c.label(19f, Ui.TEXT, bold = true).apply { text = tr("This phone") })
                if (song != null) addView(c.label(14f, Ui.GREEN, lines = 1).apply { text = song.title + " – " + song.artist; setPadding(0, c.dp(4), 0, 0) })
            }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(c.icon(R.drawable.ic_devices, Ui.GREEN, 40, 6).apply { isClickable = false; background = null })
        }
        fun open(vararg actions: String): Boolean {
            for (action in actions) if (runCatching { activity.startActivity(android.content.Intent(action)) }.isSuccess) return true
            return false
        }
        Sheet.show(activity, tr("Connect"), "", null, listOf(
            Sheet.Option(tr("Find Bluetooth device"), R.drawable.ic_devices) {
                if (!open(android.provider.Settings.ACTION_BLUETOOTH_SETTINGS)) c.say(tr("Could not open Bluetooth settings"))
            },
            Sheet.Option(tr("Sleep timer"), R.drawable.ic_moon) { sleepTimer() },
        ), header = card)
    }

    // ---- small menus ----

    private fun moreMenu(anchor: View) {
        val song = Playback.song ?: return
        val menu = SheetMenu(c, anchor)
        menu.menu.add(0, 1, 0, if (Library.isFavorite(song.id)) tr("Remove from liked songs") else tr("Add to liked songs"))
        menu.menu.add(0, 2, 1, tr("Start radio"))
        menu.menu.add(0, 3, 2, tr("Sleep timer"))
        menu.menu.add(0, 4, 3, tr("Share"))
        menu.setOnMenuItemClickListener {
            when (it.itemId) {
                1 -> Library.toggleFavorite(song)
                2 -> Thread {
                    val songs = listOf(song) + suggestionsOf(JSONObject(Core.radio(song.id, 40))).filter { s -> s.id != song.id }
                    post { if (songs.size > 1) Playback.play(songs, 0) }
                }.start()
                3 -> sleepTimer()
                4 -> share()
            }
            true
        }
        menu.show()
    }

    private fun share() {
        val song = Playback.song ?: return
        val send = android.content.Intent(android.content.Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(android.content.Intent.EXTRA_TEXT, "${song.title} - ${song.artist}\nhttps://music.youtube.com/watch?v=${song.id}")
        c.startActivity(android.content.Intent.createChooser(send, tr("Share")).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** Stops the music after a while; this is the moon on Spotify's player. */
    private fun sleepTimer() {
        val names = listOf(tr("Off"), tr("5 minutes"), tr("15 minutes"), tr("30 minutes"), tr("45 minutes"), tr("1 hour"))
        val minutes = intArrayOf(0, 5, 15, 30, 45, 60)
        Sheet.show(c as android.app.Activity, tr("Sleep timer"), tr("The music stops by itself"), null, names.mapIndexed { i, name ->
            Sheet.Option(name, R.drawable.ic_moon) {
                Playback.sleepIn(minutes[i])
                c.say(if (minutes[i] == 0) tr("Sleep timer off") else tr("Music stops in {}", name))
            }
        })
    }

    // ---- sliding in and out ----

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        sizeCover(w, h)
        if (!shown) translationY = h.toFloat()
    }

    /** The cover is a square as wide as the screen allows. */
    private fun sizeCover(w: Int, h: Int) {
        if (w <= 0) return
        // As wide as the screen allows, but never so tall that the controls fall off the bottom of a short screen.
        val side = minOf(w - c.dp(48), h - c.dp(445) - (if (lyricTeaser.visibility == View.VISIBLE) c.dp(62) else 0)).coerceAtLeast(c.dp(120))
        val params = cover.layoutParams as LinearLayout.LayoutParams
        if (params.width != side || params.height != side) {
            params.width = side
            params.height = side
            params.topMargin = c.dp(14)
            params.gravity = Gravity.CENTER_HORIZONTAL
            cover.layoutParams = params
        }
    }

    val isOpen get() = shown

    fun open() {
        shown = true
        visibility = VISIBLE
        scroll.scrollTo(0, 0)
        sizeCover(width.takeIf { it > 0 } ?: c.resources.displayMetrics.widthPixels, height.takeIf { it > 0 } ?: c.resources.displayMetrics.heightPixels)
        refresh()
        animate().translationY(0f).setDuration(300).setInterpolator(DecelerateInterpolator(1.6f)).withLayer().start()
    }

    fun close() {
        if (queuePage.visibility == View.VISIBLE) return closeQueue()
        if (lyricsPage.visibility == View.VISIBLE) return closeLyrics()
        shown = false
        animate().translationY(height.toFloat()).setDuration(240).withLayer().withEndAction { if (!shown) visibility = GONE }.start()
        onClose()
    }

    /** Pulling the screen down while it is at the top puts it away. */
    override fun onInterceptTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                startY = event.rawY
                dragging = false
            }
            MotionEvent.ACTION_MOVE -> if (!dragging && event.rawY - startY > slop * 2 && scroll.scrollY == 0 &&
                queuePage.visibility != View.VISIBLE && lyricsPage.visibility != View.VISIBLE && event.y < height * 0.7f
            ) {
                dragging = true
            }
        }
        return dragging
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_MOVE -> if (dragging) translationY = (event.rawY - startY).coerceAtLeast(0f)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> if (dragging) {
                dragging = false
                if (translationY > height * 0.22f) close() else animate().translationY(0f).setDuration(200).withLayer().start()
            }
        }
        return true
    }

    private var shownId: String? = null

    /** Everything on screen that depends on the player; cheap enough to run on every player event. */
    fun refresh() {
        val controller = Playback.controller ?: return
        val song = Playback.song
        title.text = song?.title.orEmpty()
        artist.text = song?.artist.orEmpty()
        val album = song?.album.orEmpty()
        playingKind.text = when {
            Playback.sourceName.isNotEmpty() -> tr("PLAYING FROM")
            album.isNotEmpty() -> tr("PLAYING FROM ALBUM")
            else -> tr("NOW PLAYING")
        }
        playingFrom.text = Playback.sourceName.ifEmpty { album.ifEmpty { song?.artist.orEmpty() } }
        if (song?.id != shownId) {
            shownId = song?.id
            Images.load(cover, song?.cover, c.dp(420)) { bitmap -> tint(Images.average(bitmap)) }
            queueAdapter.notifyDataSetChanged()
            loadLyrics()
        }
        drawNext(controller)
        val liked = song != null && Library.isFavorite(song.id)
        heart.setImageResource(if (liked) R.drawable.ic_heart else R.drawable.ic_heart_outline)
        heart.setColorFilter(if (liked) Ui.GREEN else Ui.TEXT)
        dislike.setColorFilter(if (song != null && Library.isDisliked(song.id)) 0xFFFF6B6B.toInt() else Ui.TEXT)
        val playing = controller.isPlaying || controller.playbackState == Player.STATE_BUFFERING && controller.playWhenReady
        play.setImageResource(if (playing) R.drawable.ic_pause else R.drawable.ic_play)
        lyricPlay.setImageResource(if (playing) R.drawable.ic_pause else R.drawable.ic_play)
        shuffle.setColorFilter(if (controller.shuffleModeEnabled) Ui.GREEN else Ui.TEXT)
        prev.alpha = if (controller.hasPreviousMediaItem()) 1f else 0.4f
        repeat.setColorFilter(if (controller.repeatMode != Player.REPEAT_MODE_OFF) Ui.GREEN else Ui.TEXT)
        repeat.alpha = if (controller.repeatMode == Player.REPEAT_MODE_ONE) 0.6f else 1f
        progress()
    }

    /** "Next in queue": the next two songs and a way into the full queue. */
    private fun drawNext(controller: androidx.media3.session.MediaController) {
        nextCard.removeAllViews()
        val index = controller.currentMediaItemIndex
        val upcoming = (index + 1 until controller.mediaItemCount).take(2).map { controller.getMediaItemAt(it) }
        nextCard.addView(LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(c.label(16f, Ui.TEXT, bold = true).apply { text = tr("Next in queue") }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(c.label(12f, Ui.TEXT, bold = true).apply {
                text = tr("Open queue")
                background = roundRect(Skins.overlay(0x33), c.dp(14))
                setPadding(c.dp(12), c.dp(6), c.dp(12), c.dp(6))
            })
            setOnClickListener { openQueue() }
        })
        if (upcoming.isEmpty()) {
            nextCard.addView(c.label(14f, Ui.MUTED).apply { text = tr("Nothing queued. Roy will pick songs like this one."); setPadding(0, c.dp(10), 0, 0) })
        }
        upcoming.forEach { item ->
            val row = LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                setPadding(0, c.dp(10), 0, 0)
            }
            val art = ImageView(c).apply {
                scaleType = ImageView.ScaleType.CENTER_CROP
                background = roundRect(Ui.RAISED, c.dp(4))
                clipRounded(c.dp(4))
            }
            Images.load(art, item.mediaMetadata.artworkUri?.toString(), c.dp(48))
            row.addView(art, LinearLayout.LayoutParams(c.dp(48), c.dp(48)))
            row.addView(
                LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(c.label(15f, Ui.TEXT, bold = true).apply { text = item.mediaMetadata.title?.toString().orEmpty() })
                    addView(c.label(13f, Ui.MUTED).apply { text = item.mediaMetadata.artist?.toString().orEmpty() })
                },
                LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = c.dp(12) },
            )
            nextCard.addView(row)
        }
    }

    /** The time bar, a few times a second while the screen is open. */
    fun progress() {
        val controller = Playback.controller ?: return
        if (seek.dragging) return
        val known = controller.duration.takeIf { it != C.TIME_UNSET && it > 0 } ?: ((Playback.song?.seconds ?: 0) * 1000)
        seek.max = known.toInt().coerceAtLeast(1)
        seek.progress = if (known > 0) controller.currentPosition.toInt() else 0
        lyricSeek.max = seek.max
        if (!lyricSeek.dragging) lyricSeek.progress = seek.progress
        elapsed.text = clock(controller.currentPosition)
        remaining.text = if (known > 0) "-" + clock((known - controller.currentPosition).coerceAtLeast(0)) else ""
        followLyrics(controller.currentPosition)
    }

    private fun clock(ms: Long): String {
        val s = (ms / 1000).coerceAtLeast(0)
        return "%d:%02d".format(s / 60, s % 60)
    }

    /** Spotify colours the whole player with the cover: the top is the cover's colour, fading into the app's black. */
    private fun tint(color: Int) {
        val hsv = FloatArray(3)
        Color.colorToHSV(color, hsv)
        hsv[1] = (hsv[1] * 1.15f).coerceAtMost(1f)
        hsv[2] = (hsv[2] * 0.62f).coerceIn(0.2f, 0.55f)
        tone = Color.HSVToColor(hsv)
        scroll.background = GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM, intArrayOf(tone, Ui.BG, Ui.BG))
        lyricCard.background = roundRect(Color.HSVToColor(floatArrayOf(hsv[0], hsv[1], (hsv[2] + 0.08f).coerceAtMost(0.7f))), c.dp(10))
        if (lyricsPage.visibility == View.VISIBLE && sceneVideo.visibility != View.VISIBLE) lyricsPage.setBackgroundColor(tone)
    }

    /** The queue, with the song that is playing marked. */
    private inner class QueueAdapter : BaseAdapter() {
        override fun getCount() = Playback.controller?.mediaItemCount ?: 0
        override fun getItem(position: Int) = Playback.controller?.getMediaItemAt(position)
        override fun getItemId(position: Int) = position.toLong()
        override fun getView(position: Int, convert: View?, parent: ViewGroup): View {
            val row = (convert?.tag as? Array<*>)?.let { convert } ?: build()
            @Suppress("UNCHECKED_CAST") val parts = row.tag as Array<View>
            val item = Playback.controller?.getMediaItemAt(position)
            val current = position == Playback.controller?.currentMediaItemIndex
            Images.load(parts[0] as ImageView, item?.mediaMetadata?.artworkUri?.toString(), c.dp(48))
            (parts[1] as TextView).apply {
                text = item?.mediaMetadata?.title?.toString().orEmpty()
                setTextColor(if (current) Ui.GREEN else Ui.TEXT)
            }
            (parts[2] as TextView).text = item?.mediaMetadata?.artist?.toString().orEmpty()
            return row
        }

        private fun build(): View {
            val art = ImageView(c).apply {
                scaleType = ImageView.ScaleType.CENTER_CROP
                background = roundRect(Ui.RAISED, c.dp(4))
                clipRounded(c.dp(4))
            }
            val name = c.label(15f, Ui.TEXT, bold = true)
            val by = c.label(13f, Ui.MUTED)
            return LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                setPadding(c.dp(16), c.dp(8), c.dp(16), c.dp(8))
                background = pressable()
                addView(art, LinearLayout.LayoutParams(c.dp(48), c.dp(48)))
                addView(
                    LinearLayout(c).apply {
                        orientation = LinearLayout.VERTICAL
                        addView(name)
                        addView(by)
                    },
                    LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = c.dp(12) },
                )
                tag = arrayOf<View>(art, name, by)
            }
        }
    }
}
