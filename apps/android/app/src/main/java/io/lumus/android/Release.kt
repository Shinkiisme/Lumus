package io.lumus.android

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.FileProvider
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL
import java.net.URLEncoder
import java.nio.file.AtomicMoveNotSupportedException
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.MessageDigest

const val RELEASES_API = "https://api.github.com/repos/Shinkiisme/Lumus/releases?per_page=50"
const val DOWNLOAD_WEB_URL = "https://lumus-app.vercel.app/#os-android"
private const val DAY_MS = 86_400_000L
private const val MAX_SUMS = 64 * 1024
private const val MAX_APK = 50 * 1024 * 1024
private val androidAsset = Regex("""lumus-android-(\d+(?:\.\d+)*)-(arm64-v8a|x86_64)\.apk""")
private val downloadHosts = setOf("github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com")
private val assetPath = Regex("""/Shinkiisme/Lumus/releases/download/[\w.-]+/[\w.-]+""")
private val checksumLine = Regex("""\s*([a-fA-F0-9]{64})\s+\*?(.+)""")

fun selectAndroidAbi(supportedAbis: Array<String>): String? =
    supportedAbis.firstOrNull { it == "arm64-v8a" || it == "x86_64" }

fun isAllowedDownloadUrl(url: String, initialGithubAsset: Boolean = false): Boolean {
    val uri = runCatching { URI(url) }.getOrNull() ?: return false
    val host = uri.host?.lowercase() ?: return false
    if (!uri.scheme.equals("https", ignoreCase = true) || host !in downloadHosts ||
        uri.rawUserInfo != null || uri.port !in listOf(-1, 443) || uri.rawFragment != null
    ) return false
    if (!initialGithubAsset) return true
    return host == "github.com" && uri.rawQuery == null && assetPath.matches(uri.rawPath) &&
        uri.rawPath.split('/').none { it == "." || it == ".." }
}

fun parseSha256Sums(text: String, fileName: String): String? =
    text.lineSequence().mapNotNull { checksumLine.matchEntire(it)?.groupValues }
        .singleOrNull { it[2] == fileName }?.get(1)?.lowercase()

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

data class AndroidRelease(val version: String, val apkName: String?, val apkUrl: String?, val sha256SumsUrl: String?)

private fun org.json.JSONObject.assetUrl(): String? = optString("browser_download_url").takeIf {
    isAllowedDownloadUrl(it, initialGithubAsset = true) && it.substringAfterLast('/') == optString("name")
}

/** Without a supported ABI, discover the version for the web fallback only. */
fun latestAndroidReleaseForAbi(releasesJson: String, abi: String?): AndroidRelease? {
    val arr = runCatching { org.json.JSONArray(releasesJson) }.getOrNull() ?: return null
    var best: AndroidRelease? = null
    for (i in 0 until arr.length()) {
        val obj = arr.optJSONObject(i) ?: continue
        if (obj.optBoolean("draft") || obj.optBoolean("prerelease")) continue
        val assets = obj.optJSONArray("assets") ?: continue
        val files = (0 until assets.length()).mapNotNull { assets.optJSONObject(it) }
        val sums = files.firstOrNull { it.optString("name") == "SHA256SUMS" }?.assetUrl()
        for (file in files) {
            val name = file.optString("name")
            val (version, arch) = androidAsset.matchEntire(name)?.destructured ?: continue
            if (abi != null && abi != arch) continue
            if (parseVersion(version) == null || (best != null && !isNewer(version, best.version))) continue
            best = if (abi == null) AndroidRelease(version, null, null, null)
            else AndroidRelease(version, name, file.assetUrl(), sums)
        }
    }
    return best
}

fun latestAndroidRelease(releasesJson: String): Pair<String, String?>? =
    latestAndroidReleaseForAbi(releasesJson, null)?.let { it.version to DOWNLOAD_WEB_URL }

fun latestAndroidVersion(releasesJson: String): String? = latestAndroidRelease(releasesJson)?.first

sealed interface InstallState {
    data object Idle : InstallState
    data class Downloading(val version: String, val percent: Int?) : InstallState
    data class NeedsPermission(val version: String, val apkName: String) : InstallState
    data class ReadyToInstall(val version: String, val apkName: String) : InstallState
    data class Error(val version: String, val message: String) : InstallState
}

private class UpdateFailure(message: String) : IOException(message)

private suspend fun <T> downloadAsset(
    url: String,
    current: String,
    limit: Int,
    read: suspend (InputStream, Long) -> T,
): T {
    require(isAllowedDownloadUrl(url, initialGithubAsset = true))
    var uri = URI(url)
    for (hop in 0..5) {
        currentCoroutineContext().ensureActive()
        val connection = uri.toURL().openConnection() as HttpURLConnection
        try {
            connection.instanceFollowRedirects = false
            connection.connectTimeout = 15_000
            connection.readTimeout = 30_000
            connection.setRequestProperty("User-Agent", "Lumus-Android/$current")
            when (connection.responseCode) {
                200 -> {
                    val length = connection.contentLengthLong
                    if (length > limit) throw UpdateFailure("Tệp cập nhật vượt quá dung lượng cho phép.")
                    return connection.inputStream.use { read(it, length) }
                }
                301, 302, 303, 307, 308 -> {
                    val location = connection.getHeaderField("Location") ?: throw IOException()
                    uri = uri.resolve(location)
                    if (!isAllowedDownloadUrl(uri.toString())) throw UpdateFailure("Đường dẫn tải bản cập nhật không hợp lệ.")
                }
                else -> throw IOException()
            }
        } finally {
            connection.disconnect()
        }
    }
    throw UpdateFailure("Quá nhiều lần chuyển hướng khi tải bản cập nhật.")
}

