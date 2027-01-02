package io.lumus.android

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.lumus_core.captureOcr
import java.io.ByteArrayOutputStream

@RunWith(AndroidJUnit4::class)
class ImageTextTest {
    @Test
    fun aPictureIsReadAndItsSentenceJoined() {
        val bitmap = Bitmap.createBitmap(1000, 260, Bitmap.Config.ARGB_8888)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { textSize = 36f }
        Canvas(bitmap).run {
            drawColor(Color.WHITE)
            drawText("Cơ sở dữ liệu: nộp phiếu chọn đề tài", 30f, 80f, paint)
            drawText("trước 11:00 ngày 06/01/2027.", 30f, 140f, paint)
        }
        val png = ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        val text = captureOcr(png.toByteArray()).orEmpty()
        assertTrue(text, text.contains("đề tài trước 11:00 ngày 06/01/2027"))
    }
}
