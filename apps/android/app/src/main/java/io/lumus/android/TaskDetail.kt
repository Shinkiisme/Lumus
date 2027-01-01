package io.lumus.android

import androidx.compose.ui.platform.LocalConfiguration
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus

/** "21:00 hôm nay, còn 8 giờ": when it is due, then where it stands. */
internal fun dueLine(d: Deadline, now: Long): Pair<String, String> {
    val today = dayOf(now)
    val `when` = (if (d.quiz) "Đóng bài " else "") + "${clockText(d.due)} ${dayWords(dayOf(d.due), today)}"
    val stands = when {
        d.status == DeadlineStatus.SUBMITTED -> if (d.site == PERSONAL) "đã xong" else "đã nộp"
        d.due <= now -> "đã quá hạn"
        else -> taskMarker(d.due, now).text.replaceFirstChar(Char::lowercaseChar)
    }
    return `when` to stands
}

/** One assignment: its course block, what it asks, its files, and the way to hand it in at the bottom. */
@Composable
fun DetailScreen(d: Deadline, ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    val now = now()
    val palette = rememberPalette(ui)
    val sampleLab = ui.sample && d.title.startsWith("Lab 05")
    val course = d.course.takeIf { it.isNotBlank() }?.let { subjectIndex(palette, it) }
    Column(modifier) {
        Row(Modifier.page().padding(horizontal = 12.dp).heightIn(min = 46.dp), verticalAlignment = Alignment.CenterVertically) {
            HeaderAction("left", "Quay lại", size = 24.dp) { model.goBack() }
            Spacer(Modifier.weight(1f).height(46.dp).domGap())
            HeaderAction("assistant", "Hỏi Lumus về bài này") { model.go(Screen.Assistant(ask = true, about = aboutOf(d))) }
            HeaderAction("clock", "Cài đặt nhắc hạn") { model.go(Screen.Alerts) }
        }
        // On a low screen the buttons scroll with the text instead of holding half of it.
        val low = LocalConfiguration.current.screenHeightDp < 480
        @Composable fun actions(inset: Modifier) {
            val submit = canSubmit(d.site, d.quiz)
            val link = hasDirectLink(d.page) || sampleLab
            val mine = d.site != PERSONAL
            if (submit || link || mine) Column(
                inset.padding(top = 8.dp, bottom = 4.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                if (submit) Pill(
                    "Nộp bài",
                    { if (model.sampling) model.notify("Đang xem dữ liệu mẫu, không nộp bài thật.") else model.openSubmit(d) },
                    Modifier.fillMaxWidth(), primary = true,
                )
                if (link) Pill(
                    if (d.site == CLASSROOM) "Mở trên Classroom" else "Mở trên Courses",
                    { if (sampleLab) model.notify("Đây là bài mẫu.") else openLink(context, d.page) }, Modifier.fillMaxWidth(), primary = !submit,
                )
                if (mine) LButton(
                    if (d.real == null) "Đặt mốc của bạn" else "Sửa mốc của bạn",
                    { model.openEdit(d.completionKey()) }, Modifier.fillMaxWidth(), kind = Kind.Muted,
                )
            }
        }
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).page().padding(horizontal = Edge).padding(top = 14.dp, bottom = 16.dp)) {
            CourseBlock(course, BlockKind.Normal, 22.dp, Hatch(0.55f, 0.7f), Modifier.fillMaxWidth()) {
                Column(Modifier.heightIn(min = 206.dp).padding(start = 22.dp, end = 22.dp, top = 20.dp, bottom = 18.dp), verticalArrangement = Arrangement.SpaceBetween) {
                    Column {
                        if (d.course.isNotBlank()) Text(d.course, Modifier.alpha(0.86f), style = lumusStyle(15.5f, 1.45f, -0.01f))
                        Text(
                            wide(d.title, -0.03f, 0.09f), Modifier.padding(top = 4.dp).widthIn(max = 290.dp).semantics { heading() },
                            style = MaterialTheme.typography.headlineSmall, maxLines = 4, overflow = TextOverflow.Ellipsis,
                        )
                    }
                    Column {
                        val (due, stands) = dueLine(d, now)
                        Text(
                            buildAnnotatedString {
                                withStyle(SpanStyle(fontWeight = FontWeight.SemiBold)) {
                                    if (d.real != null) append("Mốc của bạn: ")
                                    append(due)
                                }
                                append(", $stands")
                            },
                            Modifier.padding(top = 16.dp), style = lumusStyle(17f, 1.45f, -0.018f),
                        )
                        // Inside the block: under the buttons the real deadline was easy to miss.
                        d.real?.let { Text("Hạn thật: ${clockText(it)} ${shortDate(dayOf(it))}", style = lumusStyle(15.5f, 1.45f, -0.01f)) }
                    }
                }
            }
            val notes = listOfNotNull(
                statusLine(d, LocalClassroom.current).takeIf { d.status != DeadlineStatus.OPEN || d.site == CLASSROOM || d.quiz },
                nightNote(d.due),
            )
            for (note in notes) Text(note, Modifier.padding(top = 10.dp), style = MaterialTheme.typography.bodyMedium, color = lumus.ink2)
            val description = remember(d, sampleLab) {
                detailDescription(d).ifBlank {
                    if (sampleLab) "Cài đặt các thao tác thêm, xoá, tìm kiếm trên cây nhị phân. Nộp một tệp nén gồm mã nguồn và báo cáo." else ""
                }
            }
            if (description.isNotBlank()) {
                Spacer(Modifier.height(24.dp))
                ArticleText(description, d.anchors, lumusStyle(16.5f, 1.65f, -0.006f))
            }
            if (!ui.sample && canSubmit(d.site, d.quiz)) Column(Modifier.padding(top = 16.dp)) { Requirements(d, ui.sample) }
            if (sampleLab && d.links.isEmpty()) {
                Spacer(Modifier.height(20.dp))
                FileRow("Lab05-de-bai.pdf", "152 KB") { model.notify("Đây là tệp mẫu.") }
            }
            if (d.links.isNotEmpty()) Column(Modifier.padding(top = 20.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for (link in d.links) FileRow(link.name, Uri.parse(link.url).host) { openLink(context, link.url) }
            }
            if (low) actions(Modifier)
        }
        if (!low) actions(Modifier.page().padding(horizontal = Edge))
    }
}

