package com.music.bitchord.data.listentogether

/**
 * The public invite URL for a party, and the accepted invite shapes.
 *
 * Shared because both applications have to agree on them: a link built on one and opened on
 * the other must resolve to the same code, and a link that is not one of these shapes must be
 * refused rather than half-parsed into a join attempt.
 */
object JamInvite {

    const val ORIGIN = "https://platocord-listen-together.onrender.com"
    const val SCHEME_ORIGIN = "platocord://party"

    /** How many characters a party code carries. */
    const val CODE_LENGTH = 6

    /** The normalized party code from an HTTPS `/invite/<CODE>` or `platocord://party/<CODE>` URL. */
    fun parse(value: String?): String? {
        val text = value?.trim() ?: return null
        val schemePrefix = "$SCHEME_ORIGIN/"
        if (text.startsWith(schemePrefix, ignoreCase = true)) {
            val code = text.substring(schemePrefix.length).substringBefore('?').substringBefore('#')
            return if (code.length == CODE_LENGTH && code.all(Char::isLetterOrDigit)) code.uppercase() else null
        }
        if (text.startsWith("https://", ignoreCase = true)) {
            val withoutScheme = text.substring("https://".length)
            val slashIdx = withoutScheme.indexOf('/')
            if (slashIdx <= 0) return null
            val pathAndAfter = withoutScheme.substring(slashIdx)
            val invitePrefix = "/invite/"
            if (!pathAndAfter.startsWith(invitePrefix, ignoreCase = true)) return null
            val code = pathAndAfter.substring(invitePrefix.length).substringBefore('?').substringBefore('#')
            return if (code.length == CODE_LENGTH && code.all(Char::isLetterOrDigit)) code.uppercase() else null
        }
        return null
    }

    fun url(code: String, serverOrigin: String? = null): String {
        val base = serverOrigin?.trim()?.trimEnd('/')?.takeIf { it.isNotBlank() } ?: ORIGIN
        return "$base/invite/${code.uppercase()}"
    }
}
