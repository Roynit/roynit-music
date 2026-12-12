package org.roynit.music

import android.app.Activity
import android.app.AlertDialog
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import org.json.JSONObject
import java.io.ByteArrayOutputStream

/**
 * The Roy account on the phone, laid out like the PC app's Friends tab: sign in (password or Google), friends with
 * what they are listening to, requests, chat, and your profile with picture, cover, status and Orbs.
 */
class FriendsPage(context: Context, host: SongHost) : Page(context, host) {
    private enum class Mode { Friends, Profile, Person, Shop }

    private val body = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL; clipChildren = false }
    private val scroll = ScrollView(context).apply { isVerticalScrollBarEnabled = false; clipChildren = false; addView(body) }
    private val ui = Handler(Looper.getMainLooper())
    private var creating = false
    private var busy = false
    private var mode = Mode.Friends
    private var social = JSONObject()
    private var suggestions = emptyList<JSONObject>()
    private var shown = false
    private var picking = 0

    // Frame and effect the page being looked at is wearing, drawn over it.
    private val frameView = FrameOverlay(context)
    private val effectView = EffectView(context)
    private val shop = ShopScreen(context, { render() }, { back() }, { mode = Mode.Profile; render() })

    /** Opens the Orbs shop (from the menu or your profile). */
    fun openShop() {
        if (!Account.signedIn) return
        mode = Mode.Shop
        shop.load()
        render()
    }

    private val poll = object : Runnable {
        override fun run() {
            if (shown && Account.signedIn) {
                if (mode == Mode.Friends) loadFriends(fresh = false)
            }
            ui.postDelayed(this, 20_000)
        }
    }

    init {
        addView(scroll, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        addView(effectView, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        addView(frameView, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        Shop.load(context)
        body.setPadding(c.dp(20), c.dp(16), c.dp(20), c.dp(16))
        Account.load(context)
        Snapshot.init(context)
        // What was seen last time is drawn first; the network only brings it up to date.
        if (Account.signedIn) {
            Snapshot.object_("social")?.let { social = it }
            Snapshot.array("suggestions")?.let { found -> suggestions = (0 until found.length()).map { found.getJSONObject(it) } }
            Rooms.restore()
        }
        render()
        ui.postDelayed(poll, 1_500)
    }

    override fun libraryChanged() = Unit

    /** Called when the tab comes to the front or goes away. */
    fun visible(on: Boolean) {
        shown = on
        if (on) {
            mode = Mode.Friends
            if (Account.signedIn) {
                loadFriends()
                Thread { Account.refresh(); ui.post { if (mode == Mode.Profile) render() } }.start()
            }
            render()
        }
    }

    /** Shows your own profile (the You button). */
    fun openMe() {
        mode = Mode.Profile
        render()
        if (Account.signedIn) Thread { Account.refresh(); ui.post { if (mode == Mode.Profile) render() } }.start()
    }

    // The artists you play most, with their pictures asked for once.
    private val artistPics = HashMap<String, String?>()
    private val artistAsked = HashSet<String>()

    private fun topArtists(): List<Pair<String, Int>> = Library.events.takeLast(250).map { it.song.artist.trim() }.filter { it.isNotEmpty() }
        .groupingBy { it }.eachCount().entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key }).take(6).map { it.key to it.value }

    private fun artistCard(artists: List<Pair<String, Int>>) {
        artists.forEach { (artist, _) ->
            val name = artist.substringBefore(',').trim()
            if (artistAsked.add(name)) Thread {
                val found = runCatching {
                    JSONObject(Core.searchKind(name, "artists")).optJSONArray("items")?.let { a -> (0 until a.length()).mapNotNull { Item.fromJson(a.getJSONObject(it)) }.firstOrNull { it.kind == "artist" }?.cover }
                }.getOrNull()
                if (found != null) ui.post { artistPics[name] = found; if (mode == Mode.Profile) render() }
            }.start()
        }
        val row = LinearLayout(c)
        artists.forEach { (artist, count) ->
            val name = artist.substringBefore(',').trim()
            row.addView(LinearLayout(c).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                background = pressable()
                addView(avatar(name, artistPics[name], 72, null), LinearLayout.LayoutParams(c.dp(72), c.dp(72)))
                addView(c.label(13f, Ui.TEXT, bold = true).apply { text = artist; gravity = Gravity.CENTER; maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END; setPadding(0, c.dp(6), 0, 0) })
                addView(c.label(12f, Ui.MUTED).apply { text = "$count " + if (count == 1) "play" else "plays"; gravity = Gravity.CENTER })
                setOnClickListener { host.openArtist(name) }
            }, LinearLayout.LayoutParams(c.dp(88), ViewGroup.LayoutParams.WRAP_CONTENT))
        }
        card(c.label(14f, Ui.MUTED, bold = true).apply { text = tr("Top artists lately"); setPadding(0, 0, 0, c.dp(10)) },
            android.widget.HorizontalScrollView(c).apply { isHorizontalScrollBarEnabled = false; addView(row) })
    }

    /** Back button: leaves the profile or the shop first. */
    fun back(): Boolean {
        if (mode == Mode.Friends) return false
        mode = if (mode == Mode.Shop && Account.signedIn) Mode.Profile else Mode.Friends
        render()
        loadFriends()
        return true
    }

    // ---- small building blocks ----

    private fun input(hint: String, password: Boolean = false, text: String = "") = EditText(c).apply {
        this.hint = hint
        setText(text)
        setHintTextColor(Ui.MUTED)
        setTextColor(Ui.TEXT)
        setSingleLine()
        inputType = if (password) InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD else InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS
        background = roundRect(Ui.SURFACE, c.dp(24))
        setPadding(c.dp(18), c.dp(12), c.dp(18), c.dp(12))
    }

    private fun button(text: String, primary: Boolean = false, action: () -> Unit) = c.label(14f, if (primary) Ui.CHROME else Ui.TEXT, bold = true).apply {
        this.text = text
        gravity = Gravity.CENTER
        background = roundRect(if (primary) Ui.TEXT else Ui.SURFACE, c.dp(22))
        setPadding(c.dp(18), c.dp(10), c.dp(18), c.dp(10))
        setOnClickListener { action() }
    }

    private fun wide(top: Int = 10) = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(top) }

    private fun side(left: Int = 10) = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { leftMargin = c.dp(left) }

    private fun title(text: String) = c.label(26f, Ui.TEXT, bold = true).apply { this.text = text }

    private fun note(text: String, color: Int = Ui.MUTED) = c.label(14f, color, lines = 6).apply { this.text = text; setPadding(0, c.dp(8), 0, c.dp(4)) }

    private fun section(text: String) {
        body.addView(c.label(16f, Ui.TEXT, bold = true).apply { this.text = text; setPadding(0, c.dp(22), 0, c.dp(6)) })
    }

    /** A round picture, or the person's first letter until (or unless) there is one. */
    private fun avatar(name: String, url: String?, size: Int, equipped: JSONObject? = null): View {
        val letter = c.label(size / 2.6f, Ui.TEXT, bold = true).apply {
            text = name.take(1).uppercase()
            gravity = Gravity.CENTER
        }
        val image = ImageView(c).apply { scaleType = ImageView.ScaleType.CENTER_CROP }
        val box = FrameLayout(c).apply {
            background = roundRect(Ui.RAISED, c.dp(size))
            clipRounded(c.dp(size) / 2)
            addView(letter, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
            addView(image, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        }
        if (url != null) Images.load(image, url, c.dp(size))
        box.layoutParams = LinearLayout.LayoutParams(c.dp(size), c.dp(size))
        return Shop.decorate(c, box, size, equipped)
    }

    /** A picture address from the profile; the server sends null when there is none, which optString turns into "null". */
    private fun link(json: JSONObject, key: String): String? = if (json.isNull(key)) null else json.optString(key).ifEmpty { null }

    private fun failed(reply: JSONObject): Boolean {
        val error = reply.optString("error")
        if (error.isNotEmpty()) c.say(error)
        return error.isNotEmpty()
    }

    // ---- screens ----

    private fun render() {
        val profile = Account.signedIn && (mode == Mode.Profile || mode == Mode.Person)
        // A frame and an effect belong to the profile on screen, and to nothing else.
        val worn = when {
            !Account.signedIn -> null
            mode == Mode.Profile -> Account.profile.optJSONObject("equipped")
            mode == Mode.Person -> details?.optJSONObject("equipped") ?: viewing?.optJSONObject("equipped")
            else -> null
        }
        // An art frame, if this person picked one, goes round the whole page and the content sits inside its window.
        val whoId = if (profile) (if (mode == Mode.Profile) Account.profile.optString("id") else viewing?.optString("id")) else null
        if (!whoId.isNullOrEmpty()) NameStyle.need(whoId) { render() }
        val art = NameStyle.lookOf(whoId)?.frame?.takeIf { it.isNotEmpty() && Frames.meta(c, it) != null }
        val room = art?.let { Frames.margins(c, it, c.resources.displayMetrics.widthPixels) }
        if (art != null) frameView.art(art) else { frameView.art(null); Shop.worn(worn, "frame").let { frameView.show(it?.first, it?.second) } }
        Shop.worn(worn, "effect").let { effectView.show(it?.first, it?.second) }
        body.removeAllViews()
        // The profile runs edge to edge so its cover can; everything else has a margin.
        if (room != null) body.setPadding(room[0], room[1], room[2], maxOf(room[3], c.dp(16)))
        else body.setPadding(if (profile) 0 else c.dp(20), if (profile) 0 else c.dp(16), if (profile) 0 else c.dp(20), c.dp(16))
        when {
            !Account.signedIn -> signInForm()
            mode == Mode.Person -> drawPerson()
            mode == Mode.Shop -> shop.draw(body)
            profile -> drawProfile()
            else -> drawFriends()
        }
    }

    private fun signInForm() {
        body.addView(title(tr("Friends")))
        body.addView(note(tr("Sign in with your Roy account to see your friends and what they are listening to. It is the same account as on the PC app, and your library follows you.")))
        val login = input(if (creating) tr("Username") else tr("Email or username"))
        val email = input("Email").takeIf { creating }
        val password = input(tr("Password"), password = true)
        val error = c.label(13f, 0xFFFF6B6B.toInt(), lines = 4)
        body.addView(login, wide())
        email?.let { body.addView(it, wide()) }
        body.addView(password, wide())
        body.addView(error, wide())
        body.addView(button(if (creating) tr("Create account") else tr("Sign in"), true) {
            if (busy) return@button
            busy = true
            error.text = ""
            val (a, b, e) = Triple(login.text.toString().trim(), password.text.toString(), email?.text?.toString()?.trim())
            Thread {
                val problem = Account.enter(a, b, e)
                ui.post {
                    busy = false
                    if (problem != null) error.text = problem else signedIn()
                }
            }.start()
        }, wide())
        if (!creating) body.addView(button(tr("Continue with Google")) { google(error) }, wide())
        body.addView(button(if (creating) tr("I already have an account") else tr("Create an account")) {
            creating = !creating
            render()
        }, wide())
        if (!creating) body.addView(c.label(13f, Ui.MUTED).apply {
            text = tr("Forgot your password?")
            setPadding(0, c.dp(16), 0, 0)
            setOnClickListener { forgot(login.text.toString().trim()) }
        })
    }

    private fun signedIn() {
        mode = Mode.Friends
        render()
        loadFriends()
        Sync.now()
    }

    /** Google sign-in happens in the browser; this waits for it to finish. */
    private fun google(error: TextView) {
        if (busy) return
        busy = true
        error.text = tr("Opening Google...")
        Thread {
            val start = Account.googleStart()
            if (start == null) {
                ui.post { busy = false; error.text = tr("Google sign-in is not available right now.") }
                return@Thread
            }
            ui.post { c.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(start.first)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); error.text = tr("Finish signing in with Google in your browser, then come back here.") }
            val until = System.currentTimeMillis() + 10 * 60_000
            while (System.currentTimeMillis() < until) {
                Thread.sleep(2_000)
                val result = Account.googlePickup(start.second) ?: continue
                ui.post {
                    busy = false
                    if (result.isEmpty()) signedIn() else error.text = result
                }
                return@Thread
            }
            ui.post { busy = false; error.text = tr("Google sign-in expired. Try again.") }
        }.start()
    }

    private fun forgot(login: String) {
        val field = input(tr("Your email or username"), text = login)
        dialog(tr("Reset password"), field, tr("Send code")) {
            val email = field.text.toString().trim()
            Thread {
                val reply = Account.call("POST", "/password/forgot", JSONObject().put("login", email))
                ui.post { if (!failed(reply)) resetPassword(email) }
            }.start()
        }
    }

    private fun resetPassword(email: String) {
        val code = input(tr("6-digit code")).apply { inputType = InputType.TYPE_CLASS_NUMBER }
        val password = input(tr("New password"), password = true)
        val column = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            addView(note(tr("We emailed a code to {}. Check Spam or Junk if you do not see it.", email)))
            addView(code, wide())
            addView(password, wide())
        }
        dialog(tr("Enter the code"), column, tr("Change password")) {
            Thread {
                val reply = Account.call("POST", "/password/reset", JSONObject().put("login", email).put("code", code.text.toString().trim()).put("password", password.text.toString()))
                ui.post { if (!failed(reply)) c.say(tr("Password changed. Sign in with it now.")) }
            }.start()
        }
    }

    private fun dialog(heading: String, content: View, ok: String, action: () -> Unit) {
        val holder = LinearLayout(c).apply {
            setPadding(c.dp(20), c.dp(8), c.dp(20), 0)
            addView(content, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        }
        (c as Activity).ask(heading, content = holder, ok = ok) { action() }
    }

    // ---- friends ----

    private var suggestedAt = 0L

    /** [fresh]: the tab was just opened or something changed, so suggestions are asked for again too. */
    private fun loadFriends(fresh: Boolean = true) {
        Rooms.load { if (mode == Mode.Friends && Account.signedIn) render() }
        // Suggestions hardly change: the 20-second refresh asks for them only every 10 minutes.
        val suggest = fresh || System.currentTimeMillis() - suggestedAt > 10 * 60_000
        if (suggest) suggestedAt = System.currentTimeMillis()
        Thread {
            val reply = Account.call("GET", "/social")
            val found = if (suggest) Account.call("GET", "/friends/suggestions").optJSONArray("suggestions") else null
            val people = if (suggest) (0 until (found?.length() ?: 0)).map { found!!.getJSONObject(it) } else suggestions
            ui.post {
                suggestions = people
                if (suggest) Snapshot.write("suggestions", org.json.JSONArray(people))
                // Their pictures are ready before the list is drawn.
                val friends = reply.optJSONArray("friends")
                val pictures = ArrayList<String?>()
                for (i in 0 until (friends?.length() ?: 0)) friends!!.getJSONObject(i).let { f -> pictures += Account.avatarUrl(f.optString("id"), f.optInt("avatar_version")) }
                people.forEach { p -> pictures += Account.avatarUrl(p.optString("id"), p.optInt("avatar_version")) }
                Images.prefetch(pictures, c.dp(44))
                if (reply.has("error")) {
                    if (mode == Mode.Friends && !Account.signedIn) render()
                    social = reply
                } else {
                    social = reply
                    Snapshot.write("social", reply)
                }
                if (mode == Mode.Friends) render()
            }
        }.start()
    }

    private fun drawFriends() {
        body.addView(title(tr("Friends")))
        val me = Account.profile
        val card = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            background = roundRect(Ui.SURFACE, c.dp(14))
            setPadding(c.dp(12), c.dp(10), c.dp(12), c.dp(10))
            addView(avatar(Account.name, link(me, "avatar_url"), 44, me.optJSONObject("equipped")))
            addView(LinearLayout(c).apply {
                orientation = LinearLayout.VERTICAL
                addView(c.label(15f, Ui.TEXT, bold = true).also { NameStyle.bind(it, me.optString("id"), Account.name, 15f) })
                addView(c.label(13f, Ui.MUTED).apply { text = (if (Account.invisible) tr("Invisible") else tr("Online")) + "  -  ${Account.orbs} Orbs" })
            }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { leftMargin = c.dp(12) })
            setOnClickListener { mode = Mode.Profile; render() }
        }
        body.addView(card, wide(12))
        val actions = LinearLayout(c)
        actions.addView(button(tr("Add friend"), true) { addFriend() })
        body.addView(actions, wide(12))
        if (social.has("error")) {
            body.addView(note(social.getString("error")))
            return
        }
        drawGroups()
        val incoming = social.optJSONArray("incoming")
        if (incoming != null && incoming.length() > 0) {
            section(tr("Requests"))
            for (i in 0 until incoming.length()) request(incoming.getJSONObject(i))
        }
        // Friends asking to Blend with your music: nothing is shared until you allow it.
        val blends = social.optJSONArray("blend_requests")
        if (blends != null && blends.length() > 0) {
            section(tr("Want to Blend with your music"))
            for (i in 0 until blends.length()) blendRequest(blends.getJSONObject(i))
        }
        val friends = social.optJSONArray("friends")
        section(tr("Your friends"))
        if (friends == null || friends.length() == 0) {
            body.addView(note(tr("No friends yet. Add one by username.")))
        } else {
            (0 until friends.length()).map { friends.getJSONObject(it) }.sortedByDescending { it.optBoolean("online") }.forEach(::friend)
        }
        if (suggestions.isNotEmpty()) {
            section(tr("People you may know"))
            suggestions.forEach(::suggestion)
        }
        val outgoing = social.optJSONArray("outgoing")
        if (outgoing != null && outgoing.length() > 0) {
            section(tr("Waiting for an answer"))
            for (i in 0 until outgoing.length()) outgoing.getJSONObject(i).let { p -> row(p, tr("Request sent")).apply { foreground = pressable(); setOnClickListener { openPerson(p) } } }
        }
    }

    /** Groups, like Discord servers: each opens its channels; the voice channel you are in is shown on top. */
    private fun drawGroups() {
        section(tr("Groups"))
        Rooms.channel?.let {
            body.addView(LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                background = roundRect(Skins.overlay(0x22), c.dp(14))
                setPadding(c.dp(12), c.dp(10), c.dp(12), c.dp(10))
                addView(c.icon(R.drawable.ic_volume, Ui.GREEN, 32, 4))
                addView(LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(c.label(14f, Ui.GREEN, bold = true).apply { text = tr("Voice connected") })
                    addView(c.label(13f, Ui.MUTED).apply { text = Rooms.channelName + " / " + Rooms.groupName })
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { leftMargin = c.dp(10) })
                addView(button(tr("Leave")) { Rooms.leave(); render() })
                foreground = pressable()
                setOnClickListener { Rooms.show?.invoke(null) }
            }, wide(4))
        }
        val groups = (0 until Rooms.groups.length()).map { Rooms.groups.getJSONObject(it) }
        groups.forEach { g ->
            val listening = g.optJSONArray("channels")?.let { a -> (0 until a.length()).sumOf { a.getJSONObject(it).optJSONArray("voice")?.length() ?: 0 } } ?: 0
            val members = g.optJSONArray("members")?.length() ?: 0
            body.addView(LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                setPadding(0, c.dp(8), 0, c.dp(8))
                foreground = pressable()
                addView(c.label(18f, Ui.TEXT, bold = true).apply {
                    text = g.optString("name").take(1).uppercase()
                    gravity = Gravity.CENTER
                    background = roundRect(Ui.RAISED, c.dp(14))
                }, LinearLayout.LayoutParams(c.dp(44), c.dp(44)))
                addView(LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(c.label(15f, Ui.TEXT, bold = true).apply { text = g.optString("name") })
                    addView(c.label(13f, if (listening > 0) Ui.GREEN else Ui.MUTED).apply { text = "$members member" + (if (members == 1) "" else "s") + if (listening > 0) tr("  -  {} listening", listening) else "" })
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { leftMargin = c.dp(12) })
                setOnClickListener { Rooms.show?.invoke(g.optString("id")) }
            }, wide(0))
        }
        if (Rooms.loaded && groups.isEmpty()) body.addView(note(tr("Make a group with your friends: chat in its channels, and listen together in its voice channels.")))
        body.addView(LinearLayout(c).apply {
            addView(button(tr("New group")) {
                val field = input(tr("Group name")).apply { inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES }
                dialog(tr("New group"), field, tr("Create")) {
                    val name = field.text.toString().trim()
                    if (name.isNotEmpty()) Rooms.change("POST", "/groups", JSONObject().put("name", name)) { reply -> render(); Rooms.show?.invoke(reply.optString("created")) }
                }
            })
        }, wide(6))
    }

    private fun row(person: JSONObject, line: String, extra: View? = null, badge: Int = 0): LinearLayout {
        val name = person.optString("display_name").ifEmpty { person.optString("username") }
        val texts = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            addView(c.label(15f, Ui.TEXT, bold = true).also { NameStyle.bind(it, person.optString("id"), name, 15f) })
            addView(c.label(13f, Ui.MUTED).apply { text = line; setPadding(0, c.dp(2), 0, 0) })
        }
        val plate = Shop.plate(c, person.optJSONObject("equipped"))
        val item = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            clipChildren = false
            if (plate != null) { background = plate; setPadding(c.dp(12), c.dp(10), c.dp(12), c.dp(10)) } else setPadding(0, c.dp(8), 0, c.dp(8))
            addView(avatar(name, Account.avatarUrl(person.optString("id"), person.optInt("avatar_version")), 44, person.optJSONObject("equipped")))
            addView(texts, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { leftMargin = c.dp(12) })
            if (badge > 0) addView(c.label(12f, Ui.CHROME, bold = true).apply {
                text = badge.toString()
                gravity = Gravity.CENTER
                background = roundRect(Ui.GREEN, c.dp(10))
                setPadding(c.dp(7), c.dp(2), c.dp(7), c.dp(2))
            })
            extra?.let { addView(it) }
        }
        body.addView(item)
        return item
    }

    private fun friend(person: JSONObject) {
        val listening = person.optJSONObject("listening")
        val line = when {
            listening != null -> (if (listening.optBoolean("playing")) tr("Listening to ") else tr("Paused: ")) + listening.optString("title") + " - " + listening.optString("artist")
            person.optBoolean("online") -> tr("Online")
            else -> tr("Offline")
        }
        val unread = social.optJSONObject("unread")?.optInt(person.optString("id")) ?: 0
        row(person, line, badge = unread).apply {
            foreground = pressable()
            setOnClickListener { openPerson(person) }
        }
    }

    private var viewing: JSONObject? = null
    private var details: JSONObject? = null

    /** Opens someone's profile card: cover, picture, bio, the friends you share, and a Message button. */
    fun openPerson(person: JSONObject) {
        viewing = person
        details = null
        mode = Mode.Person
        render()
        val id = person.optString("id")
        Thread {
            val reply = Account.call("GET", "/people/$id")
            ui.post {
                if (viewing?.optString("id") == id) {
                    details = reply.takeIf { !it.has("error") }
                    if (mode == Mode.Person) render()
                }
            }
        }.start()
    }

    private fun drawPerson() {
        val person = viewing ?: return
        val inset = if (Shop.worn(details?.optJSONObject("equipped") ?: person.optJSONObject("equipped"), "frame") != null) 16 else 12
        val info = details
        val id = person.optString("id")
        val name = person.optString("display_name")
        val relation = info?.optString("relation") ?: if (social.optJSONArray("friends")?.let { list -> (0 until list.length()).any { list.getJSONObject(it).optString("id") == id } } == true) "friend" else "none"
        val tint = intArrayOf(0xFF5B3A8E.toInt(), 0xFF8E3A5B.toInt(), 0xFF3A6E8E.toInt(), 0xFF8E6E3A.toInt(), 0xFF3A8E5B.toInt())[(name.hashCode() and 0x7fffffff) % 5]
        val cover = ImageView(c).apply {
            scaleType = ImageView.ScaleType.CENTER_CROP
            background = android.graphics.drawable.GradientDrawable(android.graphics.drawable.GradientDrawable.Orientation.TL_BR, intArrayOf(tint, 0xFF14141C.toInt()))
        }
        Account.bannerUrl(id, person.optInt("banner_version"))?.let { Images.load(cover, it, c.dp(480)) }
        body.addView(FrameLayout(c).apply {
            addView(cover, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, c.dp(130)))
            addView(c.icon(R.drawable.ic_down, Ui.TEXT, 40, 9).apply {
                rotation = 90f
                background = roundRect(0x99000000.toInt(), c.dp(20))
                setOnClickListener { back() }
            }, LayoutParams(c.dp(40), c.dp(40), Gravity.TOP or Gravity.START).apply { setMargins(c.dp(inset), c.dp(inset), 0, 0) })
            if (relation == "friend") addView(c.icon(R.drawable.ic_more, Ui.TEXT, 40, 9).apply {
                background = roundRect(0x99000000.toInt(), c.dp(20))
                setOnClickListener { friendMenu(person, person.optJSONObject("listening")) }
            }, LayoutParams(c.dp(40), c.dp(40), Gravity.TOP or Gravity.END).apply { setMargins(0, c.dp(inset), c.dp(inset), 0) })
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))

        val listening = person.optJSONObject("listening")
        val online = person.optBoolean("online")
        val ring = FrameLayout(c).apply {
            clipChildren = false
            background = roundRect(Ui.BG, c.dp(52))
            setPadding(c.dp(5), c.dp(5), c.dp(5), c.dp(5))
            addView(avatar(name, Account.avatarUrl(id, person.optInt("avatar_version")), 86, details?.optJSONObject("equipped") ?: person.optJSONObject("equipped")))
            if (relation == "friend") addView(View(c).apply {
                background = roundRect(if (online) 0xFF23A55A.toInt() else 0xFF80848E.toInt(), c.dp(10)).also { it.setStroke(c.dp(3), Ui.BG) }
            }, LayoutParams(c.dp(24), c.dp(24), Gravity.BOTTOM or Gravity.END))
        }
        body.addView(ring, LinearLayout.LayoutParams(c.dp(96), c.dp(96)).apply { topMargin = -c.dp(46); marginStart = c.dp(if (Shop.worn(details?.optJSONObject("equipped") ?: person.optJSONObject("equipped"), "decoration") != null) 40 else 14) })
        body.addView(c.label(25f, Ui.TEXT, bold = true).apply { setPadding(c.dp(18), c.dp(if (Shop.worn(details?.optJSONObject("equipped") ?: person.optJSONObject("equipped"), "decoration") != null) 30 else 8), c.dp(18), 0); NameStyle.bind(this, id, name, 25f) })
        body.addView(c.label(14f, Ui.MUTED).apply { text = "@" + person.optString("username"); setPadding(c.dp(18), c.dp(2), c.dp(18), 0) })

        // Message and the rest, like the buttons under a Discord profile.
        fun wideButton(label: String, primary: Boolean, run: () -> Unit) = c.label(15f, if (primary) Ui.CHROME else Ui.TEXT, bold = true).apply {
            text = label
            gravity = Gravity.CENTER
            background = roundRect(if (primary) Ui.TEXT else Ui.SURFACE, c.dp(24))
            setPadding(0, c.dp(13), 0, c.dp(13))
            setOnClickListener { run() }
        }
        val actions = LinearLayout(c)
        fun put(view: View) = actions.addView(view, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { if (actions.childCount > 0) marginStart = c.dp(10) })
        when (relation) {
            "friend" -> {
                put(wideButton(tr("Message"), true) { host.openChat(person) })
                put(wideButton("Blend", false) { Blend.make(c as Activity, host, id, name) })
            }
            "incoming" -> {
                put(wideButton(tr("Accept"), true) { answer(person, "accept"); mode = Mode.Friends; render() })
                put(wideButton(tr("Decline"), false) { answer(person, "decline"); mode = Mode.Friends; render() })
            }
            "outgoing" -> put(wideButton(tr("Request sent"), false) {})
            "none" -> put(wideButton(tr("Add friend"), true) {
                Thread {
                    val reply = Account.call("POST", "/friends/request", JSONObject().put("username", person.optString("username")))
                    ui.post { if (!failed(reply)) c.say(if (reply.optBoolean("accepted")) tr("You are now friends") else tr("Request sent to {}", name)); loadFriends(); openPerson(person) }
                }.start()
            })
        }
        if (actions.childCount > 0) body.addView(actions, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { setMargins(c.dp(16), c.dp(14), c.dp(16), 0) })

        // The friends you both have: little overlapping pictures and a count.
        val mutual = info?.optJSONArray("mutual")
        if (mutual != null && mutual.length() > 0) {
            val people = (0 until mutual.length()).map { mutual.getJSONObject(it) }
            val faces = LinearLayout(c)
            people.take(4).forEachIndexed { i, p ->
                faces.addView(FrameLayout(c).apply {
                    background = roundRect(Ui.SURFACE, c.dp(15))
                    setPadding(c.dp(2), c.dp(2), c.dp(2), c.dp(2))
                    addView(avatar(p.optString("display_name"), Account.avatarUrl(p.optString("id"), p.optInt("avatar_version")), 26), LayoutParams(c.dp(26), c.dp(26)))
                }, LinearLayout.LayoutParams(c.dp(30), c.dp(30)).apply { if (i > 0) marginStart = -c.dp(8) })
            }
            card(LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                background = pressable()
                addView(faces)
                addView(c.label(15f, Ui.TEXT, bold = true).apply {
                    text = if (people.size == 1) tr("1 mutual friend") else tr("{} mutual friends", people.size)
                    setPadding(c.dp(12), 0, 0, 0)
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                addView(c.label(18f, Ui.MUTED).apply { text = "›" })
                setOnClickListener {
                    Sheet.show(c as Activity, tr("Mutual friends"), tr("You and {}", name), null, people.map { p ->
                        Sheet.Option(p.optString("display_name") + "  @" + p.optString("username")) { openPerson(p) }
                    })
                }
            })
        }

        if (listening != null) card(listenCard(listening)).apply {
            foreground = pressable()
            setOnClickListener { playHeard(listening) }
        }

        fun date(seconds: Long) = java.text.SimpleDateFormat("d MMMM yyyy", I18n.locale).format(java.util.Date(seconds * 1000))
        val bio = person.optString("bio").ifEmpty { info?.optString("bio").orEmpty() }
        val facts = ArrayList<View>()
        facts += c.label(14f, Ui.MUTED, bold = true).apply { text = tr("About me") }
        facts += c.label(15f, Ui.TEXT, lines = 10).apply { text = bio.ifEmpty { tr("Nothing here yet.") }; ellipsize = null; setPadding(0, c.dp(6), 0, c.dp(12)) }
        val dates = listOfNotNull(
            info?.optLong("joined")?.takeIf { it > 0 }?.let { tr("Member since") to date(it) },
            if (info != null && !info.isNull("friends_since")) info.optLong("friends_since").takeIf { it > 0 }?.let { tr("Friends since") to date(it) } else null,
        )
        if (dates.isNotEmpty()) facts += LinearLayout(c).apply {
            dates.forEachIndexed { i, (label, value) ->
                addView(LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(c.label(13f, Ui.MUTED, bold = true).apply { text = label })
                    addView(c.label(15f, Ui.TEXT, bold = true).apply { text = value; setPadding(0, c.dp(4), 0, 0) })
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { if (i > 0) marginStart = c.dp(12) })
            }
        }
        card(*facts.toTypedArray())
        body.addView(View(c), LinearLayout.LayoutParams(1, c.dp(24)))
    }


    /** What a friend is playing, like the PC app's card: the cover, the song, a green "Listening on Roy Music" line and a moving progress bar. */
    private fun listenCard(listening: JSONObject): View {
        val playing = listening.optBoolean("playing")
        val duration = listening.optDouble("duration", 0.0)
        val start = listening.optDouble("position", 0.0)
        val at = listening.optDouble("at", 0.0)
        fun position(): Double {
            val now = System.currentTimeMillis() / 1000.0
            return (if (playing && at > 0) start + (now - at) else start).coerceIn(0.0, if (duration > 0) duration else start)
        }
        fun clock(seconds: Double) = "%d:%02d".format(seconds.toInt() / 60, seconds.toInt() % 60)

        val cover = ImageView(c).apply {
            scaleType = ImageView.ScaleType.CENTER_CROP
            background = roundRect(Ui.RAISED, c.dp(10))
            clipRounded(c.dp(10))
        }
        Images.load(cover, listening.optString("cover").ifEmpty { null }, c.dp(64))
        val status = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(View(c).apply { background = roundRect(if (playing) Ui.GREEN else Ui.MUTED, c.dp(4)) }, LinearLayout.LayoutParams(c.dp(7), c.dp(7)).apply { marginEnd = c.dp(6) })
            addView(c.label(12f, if (playing) Ui.GREEN else Ui.MUTED, bold = true).apply { text = if (playing) tr("Listening on Roy Music") else tr("Paused") })
        }
        val texts = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            addView(c.label(16f, Ui.TEXT, bold = true).apply { text = listening.optString("title") })
            addView(c.label(14f, Ui.MUTED).apply { text = listening.optString("artist") })
            addView(status, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(4) })
        }
        val top = LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(cover, LinearLayout.LayoutParams(c.dp(64), c.dp(64)))
            addView(texts, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = c.dp(14) })
        }
        val box = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; addView(top) }
        if (duration > 0) {
            val done = View(c).apply { background = roundRect(Ui.GREEN, c.dp(2)) }
            val rest = View(c).apply { background = roundRect(Skins.overlay(0x33), c.dp(2)) }
            val bar = LinearLayout(c).apply {
                addView(done, LinearLayout.LayoutParams(0, c.dp(4), 0f))
                addView(rest, LinearLayout.LayoutParams(0, c.dp(4), 1f))
            }
            val elapsed = c.label(11f, Ui.MUTED).apply { text = clock(0.0) }
            val times = LinearLayout(c).apply {
                addView(elapsed, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                addView(c.label(11f, Ui.MUTED).apply { text = clock(duration) })
            }
            box.addView(bar, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(14) })
            box.addView(times, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = c.dp(4) })
            fun refresh() {
                val fraction = (position() / duration).coerceIn(0.0, 1.0).toFloat()
                (done.layoutParams as LinearLayout.LayoutParams).weight = fraction
                (rest.layoutParams as LinearLayout.LayoutParams).weight = 1f - fraction
                bar.requestLayout()
                elapsed.text = clock(position())
            }
            refresh()
            if (playing) {
                // Moves every second while the card is on screen.
                val tick = object : Runnable {
                    override fun run() {
                        if (!box.isAttachedToWindow) return
                        refresh()
                        box.postDelayed(this, 1000)
                    }
                }
                box.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
                    override fun onViewAttachedToWindow(v: View) { v.postDelayed(tick, 1000) }
                    override fun onViewDetachedFromWindow(v: View) {}
                })
            }
        }
        return box
    }

    /** Asks first, then plays the best match for what a friend is listening to; falls back to Search if nothing is found. */
    private fun playHeard(listening: JSONObject) {
        val query = "${listening.optString("title")} ${listening.optString("artist")}"
        (c as Activity).ask(tr("Play this song?"), query, ok = tr("Play")) {
            Thread {
                val found = runCatching { songsOf(JSONObject(Core.searchSource(query, "ytmusic"))) }.getOrDefault(emptyList())
                ui.post { if (found.isEmpty()) host.search(query) else host.play(found, 0) }
            }.start()
        }
    }

    private fun friendMenu(person: JSONObject, listening: JSONObject?) {
        val options = ArrayList<Pair<String, () -> Unit>>()
        options += tr("Message") to { host.openChat(person) }
        options += tr("Blend our music") to { Blend.make(c as Activity, host, person.optString("id"), person.optString("display_name")) }
        if (listening != null) options += tr("Play what they are playing") to { playHeard(listening) }
        options += tr("Remove friend") to {
            (c as Activity).ask(tr("Remove {}?", person.optString("display_name")), tr("Your chat with them is deleted too."), ok = tr("Remove"), danger = true) {
                Thread { Account.call("DELETE", "/friends/${person.optString("id")}"); loadFriends() }.start()
            }
        }
        Sheet.show(c as Activity, person.optString("display_name"), "@" + person.optString("username"), Account.avatarUrl(person.optString("id"), person.optInt("avatar_version")),
            options.map { (label, run) -> Sheet.Option(label, color = if (label == tr("Remove friend")) 0xFFFF6B6B.toInt() else Ui.TEXT, run = run) })
    }

    private fun request(person: JSONObject) {
        val buttons = LinearLayout(c).apply {
            addView(button(tr("Accept"), true) { answer(person, "accept") })
            addView(button(tr("Decline")) { answer(person, "decline") }, side(8))
        }
        row(person, "@" + person.optString("username"), buttons).apply { foreground = pressable(); setOnClickListener { openPerson(person) } }
    }

    private fun blendRequest(person: JSONObject) {
        val reply = { accept: Boolean ->
            Thread {
                Account.call("POST", "/blend/${person.optString("id")}/answer", JSONObject().put("accept", accept))
                ui.post { c.say(if (accept) tr("They can Blend with your music now") else tr("Blend request removed")) }
                loadFriends()
            }.start()
        }
        val buttons = LinearLayout(c).apply {
            addView(button(tr("Allow"), true) { reply(true) })
            addView(button(tr("Not now")) { reply(false) }, side(8))
        }
        row(person, "@" + person.optString("username"), buttons).apply { foreground = pressable(); setOnClickListener { openPerson(person) } }
    }

    /** Someone your friends know: one tap sends the request. */
    private fun suggestion(person: JSONObject) {
        val mutual = person.optInt("mutual")
        val line = "@" + person.optString("username") + "  •  " + (if (mutual == 1) tr("1 mutual friend") else tr("{} mutual friends", mutual))
        val add = button(tr("Add"), true) {
            Thread {
                val reply = Account.call("POST", "/friends/request", JSONObject().put("username", person.optString("username")))
                ui.post {
                    if (!failed(reply)) c.say(if (reply.optBoolean("accepted")) tr("You are now friends") else tr("Request sent to {}", person.optString("display_name")))
                    loadFriends()
                }
            }.start()
        }
        row(person, line, add).apply { foreground = pressable(); setOnClickListener { openPerson(person) } }
    }

    private fun answer(person: JSONObject, what: String) {
        Thread {
            Account.call("POST", "/friends/$what", JSONObject().put("id", person.optString("id")))
            loadFriends()
        }.start()
    }

    private fun addFriend() {
        val field = input(tr("Their username"))
        dialog(tr("Add friend"), field, tr("Send request")) {
            val name = field.text.toString().trim()
            Thread {
                val reply = Account.call("POST", "/friends/request", JSONObject().put("username", name))
                ui.post {
                    if (!failed(reply)) c.say(if (reply.optBoolean("accepted")) tr("You are now friends") else tr("Request sent"))
                    loadFriends()
                }
            }.start()
        }
    }

    private fun card(vararg views: View) = LinearLayout(c).apply {
        orientation = LinearLayout.VERTICAL
        background = roundRect(Ui.SURFACE, c.dp(16))
        setPadding(c.dp(16), c.dp(14), c.dp(16), c.dp(14))
        views.forEach { addView(it) }
    }.also { body.addView(it, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { setMargins(c.dp(16), c.dp(12), c.dp(16), 0) }) }

    /** A tappable line inside a card: a label and an arrow. */
    private fun action(text: String, color: Int = Ui.TEXT, run: () -> Unit) = LinearLayout(c).apply {
        gravity = Gravity.CENTER_VERTICAL
        background = pressable()
        setPadding(0, c.dp(13), 0, c.dp(13))
        addView(c.label(15f, color).apply { this.text = text }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        addView(c.label(18f, Ui.MUTED).apply { this.text = "›" })
        setOnClickListener { run() }
    }

    private fun drawProfile() {
        val me = Account.profile
        val inset = if (Shop.worn(me.optJSONObject("equipped"), "frame") != null) 16 else 12
        val green = 0xFF1B5E3A.toInt()
        // Cover, with the back button floating over it.
        val cover = ImageView(c).apply {
            scaleType = ImageView.ScaleType.CENTER_CROP
            background = android.graphics.drawable.GradientDrawable(android.graphics.drawable.GradientDrawable.Orientation.TL_BR, intArrayOf(green, 0xFF0E2B1C.toInt()))
        }
        link(me, "banner_url")?.let { Images.load(cover, it, c.dp(480)) }
        val top = FrameLayout(c).apply {
            addView(cover, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, c.dp(130)))
            addView(c.icon(R.drawable.ic_down, Ui.TEXT, 40, 9).apply {
                rotation = 90f
                background = roundRect(0x99000000.toInt(), c.dp(20))
                setOnClickListener { back() }
            }, LayoutParams(c.dp(40), c.dp(40), Gravity.TOP or Gravity.START).apply { setMargins(c.dp(inset), c.dp(inset), 0, 0) })
            // The cover's own actions sit on it as small pills.
            fun pill(label: String, run: () -> Unit) = c.label(12f, 0xFFFFFFFF.toInt(), bold = true).apply {
                text = label
                gravity = Gravity.CENTER
                background = roundRect(0xB3000000.toInt(), c.dp(16))
                setPadding(c.dp(12), c.dp(7), c.dp(12), c.dp(7))
                setOnClickListener { run() }
            }
            addView(LinearLayout(c).apply {
                addView(pill(tr("Change cover")) { pick(12) })
                if (link(me, "banner_url") != null) addView(pill(tr("Remove")) { removeImage("/me/banner") }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginStart = c.dp(6) })
            }, LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.END).apply { setMargins(0, c.dp(inset), c.dp(inset), 0) })
        }
        body.addView(top, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))

        // The picture sits half over the cover with a ring in the page colour, and a status dot like Discord's.
        val ring = FrameLayout(c).apply {
            clipChildren = false
            background = roundRect(Ui.BG, c.dp(52))
            setPadding(c.dp(5), c.dp(5), c.dp(5), c.dp(5))
            addView(avatar(Account.name, link(me, "avatar_url"), 86, me.optJSONObject("equipped")))
            addView(View(c).apply {
                background = roundRect(if (Account.invisible) 0xFF80848E.toInt() else 0xFF23A55A.toInt(), c.dp(10)).also { it.setStroke(c.dp(3), Ui.BG) }
            }, LayoutParams(c.dp(24), c.dp(24), Gravity.BOTTOM or Gravity.END))
            setOnClickListener { pick(11) }
            if (link(me, "avatar_url") != null) addView(c.label(16f, 0xFFFFFFFF.toInt(), bold = true).apply {
                text = "×"
                gravity = Gravity.CENTER
                background = roundRect(0xE6000000.toInt(), c.dp(12)).also { it.setStroke(c.dp(2), Ui.BG) }
                setOnClickListener { removeImage("/me/avatar") }
            }, LayoutParams(c.dp(26), c.dp(26), Gravity.TOP or Gravity.END))
        }
        body.addView(ring, LinearLayout.LayoutParams(c.dp(96), c.dp(96)).apply { topMargin = -c.dp(46); marginStart = c.dp(if (Shop.worn(me.optJSONObject("equipped"), "decoration") != null) 40 else 14) })

        body.addView(c.label(25f, Ui.TEXT, bold = true).apply { setPadding(c.dp(18), c.dp(if (Shop.worn(me.optJSONObject("equipped"), "decoration") != null) 30 else 8), c.dp(18), 0); NameStyle.bind(this, me.optString("id"), Account.name, 25f) })
        body.addView(c.label(14f, Ui.MUTED).apply { text = tr("@{}  ·  tap your picture to change it", Account.username); setPadding(c.dp(18), c.dp(2), c.dp(18), 0) })
        body.addView(c.label(15f, Ui.CHROME, bold = true).apply {
            text = tr("Edit profile")
            gravity = Gravity.CENTER
            background = roundRect(Ui.TEXT, c.dp(24))
            setPadding(0, c.dp(13), 0, c.dp(13))
            setOnClickListener { editProfile() }
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { setMargins(c.dp(16), c.dp(14), c.dp(16), 0) })
        body.addView(c.label(15f, Ui.TEXT, bold = true).apply {
            text = tr("Name style")
            gravity = Gravity.CENTER
            background = roundRect(Ui.SURFACE, c.dp(24))
            setPadding(0, c.dp(13), 0, c.dp(13))
            setOnClickListener { editNameStyle() }
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { setMargins(c.dp(16), c.dp(10), c.dp(16), 0) })

        if (!me.optBoolean("email_verified")) {
            card(
                c.label(14f, 0xFFFFB84D.toInt(), bold = true).apply { text = tr("Verify your email") },
                c.label(13f, Ui.MUTED, lines = 3).apply { text = tr("{} is not verified yet.", me.optString("email")); ellipsize = null; setPadding(0, c.dp(4), 0, c.dp(4)) },
                action(tr("Enter the code")) { verifyEmail() },
                action(tr("Send a new code")) { Thread { val r = Account.call("POST", "/email/resend"); ui.post { if (!failed(r)) c.say(tr("Code sent. Check Spam or Junk too.")) } }.start() },
                action(tr("Change email")) { changeEmail() },
            )
        }

        // Orbs, like the balance card on Discord's profile.
        card(LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(c.label(15f, Ui.TEXT, bold = true).apply { text = tr("Orbs balance") }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                background = roundRect(Ui.RAISED, c.dp(18))
                minimumHeight = c.dp(36)
                setPadding(c.dp(10), 0, c.dp(14), 0)
                addView(OrbView(c), LinearLayout.LayoutParams(c.dp(18), c.dp(18)))
                addView(c.label(16f, Ui.TEXT, bold = true).apply { text = String.format(java.util.Locale.US, "%,d", Account.orbs); setPadding(c.dp(8), 0, 0, 0) })
            })
        }, c.label(12f, Ui.MUTED, lines = 2).apply { text = tr("Earn Orbs with daily listening quests and spend them on looks for your profile."); ellipsize = null; setPadding(0, c.dp(8), 0, c.dp(4)) },
            action(tr("Open the shop and quests")) { openShop() })

        topArtists().takeIf { it.isNotEmpty() }?.let(::artistCard)

        val bio = me.optString("bio")
        card(
            c.label(14f, Ui.MUTED, bold = true).apply { text = tr("About me") },
            c.label(15f, Ui.TEXT, lines = 10).apply { text = bio.ifEmpty { tr("Nothing here yet. Tap Edit profile to add a bio.") }; ellipsize = null; setPadding(0, c.dp(6), 0, c.dp(12)) },
            c.label(14f, Ui.MUTED, bold = true).apply { text = tr("Member since") },
            c.label(15f, Ui.TEXT).apply {
                text = java.text.SimpleDateFormat("d MMMM yyyy", I18n.locale).format(java.util.Date(me.optLong("created_at") * 1000))
                setPadding(0, c.dp(6), 0, 0)
            },
        )

        val online = c.label(14f, if (Account.invisible) Ui.TEXT else Ui.CHROME, bold = true).apply {
            text = tr("Online"); gravity = Gravity.CENTER
            background = roundRect(if (Account.invisible) Ui.RAISED else Ui.TEXT, c.dp(20))
            setPadding(0, c.dp(10), 0, c.dp(10))
            setOnClickListener { setStatus(false) }
        }
        val hidden = c.label(14f, if (Account.invisible) Ui.CHROME else Ui.TEXT, bold = true).apply {
            text = tr("Invisible"); gravity = Gravity.CENTER
            background = roundRect(if (Account.invisible) Ui.TEXT else Ui.RAISED, c.dp(20))
            setPadding(0, c.dp(10), 0, c.dp(10))
            setOnClickListener { setStatus(true) }
        }
        card(
            c.label(14f, Ui.MUTED, bold = true).apply { text = tr("Status") },
            LinearLayout(c).apply {
                addView(online, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = c.dp(6) })
                addView(hidden, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = c.dp(6) })
                setPadding(0, c.dp(10), 0, 0)
            },
        )

        val share = android.widget.Switch(c).apply {
            isChecked = me.optBoolean("share_taste", true)
            setOnCheckedChangeListener { _, on -> Thread { Account.accept(Account.call("PATCH", "/me", JSONObject().put("share_taste", on))) }.start() }
        }
        val bubbles = android.widget.Switch(c).apply {
            isChecked = Notifier.bubbles(c)
            setOnCheckedChangeListener { _, on -> Notifier.setBubbles(c, on) }
        }
        val live = android.widget.Switch(c).apply {
            isChecked = Notifier.live(c)
            setOnCheckedChangeListener { _, on ->
                Notifier.setLive(c, on)
                if (on) LiveService.askBatteryExemption(c)
            }
        }
        card(
            LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                setPadding(0, c.dp(6), 0, c.dp(6))
                addView(c.label(15f, Ui.TEXT).apply { text = tr("Let every friend Blend with my music") }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                addView(share)
            },
            LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                setPadding(0, c.dp(6), 0, c.dp(6))
                addView(c.label(15f, Ui.TEXT).apply { text = tr("Floating chat bubbles") }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                addView(bubbles)
            },
            LinearLayout(c).apply {
                gravity = Gravity.CENTER_VERTICAL
                setPadding(0, c.dp(6), 0, c.dp(6))
                addView(LinearLayout(c).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(c.label(15f, Ui.TEXT).apply { text = tr("Instant message notifications") })
                    addView(c.label(12f, Ui.MUTED).apply { text = tr("Keeps a quiet notification in the status bar") })
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                addView(live)
            },
            action(if (me.optBoolean("has_password")) tr("Change password") else tr("Set a password")) { changePassword(me.optBoolean("has_password")) },
            c.label(12f, Ui.MUTED).apply { text = tr("Your library follows your account on every device. ") + Sync.status; setPadding(0, c.dp(4), 0, 0) },
        )
        card(action(tr("Sign out"), 0xFFFF6B6B.toInt()) {
            Thread { Account.logout(); ui.post { mode = Mode.Friends; render() } }.start()
        })
        body.addView(View(c), LinearLayout.LayoutParams(1, c.dp(24)))
    }

    private fun setStatus(invisible: Boolean) {
        Account.setInvisible(invisible)
        // The player may only be asked from the main thread, so read it before going to the network.
        val song = Playback.song
        val position = Playback.controller?.currentPosition ?: 0
        val playing = Playback.controller?.isPlaying == true
        render()
        Thread { Account.presence(song, position, playing) }.start()
    }

    private fun editProfile() {
        val me = Account.profile
        val name = input(tr("Display name"), text = me.optString("display_name"))
        val user = input(tr("Username"), text = me.optString("username"))
        val bio = input(tr("Bio"), text = me.optString("bio"))
        var birthday = me.optString("birthday")
        val pick = button(if (birthday.isEmpty()) tr("Add your birthday") else tr("Birthday: {}", birthday)) {}
        pick.setOnClickListener {
            val now = java.util.Calendar.getInstance()
            val old = birthday.split('-').mapNotNull { it.toIntOrNull() }
            val (y, m, d) = if (old.size == 3) old else listOf(now.get(java.util.Calendar.YEAR) - 20, now.get(java.util.Calendar.MONTH) + 1, now.get(java.util.Calendar.DAY_OF_MONTH))
            android.app.DatePickerDialog(c, { _, year, month, day ->
                birthday = "%04d-%02d-%02d".format(year, month + 1, day)
                pick.text = tr("Birthday: {}", birthday)
            }, y, m - 1, d).apply { datePicker.maxDate = System.currentTimeMillis() }.show()
        }
        val column = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            addView(name, wide(0))
            addView(user, wide())
            addView(bio, wide())
            addView(pick, wide())
            addView(note(tr("Only you see it.")), wide(6))
        }
        dialog(tr("Edit profile"), column, tr("Save")) {
            val patch = JSONObject().put("display_name", name.text.toString().trim()).put("bio", bio.text.toString().trim())
            if (birthday != me.optString("birthday")) patch.put("birthday", birthday)
            if (user.text.toString().trim().lowercase() != me.optString("username")) patch.put("username", user.text.toString().trim())
            Thread {
                val reply = Account.call("PATCH", "/me", patch)
                val error = Account.accept(reply)
                ui.post { if (error != null) c.say(error); render() }
            }.start()
        }
    }

    /** Font, effect and colour for my own name, with a live preview; saved to the server and shown to everyone. */
    private fun editNameStyle() {
        val myId = Account.profile.optString("id")
        var look = NameStyle.lookOf(myId) ?: NameStyle.Look()
        var shop: NameStyle.Shop? = null
        // What the current picks still need paying for, as (kind, id, price).
        fun need() = listOf(Triple("font", look.font, shop?.cost("font:${look.font}") ?: 0), Triple("effect", look.effect, shop?.cost("effect:${look.effect}") ?: 0)).plus(if (look.frame.isNotEmpty()) listOf(Triple("frame", look.frame, shop?.cost("frame:${look.frame}") ?: 0)) else listOf()).filter { it.third > 0 }
        fun priced(kind: String, key: String, label: String) = (shop?.cost("$kind:$key") ?: 0).let { if (it > 0) "$label · $it" else label }
        val preview = c.label(26f, Ui.TEXT, bold = true)
        val column = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL }
        fun chip(label: String, selected: Boolean, tint: Int? = null, pick: () -> Unit) = c.label(14f, Ui.TEXT, bold = true).apply {
            text = label
            gravity = Gravity.CENTER
            background = android.graphics.drawable.GradientDrawable().apply {
                cornerRadius = c.dp(18).toFloat()
                setColor(tint ?: Ui.SURFACE)
                if (selected) setStroke(c.dp(2), Ui.TEXT)
            }
            setPadding(c.dp(14), c.dp(9), c.dp(14), c.dp(9))
            setOnClickListener { pick() }
        }
        // The rows are rebuilt on every pick; keep where each was scrolled to so the chosen chip stays in view.
        var rows = ArrayList<android.widget.HorizontalScrollView>()
        var scrolled = IntArray(3)
        fun row(items: List<View>) = android.widget.HorizontalScrollView(c).apply {
            val slot = rows.size
            rows.add(this)
            post { scrollTo(scrolled.getOrElse(slot) { 0 }, 0) }
            isHorizontalScrollBarEnabled = false
            addView(LinearLayout(c).apply { items.forEach { addView(it, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginEnd = c.dp(8) }) } })
        }
        fun draw() {
            scrolled = IntArray(rows.size) { rows[it].scrollX }
            rows = ArrayList()
            column.removeAllViews()
            preview.text = Account.name.ifEmpty { tr("Your name") }
            NameStyle.apply(preview, look)
            column.addView(preview, wide(0))
            column.addView(note(tr("Font")), wide(8))
            column.addView(row(NameStyle.FONTS.map { (key, label) -> chip(priced("font", key, tr(label)), look.font == key) { look = look.copy(font = key); draw() }.also { tv -> NameStyle.apply(tv, NameStyle.Look(key)) } }), wide(0))
            column.addView(note(tr("Effect")), wide(4))
            column.addView(row(NameStyle.EFFECTS.map { (key, label) -> chip(priced("effect", key, tr(label)), look.effect == key) { look = look.copy(effect = key); draw() }.also { tv -> NameStyle.apply(tv, NameStyle.Look(effect = key, color = look.color)) } }), wide(0))
            column.addView(note(tr("Colour")), wide(4))
            column.addView(row(listOf(chip("∅", look.color == null) { look = look.copy(color = null); draw() }) +
                NameStyle.SWATCHES.map { swatch -> chip("   ", look.color == swatch, swatch) { look = look.copy(color = swatch); draw() } }), wide(0))
            column.addView(note(tr("Frame")), wide(4))
            column.addView(row(listOf(chip(tr("None"), look.frame.isEmpty()) { look = look.copy(frame = ""); draw() }) +
                Frames.all(c).map { f -> chip(priced("frame", f.id, f.name), look.frame == f.id) { look = look.copy(frame = f.id); draw() } }), wide(0))
            val todo = need()
            val total = todo.sumOf { it.third }
            if (total > 0) {
                val orbs = shop?.orbs ?: 0
                column.addView(note("${tr("You have")} $orbs Orbs"), wide(10))
                column.addView(chip("${tr("Buy for")} $total Orbs", false, if (orbs >= total) Ui.GREEN else null) {
                    if (orbs < total) { c.say(tr("Not enough Orbs.")); return@chip }
                    Thread {
                        val failed = todo.map { NameStyle.buy(it.first, it.second) }.firstOrNull { it != 200 }
                        shop = NameStyle.loadShop() ?: shop
                        ui.post { if (failed != null) c.say(if (failed == 402) tr("Not enough Orbs.") else tr("Could not buy it.")) else c.say(tr("Bought. Save to use it.")); draw() }
                    }.start()
                }, wide(4))
            }
        }
        draw()
        Thread { val loaded = NameStyle.loadShop(); ui.post { if (loaded != null) { shop = loaded; draw() } } }.start()
        dialog(tr("Name style"), android.widget.ScrollView(c).apply { addView(column) }, tr("Save")) {
            if (need().isNotEmpty()) { c.say(tr("Buy the locked styles first.")); return@dialog }
            Thread {
                val ok = NameStyle.save(look)
                if (ok) NameStyle.remember(myId, look)
                ui.post { if (ok) render() else c.say(tr("Could not save the name style.")) }
            }.start()
        }
    }

    private fun changePassword(has: Boolean) {
        val current = input(tr("Current password"), password = true)
        val next = input(tr("New password (6 or more)"), password = true)
        val column = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            if (has) addView(current, wide(0))
            addView(next, wide())
        }
        dialog(if (has) tr("Change password") else tr("Set a password"), column, tr("Save")) {
            Thread {
                val reply = Account.call("PUT", "/me/password", JSONObject().put("current", current.text.toString()).put("password", next.text.toString()))
                val error = Account.accept(reply)
                ui.post { c.say(error ?: tr("Password saved")); render() }
            }.start()
        }
    }

    private fun verifyEmail() {
        val code = input(tr("6-digit code")).apply { inputType = InputType.TYPE_CLASS_NUMBER }
        dialog(tr("Verify your email"), code, tr("Verify")) {
            Thread {
                val error = Account.accept(Account.call("POST", "/email/verify", JSONObject().put("code", code.text.toString().trim())))
                ui.post { c.say(error ?: tr("Email verified")); render() }
            }.start()
        }
    }

    private fun changeEmail() {
        val field = input(tr("New email"))
        dialog(tr("Change email"), field, tr("Send code")) {
            Thread {
                val error = Account.accept(Account.call("PUT", "/me/email", JSONObject().put("email", field.text.toString().trim())))
                ui.post { c.say(error ?: tr("We sent a code to the new address")); render() }
            }.start()
        }
    }

    private fun removeImage(path: String) {
        Thread {
            val error = Account.accept(Account.call("DELETE", path))
            ui.post { if (error != null) c.say(error); render() }
        }.start()
    }

    // ---- pictures ----

    private fun pick(code: Int) {
        picking = code
        (c as Activity).startActivityForResult(Intent(Intent.ACTION_GET_CONTENT).setType("image/*"), code)
    }

    /** The picture the user chose: it is cropped on screen first, then shrunk to the server's limits and sent. */
    fun picked(uri: Uri) {
        val avatar = picking == 11
        host.crop(uri, avatar, if (avatar) 384 else 960, if (avatar) 384 else 320) { cropped ->
            if (cropped == null) return@crop
            Thread {
                val bytes = compress(cropped, if (avatar) 140_000 else 380_000)
                val error = Account.accept(Account.upload(if (avatar) "/me/avatar" else "/me/banner", bytes, "image/jpeg"))
                ui.post { if (error != null) c.say(error); render() }
            }.start()
        }
    }

    private fun compress(bitmap: Bitmap, limit: Int): ByteArray {
        var quality = 90
        var out = ByteArrayOutputStream()
        bitmap.compress(Bitmap.CompressFormat.JPEG, quality, out)
        while (out.size() > limit && quality > 30) {
            quality -= 10
            out = ByteArrayOutputStream()
            bitmap.compress(Bitmap.CompressFormat.JPEG, quality, out)
        }
        return out.toByteArray()
    }
}
