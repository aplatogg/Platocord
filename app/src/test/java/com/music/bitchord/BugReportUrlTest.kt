package com.music.bitchord

import com.music.bitchord.ui.screens.buildBugReportUrl
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.URLDecoder

class BugReportUrlTest {
    @Test
    fun buildBugReportUrl_includes_version_android_device_and_log_hint() {
        val url = buildBugReportUrl(
            appVersion = "1.10.10",
            androidRelease = "15",
            sdkInt = 35,
            device = "Google Pixel 9",
        )
        assertTrue(url.startsWith("https://github.com/aplatogg/Platocord/issues/new?labels=bug&body="))
        val encodedBody = url.substringAfter("body=")
        val body = URLDecoder.decode(encodedBody, "UTF-8")
        assertTrue(body.contains("Platocord Android v1.10.10"))
        assertTrue(body.contains("Android 15 (API 35)"))
        assertTrue(body.contains("Google Pixel 9"))
        assertTrue(body.contains("adb logcat -s BitChord:*"))
    }
}
