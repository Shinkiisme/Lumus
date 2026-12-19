package io.lumus.android

import kotlinx.coroutines.runBlocking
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

    @Test fun usesWebFallbackEvenWithReleasePage() {
        val json = """[{"html_url":"https://github.com/Shinkiisme/Lumus/releases/tag/v0.7.0","assets":[{"name":"Lumus-0.7.0.dmg"}]},
            {"html_url":"https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.2.0","author":{"html_url":"https://github.com/o"},
             "assets":[{"name":"lumus-android-0.2.0-arm64-v8a.apk"}]}]"""
        assertEquals("0.2.0" to DOWNLOAD_WEB_URL, latestAndroidRelease(json))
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
        assertEquals("0.2.1" to DOWNLOAD_WEB_URL, latestAndroidRelease(json))
    }

    @Test fun feedbackCarriesOnlyTheFiveFields() {
        val body = feedbackBody(FeedbackKind.Idea, "a&b", "", "android 0.1.0", "Android 15 X Y")
        assertEquals(5, body.split("&").size)
        assertTrue(body.contains("entry.263170167=a%26b"))
        assertTrue(body.startsWith("entry.1346705726=G"))
    }

    @Test fun ignoresUntrustedReleasePage() {
        val json = """[{"html_url":"https://evil.example/Shinkiisme/Lumus/releases/tag/android-v0.2.0",
             "assets":[{"name":"lumus-android-0.2.0-arm64-v8a.apk"}]}]"""
        assertEquals("0.2.0" to DOWNLOAD_WEB_URL, latestAndroidRelease(json))
    }

    private val base = "https://github.com/Shinkiisme/Lumus/releases/download/android-v1.0"
    private val arm = "lumus-android-1.0-arm64-v8a.apk"
    private val x64 = "lumus-android-1.0-x86_64.apk"

    @Test fun webFallbackIsAlwaysTheAndroidPage() {
        assertEquals("https://lumus-app.vercel.app/#os-android", DOWNLOAD_WEB_URL)
    }

    @Test fun selectsFirstSupportedDeviceAbi() {
        assertEquals("arm64-v8a", selectAndroidAbi(arrayOf("arm64-v8a", "x86_64")))
        assertEquals("x86_64", selectAndroidAbi(arrayOf("x86", "x86_64", "arm64-v8a")))
        assertNull(selectAndroidAbi(arrayOf("x86", "armeabi-v7a")))
        assertNull(selectAndroidAbi(emptyArray()))
    }

    @Test fun acceptsGithubAssetsAndSignedRedirects() {
        assertTrue(isAllowedDownloadUrl("$base/$arm", true))
        assertTrue(isAllowedDownloadUrl("$base/SHA256SUMS", true))
        for (host in listOf("objects.githubusercontent.com", "release-assets.githubusercontent.com")) {
            val signed = "https://$host/files/123?token=example&file=abc"
            assertTrue(isAllowedDownloadUrl(signed))
            assertFalse(isAllowedDownloadUrl(signed, true))
        }
    }

    @Test fun rejectsSpoofedHostsAndNonHttps() {
        for (url in listOf(
            "http://github.com/a", "https://github.com.example.org/a", "https://evil.example/a",
            "https://github.com@evil.example/a", "https://evil.example@github.com/a",
            "https://github.com:8080/a", "https://github.com./a", "file:///tmp/apk", "not a url",
        )) assertFalse(url, isAllowedDownloadUrl(url))
    }

    @Test fun restrictsInitialAssetsToThisRepository() {
        for (url in listOf(
            "$base/$arm?next=example", "$base/$arm#other", "$base/../$arm", "$base/%2e%2e/$arm",
            "$base/..", "$base/encoded%2Fname", "https://github.com/other/Lumus/releases/download/v1/$arm",
            "https://github.com/Shinkiisme/Lumus/releases/tag/android-v1.0",
        )) assertFalse(url, isAllowedDownloadUrl(url, true))
    }

    @Test fun parsesChecksumsByExactFileName() {
        val sha = "aB09".repeat(16)
        val sums = "${"0".repeat(64)}  $x64\r\n$sha  $arm\r\n"
        assertEquals(sha.lowercase(), parseSha256Sums(sums, arm))
        assertEquals(sha.lowercase(), parseSha256Sums("$sha *$arm", arm))
        assertEquals(sha.lowercase(), parseSha256Sums("  $sha\t $arm", arm))
        assertNull(parseSha256Sums("$sha  $arm.bak", arm))
        assertNull(parseSha256Sums("$sha  dir/$arm", arm))
        assertNull(parseSha256Sums("$sha  $arm\n$sha  $arm", arm))
        for (bad in listOf(sha.drop(1), sha + "f", "z".repeat(64))) {
            assertNull(parseSha256Sums("$bad  $arm", arm))
        }
    }

    @Test fun matchesAbiAndChecksumsFromSameStableRelease() {
        val json = """[
            {"draft":true,"assets":[{"name":"lumus-android-4.0-x86_64.apk"}]},
            {"prerelease":true,"assets":[{"name":"lumus-android-3.0-x86_64.apk"}]},
            {"assets":[{"name":"Lumus-5.0.dmg"}]},
            {"assets":[{"name":"lumus-android-2.0-arm64-v8a.apk"}]},
            {"assets":[{"name":"$arm","browser_download_url":"$base/$arm"},
                       {"name":"$x64","browser_download_url":"$base/$x64"},
                       {"name":"SHA256SUMS","browser_download_url":"$base/SHA256SUMS"}]},
            {"assets":[{"name":"lumus-android-0.9-x86_64.apk"}]}
        ]"""
        assertEquals(AndroidRelease("1.0", x64, "$base/$x64", "$base/SHA256SUMS"), latestAndroidReleaseForAbi(json, "x86_64"))
        assertEquals(AndroidRelease("2.0", "lumus-android-2.0-arm64-v8a.apk", null, null), latestAndroidReleaseForAbi(json, "arm64-v8a"))
        assertEquals(AndroidRelease("2.0", null, null, null), latestAndroidReleaseForAbi(json, null))
        assertNull(latestAndroidReleaseForAbi(json, "x86"))
        assertNull(latestAndroidReleaseForAbi("broken", "arm64-v8a"))
    }

    @Test fun discardsUntrustedAssetUrls() {
        val json = """[{"assets":[{"name":"$arm","browser_download_url":"https://evil.example/$arm"},
            {"name":"SHA256SUMS","browser_download_url":"https://github.com/other/Lumus/releases/download/v1/SHA256SUMS"}]}]"""
        assertEquals(AndroidRelease("1.0", arm, null, null), latestAndroidReleaseForAbi(json, "arm64-v8a"))
    }

    @Test fun streamsAndHashesWithoutInventingProgress() = runBlocking {
        val output = java.io.ByteArrayOutputStream()
        val digest = readApk("abc".byteInputStream(), output) { error("No length supplied") }
        assertEquals("abc", output.toString("UTF-8"))
        assertEquals("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", digest)
        val progress = mutableListOf<Int>()
        val content = ByteArray(2 * 1024 * 1024)
        readApk(content.inputStream(), length = content.size.toLong()) { progress.add(it) }
        assertEquals((0..100).toList(), progress)
    }

    @Test(expected = java.io.IOException::class)
    fun rejectsOversizedStreamWithoutContentLength() {
        runBlocking {
            readApk(object : java.io.InputStream() {
                override fun read() = 0
                override fun read(bytes: ByteArray, offset: Int, length: Int) = length
            })
        }
    }
}
