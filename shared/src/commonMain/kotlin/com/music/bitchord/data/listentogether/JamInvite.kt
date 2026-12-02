package com.music.bitchord.data.listentogether

/**
 * The public invite URL for a party, and the accepted invite shapes.
 *
 * Shared because both applications have to agree on them: a link built on one and opened on
 * the other must resolve to the same code, and a link that is not one of these shapes must be
 * refused rather than half-parsed into a join attempt.
 */
object JamInvite {

    const val ORIGIN = "platocord://party"
    const val SCHEME_ORIGIN = "platocord://party"
    private const val BITCHORD_DEFAULT_HOST = "bitchord-listen-together.onrender.com"

    /** How many characters a party code carries. */
    const val CODE_LENGTH = 6

    private fun isBitChordDefaultServer(url: String): Boolean {
        val trimmed = url.trim().trimEnd('/')
        if (!trimmed.startsWith("https://", ignoreCase = true) && !trimmed.startsWith("http://", ignoreCase = true)) {
            return false
        }
        val afterScheme = trimmed.substringAfter("://")
        val host = afterScheme.substringBefore('/').substringBefore(':')
        return host.equals(BITCHORD_DEFAULT_HOST, ignoreCase = true)
    }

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
        val normalized = code.uppercase()
        val base = serverOrigin?.trim()?.trimEnd('/')?.takeIf { it.isNotBlank() }
        return if (base == null || isBitChordDefaultServer(base)) {
            "$SCHEME_ORIGIN/$normalized"
        } else {
            "$base/invite/$normalized"
        }
    }
}
