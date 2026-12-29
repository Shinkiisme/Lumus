package io.lumus.android

import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.AiPlace

class CorrectionsTest {
    @Test fun savedSuggestionKeepsItsOriginalReportWithoutCopyingFileText() {
        val draft = blankTask().copy(title = "Lab")
        val hint = uniffi.lumus_core.DeadlineHint("31/12/2026", "16:00", "file text", false, "doc.pdf", null)
        val report = hint.correction(draft)
        assertFalse(report.content.contains("file text"))
        assertTrue(hint.copy(source = null).correction(draft).content.contains("file text"))
        assertEquals(report, draft.correction(UiState(screen = Screen.Task(draft, suggestion = report))))
        val saved = draft.copy(id = 42uL, title = "Edited")
        val ui = UiState(taskSuggestions = mapOf(saved.id to report))
        assertEquals(report, saved.correction(ui))
        assertNull(saved.copy(id = 43uL).correction(ui))
    }

    @Test fun onlyPublicNewsCanSupplyTheLink() {
        val news = "https://www.fit.hcmus.edu.vn/tin/123"
        assertEquals(news, publicPost(news))
        for (url in listOf("https://courses.hcmus.edu.vn/mod/1", "https://new-portal4.hcmus.edu.vn/user",
            "https://classroom.google.com/a", "https://google.com/x", "https://fit.hcmus.edu.vn@elsewhere.org/a",
            "$news?token=abc", "$news#session", "https://fit.hcmus.edu.vn/%74oken/123")) assertEquals("", publicPost(url))
    }

    @Test fun credentialsAreNotPartOfNotesOrQuotes() {
        assertEquals("Lab … … …", reportText("Lab token=secret password: example Bearer sample"))
        assertEquals("Hạn 17:00, phòng F206", reportText("Hạn 17:00, phòng F206"))
    }

    @Test fun sendingWithoutAttachmentOmitsTheAnswerAndAnyPrivateLink() = runBlocking {
        val item = Correction(AiPlace.CHAT, "q", "private answer", "lessons", "https://portal.hcmus.edu.vn/profile")
        val draft = ReportDraft()
        draft.code = "other"
        fun body() = draft.body(item) { _, code, how, link, note, content ->
            listOf(code, how, link, note, content).joinToString("|")
        }
        assertNull(body())
        draft.note = "incorrect"
        val text = requireNotNull(body())
        assertEquals("other|lessons||incorrect|", text)
        draft.send(text, false, "1") { kind, message, contact, version ->
            val payload = feedbackBody(kind, message, contact, version, "Android")
            assertFalse(payload.contains("private"))
            assertFalse(payload.contains("portal"))
            assertTrue(payload.contains("incorrect"))
            true
        }
        assertTrue(draft.sent)
    }

    @Test fun previewIsLocalAndRetryKeepsTheReason() = runBlocking {
        val calls = mutableListOf<String>()
        val sender: suspend (FeedbackKind, String, String, String) -> Boolean = { kind, text, contact, version ->
            assertEquals(FeedbackKind.Bug, kind)
            assertEquals("", contact)
            calls.add(feedbackBody(kind, text, contact, version, "Android"))
            calls.size > 1
        }
        val item = Correction(AiPlace.DEADLINE, "a", "optional", "đề xuất", "https://courses.hcmus.edu.vn/private")
        val draft = ReportDraft()
        draft.code = "time"
        fun preview() = draft.body(item) { _, reason, _, link, _, content -> "$reason$link$content" }!!
        assertEquals("time", preview())
        draft.attach = true
        assertEquals("timeoptional", preview())
        assertTrue(calls.isEmpty())
        draft.send(preview(), true, "1", sender)
        assertTrue(calls.isEmpty())
        draft.send(preview(), false, "1", sender)
        assertTrue(draft.failed)
        assertEquals("time", draft.code)
        assertTrue(draft.attach)
        repeat(2) { draft.send(preview(), false, "1", sender) }
        assertTrue(draft.sent)
        assertEquals(2, calls.size)
        assertEquals(calls.first(), calls.last())
    }
}
