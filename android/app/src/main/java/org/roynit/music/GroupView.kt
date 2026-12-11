package org.roynit.music

import android.app.Activity
import android.content.Context
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import org.json.JSONObject

/**
 * A group, like a Discord server: its text channels (each a chat), its voice channels (listening rooms, with who is in
 * them) and its members. Opening a voice channel shows its room: what is playing, the queue, requests to the host, and
 * a search to add music.
 */
class GroupView(private val c: Context, private val openChat: (JSONObject, String) -> Unit) : FrameLayout(c) {
    private val header = LinearLayout(c).apply { gravity = Gravity.CENTER_VERTICAL; setPadding(c.dp(4), c.dp(6), c.dp(12), c.dp(6)) }
    private val body = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; setPadding(c.dp(16), c.dp(4), c.dp(16), c.dp(24)) }
    private val scroll = ScrollView(c).apply { isVerticalScrollBarEnabled = false; addView(body) }
    private var groupId = ""
    private var room: JSONObject? = null // the voice channel on screen, or null for the group's page
    private var results = emptyList<Song>()
    private var searching = false
    private val added = HashSet<String>() // songs from the results already played, queued or asked for
    private var addedFor = ""
    private var progress: android.widget.TextView? = null
    private var bar: View? = null
    private var held: android.widget.TextView? = null

    // Kept across redraws, so what is being typed survives the room changing.
    private val search = EditText(c).apply {
        hint = tr("Search songs to add")
        setHintTextColor(Ui.MUTED)
        setTextColor(Ui.TEXT)
        setSingleLine()
        imeOptions = EditorInfo.IME_ACTION_SEARCH
        inputType = InputType.TYPE_CLASS_TEXT
        background = roundRect(Ui.SURFACE, c.dp(24))
        setPadding(c.dp(18), c.dp(12), c.dp(18), c.dp(12))
        setOnEditorActionListener { _, _, _ -> find(); true }
    }

    val isOpen get() = visibility == VISIBLE

    private val changed: () -> Unit = { if (isOpen) render() }

    private val ticker = object : Runnable {
        override fun run() {
            if (!isOpen) return
            updateClock()
            postDelayed(this, 1_000)
        }
    }

    init {
        setBackgroundColor(Ui.BG)
        isClickable = true
        visibility = GONE
        val column = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL }
        column.addView(header, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        column.addView(scroll, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        addView(column, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        Rooms.listeners += changed
    }

    fun openGroup(id: String) {
        groupId = id
        room = null
        show()
        Rooms.load()
    }

    /** The voice channel this phone is in. */
    fun openRoom() {
        val ch = Rooms.channel ?: return
        val group = (0 until Rooms.groups.length()).map { Rooms.groups.getJSONObject(it) }.firstOrNull { g -> channels(g).any { it.optString("id") == ch } } ?: return
        groupId = group.optString("id")
        room = channels(group).first { it.optString("id") == ch }
        show()
    }

    private fun show() {
        visibility = VISIBLE
        results = emptyList()
        scroll.scrollTo(0, 0)
        render()
        removeCallbacks(ticker)
        post(ticker)
    }

    fun back() {
        hideKeyboard()
        if (room != null) { room = null; render() } else close()
    }

    fun close() {
        hideKeyboard()
        visibility = GONE
        removeCallbacks(ticker)
    }

    private fun hideKeyboard() = (c.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager).hideSoftInputFromWindow(windowToken, 0)

    // ---- building blocks ----

    private fun channels(g: JSONObject) = g.optJSONArray("channels")?.let { a -> (0 until a.length()).map { a.getJSONObject(it) } }.orEmpty()

    private fun members(g: JSONObject) = g.optJSONArray("members")?.let { a -> (0 until a.length()).map { a.getJSONObject(it) } }.orEmpty()

    private fun nameOf(p: JSONObject) = p.optString("display_name").ifEmpty { p.optString("username") }

    private fun wide(top: Int = 0) = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(top) }

    private fun heading(text: String) = body.addView(c.label(12f, Ui.MUTED, bold = true).apply { this.text = text.uppercase(); letterSpacing = 0.06f; setPadding(c.dp(4), c.dp(20), 0, c.dp(6)) })

    private fun note(text: String) = body.addView(c.label(14f, Ui.MUTED, lines = 4).apply { this.text = text; setPadding(c.dp(4), c.dp(4), 0, c.dp(4)) })

    private fun pill(text: String, primary: Boolean = false, danger: Boolean = false, run: () -> Unit) = c.label(14f, if (primary || danger) Ui.CHROME else Ui.TEXT, bold = true).apply {
        this.text = text
        gravity = Gravity.CENTER
        background = roundRect(when { danger -> 0xFFFF6B6B.toInt(); primary -> Ui.GREEN; else -> Ui.SURFACE }, c.dp(20))
        setPadding(c.dp(16), c.dp(9), c.dp(16), c.dp(9))
        setOnClickListener { run() }
    }

    private fun avatar(p: JSONObject, size: Int): View {
        val letter = c.label(size / 2.6f, Ui.TEXT, bold = true).apply { text = nameOf(p).take(1).uppercase(); gravity = Gravity.CENTER }
        val image = ImageView(c).apply { scaleType = ImageView.ScaleType.CENTER_CROP }
        Account.avatarUrl(p.optString("id"), p.optInt("avatar_version"))?.let { Images.load(image, it, c.dp(size)) }
        return FrameLayout(c).apply {
            background = roundRect(Ui.RAISED, c.dp(size))
            clipRounded(c.dp(size) / 2)
            addView(letter, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
            addView(image, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        }
    }

    /** A row with a leading view, a title and a line under it, and an optional view at the end. */
    private fun row(lead: View?, title: String, line: String = "", end: View? = null, leadSize: Int = 40, click: (() -> Unit)? = null): LinearLayout {
        val item = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(c.dp(6), c.dp(8), c.dp(6), c.dp(8))
            if (click != null) { background = pressable(); setOnClickListener { click() } }
        }
        lead?.let { item.addView(it, LinearLayout.LayoutParams(c.dp(leadSize), c.dp(leadSize)).apply { marginEnd = c.dp(12) }) }
        item.addView(LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            addView(c.label(15f, Ui.TEXT, bold = true).apply { text = title })
            if (line.isNotEmpty()) addView(c.label(13f, Ui.MUTED).apply { text = line })
        }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        end?.let { item.addView(it, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginStart = c.dp(8) }) }
        body.addView(item, wide())
        return item
    }

    private fun cover(url: String?, size: Int) = ImageView(c).apply {
        scaleType = ImageView.ScaleType.CENTER_CROP
        background = roundRect(Ui.RAISED, c.dp(6))
        clipRounded(c.dp(6))
        url?.let { Images.load(this, it, c.dp(size)) }
    }

    private fun drawHeader(title: String, subtitle: String, end: View? = null) {
        header.removeAllViews()
        header.addView(c.icon(R.drawable.ic_arrow_back, Ui.TEXT, 44, 10).apply { setOnClickListener { back() } })
        header.addView(LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            addView(c.label(18f, Ui.TEXT, bold = true).apply { text = title })
            if (subtitle.isNotEmpty()) addView(c.label(12f, Ui.MUTED).apply { text = subtitle })
        }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = c.dp(6) })
        end?.let { header.addView(it) }
    }

    private fun askText(title: String, hint: String, start: String, ok: String, run: (String) -> Unit) {
        val field = EditText(c).apply {
            this.hint = hint
            setText(start)
            setSelection(start.length)
            setHintTextColor(Ui.MUTED)
            setTextColor(Ui.TEXT)
            setSingleLine()
            background = roundRect(Ui.SURFACE, c.dp(24))
            setPadding(c.dp(18), c.dp(12), c.dp(18), c.dp(12))
        }
        (c as Activity).ask(title, content = field, ok = ok) { field.text.toString().trim().takeIf { it.isNotEmpty() }?.let(run) }
    }

    // ---- screens ----

    private fun render() {
        val group = Rooms.group(groupId)
        if (group == null) {
            // Left, removed, or the group was deleted.
            if (Rooms.loaded) close()
            return
        }
        body.removeAllViews()
        progress = null
        bar = null
        held = null
        val open = room?.let { r -> channels(group).firstOrNull { it.optString("id") == r.optString("id") } }
        if (room != null && open == null) room = null
        if (open != null) { room = open; drawRoom(group, open) } else drawGroup(group)
    }

    private fun drawGroup(g: JSONObject) {
        val owner = g.optBoolean("mine")
        val people = members(g)
        drawHeader(g.optString("name"), "${people.size} member" + if (people.size == 1) "" else "s", c.icon(R.drawable.ic_more, Ui.TEXT, 44, 10).apply { setOnClickListener { groupMenu(g) } })
        val all = channels(g)
        heading(tr("Text channels"))
        all.filter { it.optString("kind") == "text" }.forEach { ch ->
            row(c.label(22f, Ui.MUTED, bold = true).apply { text = "#"; gravity = Gravity.CENTER }, ch.optString("name"), leadSize = 28) { openChat(ch, g.optString("name")) }
        }
        heading(tr("Voice channels"))
        all.filter { it.optString("kind") == "voice" }.forEach { ch ->
            val here = Rooms.channel == ch.optString("id")
            val voice = ch.optJSONArray("voice")
            val count = voice?.length() ?: 0
            val line = when {
                here -> tr("Connected")
                count == 0 -> tr("Empty - join to pick the music")
                else -> "$count listening"
            }
            row(c.icon(R.drawable.ic_volume, if (here) Ui.GREEN else Ui.MUTED, 28, 2), ch.optString("name"), line, leadSize = 28) { room = ch; results = emptyList(); render(); scroll.scrollTo(0, 0) }
            // Who is in it, under the channel, like Discord.
            for (i in 0 until count) {
                val v = voice!!.getJSONObject(i)
                val person = people.firstOrNull { it.optString("id") == v.optString("id") } ?: continue
                row(avatar(person, 26), nameOf(person) + if (v.optBoolean("host")) "  ♛" else "", leadSize = 26).apply { setPadding(c.dp(46), c.dp(2), c.dp(6), c.dp(2)) }
            }
        }
        heading(tr("Members - {}", people.size))
        body.addView(pill(tr("Add friends"), primary = true) { addFriends(g) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = c.dp(6) })
        people.forEach { p ->
            val isOwner = p.optString("id") == g.optString("owner")
            val me = p.optString("id") == Account.profile.optString("id")
            val item = row(avatar(p, 40), nameOf(p) + if (me) " (you)" else "", if (isOwner) tr("Owner") else "@" + p.optString("username"))
            if (owner && !me) item.setOnLongClickListener {
                (c as Activity).ask(tr("Remove {}?", nameOf(p)), tr("They leave the group and its channels."), ok = tr("Remove"), danger = true) {
                    Rooms.change("DELETE", "/groups/${g.optString("id")}/members/${p.optString("id")}")
                }
                true
            }
        }
        if (owner && people.size > 1) note(tr("Hold a member to remove them from the group."))
    }

    private fun groupMenu(g: JSONObject) {
        val id = g.optString("id")
        val options = ArrayList<Sheet.Option>()
        options += Sheet.Option(tr("Add friends"), R.drawable.ic_people) { addFriends(g) }
        if (g.optBoolean("mine")) {
            options += Sheet.Option(tr("New text channel"), R.drawable.ic_add) { askText(tr("New text channel"), "channel-name", "", tr("Create")) { n -> Rooms.change("POST", "/groups/$id/channels", JSONObject().put("kind", "text").put("name", n)) } }
            options += Sheet.Option(tr("New voice channel"), R.drawable.ic_volume) { askText(tr("New voice channel"), tr("Channel name"), "", tr("Create")) { n -> Rooms.change("POST", "/groups/$id/channels", JSONObject().put("kind", "voice").put("name", n)) } }
            options += Sheet.Option(tr("Rename group"), R.drawable.ic_edit) { askText(tr("Rename group"), tr("Group name"), g.optString("name"), tr("Save")) { n -> Rooms.change("PATCH", "/groups/$id", JSONObject().put("name", n)) } }
            options += Sheet.Option(tr("Delete group"), R.drawable.ic_trash, 0xFFFF6B6B.toInt()) {
                (c as Activity).ask(tr("Delete {}?", g.optString("name")), tr("Its channels and messages are deleted for everyone. This cannot be undone."), ok = tr("Delete"), danger = true) {
                    if (Rooms.inRoom && channels(g).any { it.optString("id") == Rooms.channel }) Rooms.leave()
                    Rooms.change("DELETE", "/groups/$id") { close() }
                }
            }
        } else {
            options += Sheet.Option(tr("Leave group"), R.drawable.ic_close, 0xFFFF6B6B.toInt()) {
                (c as Activity).ask(tr("Leave {}?", g.optString("name")), tr("A member can add you back later."), ok = tr("Leave"), danger = true) {
                    if (Rooms.inRoom && channels(g).any { it.optString("id") == Rooms.channel }) Rooms.leave()
                    Rooms.change("DELETE", "/groups/$id/members/${Account.profile.optString("id")}") { close() }
                }
            }
        }
        Sheet.show(c as Activity, g.optString("name"), options = options)
    }

    /** Your friends who are not in the group yet; one tap adds one. */
    private fun addFriends(g: JSONObject) {
        val inside = members(g).map { it.optString("id") }.toSet()
        Thread {
            val reply = Account.call("GET", "/social")
            val friends = reply.optJSONArray("friends")?.let { a -> (0 until a.length()).map { a.getJSONObject(it) } }.orEmpty().filter { it.optString("id") !in inside }
            post {
                if (reply.has("error")) { c.say(reply.optString("error")); return@post }
                if (friends.isEmpty()) { c.say(tr("All your friends are already in this group.")); return@post }
                Sheet.show(c as Activity, tr("Add to {}", g.optString("name")), options = friends.map { f ->
                    Sheet.Option(nameOf(f), R.drawable.ic_add) { Rooms.change("POST", "/groups/${g.optString("id")}/members", JSONObject().put("id", f.optString("id"))) { c.say(tr("Added {}", nameOf(f))) } }
                })
            }
        }.start()
    }

    // ---- a voice channel ----

    private fun drawRoom(g: JSONObject, ch: JSONObject) {
        val id = ch.optString("id")
        val here = Rooms.channel == id
        val chat = pill(tr("Chat")) { openChat(ch, g.optString("name")) }
        drawHeader(ch.optString("name"), g.optString("name"), chat)
        val people = members(g)
        if (!here) {
            val voice = ch.optJSONArray("voice")
            val count = voice?.length() ?: 0
            body.addView(LinearLayout(c).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                background = roundRect(Ui.SURFACE, c.dp(16))
                setPadding(c.dp(20), c.dp(24), c.dp(20), c.dp(20))
                addView(c.icon(R.drawable.ic_volume, Ui.GREEN, 56, 8))
                addView(c.label(18f, Ui.TEXT, bold = true).apply { text = ch.optString("name"); gravity = Gravity.CENTER; setPadding(0, c.dp(8), 0, 0) })
                addView(c.label(14f, Ui.MUTED, lines = 4).apply {
                    gravity = Gravity.CENTER
                    val elsewhere = (0 until count).any { voice!!.getJSONObject(it).optString("id") == Account.profile.optString("id") }
                    text = if (elsewhere) tr("You are in this channel on another device. Join here and that device steps out, like on Discord.")
                    else if (count == 0) tr("Nobody is here yet. Join first and you pick the music for everyone who comes in.")
                    else tr("{} listening. Join to hear what the host is playing, in step with everyone. What you were playing comes back when you leave.", count)
                    setPadding(0, c.dp(6), 0, c.dp(16))
                })
                addView(pill(tr("Join voice"), primary = true) { Rooms.join(id, ch.optString("name"), g.optString("name")) })
            }, wide(8))
            if (count > 0) {
                heading(tr("In the channel"))
                for (i in 0 until count) {
                    val v = voice!!.getJSONObject(i)
                    val person = people.firstOrNull { it.optString("id") == v.optString("id") } ?: continue
                    row(avatar(person, 36), nameOf(person), if (v.optBoolean("host")) tr("Host") else "", leadSize = 36)
                }
            }
            return
        }
        val r = Rooms.room
        if (r == null) { note(tr("Joining...")); return }
        val host = Rooms.isHost
        val hostPerson = (0 until (r.optJSONArray("members")?.length() ?: 0)).map { r.getJSONArray("members").getJSONObject(it) }.firstOrNull { it.optString("id") == r.optString("host") }
        val track = r.optJSONObject("track")

        // Now playing.
        val card = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            background = roundRect(Ui.SURFACE, c.dp(16))
            setPadding(c.dp(16), c.dp(16), c.dp(16), c.dp(14))
        }
        if (track == null) {
            card.addView(c.label(16f, Ui.TEXT, bold = true).apply { text = tr("Nothing playing") })
            card.addView(c.label(14f, Ui.MUTED, lines = 3).apply { text = if (host) tr("You are the host. Search below or pick a playlist; when the queue runs out, songs like the last one carry on.") else tr("Waiting for {} to pick something. You can ask for a song below.", hostPerson?.let(::nameOf) ?: "the host") })
        } else {
            card.addView(LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                addView(cover(track.str("cover").ifEmpty { null }, 64), LinearLayout.LayoutParams(c.dp(64), c.dp(64)))
                addView(LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(c.label(16f, Ui.TEXT, bold = true, lines = 2).apply { text = track.optString("title") })
                    addView(c.label(14f, Ui.MUTED).apply { text = track.optString("artist") })
                    progress = c.label(12f, Ui.MUTED).also { addView(it.apply { setPadding(0, c.dp(4), 0, 0) }) }
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = c.dp(14) })
            })
            val track2 = FrameLayout(c).apply { background = roundRect(Skins.overlay(0x33), c.dp(2)) }
            bar = View(c).apply { background = roundRect(Ui.GREEN, c.dp(2)) }
            track2.addView(bar, LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT))
            card.addView(track2, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, c.dp(4)).apply { topMargin = c.dp(12) })
        }
        held = c.label(13f, Ui.MUTED, lines = 3).also { card.addView(it, wide(10)) }
        val controls = LinearLayout(c).apply { gravity = Gravity.CENTER_VERTICAL }
        if (host && track != null) {
            val paused = !r.isNull("paused_at_ms")
            controls.addView(c.icon(if (paused) R.drawable.ic_play else R.drawable.ic_pause, Ui.ON_ACCENT, 44, 10).apply {
                background = roundRect(Ui.GREEN, c.dp(22))
                setOnClickListener { Rooms.control(if (paused) "resume" else "pause") }
            })
            controls.addView(c.icon(R.drawable.ic_next, Ui.TEXT, 44, 10).apply { setOnClickListener { Rooms.control("next", extra = JSONObject().put("current", track.optString("id"))) } }, LinearLayout.LayoutParams(c.dp(44), c.dp(44)).apply { marginStart = c.dp(8) })
        }
        controls.addView(View(c), LinearLayout.LayoutParams(0, 1, 1f))
        controls.addView(pill(tr("Leave"), danger = true) { Rooms.leave(); render() })
        card.addView(controls, wide(12))
        body.addView(card, wide(8))
        updateClock()

        // Requests: the host answers them; a listener sees their own.
        val requests = r.optJSONArray("requests")?.let { a -> (0 until a.length()).map { a.getJSONObject(it) } }.orEmpty()
        if (requests.isNotEmpty()) {
            heading(if (host) tr("Requests") else tr("Your requests"))
            requests.forEach { q ->
                val t = q.getJSONObject("track")
                val end = if (host) LinearLayout(c).apply {
                    addView(pill(tr("Accept"), primary = true) { Rooms.answer(q.optLong("id"), true) })
                    addView(pill(tr("Decline")) { Rooms.answer(q.optLong("id"), false) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginStart = c.dp(6) })
                } else c.label(12f, Ui.MUTED).apply { text = tr("Waiting") }
                row(cover(t.str("cover").ifEmpty { null }, 40), t.optString("title"), (if (host) tr("from {}", nameOf(q.getJSONObject("from"))) + " - " else "") + t.optString("artist"), end)
            }
        }

        // Up next.
        val queue = r.optJSONArray("queue")?.let { a -> (0 until a.length()).map { a.getJSONObject(it) } }.orEmpty()
        heading(tr("Up next"))
        if (queue.isEmpty()) note(if (track != null) tr("Nothing queued: songs like this one play next.") else tr("The queue is empty."))
        queue.take(30).forEachIndexed { i, t ->
            row(cover(t.str("cover").ifEmpty { null }, 40), t.optString("title"), t.optString("artist"),
                if (host) c.icon(R.drawable.ic_close, Ui.MUTED, 36, 8).apply { setOnClickListener { Rooms.control("remove", extra = JSONObject().put("index", i)) } } else null)
        }
        if (queue.size > 30) note(tr("and {} more", queue.size - 30))

        drawAddMusic(host)

        // Who is listening.
        val inRoom = r.optJSONArray("members")?.let { a -> (0 until a.length()).map { a.getJSONObject(it) } }.orEmpty()
        heading(tr("Listening - {}", inRoom.size))
        inRoom.forEach { p -> row(avatar(p, 36), nameOf(p) + if (p.optString("id") == Account.profile.optString("id")) " (you)" else "", if (p.optBoolean("host")) tr("Host ♛") else "", leadSize = 36) }
    }

    /** A round icon button: filled with the accent for the main action, quiet otherwise. */
    private fun roundButton(icon: Int, primary: Boolean, run: () -> Unit) = c.icon(icon, if (primary) Ui.ON_ACCENT else Ui.TEXT, 38, 9).apply {
        background = roundRect(if (primary) Ui.GREEN else Skins.overlay(0x22), c.dp(19))
        foreground = pressable(true)
        setOnClickListener { run() }
    }

    private fun small() = LinearLayout.LayoutParams(c.dp(38), c.dp(38)).apply { marginStart = c.dp(8) }

    /** Search and your library, in one card: the host plays or queues songs, a listener asks for them. */
    private fun drawAddMusic(host: Boolean) {
        if (addedFor != Rooms.channel.orEmpty()) { addedFor = Rooms.channel.orEmpty(); added.clear() }
        val card = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            background = roundRect(Ui.SURFACE, c.dp(18))
            setPadding(c.dp(14), c.dp(16), c.dp(14), c.dp(14))
        }
        card.addView(c.label(17f, Ui.TEXT, bold = true).apply { text = if (host) tr("Add music") else tr("Ask the host for a song") })
        card.addView(c.label(13f, Ui.MUTED, lines = 2).apply {
            text = if (host) tr("Play a song now, or line it up next. Everyone in the room hears it.") else tr("The host gets your request and can add it to the queue.")
            setPadding(0, c.dp(2), 0, c.dp(12))
        })
        // The search bar: an icon, the field, and a button inside one rounded bar.
        (search.parent as? ViewGroup)?.removeView(search)
        search.background = null
        search.setPadding(c.dp(6), c.dp(10), c.dp(6), c.dp(10))
        card.addView(LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            background = roundRect(Skins.overlay(0x1A), c.dp(24))
            setPadding(c.dp(12), c.dp(2), c.dp(4), c.dp(2))
            addView(c.icon(R.drawable.ic_search, Ui.MUTED, 24, 0).apply { isClickable = false }, LinearLayout.LayoutParams(c.dp(22), c.dp(22)))
            addView(search, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(if (searching) android.widget.ProgressBar(c).apply { isIndeterminate = true } else roundButton(R.drawable.ic_search, true) { find() }, LinearLayout.LayoutParams(c.dp(38), c.dp(38)))
        })
        results.forEach { s ->
            val done = s.id in added
            val end: View = when {
                done -> c.label(13f, Ui.GREEN, bold = true).apply { text = if (host) tr("Added") else tr("Asked") }
                host -> LinearLayout(c).apply {
                    gravity = Gravity.CENTER_VERTICAL
                    addView(roundButton(R.drawable.ic_add, false) { Rooms.control("enqueue", listOf(s)); added += s.id; render() }, small())
                    addView(roundButton(R.drawable.ic_play, true) { Rooms.control("play", listOf(s)); added += s.id; render() }, small())
                }
                else -> pill(tr("Ask"), primary = true) { Rooms.request(s); added += s.id; render() }
            }
            card.addView(songRow(s.cover, s.title, s.artist, end), wide(4))
        }
        if (results.isNotEmpty()) card.addView(c.label(12f, Ui.MUTED, lines = 2).apply {
            text = if (host) tr("+ lines a song up next.  ▶ plays it now.") else tr("Your request waits for the host.")
            setPadding(c.dp(6), c.dp(6), 0, 0)
        })
        if (host) {
            val lists = buildList {
                if (Library.favorites.isNotEmpty()) add(Triple(tr("Liked songs"), Library.favorites.toList(), true))
                Library.playlists.filter { it.songs.isNotEmpty() }.forEach { add(Triple(it.name, it.songs.toList(), false)) }
            }
            if (lists.isNotEmpty()) {
                card.addView(c.label(15f, Ui.TEXT, bold = true).apply { text = tr("From your library"); setPadding(0, c.dp(18), 0, c.dp(8)) })
                val strip = LinearLayout(c)
                lists.forEach { (name, songs, liked) -> strip.addView(playlistCard(name, songs, liked), LinearLayout.LayoutParams(c.dp(128), ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginEnd = c.dp(12) }) }
                card.addView(android.widget.HorizontalScrollView(c).apply { isHorizontalScrollBarEnabled = false; addView(strip) })
            }
        }
        body.addView(card, wide(18))
    }

    /** A song row inside a card: cover, title and artist, and what can be done with it. */
    private fun songRow(art: String?, title: String, artist: String, end: View) = LinearLayout(c).apply {
        gravity = Gravity.CENTER_VERTICAL
        setPadding(c.dp(2), c.dp(6), c.dp(2), c.dp(6))
        addView(cover(art, 48),LinearLayout.LayoutParams(c.dp(48), c.dp(48)))
        addView(LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            addView(c.label(15f, Ui.TEXT, bold = true).apply { text = title })
            addView(c.label(13f, Ui.MUTED).apply { text = artist })
        }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = c.dp(12) })
        addView(end)
    }

    /** One playlist as a small card with its cover, name, size, and play / queue buttons. */
    private fun playlistCard(name: String, songs: List<Song>, liked: Boolean) = LinearLayout(c).apply {
        orientation = LinearLayout.VERTICAL
        val art = songs.firstNotNullOfOrNull { it.cover }
        addView(if (liked || art == null) FrameLayout(c).apply {
            background = roundRect(Ui.GREEN, c.dp(12))
            addView(c.icon(R.drawable.ic_heart, Ui.ON_ACCENT, 48, 8).apply { isClickable = false }, LayoutParams(c.dp(48), c.dp(48), Gravity.CENTER))
        } else cover(art, 128).apply { background = roundRect(Ui.RAISED, c.dp(12)); clipRounded(c.dp(12)) }, LinearLayout.LayoutParams(c.dp(128), c.dp(128)))
        addView(c.label(14f, Ui.TEXT, bold = true).apply { text = name; setPadding(0, c.dp(8), 0, 0) })
        addView(c.label(12f, Ui.MUTED).apply { text = "${songs.size} song" + if (songs.size == 1) "" else "s" })
        addView(LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, c.dp(8), 0, 0)
            addView(roundButton(R.drawable.ic_play, true) { Rooms.control("play", songs); c.say(tr("Playing {}", name)) }, LinearLayout.LayoutParams(c.dp(38), c.dp(38)))
            addView(roundButton(R.drawable.ic_add, false) { Rooms.control("enqueue", songs); c.say(tr("Added {} to the queue", name)) }, small())
        })
    }

    private fun find() {
        val q = search.text.toString().trim()
        if (q.isEmpty()) return
        hideKeyboard()
        searching = true
        render()
        Thread {
            val found = runCatching { songsOf(JSONObject(Core.searchKind(q, "songs"))) }.getOrDefault(emptyList()).filter { Rooms.trackOf(it) != null }.take(8)
            post { searching = false; results = found; if (found.isEmpty()) c.say(tr("No songs found")); render() }
        }.start()
    }

    /** The song's time and, when the host has gone, how long until someone else takes over. */
    private fun updateClock() {
        val r = Rooms.room ?: return
        if (room?.optString("id") != Rooms.channel) return
        val track = r.optJSONObject("track")
        val length = ((track?.optDouble("duration", 0.0) ?: 0.0) * 1000).toLong().takeIf { it > 0 } ?: Playback.controller?.duration?.takeIf { it > 0 } ?: 0L
        val at = Rooms.position().let { if (length > 0) it.coerceAtMost(length) else it }
        fun time(ms: Long) = "%d:%02d".format(ms / 60_000, ms / 1000 % 60)
        progress?.text = time(at) + (if (length > 0) " / " + time(length) else "") + if (!r.isNull("paused_at_ms")) tr("  -  Paused") else ""
        bar?.let { b -> (b.parent as? View)?.width?.takeIf { it > 0 }?.let { w -> b.layoutParams = b.layoutParams.apply { width = if (length > 0) (w * at / length).toInt() else 0 }; b.requestLayout() } }
        val hostName = (0 until (r.optJSONArray("members")?.length() ?: 0)).map { r.getJSONArray("members").getJSONObject(it) }.firstOrNull { it.optString("id") == r.optString("host") }
        held?.text = when {
            !r.isNull("host_left_at") -> {
                val left = (r.optLong("grace") - (System.currentTimeMillis() / 1000 - r.optLong("host_left_at"))).coerceAtLeast(0)
                tr("The host left, so the music is paused. If they are not back in %d:%02d, the next person in line becomes the host.").format(left / 60, left % 60)
            }
            Rooms.isHost -> if (track == null) "" else tr("You are the host: you pick the music.")
            hostName != null -> tr("Host: {}", nameOf(hostName))
            else -> ""
        }
    }
}
