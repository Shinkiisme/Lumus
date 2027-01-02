package io.lumus.android

import android.content.ClipboardManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.media.ExifInterface
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.lumus_core.captureOcr
import java.io.ByteArrayOutputStream
import java.io.File

private const val IMAGE_LIMIT = 10 * 1024 * 1024
private val captureLock = Mutex()

internal fun imageSample(width: Int, height: Int): Int {
    require(width in 1..64000 && height in 1..64000)
    var factor = 1
    while (((width + factor - 1) / factor).toLong() * ((height + factor - 1) / factor) > 2_000_000 ||
        maxOf(width, height) / factor > 4096) factor *= 2
    return factor
}

private fun readImage(context: Context, uri: Uri): String? {
    require(uri.scheme == "content")
    val data = context.contentResolver.openInputStream(uri)?.use { stream ->
        val out = ByteArrayOutputStream()
        val chunk = ByteArray(8192)
        while (true) {
            val size = stream.read(chunk)
            if (size == -1) break
            require(size > 0 && out.size() + size <= IMAGE_LIMIT)
            out.write(chunk, 0, size)
        }
        out.toByteArray()
    } ?: return null
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(data, 0, data.size, bounds)
    require(bounds.outMimeType in listOf("image/jpeg", "image/png"))
    val options = BitmapFactory.Options().apply { inSampleSize = imageSample(bounds.outWidth, bounds.outHeight) }
    val rotation = runCatching {
        ExifInterface(data.inputStream()).getAttributeInt(ExifInterface.TAG_ORIENTATION, 1)
    }.getOrDefault(1)
    val original = BitmapFactory.decodeByteArray(data, 0, data.size, options) ?: return null
    val bytes = try {
        val matrix = Matrix().apply {
            when (rotation) {
                3, 4 -> setRotate(180f)
                5, 6 -> setRotate(90f)
                7, 8 -> setRotate(-90f)
            }
            if (rotation in listOf(2, 4, 5, 7)) postScale(-1f, 1f)
        }
        val upright = Bitmap.createBitmap(original, 0, 0, original.width, original.height, matrix, true)
        try {
            val out = ByteArrayOutputStream()
            if (!upright.compress(Bitmap.CompressFormat.JPEG, 94, out)) return null
            out.toByteArray()
        } finally {
            if (upright !== original) upright.recycle()
        }
    } finally {
        original.recycle()
    }
    return captureOcr(bytes)?.trim()?.takeIf { it.isNotBlank() }?.take(16000)
}

@Composable
internal fun ImageInput(screen: Screen.Assistant) {
    val context = LocalContext.current
    var pending by screen.imagePending
    var error by remember { mutableStateOf(false) }
    var missing by remember { mutableStateOf(false) }
    var cameraPath by rememberSaveable { mutableStateOf<String?>(null) }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok ->
        cameraPath?.let {
            val file = File(it)
            if (ok) pending = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
            else {
                file.delete()
                cameraPath = null
            }
        }
    }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) {
        if (it != null) pending = it
    }
    LaunchedEffect(pending) {
        val uri = pending ?: return@LaunchedEffect
        error = false
        missing = false
        val captured = cameraPath
        val value = captureLock.withLock {
            withContext(Dispatchers.IO) {
                try {
                    readImage(context, uri)
                } catch (_: Exception) {
                    null
                } catch (_: OutOfMemoryError) {
                    null
                } finally {
                    captured?.let { File(it).delete() }
                }
            }
        }
        if (uri != pending) return@LaunchedEffect
        if (value == null) error = true
        else if (screen.input.value.isBlank()) {
            screen.input.value = value
            screen.analyze.value = true
        }
        pending = null
        cameraPath = null
    }
    val enabled = pending == null && screen.input.value.isBlank()
    if (enabled) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Pill("Chọn ảnh", {
            runCatching { picker.launch(arrayOf("image/jpeg", "image/png")) }.onFailure { error = true }
        }, height = 44.dp)
        Pill("Chụp ảnh", {
            runCatching {
                val dir = File(context.cacheDir, "captures").apply { mkdirs() }
                val file = File.createTempFile("scan", ".jpg", dir)
                cameraPath = file.absolutePath
                camera.launch(FileProvider.getUriForFile(context, "${context.packageName}.files", file))
            }.onFailure {
                cameraPath?.let { File(it).delete() }
                cameraPath = null
                error = true
            }
        }, height = 44.dp)
        Pill("Dán ảnh", {
            val clip = runCatching {
                context.getSystemService(ClipboardManager::class.java).primaryClip?.getItemAt(0)?.uri
            }.getOrNull()
            if (clip != null) pending = clip else missing = true
        }, height = 44.dp)
    }
    when {
        missing -> Text("Chưa thấy ảnh nào đã sao chép. Bạn sao chép ảnh rồi bấm lại, hoặc chọn ảnh.")
        error -> Text("Chưa đọc được ảnh. Hãy chọn PNG hoặc JPEG tối đa 10 MiB, hoặc dán chữ.")
        pending != null -> Muted("Đang đọc chữ trên máy…")
        !enabled -> Muted("Kiểm tra ngày giờ. Xoá nội dung để chọn ảnh khác.", small = true)
    }
}
