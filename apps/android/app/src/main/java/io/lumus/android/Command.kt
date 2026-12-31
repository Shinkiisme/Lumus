package io.lumus.android

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import uniffi.lumus_core.CommandCard
import uniffi.lumus_core.CommandPlace
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.Deadlines
import uniffi.lumus_core.EditKind
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.LessonDay
import uniffi.lumus_core.LessonInfo

internal const val SAMPLE_NOTE = "Đang xem dữ liệu mẫu, thao tác này không có tác dụng."
internal const val DISMISSED = "Thôi, mình không đổi gì."
internal const val SKIPPED = "Mình bỏ qua việc này."

private val commandStart = Regex("""^(lumus |oi |hay |giup (minh|toi) )*(doi|chuyen|nghi|nhac|them|huy|xoa|bo|danh dau|hoan tac|mo|bat|tat|nop)\b""")

/** Only for the sample screens, where the core must not be asked: it reads and writes the real files. */
internal fun looksLikeCommand(sentence: String) = commandStart.containsMatchIn(searchKey(sentence))

internal fun placeName(place: CommandPlace) = when (place) {
    CommandPlace.TODAY -> "Hôm nay"
    CommandPlace.CALENDAR -> "Lịch"
    CommandPlace.DEADLINES -> "Deadline"
    CommandPlace.EXAMS -> "Lịch thi"
    CommandPlace.NEWS -> "Tin trường"
    CommandPlace.COURSES -> "Môn học"
    CommandPlace.SETTINGS -> "Cài đặt"
}

/** The times of [fresh] on the rows already shown, which may carry statuses the cache does not. */
internal fun Deadlines.retimed(fresh: Deadlines?): Deadlines {
    val times = fresh?.items.orEmpty().associateBy { it.completionKey() }
    return copy(items = items.map { d -> times[d.completionKey()]?.let { d.copy(due = it.due, real = it.real) } ?: d }
        .sortedBy { it.due })
}

/** One thing of the calendar, named as in the core. */
data class About(val id: String, val name: String, val examples: List<String>)

internal fun aboutOf(l: LessonInfo) = About(l.id, "buổi ${shortCourseName(l.name)}, ${day(dayOf(l.start))}",
    listOf("Cho buổi này nghỉ", "Dời buổi này sang thứ sáu"))

internal fun aboutOf(e: ExamRow) = About("x:${e.key}", listOfNotNull("ca thi ${shortCourseName(e.name)}", e.at?.let { day(dayOf(it)) }).joinToString(", "),
    listOf("Nhắc mình trước ca thi này 2 giờ"))

internal fun aboutOf(d: Deadline) = About(d.completionKey(), d.title,
    listOf("Nhắc mình trước bài này 3 giờ", "Đánh dấu xong bài này"))

/** The same thing where it stands now, after a card moved it. */
internal fun About.current(ui: UiState): About =
    ui.lessonsAhead.firstNotNullOfOrNull { day -> day.lessons.find { it.id == id } }?.let(::aboutOf)
        ?: ui.exams?.rows?.find { "x:${it.key}" == id }?.let(::aboutOf) ?: this

/** Two requests made from the student's own calendar, for the empty chat. */
internal fun commandExamples(days: List<LessonDay>, deadlines: List<Deadline>, done: Set<String>, now: Long): List<String> = listOfNotNull(
    days.flatMap { it.lessons }.filter { !it.off && it.end > now }.minByOrNull { it.start }
        ?.let { "Dời ${shortCourseName(it.name)} sang thứ sáu" },
    deadlines.filter { it.due > now && it.status != DeadlineStatus.SUBMITTED && it.completionKey() !in done }
        .minByOrNull { it.due }?.let { "Nhắc mình trước ${it.title} 3 giờ" },
)

/** The card as TalkBack reads it: what, about, from, to. */
internal fun spokenCard(card: CommandCard): String = buildList {
    add("${card.title} ${card.about}".trim())
    for (change in card.changes) {
        add(if (change.from.isEmpty()) "${change.label} ${change.to}" else "${change.label} từ ${change.from} sang ${change.to}")
    }
}.joinToString(", ")

/** The course whose colour the card wears, or null for the neutral block. */
internal fun cardCourse(card: CommandCard, palette: Map<String, Int>): Int? {
    val course = when (card.form?.kind) {
        EditKind.LESSON, EditKind.EXAM -> card.form?.name
        EditKind.DEADLINE, EditKind.TASK -> card.form?.about
        null -> card.about.takeIf { subjectKey(it) in palette }
    }
    return course?.takeIf { it.isNotBlank() }?.let { subjectIndex(palette, it) }
}

