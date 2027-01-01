package io.lumus.android

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.temporal.ChronoUnit
import kotlin.math.abs
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import uniffi.lumus_core.NewsPost
import uniffi.lumus_core.PersonalTask

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NewsTab(ui: UiState, modifier: Modifier, model: LumusModel, search: @Composable () -> Unit, field: @Composable () -> Unit) {
    val book = ui.news
    val posts = remember(book, ui.newsFilter, ui.newsTopic) {
        when (ui.newsFilter) {
            NewsFilter.SAVED -> book?.saved.orEmpty()
            NewsFilter.ALL -> book?.posts.orEmpty()
            NewsFilter.FOR_YOU -> book?.posts.orEmpty().filter { it.hidden == null }
        }.filter { ui.newsTopic == null || it.topic == ui.newsTopic }
    }
    val today = dayOf(now())
    val plain = ui.newsFilter != NewsFilter.SAVED && ui.newsQuery.isBlank()
    val soon = remember(posts, ui.personal, today, plain, ui.newsTopic) { if (plain) soonPosts(posts, ui.personal, today, ui.newsTopic != null) else emptyList() }
    val groups = remember(posts, soon, plain) {
        if (plain) posts.filterNot { it in soon }.groupBy { it.group }.toList() else listOf("" to posts)
    }
    val side = Modifier.padding(horizontal = Edge)
    val listState = rememberLazyListState()
    LaunchedEffect(
        listState,
        ui.newsFilter,
        ui.newsQuery,
        ui.newsTopic,
        book?.pages,
        book?.end,
        book?.error,
        ui.newsLoading,
        ui.newsLoadingMore,
        posts.size,
    ) {
        if (ui.newsFilter != NewsFilter.SAVED &&
            ui.newsQuery.isBlank() &&
            book != null &&
            book.pages > 0u &&
            !book.end &&
            book.error == null &&
            !ui.newsLoading &&
            !ui.newsLoadingMore &&
            (posts.size >= 4 || book.pages < 5u)
        ) {
            // A post from the last three weeks may still have a deadline ahead, so it is fetched at once.
            val oldest = book.posts.minOfOrNull { it.day }?.let(::dayOf)
            if (oldest != null && oldest > today.minusDays(21) && book.pages < 5u) {
                model.moreNews()
                return@LaunchedEffect
            }
            snapshotFlow {
                val info = listState.layoutInfo
                val last = info.visibleItemsInfo.lastOrNull()?.index ?: 0
                info.totalItemsCount > 0 && last >= info.totalItemsCount - 5
            }.distinctUntilChanged().filter { it }.collect { model.moreNews() }
        }
    }
    Refreshable(isRefreshing = ui.newsLoading && book != null, onRefresh = { model.loadNews(true) }, modifier = modifier) {
        FadingList(Modifier.fillMaxSize().page(), state = listState, contentPadding = PaddingValues(bottom = AskRoom)) {
            item(key = "search") {
                var topicsOpen by remember { mutableStateOf(false) }
                Column(Modifier.padding(bottom = 6.dp)) {
                    ScreenHeader(Tab.NEWS.label) {
                        search()
                        HeaderAction("filter", "Lọc", dot = ui.newsFilter != NewsFilter.FOR_YOU) { topicsOpen = true }
                    }
                    field()
                    TopicStrip(book?.topics.orEmpty(), ui.newsTopic, Modifier.padding(horizontal = Edge - 14.dp).padding(top = 2.dp), model::topicNews)
                    ui.newsTopic?.let { topic ->
                        Row(side.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            Text(topic.replace(" & ", " và "), Modifier.weight(1f).semantics { heading() }, style = lumusStyle(20f, 1.3f, -.02f, FontWeight.SemiBold))
                            LButton("Xem tất cả", { model.topicNews(null) }, kind = Kind.Quiet)
                        }
                    }
                    if (ui.newsFilter != NewsFilter.FOR_YOU)
                        FilterChips(listOf(ui.newsFilter.label)) { model.filterNews(NewsFilter.FOR_YOU) }
                }
                if (topicsOpen) ChoiceSheet("Hiện tin", { topicsOpen = false }) {
                    items(NewsFilter.entries, key = { it.name }) { filter ->
                        ChoiceRow(filter.label, filter == ui.newsFilter) { model.filterNews(filter); topicsOpen = false }
                    }
                }
            }
            book?.error?.let {
                item(key = "error") {
                    Box(side) {
                        Banner(it, "Thử lại", error = true) {
                            if (book.pages == 0u) model.loadNews(true) else model.moreNews()
                        }
                    }
                }
            }
            book?.notice?.let { item(key = "notice") { Box(side) { Banner(it) } } }
            if (book == null) {
                item(key = "loading") {
                    Column {
                        if (ui.newsLoading) WorkBar(side.fillMaxWidth().padding(top = 8.dp))
                        Note(if (ui.newsLoading) "Đang tải tin trường…" else "Kéo xuống để tải tin trường.")
                    }
                }
            } else if (posts.isEmpty() && !ui.newsLoading && book.error == null) {
                item(key = "empty") {
                    Empty(if (ui.newsFilter == NewsFilter.SAVED && ui.newsQuery.isBlank() && ui.newsTopic == null) "Chưa có tin đã lưu." else "Không tìm thấy tin phù hợp.")
                }
            }
            fun group(name: String, rows: List<NewsPost>) {
                if (name.isNotEmpty() && rows.isNotEmpty()) item(key = "g-$name") {
                    Text(name, side.padding(top = 14.dp, bottom = 2.dp).animateItem().semantics { heading() },
                        color = lumus.ink2, style = lumusStyle(14.5f, 1.4f, -.008f, FontWeight.SemiBold))
                }
                items(rows, key = { "p-" + it.link }) { post ->
                    Column(Modifier.animateItem()) { NewsRow(post, ui, model, rows === soon) }
                }
            }
            group("Sắp hết hạn", soon)
            for ((name, rows) in groups) group(name, rows)
            if (ui.newsFilter != NewsFilter.SAVED && book != null) {
                if (ui.newsLoadingMore) {
                    item(key = "more-loading") {
                        Row(
                            Modifier.fillMaxWidth().padding(top = 12.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            WorkBar(Modifier.width(38.dp))
                            Text(
                                "Đang tải thêm tin cũ…",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                } else if (book.end && posts.isNotEmpty()) {
                    item(key = "end") {
                        Text(
                            "Đã hiển thị hết tin",
                            Modifier.fillMaxWidth().padding(top = 12.dp),
                            textAlign = TextAlign.Center,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } else if (!book.end && book.error == null && posts.size < 4 && book.pages >= 5u && ui.newsQuery.isBlank()) {
                    item(key = "more") {
                        LButton("Tải thêm tin cũ", { model.moreNews() }, side.padding(top = 12.dp).fillMaxWidth(), Kind.Tint)
                    }
                }
            }
        }
    }
}

/** A post's deadline is known only once the student has set a reminder for it. */
internal fun knownDue(link: String, personal: List<PersonalTask>): Long? =
    personal.filter { !it.done && it.source == link }.mapNotNull { parseDue(it.due) }.minOrNull()

internal fun UiState.currentPost(post: NewsPost) =
    news?.posts?.firstOrNull { it.link == post.link } ?: news?.saved?.firstOrNull { it.link == post.link } ?: post

// The search index loses accents and punctuation. Read the original notice or the
// dated excerpts in the local cache. The source link always opens the whole post.
private fun NewsPost.articleText(ui: UiState, hints: List<uniffi.lumus_core.DeadlineHint>): String = when {
    ui.captureAt != null && ui.sample && link == "preview-0" ->
        "Đăng ký học phần trên Portal trước 17:00 ngày " +
            dayOf(ui.captureAt).plusDays(7).format(java.time.format.DateTimeFormatter.ofPattern("dd/MM/yyyy")) +
            ".\n\nSinh viên kiểm tra điều kiện tiên quyết trước khi đăng ký."
    ui.sample && link == "preview-0" -> "Sinh viên đăng ký trên Portal theo khung giờ của từng khoá. Kiểm tra học phí và điều kiện tiên quyết trước khi đăng ký.\n\nSau khi hết khung giờ, danh sách lớp được khoá để xếp phòng."
    ui.sample -> withoutRepeat(title, searchText).trim().removePrefix(topic).trim()
    else -> ui.inbox.items.firstOrNull { it.link == link && it.kind == "Tin trường" && it.content.isNotBlank() }
        ?.let { withoutRepeat(title, it.content) } ?: hints.map { it.quote }.distinct().joinToString("\n\n")
}

/** Who published a post, from its address, named as the desktop names them. */
internal fun newsSource(link: String): String {
    val host = runCatching { java.net.URI(link).host }.getOrNull()?.lowercase()?.removePrefix("www.") ?: return ""
    return when (host.removeSuffix(".hcmus.edu.vn")) {
        "hcmus.edu.vn" -> "HCMUS"
        "ctsv" -> "CTSV"
        "ktdbcl" -> "Khảo thí"
        "ctda" -> "CTĐA"
        "fit" -> "Khoa CNTT"
        "math" -> "Khoa Toán – Tin học"
        "phys", "oceanology", "vlhn-hcmus.com" -> "Khoa Vật lý"
        "fetel" -> "Khoa ĐTVT"
        "mst" -> "Khoa KH&CN Vật liệu"
        "chemistry" -> "Khoa Hóa học"
        "fbb" -> "Khoa Sinh học"
        "geology" -> "Khoa Địa chất"
        "environment" -> "Khoa Môi trường"
        "fis" -> "Khoa KH Liên ngành"
        else -> ""
    }
}

/** A reminder the student set wins over the day the post names. */
internal fun NewsPost.dueDay(personal: List<PersonalTask>): LocalDate? = (knownDue(link, personal) ?: due?.day)?.let(::dayOf)

/** The posts to act on within two weeks, the nearest first and three at most. An event or a job
 *  counts only once the student saved it, set a reminder or chose its topic ([all]). */
internal fun soonPosts(posts: List<NewsPost>, personal: List<PersonalTask>, today: LocalDate, all: Boolean = false): List<NewsPost> = posts
    .filter { it.hidden == null && it.due?.expired != true && (all || it.duty || it.saved || knownDue(it.link, personal) != null) }
    .mapNotNull { post -> post.dueDay(personal)?.takeIf { ChronoUnit.DAYS.between(today, it) in 0..14 }?.let { it to post } }
    .sortedBy { it.first }.take(3).map { it.second }

/** How long is left on a post's deadline, as the desktop says it. */
internal fun timeLeft(due: LocalDate, expired: Boolean, today: LocalDate): String {
    val days = ChronoUnit.DAYS.between(today, due)
    return when {
        expired || days < 0 -> "đã hết hạn"
        days == 0L -> "hạn hôm nay"
        days == 1L -> "hạn ngày mai"
        days <= 14 -> "còn $days ngày"
        else -> "hạn ${due.dayOfMonth}/${due.monthValue}" + if (due.year == today.year) "" else "/${due.year}"
    }
}

/** A post's text with a blank line between paragraphs, and numbered items written inline set apart. */
internal fun readableBody(text: String): String = text
    .replace(Regex("""(?<=[:;.])[ \t]+(?=\d{1,2}[.)] )"""), "\n")
    .lines().map(String::trim).filter(String::isNotEmpty).joinToString("\n\n")

private fun NewsPost.byline(today: LocalDate, sample: Boolean, detail: Boolean = false): String {
    val date = dayOf(day)
    val posted = when (date) {
        today -> "hôm nay"
        today.minusDays(1) -> "hôm qua"
        else -> shortDate(date) + if (date.year == today.year) "" else "/${date.year}"
    }
    val source = if (sample && link == "preview-0") "Phòng Đào tạo" else newsSource(link)
    return listOfNotNull(source.takeIf(String::isNotEmpty), posted, (hidden ?: reason).takeIf { detail }, "đã lưu".takeIf { detail && saved }).distinct().joinToString(", ").replaceFirstChar(Char::uppercaseChar)
}

@Composable
private fun NewsPost.hints(sample: Boolean, today: LocalDate): List<uniffi.lumus_core.DeadlineHint> {
    if (sample) return emptyList()
    val hints by produceState(emptyList<uniffi.lumus_core.DeadlineHint>(), link, searchText, today) {
        value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
            try {
                uniffi.lumus_core.newsReminder(link).hints
            } catch (_: uniffi.lumus_core.LumusException) { emptyList() }
        }
    }
    return hints
}

/** A day on a small calendar leaf. */
@Composable
private fun PostDate(date: LocalDate, on: Boolean = true) {
    Column(Modifier.widthIn(min = 46.dp).heightIn(min = 50.dp).background(if (on) lumus.blues else lumus.soft, RoundedCornerShape(13.dp))
        .padding(horizontal = 3.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        val ink = if (on) lumus.blue else lumus.ink2
        Text("Tháng ${date.monthValue}", color = ink, style = lumusStyle(10.5f, 1.2f, -.01f, FontWeight.Medium))
        Text(date.dayOfMonth.toString(), color = ink, style = lumusStyle(21f, 1.15f, -.02f, FontWeight.SemiBold))
    }
}

internal fun postActions(post: NewsPost, model: LumusModel, missed: () -> Unit) = listOf(
    MenuAction(if (post.saved) "Bỏ lưu" else "Lưu tin", "bookmark") { model.bookmark(post.link) },
    MenuAction("Nhắc tôi", "clock") { model.remind(post.link) },
    MenuAction("Lumus bỏ sót điều gì?", "message", missed),
    if (post.ignored) MenuAction("Quan tâm lại", "bell") { model.ignore(post.link) }
    else MenuAction("Không quan tâm", "eye-off") { model.hideNews(post.link) },
)

@Composable
private fun NewsPost.MissedReport(body: String) = InlineReport(
    Correction(uniffi.lumus_core.AiPlace.MISSED, link, "$title\n$body", link = link),
    Modifier.padding(horizontal = Edge), "Lumus bỏ sót điều gì?", opened = true,
)

@Composable
private fun NewsRow(post: NewsPost, ui: UiState, model: LumusModel, soon: Boolean) {
    val today = dayOf(now())
    val due = post.dueDay(ui.personal)
    val expired = post.due?.expired == true
    var missed by rememberSaveable(post.link) { mutableStateOf(false) }
    val touch = remember { MutableInteractionSource() }
    val held by touch.collectIsPressedAsState()
    MenuRow(postActions(post, model) { missed = true }, { model.go(Screen.Article(post)) }, touch) {
        Row(Modifier.fillMaxWidth().padding(horizontal = RowPad, vertical = 9.dp).heightIn(min = 44.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            if (soon && due != null) PostDate(due)
            else Box(Modifier.width(46.dp), contentAlignment = Alignment.Center) { TopicThing(post.topic, 40.dp, held, post.unread) }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                Text(wide(post.headline, -.016f), style = lumusStyle(16.5f, 1.32f, -.016f, if (post.unread) FontWeight.SemiBold else FontWeight.Normal),
                    color = if (post.hidden != null) lumus.ink2 else lumus.ink, maxLines = 3, overflow = TextOverflow.Ellipsis,
                    modifier = if (post.unread) Modifier.semantics { stateDescription = "Chưa đọc" } else Modifier)
                // Under a chosen topic every post would say the same.
                val about = listOfNotNull(topicName(post.topic).takeIf { ui.newsTopic == null }, post.hidden?.replaceFirstChar(Char::lowercaseChar))
                if (about.isNotEmpty() || due != null) Text(buildAnnotatedString {
                    append(about.joinToString(", "))
                    if (due != null) {
                        if (about.isNotEmpty()) append(", ")
                        val over = expired || due < today
                        withStyle(if (over) SpanStyle() else SpanStyle(lumus.blue, fontWeight = FontWeight.SemiBold)) { append(timeLeft(due, expired, today)) }
                    }
                }, color = lumus.ink2, style = lumusStyle(13.5f, 1.4f, -.006f))
            }
            if (soon) IconTap({ model.hideNews(post.link) }, Modifier.offset(x = 10.dp)) {
                Icon(icon("close"), "Không quan tâm", Modifier.size(15.dp), tint = lumus.ink2)
            }
        }
    }
    if (missed) post.MissedReport(post.articleText(ui, post.hints(ui.sample, today)))
}

@Composable
private fun NewsBlockView(block: uniffi.lumus_core.NewsBlock, scale: Float, room: Float) {
    if (block.head) {
        Text(block.text, Modifier.padding(top = 20.dp).semantics { heading() }, style = lumusStyle(18f, 1.35f, -.018f, FontWeight.SemiBold))
        return
    }
    if (block.rows.isEmpty()) {
        Row(Modifier.padding(top = if (block.item) 4.dp else 10.dp)) {
            if (block.item) Text("•", Modifier.width(18.dp), color = lumus.ink2, style = lumusStyle(17f, 1.55f, -.012f))
            ArticleText(block.text, null, lumusStyle(17f, 1.55f, -.012f), block.mark)
        }
        return
    }
    val widths = block.widths.map { it.toInt() }
    // Columns that need more than the screen keep their words whole and slide sideways.
    val wide = widths.sum() > room + widths.size
    Column(
        Modifier.padding(vertical = 14.dp).then(
            if (wide) Modifier.horizontalScroll(rememberScrollState()).width((widths.sum() * scale).dp) else Modifier.fillMaxWidth()
        ),
    ) {
        block.rows.forEachIndexed { i, row ->
            var at = 0
            Row(if (i == 0) Modifier.fillMaxWidth().background(lumus.soft, RoundedCornerShape(10.dp)) else Modifier.fillMaxWidth()) {
                for (cell in row) {
                    val share = widths.subList(at, at + cell.span.toInt()).sum()
                    at += cell.span.toInt()
                    // The first row names the columns; one cell across them all names a group of rows.
                    val heading = i == 0 || cell.span.toInt() == widths.size
                    Column(Modifier.weight(share.toFloat())) {
                        if (i > 1 && !cell.joined) Box(Modifier.fillMaxWidth().height(1.dp).background(lumus.line))
                        Box(Modifier.padding(horizontal = 8.dp, vertical = 8.dp)) {
                            ArticleText(cell.text, null, lumusStyle(15f, 1.45f, -.01f, if (heading) FontWeight.SemiBold else FontWeight.Normal))
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun Article(post: NewsPost, ui: UiState, modifier: Modifier, model: LumusModel, missed: Boolean) {
    val context = LocalContext.current
    val today = dayOf(now())
    val hints = post.hints(ui.sample, today)
    val scope = rememberCoroutineScope()
    val scroll = rememberScrollState()
    val reduced = LocalReducedMotion.current
    // Its light in the list goes out once the page has slid over it.
    LaunchedEffect(post.link) { delay(400); model.opened(post.link) }
    // On a low screen the button scrolls with the text instead of holding a third of it.
    val low = LocalConfiguration.current.screenHeightDp < 480
    @Composable fun original() = Pill("Mở bài gốc", { if (!ui.sample) openLink(context, post.link) else model.notify("Tin mẫu không có bài gốc.") },
        Modifier.padding(horizontal = Edge, vertical = 8.dp).fillMaxWidth())
    val scale = LocalDensity.current.fontScale
    val width = LocalConfiguration.current.screenWidthDp - 2 * Edge.value
    val article by produceState<List<uniffi.lumus_core.NewsBlock>?>(null, post.link, post.searchText, width, scale) {
        value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { uniffi.lumus_core.newsArticle(post.link, width / scale) }
    }
    // Empty until it is read from the store, so the page does not show its words twice.
    val body = article?.ifEmpty {
        readableBody(post.articleText(ui, hints)).split("\n\n").filter(String::isNotBlank)
            .map { uniffi.lumus_core.NewsBlock(it, false, false, null, emptyList(), emptyList()) }
    }
    val rail = remember(post.link) { Rail() }
    fun show(y: Float) = scope.launch {
        val to = (scroll.value + y).toInt()
        if (reduced) scroll.scrollTo(to) else scroll.animateScrollTo(to)
    }
    Column(modifier.page()) {
        FadingColumn(
            Modifier.weight(1f).onGloballyPositioned { rail.top = it.positionInWindow().y; rail.height = it.size.height },
            contentPadding = PaddingValues(top = 10.dp, bottom = 24.dp), state = scroll,
        ) {
            Column(Modifier.padding(horizontal = Edge)) {
                TopicThing(post.topic, 56.dp, awake = true, modifier = Modifier.padding(start = 2.dp, top = 4.dp, bottom = 12.dp))
                Text(wide(post.title, -.024f), Modifier.semantics { heading() }, style = lumusStyle(25f, 1.27f, -.024f, FontWeight.SemiBold))
                Text(post.byline(today, ui.sample, detail = true), Modifier.padding(top = 5.dp, bottom = 18.dp),
                    color = lumus.ink2, style = MaterialTheme.typography.bodyLarge)
            }
            if (missed) post.MissedReport(post.articleText(ui, hints))
            Column(Modifier.padding(horizontal = Edge)) {
                val due = post.dueDay(ui.personal)
                if (due != null) {
                    val over = post.due?.expired == true || due < today
                    DueCard(
                        due, timeLeft(due, over, today).replaceFirstChar(Char::uppercaseChar) + post.due?.time.orEmpty().let { if (it.isEmpty()) "" else ", lúc $it" },
                        over, post.due?.quote.orEmpty(), if (body.orEmpty().any { it.mark != null }) ({ show(rail.cited - rail.top - rail.height * .35f) }) else null,
                    ) { model.remind(post.link) }
                }
                post.audience?.let {
                    Muted("Dành cho", Modifier.padding(top = 2.dp), small = true)
                    Text(it, Modifier.padding(bottom = 6.dp), style = lumusStyle(16.5f, 1.5f, -.012f))
                }
                if (body == null) Spacer(Modifier.height(1.dp))
                else if (body.isEmpty()) Muted("Mở bài gốc để đọc nội dung.")
                else {
                    val heads = body.count { it.head }
                    val railed = heads > 2
                    val room = (width - if (railed) 26 else 0) / scale
                    Column((if (railed) Modifier.threaded(rail, scroll) else Modifier).fillMaxWidth()) {
                        var n = 0
                        for (block in body) {
                            val at = if (block.head) n++ else -1
                            val spot = when {
                                at >= 0 -> Modifier.onPlaced { rail.knots[at] = it.positionInParent().y }
                                    .then(if (railed) Modifier.clickable(onClickLabel = "Cuộn tới mục này") { show(rail.start + (rail.knots[at] ?: 0f) - rail.top) } else Modifier)
                                block.mark != null -> Modifier.onGloballyPositioned { rail.cited = it.positionInWindow().y }
                                else -> Modifier
                            }
                            Box(spot) { NewsBlockView(block, scale, room) }
                        }
                    }
                }
                if (post.attached) Row(Modifier.padding(top = 18.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Icon(icon("file"), null, Modifier.size(20.dp), tint = lumus.ink2)
                    Muted("Bài gốc có tệp đính kèm")
                }
            }
            if (low) original()
        }
        if (!low) original()
    }
}

/** The day something is due, where the post says so, and the reminder. */
@Composable
private fun DueCard(day: LocalDate, left: String, over: Boolean, quote: String, cite: (() -> Unit)?, remind: () -> Unit) {
    // Large text needs the whole width for its words.
    val stacked = LocalDensity.current.fontScale > 1.2f
    Column(Modifier.padding(bottom = 14.dp).fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(lumus.soft)
        .then(if (cite != null) Modifier.clickable(onClickLabel = "Xem câu ghi hạn", onClick = cite) else Modifier).padding(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(13.dp)) {
            PostDate(day, !over)
            Column(Modifier.weight(1f)) {
                Text(left, style = lumusStyle(16f, 1.4f, -.014f, FontWeight.SemiBold))
                if (cite != null) Text("Xem câu ghi hạn", color = lumus.blue, style = lumusStyle(14f, 1.4f, -.008f, FontWeight.Medium))
                else if (quote.isNotEmpty()) Muted(quote, small = true, maxLines = 2)
            }
            if (!over && !stacked) Pill("Nhắc tôi", remind, primary = true, height = 46.dp)
        }
        if (!over && stacked) Pill("Nhắc tôi", remind, Modifier.padding(top = 10.dp).fillMaxWidth(), primary = true, height = 48.dp)
    }
}

/** Where the parts of a long post are, for the thread beside them. Lengths are px, in the window unless they are knots. */
private class Rail {
    var top by mutableFloatStateOf(0f)
    var height by mutableIntStateOf(0)
    var start by mutableFloatStateOf(0f)
    var cited by mutableFloatStateOf(0f)
    val knots = mutableStateMapOf<Int, Float>()
}

/** A thread beside a long post with a knot at each part. Its light follows the reading. */
@Composable
private fun Modifier.threaded(rail: Rail, scroll: ScrollState): Modifier {
    val reduced = LocalReducedMotion.current
    val at = remember { Animatable(0f) }
    var long by remember { mutableIntStateOf(0) }
    val edge = with(LocalDensity.current) { 10.dp.toPx() }
    LaunchedEffect(rail, reduced) {
        snapshotFlow {
            val end = (long - edge).coerceAtLeast(edge)
            if (!scroll.canScrollForward && scroll.value > 0) end else (rail.top - rail.start + rail.height * .3f).coerceIn(edge, end)
        }.collectLatest { at.animateTo(it, calm(reduced, spring(.85f, 140f))) }
    }
    val ink = threads
    return onGloballyPositioned { rail.start = it.positionInWindow().y; long = it.size.height }
        .drawBehind {
            val x = 8.dp.toPx()
            val y = at.value
            val pull = (at.velocity * .004f).coerceIn(-5f, 5f).dp.toPx()
            val reach = 26.dp.toPx()
            val line = Path().apply {
                moveTo(x, 4.dp.toPx())
                lineTo(x, (y - reach).coerceAtLeast(4.dp.toPx()))
                quadraticTo(x, y - reach / 3, x + pull, y)
                quadraticTo(x, y + reach / 3, x, (y + reach).coerceAtMost(size.height))
                lineTo(x, size.height)
            }
            drawPath(line, ink.thread, style = Stroke(2.dp.toPx(), cap = StrokeCap.Round))
            for (knot in rail.knots.values) {
                // The first line of a heading, under the space above it.
                val k = knot + 32.dp.toPx()
                if (abs(k - y) > 10.dp.toPx()) drawCircle(if (k < y) ink.lit else ink.edge, 4.dp.toPx(), Offset(x, k))
            }
            bead(Offset(x + pull, y), 6.5.dp.toPx(), 1f, ink, if (abs(at.velocity) > 90.dp.toPx()) 1f else 0f)
        }
        .padding(start = 26.dp)
}
