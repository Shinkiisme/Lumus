package io.lumus.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SlantTest {
    @Test fun barKeepsItsWidthWhicheverWayItLeans() {
        for (lean in listOf(-1f, 0f, .5f, 1f, 3f)) {
            val (topLeft, topRight, bottomRight, bottomLeft) = leanCorners(60f, 30f, lean)
            assertEquals(topRight.x - topLeft.x, bottomRight.x - bottomLeft.x, .01f)
            assertEquals(0f, minOf(topLeft.x, bottomLeft.x), .01f)
            assertEquals(60f, maxOf(topRight.x, bottomRight.x), .01f)
            assertTrue(topRight.x > topLeft.x)
        }
        assertTrue(leanCorners(60f, 30f, 1f).let { it[0].x > it[3].x })
        assertTrue(leanCorners(60f, 30f, -1f).let { it[0].x < it[3].x })
    }

    @Test fun linesStayOffTheWordsOfAButton() {
        assertNull(lineStart(200f, 160f))
        assertTrue(lineStart(340f, 40f)!! in .5f..<1f)
        assertTrue(lineStart(340f, 200f)!! > lineStart(340f, 40f)!!)
    }
}
