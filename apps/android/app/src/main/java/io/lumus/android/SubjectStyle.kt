package io.lumus.android

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color

/** Matches the desktop planner's section suffix, including codes such as CQ2024/21. */
fun shortCourseName(name: String): String {
    val suffix = name.substringAfterLast(" - ", "")
    return if (' ' !in suffix && suffix.any { it in '0'..'9' }) name.substringBeforeLast(" - ") else name
}

fun subjectKey(name: String) = shortCourseName(name).trim().lowercase()

fun subjectPalette(names: Iterable<String>): Map<String, Int> =
    names.map(::subjectKey).filter(String::isNotEmpty).toSortedSet()
        .mapIndexed { index, key -> key to index % SUBJECT_LIGHT.size }.toMap()

/**
 * Every subject known for the current term, so one palette serves every screen: the catalogue,
 * the timetable, the exams and the assignments.
 */
fun termSubjectNames(ui: UiState): List<String> = buildList {
    ui.subjects?.let { list -> addAll(list.subjects.filter { it.term == list.current }.map { it.name }) }
    addAll(ui.todaySubjects)
    addAll(ui.lessonsAhead.flatMap { day -> day.lessons.map { it.name } })
    addAll((ui.exams?.rows.orEmpty() + ui.exams?.hidden.orEmpty()).map { it.name })
    addAll(ui.agenda?.items.orEmpty().map { it.course })
}

// Keep the tutorial timetable and the sample screens in the same colours.
internal val sampleCourses = listOf("Kỹ năng mềm", "Cơ sở dữ liệu", "Mạng máy tính", "Hệ điều hành",
    "Lập trình nâng cao", "Cấu trúc dữ liệu", "Trí tuệ nhân tạo", "Toán rời rạc")
private val samplePalette = sampleCourses.mapIndexed { i, name -> subjectKey(name) to i }.toMap()

@Composable
fun rememberPalette(ui: UiState): Map<String, Int> =
    if (ui.sample) samplePalette else remember(ui.subjects, ui.todaySubjects, ui.lessonsAhead, ui.exams, ui.agenda) { subjectPalette(termSubjectNames(ui)) }

/** The place of a course in the ten colours, the same on every screen. */
fun subjectIndex(palette: Map<String, Int>, title: String): Int {
    val key = subjectKey(title)
    return palette[key] ?: run {
        // FNV-1a over UTF-8, with unsigned 32-bit wrapping as in planner.rs.
        var hash = 2166136261u
        for (byte in key.encodeToByteArray()) hash = (hash xor byte.toUByte().toUInt()) * 16777619u
        (hash % SUBJECT_LIGHT.size.toUInt()).toInt()
    }
}

fun subjectAccent(palette: Map<String, Int>, title: String, dark: Boolean): Color =
    (if (dark) SUBJECT_DARK else SUBJECT_LIGHT)[subjectIndex(palette, title) % SUBJECT_LIGHT.size]

fun vnBaseUpper(ch: Char): Char = when (val upper = ch.uppercaseChar()) {
    in "ÀÁẢÃẠ" -> 'A'
    in "ẰẮẲẴẶ" -> 'Ă'
    in "ẦẤẨẪẬ" -> 'Â'
    in "ÈÉẺẼẸ" -> 'E'
    in "ỀẾỂỄỆ" -> 'Ê'
    in "ÌÍỈĨỊ" -> 'I'
    in "ÒÓỎÕỌ" -> 'O'
    in "ỒỐỔỖỘ" -> 'Ô'
    in "ỜỚỞỠỢ" -> 'Ơ'
    in "ÙÚỦŨỤ" -> 'U'
    in "ỪỨỬỮỰ" -> 'Ư'
    in "ỲÝỶỸỴ" -> 'Y'
    else -> upper
}

private val connectors = setOf("và", "của", "cho", "trong", "với", "về", "các", "từ", "and", "of", "for", "in", "to")
private val numerals = setOf("I", "II", "III", "IV", "V")
private val numberToken = Regex("[0-9]{1,3}|[0-9]{1,2}[a-zA-Z]")
private val courseWord = Regex("""[\p{L}\p{N}]+""")

