package io.lumus.android

import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.InsightRow
import uniffi.lumus_core.StudyFact

class IntelligenceTest {
    @Test fun dictationKeepsTheDraftAndLimitsCourseHints() {
        assertEquals("Mai học gì?", voiceDraft("Mai ", "học gì?"))
        assertEquals("Học gì?", voiceDraft("", "Học gì?"))
        assertTrue(voiceDraft("a".repeat(299), "học gì?").endsWith("học gì?"))
        val names = List(45) { "Môn $it" }
        assertEquals(names.take(40), UiState(todaySubjects = listOf(" ", names.first()) + names).voiceNames())
    }

    @Test fun courseScopeRespectsLessonCodesAndDeadlineAliases() {
        val plan = uniffi.lumus_core.ChatPlan(
            courseNames = listOf("Hải dương học", "Hải dương học - 24TN"), courseCode = "OCE10001",
            examKeys = emptyList(), query = "Mai học gì?", course = "Hải dương học",
            pick = null, prompt = "", follow = false, kind = "lessons",
        )
        assertTrue(plan.matchesCourse("Hải dương học - 24TN"))
        assertFalse(plan.matchesCourse("Hải dương học 2"))
        assertTrue(plan.matchesCourse("Oceanography", "oce10001"))
        assertFalse(plan.matchesCourse("Hải dương học", "OCE10002"))
        assertTrue(plan.copy(course = "").matchesCourse("Môn khác"))
    }

    @Test fun selectedRowsMustStillMatchTheirDisplayedSource() {
        val row = StudyFact("open", "Lab · Vật liệu", "2027-03-11", "08:10")
        assertTrue(sameChatRecord(row, row.copy(text = row.text + "\nNộp PDF")))
        assertFalse(sameChatRecord(row, row.copy(time = "07:10")))
        assertFalse(sameChatRecord(row, row.copy(kind = "submitted")))
        assertFalse(sameChatRecord(row, row.copy(text = "Lab · Cơ học")))
    }

    @Test fun sameTitleAndPublicationDayMustNotRedirectToAnotherArticle() {
        val fact = StudyFact("news", "Học bổng\nNội dung", "2026-12-21", "")
        val answer = Answer(fact, "Học bổng", "", link = "https://example.org/first")
        assertFalse(answer.sameSource(answer.copy(link = "https://example.org/second")))
        assertTrue(answer.sameSource(answer.copy(fact = fact.copy(text = "Học bổng\nBổ sung"))))
    }

    @Test fun selectedExamMustKeepItsSlot() {
        val fact = StudyFact("exam", "Toán", "2026-12-21", "08:00")
        val answer = Answer(fact, "Toán", "", examKey = "MTH-1")
        assertFalse(answer.sameSource(answer.copy(examKey = "MTH-2")))
    }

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

    @Test fun numberedRepliesOnlyReuseTheCurrentConversationList() {
        val chat = LumusChat()
        val row = Answer(StudyFact("open", "Bài tập", "2026-12-22", "08:00"), "", "")
        val list = ChatTurn("Deadline", "", listOf(row, row))
        val detail = ChatTurn("Bài đầu", "", listOf(row), linked = true)
        chat.turns.add(list)
        chat.turns.add(detail)
        chat.turns.add(ChatTurn("Còn bao lâu?", "", listOf(row), linked = true))
        assertSame(list, chat.previous(true))
        assertSame(chat.turns.last(), chat.previous(false))
        val fresh = ChatTurn("Có học bổng nào?", "", emptyList())
        chat.turns.add(fresh)
        assertSame(fresh, chat.previous(true))
    }

    @Test fun messagesRequireSendAndNeverSurviveReset() {
        val chat = Screen.Assistant(ask = true).chat
        assertFalse(chat.send("  "))
        assertTrue(chat.send("Tuần này còn deadline nào?"))
        assertFalse(chat.send("Gửi lặp"))
        chat.reply(ChatTurn("Tuần này còn deadline nào?", "2 bài", emptyList()))
        assertTrue(chat.send("Cái nào gần nhất?"))
        chat.reply(ChatTurn("Cái nào gần nhất?", "Lab 3", emptyList()))
        assertEquals(listOf("2 bài", "Lab 3"), chat.turns.map { it.note })
        assertTrue(Screen.Assistant(ask = true).chat.turns.isEmpty())
        assertTrue(chat.send("Bài nháp"))
        chat.reset()
        chat.reply(ChatTurn("Bài nháp", "Đã cũ", emptyList()))
        assertTrue(chat.turns.isEmpty())
        assertNull(chat.sending)
    }

    @Test fun hiddenDeadlineUsesNoDiscoveryDateAndSkipsOfficialAlerts() {
        val task = uniffi.lumus_core.NoticeInfo(10L, "Bài tập mới", "Lab 1\nCSDL", "", "Hạn nộp ngày mai")
        assertTrue(task.undatedAssignment())
        assertNull(task.analysisDate())
        assertFalse(task.copy(body = "Lab 1\nCSDL, 17:00 ngày 25/12").undatedAssignment())
        assertFalse(task.copy(kind = "Sắp đến hạn").undatedAssignment())
        assertNull(task.copy(kind = "Bài diễn đàn đã chỉnh sửa").analysisDate())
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
