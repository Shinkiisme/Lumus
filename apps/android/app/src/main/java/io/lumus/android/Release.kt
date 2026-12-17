package io.lumus.android

import android.content.Context
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

// Same rules as the desktop's update.rs and feedback.rs: one public request a day, no personal data,
// nothing downloaded or installed, and a note sent only when the student presses Gửi.
const val RELEASES_API = "https://api.github.com/repos/Shinkiisme/Lumus/releases?per_page=20"
const val RELEASES_PAGE = "https://github.com/Shinkiisme/Lumus/releases"
private const val DAY_MS = 86_400_000L
private val androidAsset = Regex("""lumus-android-(\d+(?:\.\d+)*)-arm64-v8a\.apk""")

/** "v0.10.2" → [0, 10, 2]; null for anything that is not plain numbers. */
fun parseVersion(v: String): List<Long>? =
    v.trim().removePrefix("v").split('.').map { it.toLongOrNull() ?: return null }

fun isNewer(candidate: String, current: String): Boolean {
    val a = parseVersion(candidate) ?: return false
    val b = parseVersion(current) ?: return false
    for (i in 0 until maxOf(a.size, b.size)) {
        val x = a.getOrElse(i) { 0 }
        val y = b.getOrElse(i) { 0 }
        if (x != y) return x > y
    }
    return false
}

/** The newest version that has an Android APK among the releases; desktop-only releases are skipped. */
fun latestAndroidVersion(releasesJson: String): String? =
    androidAsset.findAll(releasesJson).map { it.groupValues[1] }
        .filter { parseVersion(it) != null }
        .fold(null as String?) { best, v -> if (best == null || isNewer(v, best)) v else best }

class UpdateChecker(private val context: Context) {
    private val prefs = context.getSharedPreferences("update", Context.MODE_PRIVATE)
    val current: String = context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: "0"

    var on by mutableStateOf(prefs.getBoolean("on", true))
        private set
    /** A newer version, when the last check saw one. */
    var latest by mutableStateOf(prefs.getString("latest", null)?.takeIf { on && isNewer(it, current) })
        private set
    /** The answer to a check the student asked for. */
    var manual by mutableStateOf<String?>(null)
        private set
    var checking by mutableStateOf(false)
        private set

    fun toggle() {
        on = !on
        prefs.edit().putBoolean("on", on).apply()
        latest = prefs.getString("latest", null)?.takeIf { on && isNewer(it, current) }
    }

    /** At most once a day; a failed check stays silent and the next launch tries again. */
    suspend fun auto() {
        if (!on || System.currentTimeMillis() - prefs.getLong("at", 0) < DAY_MS) return
        runCatching { fetch() }.onSuccess { found(it) }
    }

    suspend fun now() {
        if (checking) return
        checking = true
        manual = null
        manual = runCatching { fetch() }.fold(
            { v -> found(v); if (isNewer(v ?: "", current)) "Có bản mới $v" else "Bạn đang dùng bản mới nhất ($current)" },
            { "Không kiểm tra được, thử lại" },
        )
        checking = false
    }

    private fun found(version: String?) {
        prefs.edit().putLong("at", System.currentTimeMillis()).putString("latest", version).apply()
        if (on) latest = version?.takeIf { isNewer(it, current) }
    }

    private suspend fun fetch(): String? = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
        val c = URL(RELEASES_API).openConnection() as HttpURLConnection
        c.connectTimeout = 10_000
        c.readTimeout = 10_000
        c.setRequestProperty("User-Agent", "Lumus-Android/$current")
        c.setRequestProperty("Accept", "application/vnd.github+json")
        try {
            check(c.responseCode == 200)
            latestAndroidVersion(c.inputStream.bufferedReader().readText())
        } finally {
            c.disconnect()
        }
    }
}

enum class FeedbackKind(val label: String, val form: String) { Bug("Báo lỗi", "Lỗi"), Idea("Góp ý", "Góp ý") }

private const val FORM =
    "https://docs.google.com/forms/d/e/1FAIpQLSf2KcDhV3gs59iwMC7yrZOyvN5XNDYVhNVk6azHIzb5b7B_rg/formResponse"
const val MAX_NOTE = 2000
const val MAX_CONTACT = 200

fun feedbackBody(kind: FeedbackKind, text: String, contact: String, version: String, system: String): String =
    listOf(
        "entry.1346705726" to kind.form,
        "entry.263170167" to text.take(MAX_NOTE),
        "entry.551721612" to contact.take(MAX_CONTACT),
        "entry.232110111" to version,
        "entry.178295501" to system,
    ).joinToString("&") { (k, v) -> "$k=${URLEncoder.encode(v, "UTF-8")}" }

fun androidSystem() = "Android ${Build.VERSION.RELEASE} ${Build.MANUFACTURER} ${Build.MODEL}"

/** True when the form took the note; a form that wants a sign-in answers with a redirect, which counts as failure. */
suspend fun sendFeedback(kind: FeedbackKind, text: String, contact: String, version: String): Boolean =
    kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
        runCatching {
            val c = URL(FORM).openConnection() as HttpURLConnection
            try {
                c.connectTimeout = 15_000
                c.readTimeout = 15_000
                c.instanceFollowRedirects = false
                c.doOutput = true
                c.setRequestProperty("Content-Type", "application/x-www-form-urlencoded")
                c.outputStream.use { it.write(feedbackBody(kind, text, contact, "android $version", androidSystem()).toByteArray()) }
                c.responseCode in 200..299
            } finally {
                c.disconnect()
            }
        }.getOrDefault(false)
    }
