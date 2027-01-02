package io.lumus.android

import android.Manifest
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.os.ParcelFileDescriptor
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import android.util.Log
import android.webkit.CookieManager
import android.webkit.WebStorage
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import com.googlecode.tesseract.android.TessBaseAPI
import java.io.File
import java.net.URI
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlin.coroutines.resume
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import uniffi.lumus_core.Host
import uniffi.lumus_core.WebCookieSnapshot

/**
 * Serializes all CookieManager reads, response-header writes, and sign-out cleanups behind one
 * monotonic generation counter so delayed native HTTP responses cannot repopulate cleared cookies.
 */
internal class WebCookieAuthority(
    private val getRaw: (String) -> String? = { url -> runCatching { CookieManager.getInstance().getCookie(url) }.getOrNull() },
    private val setRaw: (String, String) -> Unit = { url, header -> runCatching { CookieManager.getInstance().setCookie(url, header) } },
    private val flushRaw: () -> Unit = { runCatching { CookieManager.getInstance().flush() } },
) {
    private val lock = Any()
    private var generation = 0UL

    fun currentGeneration(): ULong = synchronized(lock) { generation }

    fun bumpGeneration(): ULong = synchronized(lock) {
        generation += 1UL
        generation
    }

    fun snapshot(url: String): WebCookieSnapshot = synchronized(lock) {
        val cookies = runCatching { getRaw(url)?.takeIf { it.isNotBlank() } }.getOrNull()
        WebCookieSnapshot(cookies, generation)
    }

    fun setIf(url: String, header: String, expectedGen: ULong): Boolean = synchronized(lock) {
        if (generation != expectedGen) return false
        runCatching {
            setRaw(url, header)
            flushRaw()
        }.isSuccess
    }

    suspend fun clearAllWebData() {
        bumpGeneration()
        try {
            withContext(Dispatchers.Main) {
                val cookies = CookieManager.getInstance()
                suspendCancellableCoroutine<Unit> { cont ->
                    cookies.removeAllCookies {
                        if (cont.isActive) cont.resume(Unit)
                    }
                }
                cookies.flush()
                WebStorage.getInstance().deleteAllData()
            }
        } finally {
            bumpGeneration()
        }
    }

    suspend fun clearCoursesSite(siteUrl: String): Boolean {
        val base = siteUrl.trimEnd('/')
        val host = runCatching { URI(base).host?.lowercase() }.getOrNull() ?: return false
        bumpGeneration()
        return try {
            withContext(Dispatchers.Main) {
                val mgr = CookieManager.getInstance()
                val targetPaths = listOf(
                    "/",
                    "/my",
                    "/my/",
                    "/my/index.php",
                    "/my/courses.php",
                    "/mod",
                    "/mod/assign",
                    "/mod/assign/",
                    "/mod/assign/view.php",
                    "/repository",
                    "/repository/",
                    "/repository/draftfiles_ajax.php",
                    "/lib",
                    "/lib/ajax",
                    "/lib/ajax/service.php",
                )
                fun collectNames(): LinkedHashSet<String> {
                    val found = LinkedHashSet<String>()
                    for (p in targetPaths) {
                        val header = runCatching { mgr.getCookie("$base$p") }.getOrNull() ?: continue
                        for (pair in header.split(';')) {
                            val name = pair.substringBefore('=').trim()
                            if (name.isNotEmpty()) found.add(name)
                        }
                    }
                    return found
                }
                suspend fun expireNames(names: Collection<String>, domains: List<String?>) {
                    if (names.isEmpty() || domains.isEmpty()) return
                    val lastName = names.last()
                    val lastPath = targetPaths.last()
                    val lastDomain = domains.last()
                    for (name in names) {
                        for (path in targetPaths) {
                            for (domain in domains) {
                                val domAttr = if (domain != null) "; Domain=$domain" else ""
                                mgr.setCookie(
                                    "$base$path",
                                    "$name=; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Max-Age=0; Path=$path$domAttr; Secure",
                                )
                            }
                        }
                    }
                    val lastDomAttr = if (lastDomain != null) "; Domain=$lastDomain" else ""
                    val lastHeader = "$lastName=; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Max-Age=0; Path=$lastPath$lastDomAttr; Secure"
                    suspendCancellableCoroutine<Unit> { cont ->
                        mgr.setCookie("$base$lastPath", lastHeader) {
                            if (cont.isActive) cont.resume(Unit)
                        }
                    }
                    mgr.flush()
                }
                val discovered = collectNames()
                expireNames(discovered, siteCookieDomains(host))
                var remainingSessions = collectNames().filter { it.startsWith("moodlesession", ignoreCase = true) }
                if (remainingSessions.isNotEmpty() && host.endsWith(".hcmus.edu.vn")) {
                    // Targeted fallback: only expire surviving MoodleSession* names on the shared school domain.
                    expireNames(remainingSessions, listOf(".hcmus.edu.vn"))
                    remainingSessions = collectNames().filter { it.startsWith("moodlesession", ignoreCase = true) }
                }
                remainingSessions.isEmpty()
            }
        } catch (e: Exception) {
            Log.w("Lumus", "Cannot clear Courses cookies for $siteUrl", e)
            false
        } finally {
            bumpGeneration()
        }
    }
}

