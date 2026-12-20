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
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import com.googlecode.tesseract.android.TessBaseAPI
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import uniffi.lumus_core.Host

/** Answers the Rust core: Courses tokens sealed with an Android Keystore key, and notifications. */
class AndroidHost(context: Context) : Host {
    private val app = context.applicationContext
    private val prefs = app.getSharedPreferences("logins", Context.MODE_PRIVATE)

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

    override fun readLogin(site: String): String? {
        val sealed = prefs.getString(site, null) ?: return null
        return try {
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

    override fun saveLogin(site: String, token: String): Boolean = try {
        val cipher = Cipher.getInstance(AES)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val sealed = cipher.iv + cipher.doFinal(token.toByteArray(Charsets.UTF_8))
        prefs.edit().putString(site, Base64.encodeToString(sealed, Base64.NO_WRAP)).commit()
    } catch (e: Exception) {
        Log.w(TAG, "Cannot save the login for $site", e)
        false
    }

    override fun clearLogin(site: String): Boolean = prefs.edit().remove(site).commit()

    override fun webCookies(url: String): String? =
        runCatching { CookieManager.getInstance().getCookie(url)?.takeIf { it.isNotBlank() } }.getOrNull()

    override fun setWebCookie(url: String, header: String) {
        runCatching {
            val mgr = CookieManager.getInstance()
            mgr.setCookie(url, header)
            mgr.flush()
        }
    }

    override fun notify(title: String, body: String, link: String): Boolean {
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
        val notification = NotificationCompat.Builder(app, LumusApp.CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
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
            val options = BitmapFactory.Options()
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
                val bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                try {
                    bitmap.eraseColor(Color.WHITE)
                    p.render(bitmap, null, null, PdfRenderer.Page.RENDER_MODE_FOR_PRINT)
                    tess.setImage(bitmap)
                    tess.getUTF8Text()
                } finally {
                    bitmap.recycle()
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