internal suspend fun readApk(
    input: InputStream,
    output: OutputStream? = null,
    length: Long = -1,
    progress: suspend (Int) -> Unit = {},
): String {
    val digest = MessageDigest.getInstance("SHA-256")
    val buffer = ByteArray(16 * 1024)
    var total = 0L
    var previous = -1
    while (true) {
        currentCoroutineContext().ensureActive()
        val count = input.read(buffer)
        if (count < 0) break
        total += count
        if (total > MAX_APK) throw UpdateFailure("Tệp APK vượt quá 50 MiB.")
        output?.write(buffer, 0, count)
        digest.update(buffer, 0, count)
        if (length > 0) {
            val percent = (total * 100 / length).coerceAtMost(100).toInt()
            if (percent != previous) {
                progress(percent)
                previous = percent
            }
        }
    }
    return digest.digest().joinToString("") { "%02x".format(it) }
}

class UpdateChecker(private val context: Context) {
    private val prefs = context.getSharedPreferences("update", Context.MODE_PRIVATE)
    private val directory = File(context.cacheDir, "updates")
    private var downloadJob: Job? = null
    private val fileLock = Mutex()
    private var verifiedApk: String? = null
    private var latestRelease: AndroidRelease? = null
    val current: String = context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: "0"
    val supportedAbi: String? = selectAndroidAbi(Build.SUPPORTED_ABIS)
    val canSelfUpdate: Boolean get() = supportedAbi != null
    val page: String get() = DOWNLOAD_WEB_URL

    var installState by mutableStateOf<InstallState>(InstallState.Idle)
        private set
    var on by mutableStateOf(prefs.getBoolean("on", true))
        private set
    var latest by mutableStateOf(prefs.getString("latest", null)?.takeIf { isNewer(it, current) })
        private set
    var dismissed by mutableStateOf(prefs.getString("dismissed", null))
        private set
    var manual by mutableStateOf<String?>(null)
        private set
    var checking by mutableStateOf(false)
        private set

    init {
        if (prefs.contains("url")) prefs.edit().remove("url").apply()
        cleanupStaleDownloads()
    }

    private fun cleanupStaleDownloads() {
        directory.listFiles()?.forEach { file ->
            val version = androidAsset.matchEntire(file.name)?.groupValues?.get(1)
            if (file.extension == "part" || (version != null && !isNewer(version, current))) file.delete()
        }
    }

    fun toggle() {
        on = !on
        prefs.edit().putBoolean("on", on).apply()
    }

    fun dismiss() {
        dismissed = latest
        prefs.edit().putString("dismissed", latest).apply()
    }

    fun cancelDownload() {
        downloadJob?.cancel()
        directory.listFiles()?.filter { it.extension == "part" }?.forEach { it.delete() }
        installState = InstallState.Idle
    }

    fun reset() {
        cancelDownload()
        directory.listFiles()?.forEach { it.delete() }
        verifiedApk = null
        latestRelease = null
        on = true
        latest = null
        dismissed = null
        manual = null
        checking = false
        prefs.edit().clear().commit()
    }

    /** At most once a day; a failed check stays silent and the next launch tries again. */
    suspend fun auto() {
        if (!on || installState != InstallState.Idle || System.currentTimeMillis() - prefs.getLong("at", 0) < DAY_MS) return
        runCatching { fetch() }.onSuccess { found(it) }
    }

    suspend fun now() {
        if (checking) return
        checking = true
        manual = null
        try {
            found(fetch())
            manual = latest?.let { "Có bản mới $it" } ?: "Bạn đang dùng bản mới nhất ($current)"
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            manual = "Không kiểm tra được, thử lại"
        } finally {
            checking = false
        }
    }

    private fun found(release: AndroidRelease?) {
        latestRelease = release
        latest = release?.version?.takeIf { isNewer(it, current) }
        prefs.edit().putLong("at", System.currentTimeMillis()).putString("latest", latest).apply()
    }

    private suspend fun fetch(): AndroidRelease? = withContext(Dispatchers.IO) {
        val c = URL(RELEASES_API).openConnection() as HttpURLConnection
        c.instanceFollowRedirects = false
        c.connectTimeout = 10_000
        c.readTimeout = 10_000
        c.setRequestProperty("User-Agent", "Lumus-Android/$current")
        c.setRequestProperty("Accept", "application/vnd.github+json")
        try {
            check(c.responseCode == 200)
            latestAndroidReleaseForAbi(c.inputStream.bufferedReader().use { it.readText() }, supportedAbi)
        } finally {
            c.disconnect()
        }
    }

