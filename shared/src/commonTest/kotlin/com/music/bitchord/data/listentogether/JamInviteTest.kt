package com.music.bitchord.data.listentogether

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/**
 * What counts as an invite. Anything that is not an HTTPS `/invite/<CODE>` or `platocord://party/<CODE>`
 * URL must be refused outright rather than half-parsed: a join is an action taken on someone else's behalf.
 */
class JamInviteTest {

    @Test
    fun `it reads the code out of an invite url`() {
        assertEquals("ABC123", JamInvite.parse("https://jam.example.com/invite/ABC123"))
        assertEquals("ABC123", JamInvite.parse("${JamInvite.SCHEME_ORIGIN}/ABC123"))
    }

    @Test
    fun `a code is normalised to upper case`() {
        assertEquals("ABC123", JamInvite.parse("https://jam.example.com/invite/abc123"))
        assertEquals("ABC123", JamInvite.parse("${JamInvite.SCHEME_ORIGIN}/abc123"))
    }

    @Test
    fun `the scheme and host may be in any case`() {
        assertEquals("ABC123", JamInvite.parse("HTTPS://JAM.EXAMPLE.COM/INVITE/ABC123"))
        assertEquals("ABC123", JamInvite.parse("PLATOCORD://PARTY/ABC123"))
        assertEquals("ABC123", JamInvite.parse("Platocord://Party/abc123"))
    }

    @Test
    fun `query and fragment are ignored`() {
        assertEquals("ABC123", JamInvite.parse("https://jam.example.com/invite/ABC123?utm=x"))
        assertEquals("ABC123", JamInvite.parse("https://jam.example.com/invite/ABC123#top"))
        assertEquals("ABC123", JamInvite.parse("${JamInvite.SCHEME_ORIGIN}/ABC123?server=https%3A%2F%2Fjam.example.com"))
    }

    @Test
    fun `non-invite paths and legacy schemes are refused`() {
        assertNull(JamInvite.parse("https://example.com/party/ABC123"))
        assertNull(JamInvite.parse("bitchord://party/ABC123"))
        assertNull(JamInvite.parse("http://jam.example.com/invite/ABC123"))
    }

    @Test
    fun `a wrong-length code is refused`() {
        assertNull(JamInvite.parse("https://jam.example.com/invite/ABC12"))
        assertNull(JamInvite.parse("https://jam.example.com/invite/ABC1234"))
        assertNull(JamInvite.parse("${JamInvite.SCHEME_ORIGIN}/ABC12"))
    }

    @Test
    fun `rubbish is refused rather than guessed at`() {
        assertNull(JamInvite.parse(null))
        assertNull(JamInvite.parse(""))
        assertNull(JamInvite.parse("ABC123"))
    }

    @Test
    fun `uses platocord scheme for default BitChord server and https for custom server`() {
        assertEquals("platocord://party/ZZ99QQ", JamInvite.url("zz99qq"))
        assertEquals("platocord://party/ZZ99QQ", JamInvite.url("zz99qq", "https://bitchord-listen-together.onrender.com/"))
        assertEquals("https://jam.example.com/invite/ZZ99QQ", JamInvite.url("zz99qq", "https://jam.example.com/"))
        assertEquals("ZZ99QQ", JamInvite.parse(JamInvite.url("zz99qq")))
        assertEquals("ZZ99QQ", JamInvite.parse(JamInvite.url("zz99qq", "https://jam.example.com/")))
    }
}
