package io.lumus.android

import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.Deadlines
import uniffi.lumus_core.NoticeInfo

class ClassroomTest {
    @Test fun onlyCoursesAssignmentsCanSubmit() {
        assertFalse(canSubmit("classroom", false))
        assertFalse(canSubmit(PERSONAL, false))
        assertFalse(canSubmit("fit", true))
        assertTrue(canSubmit("fit", false))
        val item = Deadline("classroom", 1uL, false, false, "Lab", "Math", 100, DeadlineStatus.PENDING, "", "", emptyList(), null)
        assertTrue(unchecked(listOf(item), 0).isEmpty())
        val stale = Deadlines(0, listOf(item, item.copy(site = "fit")), emptyList(), false)
        assertEquals(listOf("fit"), stale.withClassroom(null).items.map { it.site })
        assertEquals(listOf("classroom"), stale.onlyClassroom().items.map { it.site })
        assertEquals(1, stale.withClassroom(stale).items.count { it.site == CLASSROOM })
    }

    @Test fun bothGoogleScopeNamesAreAcceptedButOnePermissionAloneIsNotEnough() {
        val prefix = "https://www.googleapis.com/auth/classroom."
        val classes = prefix + "courses.readonly"
        val coursework = prefix + "coursework.me.readonly"
        assertFalse(hasClassroomScopes(listOf(classes)))
        assertFalse(hasClassroomScopes(listOf(coursework)))
        assertTrue(hasClassroomScopes(listOf(classes, coursework)))
        assertTrue(hasClassroomScopes(listOf(classes, prefix + "student-submissions.me.readonly")))
    }

    @Test fun aDeclinedOptionalPermissionNeverStopsTheSilentSync() {
        val prefix = "https://www.googleapis.com/auth/classroom."
        val old = listOf(prefix + "courses.readonly", prefix + "coursework.me.readonly")
        // What the student granted beyond the two required ones decides which request gives a token.
        fun attempts(vararg granted: String): Pair<String?, Int> {
            var asked = 0
            val token = silentClassroomToken { optional ->
                asked++
                if (optional.all { it.removePrefix(prefix) in granted }) "token" to old + optional
                else null to emptyList()
            }
            return token to asked
        }
        assertEquals("token" to 1, attempts("courseworkmaterials.readonly", "announcements.readonly"))
        assertEquals("token" to 2, attempts("courseworkmaterials.readonly"))
        assertEquals("token" to 3, attempts("announcements.readonly"))
        assertEquals("token" to 4, attempts())
        assertEquals("", silentClassroomToken { null to emptyList() })
        var asked = 0
        assertNull(silentClassroomToken { asked++; null })
        assertEquals(1, asked)
        assertFalse(parseClassroom("""{"email":"","at":0,"error":"","classes":[]}""").missing)
        assertTrue(parseClassroom("""{"email":"","at":0,"error":"","classes":[],"missing":true}""").missing)
    }

    @Test fun noDateStillAppearsInItsClassAndKeepsLongIdsExact() {
        val work = (1..4).joinToString { """{"id":9007199254740992$it,"title":"Lab $it","status":"Đã trả bài","link":"","due":null}""" }
        val data = parseClassroom("""{"email":"test@example.org","at":123,"error":"","classes":[
            {"id":"c1","name":"Math","group":"Chưa xác định","reason":"Thiếu dữ liệu","mode":"auto","follow":true,"work":[$work]}
        ]}""")
        assertEquals(4, data.classes.single().work.size)
        assertTrue(data.classes.single().work.all { it.due == null })
        assertEquals("Đã trả bài", data.status[90071992547409921uL])
    }

    @Test fun onlyClassroomNoticesAreRemovedEvenWhenOtherNoticesLinkThere() {
        val notice = NoticeInfo(10, "Bài tập mới", "Classroom, Lab", "https://classroom.google.com/c/1", "")
        assertTrue(notice.fromClassroom())
        assertTrue(notice.copy(body = "Classroom · Lab").fromClassroom())
        assertFalse(notice.copy(body = "Tin trường").fromClassroom())
        assertFalse(notice.copy(link = "https://example.org").fromClassroom())
    }

    @Test fun workerOnlyRequestsWhenDueAndNeverPrompts() {
        assertFalse(shouldLaunchConsent(false, true))
        assertFalse(shouldLaunchConsent(true, false))
        assertTrue(shouldLaunchConsent(true, true))
        assertFalse(classroomDue(100, 999, 15))
        assertTrue(classroomDue(100, 1000, 15))
        assertTrue(classroomDue(1000, 100, 15))
    }

    @Test fun directLinksAndClassroomAgendaMergingRespectCoursesState() {
        assertFalse(hasDirectLink(""))
        assertFalse(hasDirectLink("https://classroom.google.com/"))
        assertTrue(hasDirectLink("https://classroom.google.com/c/9/a/1"))
        assertTrue(hasDirectLink("https://courses.fit.hcmus.edu.vn/mod/assign/view.php?id=1"))

        val coursesItem = Deadline("fit", 1uL, false, false, "HW", "OS", 100, DeadlineStatus.OPEN, "", "", emptyList(), null)
        val oldClass = Deadline("classroom", 2uL, false, false, "Old", "Math", 200, DeadlineStatus.OPEN, "", "", emptyList(), null)
        val newClass = oldClass.copy(id = 3uL, title = "New")
        val current = Deadlines(10, listOf(coursesItem, oldClass), emptyList(), false)
        val cached = Deadlines(20, listOf(coursesItem, newClass), emptyList(), false)

        val coldStart = mergeClassroomAgenda(current, cached, hasCourses = null, connected = true)!!
        assertEquals(listOf("fit", "classroom"), coldStart.items.map { it.site })
        assertEquals(listOf(1uL, 3uL), coldStart.items.map { it.id })

        val onlyClassroom = mergeClassroomAgenda(current, cached, hasCourses = false, connected = true)!!
        assertEquals(listOf("classroom"), onlyClassroom.items.map { it.site })
        assertEquals(listOf(3uL), onlyClassroom.items.map { it.id })

        assertNull(mergeClassroomAgenda(current, cached, hasCourses = false, connected = false))

        val coursesOnly = mergeClassroomAgenda(current, null, hasCourses = true, connected = false)!!
        assertEquals(listOf("fit"), coursesOnly.items.map { it.site })
    }
}
