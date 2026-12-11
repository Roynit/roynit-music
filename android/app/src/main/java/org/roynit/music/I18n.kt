package org.roynit.music

import android.content.Context
import org.json.JSONObject

/** The interface's language: the same assets/i18n files as the PC app, from the English text to its translation. */
object I18n {
    /** Each language's code and own name. */
    val LANGUAGES = listOf("en" to "English", "vi" to "Tiếng Việt", "de" to "Deutsch (Beta)", "ko" to "한국어 (Beta)", "ja" to "日本語 (Beta)", "zh" to "简体中文 (Beta)")

    var code = "en"
        private set
    private var table = JSONObject()

    /** Switches to [wanted], or to the phone's language when it is empty. */
    fun load(context: Context, wanted: String) {
        val lang = wanted.ifEmpty { context.resources.configuration.locales[0].language }
        val next = if (LANGUAGES.any { it.first == lang }) lang else "en"
        if (next == code) return
        table = if (next == "en") JSONObject() else JSONObject(context.assets.open("$next.json").use { it.readBytes() }.decodeToString())
        code = next
    }

    /** For dates: the chosen language, whatever the phone is set to. */
    val locale: java.util.Locale get() = java.util.Locale.forLanguageTag(code)

    fun find(text: String): String = table.optString(text, text)
}

/** [text] in the chosen language, with each {} filled in; {1}, {2} let a translation change the order. */
fun tr(text: String, vararg args: Any?): String {
    val found = I18n.find(text)
    if (args.isEmpty()) return found
    var next = 0
    return Regex("\\{(\\d*)\\}").replace(found) { m ->
        val i = m.groupValues[1].toIntOrNull()?.minus(1) ?: next
        next++
        args.getOrNull(i)?.toString().orEmpty()
    }
}