    fun startUpdate(scope: CoroutineScope, activityContext: Context) {
        if (!canSelfUpdate) return openLink(activityContext, page)
        if (downloadJob?.isActive == true) return
        downloadJob = scope.launch {
            var version = latest ?: current
            installState = InstallState.Downloading(version, null)
            try {
                val release = latestRelease?.takeIf { it.apkUrl != null && it.sha256SumsUrl != null }
                    ?: fetch()?.also { found(it) }
                if (release == null || !isNewer(release.version, current)) {
                    throw UpdateFailure("Không tìm thấy bản cập nhật phù hợp với máy.")
                }
                version = release.version
                val name = release.apkName ?: throw UpdateFailure("Không tìm thấy tệp APK phù hợp với máy.")
                val apk = File(directory, name)
                if (verifiedApk != name || !apk.isFile) {
                    installState = InstallState.Downloading(version, null)
                    // A cancelled transfer may still be unwinding a blocking read on the same .part file.
                    fileLock.withLock {
                        withContext(Dispatchers.IO) { verifyOrDownload(release, apk) }
                    }
                    verifiedApk = name
                }
                install(activityContext, version, name)
            } catch (e: CancellationException) {
                if (downloadJob == coroutineContext[Job]) installState = InstallState.Idle
                throw e
            } catch (e: Exception) {
                coroutineContext.ensureActive()
                val message = (e as? UpdateFailure)?.message ?: "Không tải được bản cập nhật. Kiểm tra kết nối rồi thử lại."
                installState = InstallState.Error(version, message)
            }
        }
    }

    private suspend fun verifyOrDownload(release: AndroidRelease, apk: File) {
        val sumsUrl = release.sha256SumsUrl ?: throw UpdateFailure("Không tìm thấy tệp SHA256SUMS để xác minh bản cập nhật.")
        val apkUrl = release.apkUrl ?: throw UpdateFailure("Đường dẫn tải tệp APK không hợp lệ.")
        val expected = downloadAsset(sumsUrl, current, MAX_SUMS) { input, _ ->
            val bytes = ByteArray(MAX_SUMS + 1)
            var size = 0
            while (size <= MAX_SUMS) {
                currentCoroutineContext().ensureActive()
                val count = input.read(bytes, size, bytes.size - size)
                if (count < 0) break
                size += count
            }
            if (size > MAX_SUMS) throw UpdateFailure("Tệp SHA256SUMS vượt quá 64 KiB.")
            parseSha256Sums(String(bytes, 0, size, Charsets.UTF_8), apk.name)
        } ?: throw UpdateFailure("Không tìm thấy mã SHA-256 hợp lệ cho tệp APK.")
        if (apk.isFile && apk.length() <= MAX_APK && apk.inputStream().use { readApk(it) } == expected) return

        directory.mkdirs()
        val part = File(directory, "${apk.name}.part")
        try {
            val actual = downloadAsset(apkUrl, current, MAX_APK) { input, length ->
                part.outputStream().use { output ->
                    readApk(input, output, length) { percent ->
                        withContext(Dispatchers.Main) { installState = InstallState.Downloading(release.version, percent) }
                    }
                }
            }
            if (actual != expected) throw UpdateFailure("Mã SHA-256 không khớp. Đã huỷ tệp tải xuống.")
            currentCoroutineContext().ensureActive()
            try {
                Files.move(part.toPath(), apk.toPath(), StandardCopyOption.ATOMIC_MOVE)
            } catch (_: AtomicMoveNotSupportedException) {
                Files.move(part.toPath(), apk.toPath(), StandardCopyOption.REPLACE_EXISTING)
            }
            directory.listFiles()?.filter { it != apk }?.forEach { it.delete() }
        } finally {
            part.delete()
        }
    }

    fun onAppResume(context: Context) {
        val pending = installState as? InstallState.NeedsPermission ?: return
        install(context, pending.version, pending.apkName, resumed = true)
    }

    private fun install(activity: Context, version: String, name: String, resumed: Boolean = false) {
        val apk = File(directory, name)
        if (!apk.isFile || verifiedApk != name) {
            installState = InstallState.Error(version, "Không còn tệp cập nhật. Vui lòng tải lại.")
            return
        }
        try {
            if (!activity.packageManager.canRequestPackageInstalls()) {
                if (resumed) return
                installState = InstallState.NeedsPermission(version, name)
                activity.startActivity(
                    Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}"))
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                )
                return
            }
            val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", apk)
            installState = InstallState.ReadyToInstall(version, name)
            activity.startActivity(
                Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive")
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK),
            )
        } catch (_: ActivityNotFoundException) {
            installState = InstallState.Error(version, "Không mở được trình cài đặt hoặc cài đặt quyền trên máy.")
        } catch (_: SecurityException) {
            installState = InstallState.Error(version, "Android không cho phép Lumus yêu cầu cài đặt.")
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
