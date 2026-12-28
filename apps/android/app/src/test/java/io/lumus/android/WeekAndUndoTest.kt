package io.lumus.android

import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.lumus_core.NoticeInfo

class WeekAndUndoTest {
    private fun block(start: Int, end: Int) = TimetableBlock(start, end, CalendarItem(0, CalendarKind.Class, "$start-$end"))
    private fun shape(blocks: List<TimetableBlock>) =
        layoutDay(blocks).map { listOf(it.startMinute, it.endMinute, it.lane, it.lanes, it.hidden) }

    @Test fun aClashNarrowsOnlyTheLessonsThatOverlap() {
        assertEquals(
            listOf(listOf(420, 540, 0, 2, 0), listOf(480, 600, 1, 2, 0), listOf(780, 900, 0, 1, 0)),
            shape(listOf(block(780, 900), block(420, 540), block(480, 600))),
        )
        // Back to back is not a clash.
        assertEquals(listOf(listOf(420, 540, 0, 1, 0), listOf(540, 600, 0, 1, 0)), shape(listOf(block(420, 540), block(540, 600))))
    }

    @Test fun threeAtOnceShowTheFirstAndCountTheRest() {
        assertEquals(
            listOf(listOf(420, 540, 0, 2, 0), listOf(430, 660, 1, 2, 2)),
            shape(listOf(block(420, 540), block(430, 660), block(440, 600))),
        )
    }

    @Test fun aLabelShrinksBeforeItIsShortened() {
        val sizes = listOf(12, 11, 10, 9)
        fun fit(room: Int) = fitLabel("PTPMHĐ", sizes) { text, sp -> text.length * sp <= room }
        assertEquals("PTPMHĐ" to 12, fit(72))
        assertEquals("PTPMHĐ" to 9, fit(54))
        assertEquals("PTP" to 9, fit(30))
        assertEquals("PT" to 9, fit(1))
    }

    @Test fun tenSubjectsNeverShareAColourAndTheOrderIsFixed() {
        val names = (0..9).map { "Môn $it" }
        val palette = subjectPalette(names + "Môn 3 - 23CLC01")
        assertEquals(10, names.map { subjectAccent(palette, it, false) }.distinct().size)
        assertEquals(10, names.map { subjectAccent(palette, it, true) }.distinct().size)
        assertEquals(
            listOf(0xFF1D5FBF, 0xFF0D8A6A, 0xFF7048C6, 0xFFB86B00, 0xFFB03A7E, 0xFF0284A8, 0xFF4F8419, 0xFFB4532A, 0xFF3F51B5, 0xFF3B7A8C),
            SUBJECT_LIGHT.map { it.value.shr(32).toLong() },
        )
    }

    private val notice = NoticeInfo(1, "Tin trường", "A", "a", "")
    private val other = NoticeInfo(2, "Tin trường", "B", "b", "")
    private val deleted = mutableListOf<NoticeInfo>()
    private val state = MutableStateFlow(UiState())
    private fun delete(n: NoticeInfo) = state.offerDelete(n) { done -> deleted += n; done() }

    @Test fun aDeletionHappensOnceWhenTheOfferLapses() {
        delete(notice)
        assertEquals(setOf(notice), state.value.deleting)
        assertEquals(emptyList<NoticeInfo>(), deleted)
        val offer = state.value.undo!!
        state.settleUndo(offer, back = false)
        state.settleUndo(offer, back = false)
        assertEquals(listOf(notice), deleted)
        assertEquals(emptySet<NoticeInfo>(), state.value.deleting)
        assertNull(state.value.undo)
    }

    @Test fun undoCancelsTheDeletion() {
        delete(notice)
        val offer = state.value.undo!!
        state.settleUndo(offer, back = true)
        state.settleUndo(offer, back = false)
        assertEquals(emptyList<NoticeInfo>(), deleted)
        assertEquals(emptySet<NoticeInfo>(), state.value.deleting)
    }

    @Test fun aSecondDeletionSettlesTheFirst() {
        delete(notice)
        val first = state.value.undo!!
        delete(other)
        assertEquals(listOf(notice), deleted)
        assertEquals(setOf(other), state.value.deleting)
        // The first offer closing late changes nothing.
        state.settleUndo(first, back = true)
        assertEquals(setOf(other), state.value.deleting)
    }

    @Test fun hidingThenUndoingTogglesTwice() {
        var hidden = false
        var calls = 0
        state.offerHide { hidden = !hidden; calls++ }
        assertEquals(true, hidden)
        state.settleUndo(state.value.undo!!, back = true)
        assertEquals(false, hidden)
        state.offerHide { hidden = !hidden; calls++ }
        state.settleUndo(state.value.undo!!, back = false)
        assertEquals(true, hidden)
        assertEquals(3, calls)
    }

    @Test fun aRepeatedTitleLineIsDropped() {
        assertEquals("Nội dung", withoutRepeat("Tiêu đề", "Tiêu đề\n\nNội dung"))
        assertEquals("", withoutRepeat("Tiêu đề", "Tiêu đề"))
        assertEquals("Tiêu đề khác\nNội dung", withoutRepeat("Tiêu đề", "Tiêu đề khác\nNội dung"))
    }
}