/** The course's own block: what is done, to what, then old and new in two columns. */
@Composable
internal fun CommandBlock(card: CommandCard, palette: Map<String, Int>) {
    CourseBlock(
        cardCourse(card, palette), BlockKind.Normal, 20.dp, Hatch(0.5f, 0.82f),
        Modifier.fillMaxWidth().clearAndSetSemantics { contentDescription = spokenCard(card) },
    ) {
        Column(Modifier.fillMaxWidth().animateContentSize(tween(motionDuration(Motion.MediumMs, LocalReducedMotion.current))).padding(horizontal = 18.dp, vertical = 16.dp)) {
            val soft = LocalContentColor.current.copy(alpha = .86f)
            Text(card.title, color = soft, style = MaterialTheme.typography.bodyMedium)
            if (card.about.isNotBlank()) Text(card.about, style = MaterialTheme.typography.titleLarge)
            if (card.changes.isNotEmpty()) {
                Spacer(Modifier.height(20.dp))
                Changes(card)
            }
        }
    }
}

@Composable
private fun Changes(card: CommandCard) {
    val old = MaterialTheme.typography.bodyLarge
    val new = old.copy(fontWeight = FontWeight.SemiBold)
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    fun widest(texts: List<String>, style: TextStyle) =
        with(density) { (texts.maxOfOrNull { measurer.measure(it, style).size.width } ?: 0).toDp() + 1.dp }
    val left = widest(card.changes.map { it.from.ifEmpty { it.label } }, old)
    val right = widest(card.changes.map { it.to }, new)
    BoxWithConstraints {
        // Side by side only while both columns fit; otherwise the new value goes under the old one.
        val beside = left + right + 34.dp <= maxWidth
        Column(verticalArrangement = Arrangement.spacedBy(if (beside) 6.dp else 10.dp)) {
            for (change in card.changes) {
                val before = @Composable {
                    Text(change.from.ifEmpty { change.label }, if (beside) Modifier.width(left) else Modifier,
                        style = old, color = LocalContentColor.current.copy(alpha = .78f))
                }
                val arrow = @Composable {
                    Box(Modifier.width(34.dp).height(with(density) { old.lineHeight.toDp() }), contentAlignment = Alignment.Center) {
                        if (change.from.isNotEmpty()) Icon(icon("right"), null, Modifier.size(16.dp).alpha(.6f))
                    }
                }
                if (beside) Row {
                    before()
                    arrow()
                    NewValue(change.to, new, Modifier.weight(1f))
                } else Column {
                    before()
                    Row {
                        if (change.from.isNotEmpty()) arrow() // only a label above: nothing to point from
                        NewValue(change.to, new, Modifier.weight(1f))
                    }
                }
            }
        }
    }
}

@Composable
private fun NewValue(text: String, style: TextStyle, modifier: Modifier) {
    val reduced = LocalReducedMotion.current
    AnimatedContent(
        text, modifier,
        transitionSpec = {
            fadeIn(tween(motionDuration(Motion.MediumMs, reduced))) togetherWith fadeOut(tween(motionDuration(Motion.FastMs, reduced)))
        },
        label = "newValue",
    ) { Text(it, style = style) }
}

/** The card with its warning and buttons. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun CommandCardView(card: CommandCard, palette: Map<String, Int>, chat: LumusChat, model: LumusModel) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        CommandBlock(card, palette)
        if (card.warning.isNotEmpty()) WarningLine(card.warning, Modifier.padding(start = 4.dp))
        if (card.question.isNotEmpty()) {
            Text(card.question, style = MaterialTheme.typography.bodyLarge)
            Choices(card, chat, model)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            val agree = card.ready && card.question.isEmpty()
            if (agree) Pill("Đồng ý", { model.agreeCard(chat) }, Modifier.weight(1f), primary = true, height = 48.dp)
            if (card.form != null) Pill("Sửa", { model.editCard(chat) }, height = 48.dp)
            Pill("Thôi", { model.dismissCard(chat) }, height = 48.dp, bare = lumus.ink2)
        }
        if (card.question.isEmpty() && card.choices.isNotEmpty()) {
            Muted("Hay là")
            Choices(card, chat, model)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Choices(card: CommandCard, chat: LumusChat, model: LumusModel) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        card.choices.forEachIndexed { i, choice -> Pill(choice, { model.pickCard(chat, i) }, height = 44.dp) }
    }
}
