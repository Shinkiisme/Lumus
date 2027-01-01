package io.lumus.android

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.lumus_core.FacultyInfo
import uniffi.lumus_core.MajorInfo
import uniffi.lumus_core.ProgramInfo

class UiHelpersTest {
    @Test
    fun programIsRequiredOnlyForTheFirstFacultyWithPrograms() {
        val programs = listOf(ProgramInfo("cq", "Chính quy"))
        val fit = FacultyInfo("fit", "Công nghệ Thông tin", listOf(MajorInfo("Khoa học máy tính", programs, null)))
        val math = FacultyInfo("math", "Toán - Tin học", listOf(MajorInfo("Toán học", programs, null)))
        val faculties = listOf(fit, math)

        assertTrue(needsProgram(fit, faculties, programs))
        assertFalse(needsProgram(math, faculties, programs))
        assertFalse(needsProgram(fit, faculties, emptyList()))
        assertFalse(needsProgram(null, faculties, programs))
    }

    @Test
    fun calendarDayDescriptionOmitsTrailingSpacesAndFormatsToday() {
        val day = LocalDate.of(2026, 12, 17)
        val empty = calendarDayDescription(day.plusDays(1), 0, emptyList(), isToday = false)
        assertEquals("Thứ Sáu, 18/12, không có sự kiện", empty)
        assertFalse(empty.endsWith(" "))

        val todayWithEvents = calendarDayDescription(day, 2, listOf("Học", "Deadline"), isToday = true)
        assertEquals("Thứ Năm, 17/12, hôm nay, 2 sự kiện: Học, Deadline", todayWithEvents)
    }

    @Test
    fun validateTaskCatchesBlankTitleAndImpossibleDates() {
        val blank = validateTask("   ", "20122026", "2359")
        assertFalse(blank.valid)
        assertNotNull(blank.titleError)
        assertNull(blank.dateError)
        assertNull(blank.timeError)

        val incomplete = validateTask("Ôn thi", "2012", "23")
        assertFalse(incomplete.valid)
        assertNull(incomplete.titleError)
        assertNotNull(incomplete.dateError)
        assertNotNull(incomplete.timeError)

        val impossible = validateTask("Ôn thi", "31022026", "2599")
        assertFalse(impossible.valid)
        assertNotNull(impossible.dateError)
        assertNotNull(impossible.timeError)

        val outOfMonth = validateTask("Ôn thi", "32132026", "0930")
        assertFalse(outOfMonth.valid)
        assertNotNull(outOfMonth.dateError)
        assertNull(outOfMonth.timeError)

        val valid = validateTask("Ôn thi", "20122026", "2359")
        assertTrue(valid.valid)
        assertNull(valid.titleError)
        assertNull(valid.dateError)
        assertNull(valid.timeError)
    }

    @Test
    fun formatBytesUsesBinaryUnits() {
        assertEquals("0 byte", formatBytes(0uL))
        assertEquals("512 byte", formatBytes(512uL))
        assertEquals("1.5 KiB", formatBytes(1536uL))
        assertEquals("2.5 MiB", formatBytes(2_621_440uL))
    }
}

class NewsListTest {
    @org.junit.Test
    fun `source comes from the address`() {
        org.junit.Assert.assertEquals("Khoa CNTT", newsSource("https://www.fit.hcmus.edu.vn/a"))
        org.junit.Assert.assertEquals("HCMUS", newsSource("https://hcmus.edu.vn/a"))
        org.junit.Assert.assertEquals("", newsSource("preview-1"))
    }

    @org.junit.Test
    fun `the nearest deadlines within two weeks stand on top`() {
        val today = java.time.LocalDate.of(2026, 12, 30)
        val zero = java.time.ZoneId.systemDefault()
        fun post(link: String, days: Long?, expired: Boolean = false, hidden: String? = null, duty: Boolean = true, saved: Boolean = false) = uniffi.lumus_core.NewsPost(
            "", link, link, 0, "Học vụ", hidden, null, saved, false, link,
            days?.let { uniffi.lumus_core.NewsDue(today.plusDays(it).atStartOfDay(zero).toEpochSecond(), "", expired, "") },
            duty, "Hôm nay", false, null, false,
        )
        val posts = listOf(post("a", 14), post("b", 15), post("c", 2), post("d", 0, expired = true), post("e", 1, hidden = "Khóa khác"), post("f", null), post("g", 5), post("h", 9))
        org.junit.Assert.assertEquals(listOf("c", "g", "h"), soonPosts(posts, emptyList(), today).map { it.link })
        // An event is a choice: on top only once it was saved, or when its topic is open.
        val events = listOf(post("i", 1, duty = false), post("j", 3, duty = false, saved = true))
        org.junit.Assert.assertEquals(listOf("j"), soonPosts(events, emptyList(), today).map { it.link })
        org.junit.Assert.assertEquals(listOf("i", "j"), soonPosts(events, emptyList(), today, all = true).map { it.link })
        org.junit.Assert.assertEquals("còn 14 ngày", timeLeft(today.plusDays(14), false, today))
        org.junit.Assert.assertEquals("hạn 14/1/2027", timeLeft(today.plusDays(15), false, today))
        org.junit.Assert.assertEquals("đã hết hạn", timeLeft(today, true, today))
    }

    @org.junit.Test
    fun `inline numbered items get their own paragraph`() {
        org.junit.Assert.assertEquals("Gồm:\n\n1. Đơn.\n\n2) Bảng điểm", readableBody("Gồm: 1. Đơn. 2) Bảng điểm"))
        org.junit.Assert.assertEquals("a\n\nb", readableBody("a\n\n\nb"))
    }
}

class PickAheadTest {
    private val need = listOf("Enabled", "Exams", "DueExam")

    @org.junit.Test
    fun `picking an hour turns its type on and keeps the hour`() {
        val (flags, hours) = pickAhead(listOf("Enabled"), listOf(24L), need, 24L)
        org.junit.Assert.assertEquals(need, flags)
        org.junit.Assert.assertEquals(listOf(24L), hours)
    }

    @org.junit.Test
    fun `picking again removes it`() {
        org.junit.Assert.assertEquals(emptyList<Long>(), pickAhead(need, listOf(24L), need, 24L).second)
    }
}

class ScanWhenTest {
    @org.junit.Test
    fun `time comes before the date`() {
        org.junit.Assert.assertEquals("11:00, 06/01/2027", scanWhen("2027-01-06", "11:00"))
        org.junit.Assert.assertEquals("06/01/2027", scanWhen("2027-01-06", ""))
        org.junit.Assert.assertEquals("Chưa rõ ngày", scanWhen("", ""))
    }
}
