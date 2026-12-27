
package io.lumus.android

import android.content.Context
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.ResolverStyle
import org.json.JSONArray
import uniffi.lumus_core.NoticeInfo

private val publicationDate = DateTimeFormatter.ofPattern("dd/MM/uuuu").withResolverStyle(ResolverStyle.STRICT)

internal fun NoticeInfo.schoolDate(): LocalDate? {
    if (kind != "Tin trường") return null
    return runCatching { LocalDate.parse(body.substringAfterLast(" · ").substringAfterLast(", "), publicationDate) }.getOrNull()
}

internal fun noticeOrder(pinned: Set<NoticeInfo>) =
    compareByDescending<NoticeInfo> { it in pinned }
        .thenByDescending { it.schoolDate() ?: dayOf(it.at) }
        .thenByDescending { it.at }

// notices() converts the original source separator into a comma before UniFFI.
internal fun NoticeInfo.fromClassroom() = link.startsWith("https://classroom.google.com/") &&
    (body.startsWith("Classroom, ") || body.startsWith("Classroom · "))

fun noticeKey(n: NoticeInfo): String {
    val data = listOf(n.at.toString(), n.kind, n.link, n.body, n.content)
        .joinToString("") { "${it.length}:$it" }
    return java.security.MessageDigest.getInstance("SHA-256")
        .digest(data.toByteArray()).let { java.util.Base64.getEncoder().encodeToString(it) }
}



enum class NoticeAction { Read, Unread, ReadAll, Pin, Unpin, Delete }

data class Inbox(val items: List<NoticeInfo> = emptyList(), val read: Set<NoticeInfo> = emptySet(), val pinned: Set<NoticeInfo> = emptySet())

class InboxStore(context: Context) {
    private val prefs = context.getSharedPreferences("inbox", Context.MODE_PRIVATE)

    @Synchronized
    fun clear() {
        check(prefs.edit().clear().commit())
    }

    @Synchronized
    fun pruneAccountNotices(classroomOnly: Boolean = false) {
        fun isAccountNotice(n: NoticeInfo): Boolean = n.kind.contains("thi") ||
            listOf(
                "https://courses.fit.hcmus.edu.vn/",
                "https://courses.hcmus.edu.vn/",
                "https://courses.ctda.hcmus.edu.vn/",
            ).any { n.link.startsWith(it) } ||
            listOf("FIT", "HCMUS", "CTĐA").any { site ->
                n.body.lines().getOrNull(1)?.let { line ->
                    line.startsWith("$site, ") || line.startsWith("$site · ")
                } == true
            }
        val read = prefs.getStringSet("read", null).orEmpty().toMutableSet()
        val deleted = prefs.getStringSet("deleted", null).orEmpty().toMutableSet()
        val pinned = prefs.getStringSet("pins", null).orEmpty().map {
            val a = JSONArray(it)
            NoticeInfo(a.getLong(0), a.getString(1), a.getString(2), a.getString(3), a.getString(4), if (a.isNull(5)) null else a.getString(5))
        }.filter { n ->
            val remove = n.fromClassroom() || (!classroomOnly && isAccountNotice(n))
            if (remove) {
                val key = noticeKey(n)
                read.remove(key)
                deleted.remove(key)
            }
            !remove
        }
        val pins = pinned.map { JSONArray(listOf(it.at, it.kind, it.body, it.link, it.content, it.anchors)).toString() }.toSet()
        check(
            prefs.edit()
                .putStringSet("read", read)
                .putStringSet("deleted", deleted)
                .putStringSet("pins", pins)
                .commit(),
        )
    }

    @Synchronized
    fun update(action: NoticeAction? = null, selection: List<NoticeInfo> = emptyList()): Inbox {
        val read = prefs.getStringSet("read", null).orEmpty().toMutableSet()
        val deleted = prefs.getStringSet("deleted", null).orEmpty().toMutableSet()
        val pinned = prefs.getStringSet("pins", null).orEmpty().map {
            val a = JSONArray(it)
            NoticeInfo(a.getLong(0), a.getString(1), a.getString(2), a.getString(3), a.getString(4), if (a.isNull(5)) null else a.getString(5))
        }.toMutableSet()
        val recent = uniffi.lumus_core.notices()
        for (n in selection) {
            val key = noticeKey(n)
            when (action) {
                NoticeAction.Read, NoticeAction.ReadAll -> read.add(key)
                NoticeAction.Unread -> read.remove(key)
                NoticeAction.Pin -> pinned.add(n)
                NoticeAction.Unpin -> pinned.remove(n)
                NoticeAction.Delete -> {
                    pinned.remove(n)
                    read.remove(key)
                    deleted.add(key)
                }
                null -> Unit
            }
        }
        val keys = (recent + pinned).associateWith(::noticeKey)
        if (action != null) {
            val pins = pinned.map { JSONArray(listOf(it.at, it.kind, it.body, it.link, it.content, it.anchors)).toString() }.toSet()
            check(prefs.edit().putStringSet("read", read)
                .putStringSet("deleted", deleted).putStringSet("pins", pins).commit())
        }
        val items = keys.keys.filter { keys[it] !in deleted }
            .sortedWith(noticeOrder(pinned))
        return Inbox(items, items.filterTo(mutableSetOf()) { keys[it] in read }, pinned)
    }
}
