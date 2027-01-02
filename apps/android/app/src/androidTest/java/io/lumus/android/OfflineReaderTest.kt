package io.lumus.android

import android.os.Debug
import android.os.SystemClock
import android.util.Log
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.lumus_core.CommandAnswer
import uniffi.lumus_core.commandDismiss
import uniffi.lumus_core.commandForget
import uniffi.lumus_core.commandNext
import uniffi.lumus_core.commandSay
import uniffi.lumus_core.releaseCommandReader

class OfflineReaderTest {
    @Test
    fun packagedReaderPreviewsWithoutSaving() {
        commandForget()
        val before = Debug.getPss()
        val start = SystemClock.elapsedRealtime()
        val answer = commandSay("thêm việc mua sách tối mai 8h", "")
        val elapsed = SystemClock.elapsedRealtime() - start
        Log.i("OfflineReaderTest", "First request ${elapsed}ms, PSS $before -> ${Debug.getPss()} KiB")
        val card = (answer as CommandAnswer.Look).card
        assertTrue(card.ready)
        assertEquals("Mua sách", card.about)
        assertEquals(CommandAnswer.Closed, commandDismiss())
        assertEquals(CommandAnswer.Closed, commandNext())
        assertTrue(releaseCommandReader())
        commandForget()
        val again = commandSay("thêm việc mua sách tối mai 8h", "")
        assertEquals(card, (again as CommandAnswer.Look).card)
        commandForget()
    }
}