/** Answers the Rust core: Courses tokens sealed with an Android Keystore key, and notifications. */
class AndroidHost(context: Context) : Host {
    private val app = context.applicationContext
    private val prefs = app.getSharedPreferences("logins", Context.MODE_PRIVATE)
    private val loginLock = Any()
    internal val cookieAuthority = WebCookieAuthority()

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build(),
        )
        return generator.generateKey()
    }

    override fun readLogin(site: String): String? = synchronized(loginLock) {
        val sealed = prefs.getString(site, null) ?: return null
        try {
            val bytes = Base64.decode(sealed, Base64.NO_WRAP)
            val cipher = Cipher.getInstance(AES)
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, bytes, 0, IV))
            String(cipher.doFinal(bytes, IV, bytes.size - IV), Charsets.UTF_8)
        } catch (e: Exception) {
            // A key lost with a device reset cannot open old tokens; the user signs in again.
            Log.w(TAG, "Cannot open the saved login for $site", e)
            null
        }
    }

    override fun saveLogin(site: String, token: String): Boolean = synchronized(loginLock) {
        try {
            val cipher = Cipher.getInstance(AES)
            cipher.init(Cipher.ENCRYPT_MODE, key())
            val sealed = cipher.iv + cipher.doFinal(token.toByteArray(Charsets.UTF_8))
            prefs.edit().putString(site, Base64.encodeToString(sealed, Base64.NO_WRAP)).commit()
        } catch (e: Exception) {
            Log.w(TAG, "Cannot save the login for $site", e)
            false
        }
    }

    override fun clearLogin(site: String): Boolean = synchronized(loginLock) {
        prefs.edit().remove(site).commit()
    }

    override fun webCookiesSnapshot(url: String): WebCookieSnapshot = cookieAuthority.snapshot(url)

    override fun setWebCookieIf(url: String, header: String, expectedGen: ULong): Boolean =
        cookieAuthority.setIf(url, header, expectedGen)

    override fun notify(title: String, body: String, link: String, classroom: Boolean): Boolean {
        if (Build.VERSION.SDK_INT >= 33 &&
            ContextCompat.checkSelfPermission(app, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            // Not an error: the core records the notice either way, and the app shows it.
            return true
        }
        val open = Intent(app, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
            .putExtra(MainActivity.EXTRA_LINK, link)
        val id = if (link.isEmpty()) 0 else link.hashCode()
        val pending = PendingIntent.getActivity(
            app, id, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val twoCampuses = (app as LumusApp).twoCampuses
        val message = scheduleText(body, twoCampuses)
        val notification = NotificationCompat.Builder(app, LumusApp.CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .addExtras(android.os.Bundle().apply { putBoolean(CLASSROOM_NOTICE, classroom) })
            .setContentTitle(scheduleText(title, twoCampuses))
            .setContentText(message)
            .setStyle(NotificationCompat.BigTextStyle().bigText(message))
            .setContentIntent(pending)
            .setAutoCancel(true)
            .build()
        return try {
            NotificationManagerCompat.from(app).notify(id, notification)
            true
        } catch (e: SecurityException) {
            Log.w(TAG, "Notification refused", e)
            false
        }
    }

    // Rust serializes PDF sessions and closes each one even on cancellation.
    private var image: Bitmap? = null
    private var renderer: PdfRenderer? = null
    private var pdfFd: ParcelFileDescriptor? = null
    private var engine: TessBaseAPI? = null

    override fun downloadProgress(subject: String, index: UInt, bytes: ULong, total: ULong) {
        (app as LumusApp).progress.value = Transfer(subject, index, bytes, total)
    }

    override fun closePdf() {
        engine?.recycle()
        engine = null
        image?.recycle()
        image = null
        renderer?.close()
        renderer = null
        runCatching { pdfFd?.close() }
        pdfFd = null
    }

    override fun pdfText(pdf: ByteArray, pages: UInt): String? = try {
        closePdf()
        if (pages == 0u) {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(pdf, 0, pdf.size, bounds)
            val options = BitmapFactory.Options().apply { inSampleSize = 1 }
            while (maxOf(bounds.outWidth, bounds.outHeight) / options.inSampleSize > 3508) {
                options.inSampleSize *= 2
            }
            image = BitmapFactory.decodeByteArray(pdf, 0, pdf.size, options)
            image?.let { "\u000c" }
        } else {
            renderPdf(pdf, pages)
        }
    } catch (e: OutOfMemoryError) {
        null
    } catch (e: Exception) {
        Log.w(TAG, "Attachment not readable", e)
        null
    }

    private fun renderPdf(pdf: ByteArray, pages: UInt): String {
        val file = File.createTempFile("attachment", ".pdf", app.cacheDir)
        var fd: ParcelFileDescriptor? = null
        val doc = try {
            file.writeBytes(pdf)
            fd = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
            PdfRenderer(fd)
        } catch (e: Exception) {
            runCatching { fd?.close() }
            throw e
        } finally {
            // The open descriptor keeps the data available until closePdf.
            file.delete()
        }
        pdfFd = fd
        renderer = doc
        return (0 until minOf(doc.pageCount, pages.toInt())).joinToString("") { i ->
            val text = if (Build.VERSION.SDK_INT >= 35) {
                doc.openPage(i).use { page -> page.textContents.joinToString("\n") { it.text } }
            } else {
                ""
            }
            text + "\u000c"
        }
    }

    override fun ocrPage(page: UInt, data: String): String? {

        return try {
            val tess = engine ?: TessBaseAPI().also {
                engine = it
                if (!it.init(data, "vie")) {
                    it.recycle()
                    engine = null
                    return null
                }
            }
            image?.let {
                tess.setImage(it)
                return tess.getUTF8Text()
            }
            val doc = renderer ?: return null
            val index = page.toInt() - 1
            if (index !in 0 until doc.pageCount) return null
            doc.openPage(index).use { p ->
                val scale = 3508f / maxOf(p.width, p.height).coerceAtLeast(1)
                val w = (p.width * scale).toInt().coerceAtLeast(1)
                val h = (p.height * scale).toInt().coerceAtLeast(1)
                tess.readPage(w, h) { bitmap ->
                    p.render(bitmap, null, null, PdfRenderer.Page.RENDER_MODE_FOR_PRINT)
                }
            }
        } catch (e: Exception) {
            Log.w(TAG, "PDF page not readable", e)
            null
        } catch (e: OutOfMemoryError) {
            Log.w(TAG, "PDF page out of memory", e)
            null
        }
    }

    private companion object {
        const val TAG = "Lumus"
        const val ALIAS = "lumus-login"
        const val AES = "AES/GCM/NoPadding"
        const val IV = 12
    }
}

internal inline fun TessBaseAPI.readPage(width: Int, height: Int, render: (Bitmap) -> Unit): String? {
    // Tesseract retains the last page and makes its own copy of the next bitmap.
    clear()
    val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
    try {
        bitmap.eraseColor(Color.WHITE)
        render(bitmap)
        setImage(bitmap)
    } finally {
        bitmap.recycle()
    }
    return getUTF8Text()
}
