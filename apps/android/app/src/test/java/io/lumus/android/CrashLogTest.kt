package io.lumus.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.util.concurrent.CountDownLatch

class CrashLogTest {
    @get:Rule val folder = TemporaryFolder()

    @Test fun nativeLoadFailureKeepsOnlyTheFirstAppFramesAndChains() {
        val log = folder.root.resolve("data/lumus.log")
        val error = UnsatisfiedLinkError("private text").apply {
            stackTrace = Array(8) {
                StackTraceElement(if (it == 0) "other.Library" else "io.lumus.android.A", "f$it", "private text", it)
            }
        }
        var calls = 0
        val handler = CrashLog({ thread, cause ->
            assertSame(Thread.currentThread(), thread)
            assertSame(error, cause)
            calls++
        }) { log }
        handler.uncaughtException(Thread.currentThread(), error)
        val text = log.readText()
        assertTrue(text.contains("java.lang.UnsatisfiedLinkError"))
        assertTrue(text.contains("io.lumus.android.A.f5(SourceFile:5)"))
        assertFalse(text.contains("f6") || text.contains("other.Library") || text.contains("private text"))
        log.writeText("x".repeat(256 * 1024))
        handler.uncaughtException(Thread.currentThread(), error)
        assertEquals(256 * 1024L, log.resolveSibling("lumus.log.1").length())
        assertEquals(2, calls)
    }

    @Test(timeout = 2000) fun aBlockedWriterCannotHoldUpThePreviousHandler() {
        val latch = CountDownLatch(1)
        var called = false
        val handler = CrashLog({ _, _ -> called = true }) {
            latch.await()
            throw IllegalStateException()
        }
        try {
            handler.uncaughtException(Thread.currentThread(), OutOfMemoryError())
            assertTrue(called)
        } finally {
            latch.countDown()
        }
    }
}
