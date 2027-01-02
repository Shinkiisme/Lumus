package io.lumus.android

import android.graphics.Bitmap
import com.googlecode.tesseract.android.TessBaseAPI
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PdfPageTest {
    @Test fun pagesDoNotOverlapAndTheBitmapIsGoneBeforeRecognition() {
        var cleared = false
        val tess = object : TessBaseAPI() {
            lateinit var page: Bitmap
            override fun clear() { cleared = true }
            override fun setImage(bitmap: Bitmap) { page = bitmap }
            override fun getUTF8Text(): String {
                assertTrue(page.isRecycled)
                return "Học phí"
            }
        }
        try {
            assertEquals("Học phí", tess.readPage(10, 10) { assertTrue(cleared) })
        } finally {
            tess.recycle()
        }
    }
}
