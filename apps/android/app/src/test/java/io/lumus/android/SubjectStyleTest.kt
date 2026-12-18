package io.lumus.android

import org.junit.Assert.*
import org.junit.Test

class SubjectStyleTest {
    @Test fun stripOnlySectionCodes() {
        assertEquals("Cơ sở dữ liệu", shortCourseName("Cơ sở dữ liệu - CQ2024/21"))
        for (name in listOf("Linux", "A - SQL", "A - Lớp 2", "A - ٢", "A - 1A ")) {
            assertEquals(name, shortCourseName(name))
        }
    }

    @Test fun vietnameseInitialsAndCodes() {
        for ((name, expected) in mapOf(
            "Hệ điều hành" to "HĐH",
            "Cơ sở dữ liệu - CQ2024/21" to "CSDL",
            "Lập trình hướng đối tượng" to "LTHĐT",
            "Toán ứng dụng và thống kê" to "TƯDTK",
            "Cấu trúc dữ liệu và giải thuật" to "CTDLGT",
            "Xử lý ảnh" to "XLA",
            "Giải tích 2" to "GT2",
            "Giải tích II" to "GTII",
            "Cơ sở AI" to "CSAI",
            "Linux" to "Linux",
            "Python" to "Pyth",
            "SQL and OOP for CNTT 1A" to "SQLOOP1A",
            "Kỹ thuật 12 đồ họa IV" to "KT12ĐHIV",
            "AI và" to "AIV",
            "  -- " to "",
        )) assertEquals(name, expected, abbrevCourseName(name))
        assertEquals("ĂÂĐÊÔƠƯ", "ắậđểồỡự".map(::vnBaseUpper).joinToString(""))
    }

    @Test fun paletteIsStablePerTerm() {
        val names = listOf("Linux", " Hệ điều hành - CQ2024/1", "SQL", "hệ điều hành", " ")
        val palette = subjectPalette(names)
        assertEquals(mapOf("hệ điều hành" to 0, "linux" to 1, "sql" to 2), palette)
        assertEquals(palette, subjectPalette(names.reversed()))
        for (dark in listOf(false, true)) {
            assertEquals(3, names.take(3).map { subjectAccent(palette, it, dark) }.distinct().size)
            assertEquals(subjectAccent(palette, names[1], dark), subjectAccent(palette, "Hệ điều hành - CQ2024/2", dark))
            assertEquals(subjectAccent(emptyMap(), names[1], dark), subjectAccent(emptyMap(), "Hệ điều hành", dark))
        }
        assertEquals(10, subjectPalette(('A'..'K').map { it.toString() }).values.distinct().size)
    }

    private fun block(start: Int, end: Int) = TimetableBlock(start, end, CalendarItem(0, CalendarKind.Class, "test"))

    @Test fun schoolDayExpandsToPartialHoursAndStopsAtMidnight() {
        assertEquals(7..17, computeHourSpan(emptyList()))
        assertEquals(7..17, computeHourSpan(listOf(block(420, 1020))))
        assertEquals(6..19, computeHourSpan(listOf(block(410, 1081))))
        assertEquals(0..24, computeHourSpan(listOf(block(0, 1500))))
    }

    @Test fun weekHourStepFitsSingleScreenAndClampsExtremes() {
        assertEquals(48f, computeHourStepDp(480f, 10), 0.01f)
        assertEquals(32f, computeHourStepDp(448f, 14), 0.01f)
        assertEquals(18f, computeHourStepDp(100f, 12), 0.01f)
        assertEquals(56f, computeHourStepDp(900f, 10), 0.01f)
    }

    @Test fun overlapsUseFirstFreeLane() {
        val a = block(420, 470)
        val b = block(420, 540)
        val c = block(470, 520)
        val d = block(540, 600)
        assertEquals(listOf(listOf(a, c, d), listOf(b)), assignLanes(listOf(b, d, c, a)))
        assertEquals(listOf(listOf(a, c, d)), assignLanes(listOf(d, a, c)))
        assertTrue(assignLanes(emptyList()).isEmpty())
    }
}