/** Text with its links live, selectable. */
@Composable
internal fun ArticleText(content: String, anchors: String?, style: androidx.compose.ui.text.TextStyle = MaterialTheme.typography.bodyLarge, mark: String? = null) {
    val context = LocalContext.current
    val color = MaterialTheme.colorScheme.primary
    val parts = remember(content, anchors) { uniffi.lumus_core.articleParts(content, anchors) }
    val light = threads.lit.copy(alpha = if (lumus.dark) .28f else .5f)
    val text = remember(parts, color, context, mark, light) {
        val styles = TextLinkStyles(style = SpanStyle(color = color, textDecoration = TextDecoration.Underline))
        buildAnnotatedString {
            for (part in parts) {
                val url = part.url
                if (url == null) append(part.text)
                else withLink(LinkAnnotation.Url(url, styles) { openLink(context, url) }) {
                    append(part.text)
                }
            }
            val at = mark?.let { parts.joinToString("") { part -> part.text }.indexOf(it) } ?: -1
            if (at >= 0) addStyle(SpanStyle(background = light), at, at + mark!!.length)
        }
    }
    SelectionContainer { Text(text, style = style) }
}

/** A file or link of the task, on the soft ground. */
@Composable
private fun FileRow(name: String, note: String?, open: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(lumus.soft).clickable(onClick = open)
            .heightIn(min = 52.dp).padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(11.dp),
    ) {
        Icon(icon("file"), null, Modifier.size(20.dp), tint = lumus.blue)
        Text(name, Modifier.weight(1f), style = lumusStyle(16f, 1.45f, -0.014f, FontWeight.Medium), maxLines = 2, overflow = TextOverflow.Ellipsis)
        if (!note.isNullOrEmpty()) Text(note, style = lumusStyle(14f, 1.45f, -0.006f), color = lumus.ink2, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
