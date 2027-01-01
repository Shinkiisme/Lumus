package io.lumus.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.lumus_core.DocInfo
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.SubjectInfo

class SubjectsTest {
    private fun info(
        id: String = "moodle:fit:1",
        site: String = "FIT (2 lớp), Classroom",
        name: String = "Cấu trúc dữ liệu",
        short: String = "CQ2627HK1_CSC10007_LT",
        code: String = "CSC10007",
        saved: UInt = 2u,
        ended: Boolean = false,
        classroomWork: UInt = 3u,
        searchText: String = "Cấu trúc dữ liệu TH Lab 01",
    ) = SubjectInfo(
        id = id,
        site = site,
        name = name,
        short = short,
        listCode = code,
        term = "26-27/1",
        saved = saved,
        ended = ended,
        classroomWork = classroomWork,
        sourceCount = 3u,
        searchText = searchText,
        newItems = 0u,
        pages = emptyList(),
    )

    @Test fun cardSubtitleShowsCodeSourcesEndedSavedAndWork() {
        assertEquals(
            "CSC10007, FIT (2 lớp), Classroom, Đã kết thúc, 2 tệp đã tải, 3 bài",
            subjectCardSubtitle(info(ended = true)),
        )
        assertEquals(
            "Classroom, 1 bài",
            subjectCardSubtitle(info(site = "Classroom", code = "", saved = 0u, classroomWork = 1u)),
        )
    }

    @Test fun docSubtitleIncludesSourceTagAndTransferState() {
        val doc = DocInfo(0u, "Tuần 1", "Slide.pdf", "1,2 MB", null, true, "FIT TH", "")
        assertEquals("1,2 MB, FIT TH", docRowSubtitle(doc, busy = false))
        assertEquals("1,2 MB, FIT TH, Đang tải…", docRowSubtitle(doc, busy = true))
        assertEquals("1,2 MB, FIT TH, Đã tải", docRowSubtitle(doc.copy(path = "/tmp/doc.pdf"), busy = false))
        assertEquals("Đã cập nhật, 1,2 MB, FIT TH", docRowSubtitle(doc.copy(mark = "Đã cập nhật"), busy = false))
    }

    @Test fun cardTagJoinsWorkAndNewItems() {
        assertEquals("2 bài, 3 mục mới", cardTag(false, 2, 3u))
        assertEquals("Thi", cardTag(true, 2, 0u))
        assertEquals("", cardTag(false, null, 0u))
    }

    @Test fun aCardTakesTheSoonestComingExamOfItsSubject() {
        fun exam(name: String, at: Long?) =
            ExamRow("$name$at", name, "", at, "", "", false, false, false, false, emptyList(), "", null)
        val rows = listOf(exam("Quang học", 50), exam("Quang học", 200), exam("Quang học", 900), exam("Hoá học", null))
        assertEquals(mapOf(subjectKey("Quang học") to 200L), nextExams(rows, 100))
    }

    @Test fun queryMatchesMergedNamesCodesAndClassroomWork() {
        val s = info()
        assertTrue(subjectMatchesQuery(s, ""))
        assertTrue(subjectMatchesQuery(s, searchKey("Cấu trúc")))
        assertTrue(subjectMatchesQuery(s, searchKey("CSC10007")))
        assertTrue(subjectMatchesQuery(s, searchKey("Lab 01")))
        assertFalse(subjectMatchesQuery(s, searchKey("Giải tích")))
    }
}
