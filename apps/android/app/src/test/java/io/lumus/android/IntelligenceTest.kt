package io.lumus.android

import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.InsightRow

class IntelligenceTest {
    @Test fun onlyImportedTextStartsScanOnEntry() {
        assertFalse(Screen.Assistant(ask = true, initial = "Mai học gì?").analyze.value)
        assertFalse(Screen.Assistant().analyze.value)
        val scan = Screen.Assistant(initial = "Lớp nghỉ.")
        assertTrue(scan.analyze.value)
        scan.analyze.value = false
        val result = Screen.ScanReview(listOf(InsightRow("off", "Nghỉ", scan.input.value, "", "")), "", "")
        assertNotEquals(screenTransitionKey(scan), screenTransitionKey(result))
        assertEquals("Lớp nghỉ.", scan.input.value)
        assertFalse(scan.analyze.value)
    }

    @Test fun edgeAiStatusDistinguishesDisabledFromUnavailable() {
        assertEquals(edgeAiStatus(false, null), edgeAiStatus(false, true))
        assertTrue(edgeAiStatus(false, true).contains("Đã tắt"))
        assertTrue(edgeAiStatus(true, null).contains("Đang kiểm tra"))
        assertTrue(edgeAiStatus(true, false).contains("Chỉ dùng quy tắc"))
        assertTrue(edgeAiStatus(true, true).contains("trên máy"))
    }

    @Test fun queryPreservesCoreOrderAndOriginalIds() {
        val ids = listOf("L2", "L1", "L3")
        assertEquals(listOf("L3", "L1"), answerMatches(ids, listOf(2u, 1u)))
        assertEquals(listOf("L1"), answerMatches(ids, listOf(UInt.MAX_VALUE, 1u, 3u)))
        assertTrue(answerMatches(emptyList<String>(), listOf(1u)).isEmpty())
    }

    @Test fun prefillNeverInventsMissingTime() {
        val row = InsightRow("task", "Đăng ký", "Đăng ký nhóm", "2026-12-25", "")
        assertEquals("25/12/2026", row.taskDraft("CSDL").due)
        assertEquals("17:00 25/12/2026", row.copy(time = "17:00").taskDraft("").due)
        assertEquals("", row.copy(date = "").taskDraft("").due)
        assertEquals("", row.taskDraft("").source)
    }

    @Test fun imageLimitsAndInvalidDates() {
        assertEquals(4, imageSample(4000, 3000))
        assertEquals(1, imageSample(1200, 1200))
        assertEquals(null, referenceDay("31/02/2026"))
        assertEquals("2026-12-21", referenceDay("21/12/2026"))
        assertEquals("", referenceDay(""))
    }
}