fun abbrevCourseName(raw: String): String {
    val words = courseWord.findAll(shortCourseName(raw)).map { it.value }.toList()
    if (words.isEmpty()) return ""
    if (words.size == 1) return words.first().let { if (it.length <= 5) it else it.take(4) }
    val suffix = words.last().takeIf { it in numerals || numberToken.matches(it) }
    val main = if (suffix != null) words.dropLast(1) else words
    val filtered = main.filterNot { it.lowercase() in connectors }
    val body = buildString {
        for (word in if (filtered.size >= 2) filtered else main) {
            if ((word.length in 2..4 && word.all { it in 'A'..'Z' }) || numberToken.matches(word)) append(word)
            else append(vnBaseUpper(word.first()))
        }
    }
    return body.take(6) + suffix.orEmpty()
}

data class TimetableBlock(val startMinute: Int, val endMinute: Int, val event: CalendarItem)

fun computeHourSpan(blocks: List<TimetableBlock>): IntRange {
    val from = blocks.minOfOrNull { it.startMinute / 60 } ?: 7
    val to = blocks.maxOfOrNull { (it.endMinute + 59) / 60 } ?: 17
    return from.coerceIn(0, 7)..to.coerceIn(17, 24)
}

fun computeHourStepDp(availableHeightDp: Float, hourCount: Int): Float =
    (availableHeightDp / hourCount.coerceAtLeast(1)).coerceIn(18f, 56f)

fun assignLanes(blocks: List<TimetableBlock>): List<List<TimetableBlock>> {
    val lanes = mutableListOf<MutableList<TimetableBlock>>()
    for (block in blocks.sortedWith(compareBy({ it.startMinute }, { it.endMinute }))) {
        val free = lanes.firstOrNull { it.last().endMinute <= block.startMinute }
        if (free == null) lanes.add(mutableListOf(block)) else free.add(block)
    }
    return lanes
}

/** One block of a day column: a class or exam, or [hidden] more that the day's list holds. */
data class Slot(
    val startMinute: Int, val endMinute: Int, val event: CalendarItem?, val hidden: Int,
    val lane: Int, val lanes: Int,
)

/**
 * Lanes are shared only by blocks that actually overlap; a block with no clash takes the whole
 * column. Three or more at once show the first lane and one "+N" beside it.
 */
fun layoutDay(blocks: List<TimetableBlock>): List<Slot> {
    val out = mutableListOf<Slot>()
    val cluster = mutableListOf<TimetableBlock>()
    var end = 0
    fun flush() {
        if (cluster.isEmpty()) return
        val lanes = assignLanes(cluster)
        val shown = if (lanes.size > 2) lanes.take(1) else lanes
        val columns = if (lanes.size > 2) 2 else lanes.size
        shown.forEachIndexed { i, lane ->
            lane.forEach { out += Slot(it.startMinute, it.endMinute, it.event, 0, i, columns) }
        }
        val rest = lanes.drop(shown.size).flatten()
        if (rest.isNotEmpty()) {
            out += Slot(rest.minOf { it.startMinute }, rest.maxOf { it.endMinute }, null, rest.size, 1, columns)
        }
        cluster.clear()
    }
    for (block in blocks.sortedWith(compareBy({ it.startMinute }, { it.endMinute }))) {
        if (block.startMinute >= end) flush()
        end = if (cluster.isEmpty()) block.endMinute else maxOf(end, block.endMinute)
        cluster += block
    }
    flush()
    return out
}

/** The whole abbreviation at the largest size that fits one line, else a shorter one at the smallest. */
fun fitLabel(code: String, sizes: List<Int>, fits: (String, Int) -> Boolean): Pair<String, Int> {
    sizes.firstOrNull { fits(code, it) }?.let { return code to it }
    val smallest = sizes.last()
    val cut = (code.length - 1 downTo 2).map { code.take(it) }.firstOrNull { fits(it, smallest) }
    return (cut ?: code.take(2)) to smallest
}
