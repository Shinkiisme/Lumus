
package io.lumus.android

import android.content.Context
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.ResolverStyle
import org.json.JSONArray
import uniffi.lumus_core.NoticeInfo
import uniffi.lumus_core.NoticeGroup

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

data class Inbox(val items: List<NoticeInfo> = emptyList(), val read: Set<NoticeInfo> = emptySet(), val pinned: Set<NoticeInfo> = emptySet(),
    val groups: Map<NoticeInfo, NoticeGroup> = emptyMap(),
) {
    fun matches(n: NoticeInfo, link: String) = groups[n]?.members?.hasLink(link) ?: (link.isNotBlank() && n.link == link)
}

internal fun List<NoticeInfo>.hasLink(link: String) = link.isNotBlank() && any { it.link == link }
internal fun inboxForSession(start: Long, current: Long, inbox: Inbox): Inbox? = inbox.takeIf { start == current }

class InboxStore(context: Context) {
    private val prefs = context.getSharedPreferences("inbox", Context.MODE_PRIVATE)

    @Synchronized
    fun clear() {
        check(prefs.edit().clear().commit())
    }

    @Synchronized
    fun pruneAccountNotices(classroomOnly: Boolean = false, siteUrl: String? = null) {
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
            val remove = if (siteUrl != null) n.link.startsWith(siteUrl.trimEnd('/') + "/") else n.fromClassroom() || (!classroomOnly && isAccountNotice(n))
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
        uniffi.lumus_core.noticePins(pinned)
    }

    @Synchronized
    fun update(action: NoticeAction? = null, selection: List<NoticeInfo> = emptyList()): Inbox {
        val read = prefs.getStringSet("read", null).orEmpty().toMutableSet()
        val deleted = prefs.getStringSet("deleted", null).orEmpty().toMutableSet()
        val pinned = prefs.getStringSet("pins", null).orEmpty().map {
            val a = JSONArray(it)
            NoticeInfo(a.getLong(0), a.getString(1), a.getString(2), a.getString(3), a.getString(4), if (a.isNull(5)) null else a.getString(5))
        }.toMutableSet()
        val groups = uniffi.lumus_core.noticeGroups(pinned.toList()).associateBy { it.head }
        val batch = selection.toSet()
        for ((head, group) in groups) {
            if (head !in batch) continue
            val keys = group.members.map(::noticeKey).toSet()
            when (action) {
                NoticeAction.Read, NoticeAction.ReadAll -> read.addAll(keys)
                NoticeAction.Unread -> read.removeAll(keys)
                NoticeAction.Pin -> pinned.add(head)
                NoticeAction.Unpin -> pinned.removeAll(group.members.toSet())
                NoticeAction.Delete -> {
                    pinned.removeAll(group.members.toSet())
                    read.removeAll(keys)
                    deleted.addAll(keys)
                }
                null -> Unit
            }
        }
        if (action != null) {
            val pins = pinned.map { JSONArray(listOf(it.at, it.kind, it.body, it.link, it.content, it.anchors)).toString() }.toSet()
            check(prefs.edit().putStringSet("read", read)
                .putStringSet("deleted", deleted).putStringSet("pins", pins).commit())
        }
        if (action in setOf(NoticeAction.Pin, NoticeAction.Unpin, NoticeAction.Delete)) {
            uniffi.lumus_core.noticePins(pinned.toList())
        }
        val pinnedHeads = groups.filterValues { g -> g.members.any { it in pinned } }.keys
        val items = groups.keys.filter { noticeKey(it) !in deleted }.sortedWith(noticeOrder(pinnedHeads))
        val readHeads = items.filterTo(mutableSetOf()) { n ->
            val g = groups.getValue(n)
            noticeKey(n) in read || (g.before.isBlank() && n.kind !in setOf("Sắp đến hạn", "Hạn nộp đã thay đổi", "Bài diễn đàn đã chỉnh sửa")
                && g.members.any { noticeKey(it) in read })
        }
        return Inbox(items, readHeads, pinnedHeads, groups)
    }
}
