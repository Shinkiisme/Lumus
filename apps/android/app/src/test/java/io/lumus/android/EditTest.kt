package io.lumus.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.lumus_core.CardChange
import uniffi.lumus_core.CommandCard
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.Deadlines
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.LessonDay
import uniffi.lumus_core.LessonInfo

class EditTest {
    @Test fun resetInvalidatesAnOutstandingCommand() {
        val chat = LumusChat()
        val generation = chat.generation
        chat.busy = true
        chat.reset()
        assertTrue(chat.generation != generation && !chat.busy)
    }

    private fun deadline(id: Int, due: Long, status: DeadlineStatus = DeadlineStatus.OPEN, real: Long? = null) =
        Deadline("fit", id.toULong(), false, false, "Lab $id", "Môn", due, status, "", "", emptyList(), real = real)

    @Test fun typedTimesAreOnlyTimesWhenComplete() {
        assertEquals("13:00", typedClock("1300"))
        assertEquals("", typedClock("130"))
        assertEquals("", typedClock("2500"))
        assertEquals("", typedClock("13_0"))
    }

    @Test fun movingTheStartKeepsTheLength() {
        assertEquals("15:30", movedEnd("09:30", "12:00", "13:00"))
        assertEquals("23:59", movedEnd("09:30", "12:00", "23:00"))
        assertEquals("12:00", movedEnd("09:30", "12:00", ""))
    }

    @Test fun remindersReadInTheLargestUnit() {
        assertEquals("Không nhắc", reminderLabel(null, lesson = true))
        assertEquals("Không", reminderLabel(null, lesson = false))
        assertEquals("30 phút", reminderLabel(30u, lesson = true))
        assertEquals("3 giờ", reminderLabel(180u, lesson = true))
        assertEquals("1 giờ 30 phút", reminderLabel(90u, lesson = true))
        assertEquals("1 ngày", reminderLabel(1440u, lesson = true))
    }

    @Test fun aMarkedDeadlineNamesBothTimes() {
        assertTrue(bothDue(deadline(1, 1000, real = 90000)).contains("hạn thật"))
        assertEquals(dueText(1000), bothDue(deadline(1, 1000)))
    }

    @Test fun savingRetimesRowsAndKeepsTheirStatus() {
        val shown = Deadlines(0, listOf(deadline(1, 100, DeadlineStatus.SUBMITTED), deadline(2, 200)), emptyList(), false, 0uL)
        val cached = shown.copy(items = listOf(deadline(1, 300, real = 100), deadline(2, 200)))
        val next = shown.retimed(cached).items
        assertEquals(listOf(2uL, 1uL), next.map { it.id })
        assertEquals(DeadlineStatus.SUBMITTED, next[1].status)
        assertEquals(100L, next[1].real)
        assertEquals(shown.items.map { it.due }, shown.retimed(null).items.map { it.due })
    }

    @Test fun examplesComeFromTheNearestOpenThings() {
        val past = LessonInfo("A", "Đã qua", "", "", "", "", "", 10, 20, false)
        val next = LessonInfo("B", "Quang học", "", "", "", "", "", 200, 300, false)
        val examples = commandExamples(listOf(LessonDay("2027-01-01", listOf(past, next))),
            listOf(deadline(1, 500, DeadlineStatus.SUBMITTED), deadline(2, 600), deadline(3, 700)), emptySet(), 100)
        assertEquals(listOf("Dời Quang học sang thứ sáu", "Nhắc mình trước Lab 2 3 giờ"), examples)
        assertTrue(commandExamples(emptyList(), emptyList(), emptySet(), 0).isEmpty())
    }

    @Test fun theChatNamesWhatItWasOpenedFromAsTheCoreDoes() {
        val lesson = LessonInfo("B", "Quang học - 24_1", "", "", "", "", "", 200, 300, false, id = "l:B|1")
        assertEquals("l:B|1", aboutOf(lesson).id)
        assertEquals("buổi Quang học, ${day(dayOf(200))}", aboutOf(lesson).name)
        val moved = UiState(lessonsAhead = listOf(LessonDay("", listOf(lesson.copy(start = 900000)))))
        assertEquals(aboutOf(lesson.copy(start = 900000)), aboutOf(lesson).current(moved))
        assertEquals(aboutOf(lesson), aboutOf(lesson).current(UiState()))
        val exam = ExamRow("k", "Quang học", "", null, "", "", false, false, false, false, emptyList(), "", null)
        assertEquals("x:k", aboutOf(exam).id)
        assertEquals("ca thi Quang học", aboutOf(exam).name)
        assertEquals("d:fit:2", aboutOf(deadline(2, 600)).id)
    }

    @Test fun talkBackReadsTheCardAsOneSentence() {
        val card = CommandCard("Dời buổi học", "Quang học", listOf(CardChange("Phòng", "", "E204"), CardChange("Giờ", "09:30", "13:00")),
            "", "", emptyList(), null, true)
        assertEquals("Dời buổi học Quang học, Phòng E204, Giờ từ 09:30 sang 13:00", spokenCard(card))
        assertNull(cardCourse(card, emptyMap()))
    }

    @Test fun sampleScreensRecogniseRequests() {
        assertTrue(looksLikeCommand("Dời quang học sang thứ sáu"))
        assertTrue(looksLikeCommand("giúp mình nhắc trước 3 giờ"))
        assertTrue(!looksLikeCommand("Mai học gì?"))
    }

    @Test fun followUpsStayOnOneCard() {
        val chat = LumusChat()
        val card = CommandCard("Dời buổi học", "Quang học", emptyList(), "", "", emptyList(), null, true)
        chat.send("dời quang học")
        chat.show(card, "dời quang học")
        chat.send("3 giờ cơ")
        chat.show(card.copy(about = "Quang học 2"), "3 giờ cơ")
        assertEquals(1, chat.turns.size)
        assertEquals(listOf("3 giờ cơ"), chat.open!!.said.toList())
        assertNull(chat.sending)
        chat.settle("Đã đổi Quang học", null)
        assertNull(chat.open)
        assertEquals("Đã đổi Quang học", chat.turns.single().line)
    }
}
