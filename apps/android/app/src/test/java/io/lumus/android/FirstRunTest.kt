package io.lumus.android

import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.AlertSettings
import uniffi.lumus_core.FacultyInfo
import uniffi.lumus_core.MajorInfo
import uniffi.lumus_core.ProgramInfo

class FirstRunTest {
    private fun program(key: String) = ProgramInfo(key, key)
    private val it = FacultyInfo(
        "cntt", "CNTT",
        listOf(MajorInfo("KHMT", listOf(program("cq"), program("clc")), null), MajorInfo("KTPM", listOf(program("cq")), null)),
    )
    private val physics = FacultyInfo("vatly", "Vật lý", listOf(MajorInfo("Vật lý", listOf(program("cq"), program("tn")), null)))
    private val faculties = listOf(it, physics)

    @Test fun theProgrammeIsAskedOnlyWhereItPicksTheCoursesSite() {
        assertEquals(listOf("cq", "clc"), programsToAsk(it, faculties).map { p -> p.key })
        assertTrue(programsToAsk(physics, faculties).isEmpty())
    }

    @Test fun theMajorIsAskedOnlyWhileThereIsAChoiceToMake() {
        assertEquals(2, majorsToAsk(it, null).size)
        assertTrue(majorsToAsk(it, "KHMT").isEmpty())
        assertTrue(majorsToAsk(physics, null).isEmpty())
        assertTrue(majorsToAsk(null, null).isEmpty())
    }

    @Test fun remindersAreOfferedOnceAndOnlyWithRealDeadlines() {
        assertTrue(offerReminder(sample = false, deadlines = 1, granted = false, answered = false))
        assertFalse(offerReminder(sample = true, deadlines = 1, granted = false, answered = false))
        assertFalse(offerReminder(sample = false, deadlines = 0, granted = false, answered = false))
        assertFalse(offerReminder(sample = false, deadlines = 1, granted = true, answered = false))
        assertFalse(offerReminder(sample = false, deadlines = 1, granted = false, answered = true))
    }

    @Test fun aModeIsRecognisedUntilATypeIsChangedByHand() {
        val preset = AlertSettings(listOf("Enabled", "Deadline"), listOf(24L), listOf(2L, 24L), "", 23u, 7u, 30u)
        assertTrue(sameAlerts(preset.copy(flags = listOf("Deadline", "Enabled"), keywords = "TOEIC", quietStart = 22u), preset))
        assertFalse(sameAlerts(preset.copy(flags = listOf("Enabled")), preset))
        assertFalse(sameAlerts(preset.copy(taskHours = listOf(1L, 24L)), preset))
    }
}
