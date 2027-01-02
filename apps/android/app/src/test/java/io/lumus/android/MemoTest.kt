package io.lumus.android

import org.junit.Assert.assertEquals
import org.junit.Test

class MemoTest {
    @Test fun unchangedInputIsReadOnceAndTheOldestIsDropped() {
        val read = mutableListOf<String>()
        val memo = Memo<String, Int>(2) { read += it; it.length }
        assertEquals(1, memo["a"])
        assertEquals(1, memo["a"])
        memo["bb"]
        memo["a"]
        memo["ccc"]
        memo["a"]
        memo["bb"]
        assertEquals(listOf("a", "bb", "ccc", "bb"), read)
    }
}
