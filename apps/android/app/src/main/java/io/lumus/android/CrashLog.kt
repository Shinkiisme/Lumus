package io.lumus.android

import android.content.Context
import android.content.Intent
import androidx.core.content.FileProvider
import java.io.File
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal val Context.errorLog get() = filesDir.resolve("data/lumus.log")
internal val Context.sharedLog get() = cacheDir.resolve("reports/lumus.log")

internal class CrashLog(
    private val previous: Thread.UncaughtExceptionHandler?,
    private val file: () -> File,
) : Thread.UncaughtExceptionHandler {
    override fun uncaughtException(thread: Thread, error: Throwable) {
        // A crashing thread may already hold a lock needed by the writer.
        try {
            val writer = Thread {
                try {
                    append(file(), error)
                } catch (_: Throwable) {
                    // Never recurse into the crash handler.
                }
            }
            writer.isDaemon = true
            writer.start()
            writer.join(250)
        } catch (_: Throwable) {
            // Even starting a thread can fail when memory runs out.
        } finally {
            previous?.uncaughtException(thread, error)
        }
    }

    private fun append(log: File, error: Throwable) {
        val time = LocalDateTime.now().format(DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss"))
        val entry = buildString {
            appendLine("$time ${BuildConfig.VERSION_NAME} ${error.javaClass.name}")
            error.stackTrace.asSequence().filter { it.className.startsWith("io.lumus.") }.take(5).forEach {
                appendLine("    at ${it.className}.${it.methodName}(SourceFile:${it.lineNumber})")
            }
        }.take(1000).toByteArray()
        log.parentFile?.mkdirs()
        // Match the Rust log's rotation even when the native library could not load.
        if (log.length() + entry.size > 256 * 1024 && !log.renameTo(log.resolveSibling("lumus.log.1"))) return
        log.appendBytes(entry)
    }
}

internal suspend fun Context.shareErrorLog() {
    // Share a snapshot so the provider never needs access to the whole data directory.
    val uri = withContext(Dispatchers.IO) {
        val snapshot = errorLog.copyTo(sharedLog, overwrite = true)
        FileProvider.getUriForFile(this@shareErrorLog, "$packageName.files", snapshot)
    }
    val send = Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        putExtra(Intent.EXTRA_STREAM, uri)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    startActivity(Intent.createChooser(send, "Nhật ký lỗi"))
}
