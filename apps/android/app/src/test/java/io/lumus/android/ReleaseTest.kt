package io.lumus.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ReleaseTest {
    @Test fun comparesVersionsByNumber() {
        assertEquals(listOf(0L, 10L, 2L), parseVersion("v0.10.2"))
        assertNull(parseVersion("0.2.0-rc1"))
        assertTrue(isNewer("0.10.0", "0.9.9"))
        assertTrue(isNewer("v1.0", "0.9.9"))
        assertFalse(isNewer("0.1.0", "0.1.0"))
        assertFalse(isNewer("0.1.0", "0.1"))
        assertFalse(isNewer("latest", "0.1.0"))
    }

    @Test fun picksTheNewestAndroidAsset() {
        val json = """[{"tag_name":"v0.7.0","assets":[{"name":"Lumus-0.7.0-setup.exe"}]},
            {"tag_name":"android-v0.2.0","assets":[{"name":"lumus-android-0.2.0-arm64-v8a.apk"},{"name":"lumus-android-0.2.0-x86_64.apk"}]},
            {"tag_name":"android-v0.1.0","assets":[{"name":"lumus-android-0.1.0-arm64-v8a.apk"}]}]"""
        assertEquals("0.2.0", latestAndroidVersion(json))
        assertNull(latestAndroidVersion("""[{"assets":[{"name":"Lumus-0.7.0.dmg"}]}]"""))
    }

    @Test fun keepsTheNewestReleasesOwnPage() {
        val json = """[{"html_url":"https://github.com/Shinkiisme/Lumus/releases/tag/v0.7.0","assets":[{"name":"Lumus-0.7.0.dmg"}]},
            {"html_url":"https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.2.0","author":{"html_url":"https://github.com/o"},
             "assets":[{"name":"lumus-android-0.2.0-arm64-v8a.apk"}]}]"""
        assertEquals("0.2.0" to "https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.2.0", latestAndroidRelease(json))
    }

    @Test fun ignoresPrereleasesDraftsAndBodyMentions() {
        val json = """[{"html_url":"https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.9.0-rc1","prerelease":true,
             "assets":[{"name":"lumus-android-0.9.0-arm64-v8a.apk"}]},
            {"html_url":"https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.8.0","draft":true,
             "assets":[{"name":"lumus-android-0.8.0-arm64-v8a.apk"}]},
            {"html_url":"https://github.com/Shinkiisme/Lumus/releases/tag/v0.7.0","body":"See lumus-android-9.9.9-arm64-v8a.apk",
             "assets":[{"name":"Lumus-0.7.0.dmg"}]},
            {"html_url":"https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.2.1",
             "assets":[{"name":"lumus-android-0.2.1-arm64-v8a.apk"}]}]"""
        assertEquals("0.2.1" to "https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.2.1", latestAndroidRelease(json))
    }

    @Test fun feedbackCarriesOnlyTheFiveFields() {
        val body = feedbackBody(FeedbackKind.Idea, "a&b", "", "android 0.1.0", "Android 15 X Y")
        assertEquals(5, body.split("&").size)
        assertTrue(body.contains("entry.263170167=a%26b"))
        assertTrue(body.startsWith("entry.1346705726=G"))
    }

    @Test fun keepsOnlyThisRepositorysReleasePage() {
        val json = """[{"html_url":"https://evil.example/Shinkiisme/Lumus/releases/tag/android-v0.2.0",
             "assets":[{"name":"lumus-android-0.2.0-arm64-v8a.apk"}]}]"""
        assertEquals("0.2.0" to null, latestAndroidRelease(json))
    }
}
