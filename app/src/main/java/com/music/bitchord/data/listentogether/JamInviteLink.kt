package com.music.bitchord.data.listentogether

import android.content.Intent
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.net.URI
import java.net.URLDecoder
import java.net.URLEncoder

data class ParsedJamInvite(
    val code: String,
    val serverUrl: String? = null,
)

/** Relays a Platocord web or scheme invite from [com.music.bitchord.MainActivity] to Compose. */
object JamInviteLink {

    const val ORIGIN = "platocord://party"

    private const val EXTRA_CONSUMED = "platocord.jamInviteConsumed"
    private const val CUSTOM_SCHEME = "platocord"
    private const val CUSTOM_HOST = "party"
    private const val BITCHORD_DEFAULT_HOST = "bitchord-listen-together.onrender.com"

    private fun isBitChordDefaultServer(url: String): Boolean {
        val host = runCatching { URI(url).host }.getOrNull() ?: return false
        return host.equals(BITCHORD_DEFAULT_HOST, ignoreCase = true)
    }

    private val _pending = MutableStateFlow<ParsedJamInvite?>(null)
    val pending: StateFlow<ParsedJamInvite?> = _pending.asStateFlow()

    /** Reads a party invite from a cold launch or a new intent on the existing task. */
    fun consume(intent: Intent?): Boolean {
        if (
            intent == null ||
            intent.action != Intent.ACTION_VIEW ||
            intent.getBooleanExtra(EXTRA_CONSUMED, false)
        ) return false

        val invite = parseInvite(intent.dataString) ?: return false
        intent.putExtra(EXTRA_CONSUMED, true)
        _pending.value = invite
        return true
    }

    fun handled() {
        _pending.value = null
    }

    /** Returns the normalized party code for accepted invite URLs. */
    fun parse(value: String?): String? = parseInvite(value)?.code

    /**
     * Parses an incoming invite:
     * 1. platocord://party/<CODE>?server=<SERVER> or platocord://party?code=<CODE>&server=<SERVER>
     * 2. https://<SERVER>/invite/<CODE>?server=<SERVER>
     */
    fun parseInvite(value: String?): ParsedJamInvite? {
        val uri = runCatching { URI(value ?: return null) }.getOrNull() ?: return null
        val scheme = uri.scheme?.lowercase() ?: return null
        val host = uri.host?.lowercase() ?: return null
        val query = uri.rawQuery
        val queryServer = extractQueryParam(query, "server")?.let { sanitizeServerUrl(it) }

        if (scheme == CUSTOM_SCHEME && host == CUSTOM_HOST) {
            val pathPart = uri.path.orEmpty().trim('/').takeIf { it.isNotBlank() }
            val candidate = pathPart ?: extractQueryParam(query, "code") ?: return null
            val code = cleanCode(candidate) ?: return null
            return ParsedJamInvite(code = code, serverUrl = queryServer)
        }

        if (scheme == "https") {
            val match = INVITE_PATH.matchEntire(uri.path.orEmpty()) ?: return null
            val code = match.groupValues[1].uppercase()
            val portSuffix = if (uri.port != -1) ":${uri.port}" else ""
            val uriOrigin = "https://$host$portSuffix"
            val defaultOrigin = ListenTogether.defaultServer.trimEnd('/')
            val inferredServer = if (uriOrigin.equals(defaultOrigin, ignoreCase = true)) null else uriOrigin
            return ParsedJamInvite(code = code, serverUrl = queryServer ?: inferredServer)
        }

        return null
    }

    /**
     * Invite link for sharing: `platocord://party/<CODE>` when using the default BitChord server
     * (whose web invite opens BitChord), or `<custom server>/invite/<CODE>` for custom servers.
     */
    fun url(code: String, customServer: String? = null): String {
        val base = customServer?.trim()?.trimEnd('/')?.takeIf { it.isNotBlank() }
            ?: ListenTogether.defaultServer.trimEnd('/')
        return if (base.isBlank() || isBitChordDefaultServer(base)) {
            schemeUrl(code, null)
        } else {
            "$base/invite/${code.uppercase()}"
        }
    }

    fun schemeUrl(code: String, customServer: String? = null): String {
        val normalizedCode = code.uppercase()
        val base = customServer?.trim()?.trimEnd('/')
        return if (!base.isNullOrBlank()) {
            val encoded = runCatching { URLEncoder.encode(base, "UTF-8") }.getOrDefault(base)
            "$ORIGIN/$normalizedCode?server=$encoded"
        } else {
            "$ORIGIN/$normalizedCode"
        }
    }

    private fun cleanCode(raw: String): String? {
        val cleaned = raw.filter { it.isLetterOrDigit() }.uppercase()
        return if (cleaned.length == ListenTogether.CODE_LENGTH) cleaned else null
    }

    private fun extractQueryParam(query: String?, paramName: String): String? {
        if (query.isNullOrBlank()) return null
        return query.split('&').asSequence()
            .map { it.split('=', limit = 2) }
            .firstOrNull { it.isNotEmpty() && it[0].equals(paramName, ignoreCase = true) }
            ?.getOrNull(1)
            ?.let { runCatching { URLDecoder.decode(it, "UTF-8") }.getOrDefault(it) }
    }

    private fun sanitizeServerUrl(raw: String?): String? {
        val trimmed = raw?.trim()?.trimEnd('/') ?: return null
        if (trimmed.isBlank()) return null
        val withScheme = if (trimmed.startsWith("http://", ignoreCase = true) || trimmed.startsWith("https://", ignoreCase = true)) {
            trimmed
        } else {
            "https://$trimmed"
        }
        val uri = runCatching { URI(withScheme) }.getOrNull() ?: return null
        if (uri.host.isNullOrBlank()) return null
        return withScheme
    }

    private val INVITE_PATH = Regex("""/invite/([A-Za-z0-9]{${ListenTogether.CODE_LENGTH}})""")
}
