package io.lumus.android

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

fun subjectAccent(palette: Map<String, Int>, title: String, dark: Boolean): Color {
    val key = subjectKey(title)
    val colors = if (dark) SUBJECT_DARK else SUBJECT_LIGHT
    val index = palette[key] ?: run {
        // FNV-1a over UTF-8, with unsigned 32-bit wrapping as in planner.rs.
        var hash = 2166136261u
        for (byte in key.encodeToByteArray()) hash = (hash xor byte.toUByte().toUInt()) * 16777619u
        (hash % colors.size.toUInt()).toInt()
    }
    return colors[index % colors.size]
}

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
